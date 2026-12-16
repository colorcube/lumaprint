//! Canvas zoom in physical size: *Fit* (the sheet fits the window, default) or a factor of the
//! real paper size (`100 %` = an A5 sheet on screen is as large as a real A5 sheet), panning of
//! a sheet larger than the window, and the screen calibration that makes `100 %` exact.

use egui::{Pos2, Rect, RichText, Ui, Vec2};
use lumaprint_i18n::tr;

use crate::{Tokens, locale_drag};

/// Smallest and largest zoom factor of the real size.
pub const ZOOM_MIN: f32 = 0.1;
pub const ZOOM_MAX: f32 = 8.0;
/// Zoom steps offered in the zoom box and used by *Zoom in / out*.
pub const ZOOM_PRESETS: [f32; 9] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0];
/// Zoom factor per wheel notch (`Ctrl + wheel`).
const WHEEL_STEP: f32 = 1.12;

/// Screen points per millimeter without calibration: the nominal 96 points per inch.
pub const NOMINAL_POINTS_PER_MM: f32 = 96.0 / 25.4;

/// A monitor whose size was read from its EDID.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedScreen {
    /// Monitor name (EDID), several joined with ` / ` when the match is ambiguous.
    pub name: String,
    pub width_mm: u32,
    pub height_mm: u32,
    /// Physical screen pixels per millimeter.
    pub pixels_per_mm: f32,
    /// Several connected monitors with the same resolution but a different size: the value is
    /// their average.
    pub ambiguous: bool,
}

/// Native resolution and size of a monitor from its EDID block.
#[derive(Debug, Clone, PartialEq)]
struct EdidScreen {
    name: String,
    pixels: [u32; 2],
    mm: [u32; 2],
}

/// Reads the preferred resolution (first detailed timing descriptor) and the image size in
/// millimeters from an EDID block. Falls back to the whole centimeters of bytes 21/22 when the
/// descriptor has no size, and rejects sizes that are clearly an aspect ratio.
fn parse_edid(e: &[u8]) -> Option<EdidScreen> {
    const HEADER: [u8; 8] = [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];
    if e.len() < 128 || e[..8] != HEADER {
        return None;
    }
    let d = &e[54..72];
    if d[0] == 0 && d[1] == 0 {
        return None;
    }
    let hi = |b: u8| u32::from(b >> 4) << 8;
    let lo = |b: u8| u32::from(b & 0x0F) << 8;
    let pixels = [u32::from(d[2]) | hi(d[4]), u32::from(d[5]) | hi(d[7])];
    let mut mm = [u32::from(d[12]) | hi(d[14]), u32::from(d[13]) | lo(d[14])];
    if mm[0] == 0 || mm[1] == 0 {
        mm = [u32::from(e[21]) * 10, u32::from(e[22]) * 10];
    }
    if pixels[0] == 0 || mm[0] == 0 || mm[1] == 0 {
        return None;
    }
    // Plausible: 38 to 760 dpi (otherwise e.g. "16 × 9" as aspect ratio).
    let ppm = pixels[0] as f32 / mm[0] as f32;
    if !(1.5..=30.0).contains(&ppm) {
        return None;
    }
    let name = e[54..126]
        .as_chunks::<18>()
        .0
        .iter()
        .find(|c| c[..3] == [0, 0, 0] && c[3] == 0xFC)
        .map(|c| {
            // Ends at a line feed, padded with spaces.
            let text = c[5..18].split(|b| *b == b'\n').next().unwrap_or_default();
            String::from_utf8_lossy(text).trim().to_string()
        })
        .unwrap_or_default();
    Some(EdidScreen { name, pixels, mm })
}

/// Picks the monitor showing the window among `screens` by its resolution `monitor_px`
/// (physical pixels; Wayland does not tell where the window is). Rotated monitors match with
/// swapped axes. Several matches with different sizes give their average, marked ambiguous.
fn match_screen(screens: &[EdidScreen], monitor_px: Option<[u32; 2]>) -> Option<DetectedScreen> {
    let matches: Vec<(&EdidScreen, bool)> = screens
        .iter()
        .filter_map(|s| match monitor_px {
            None => Some((s, false)),
            Some(px) if s.pixels == px => Some((s, false)),
            Some(px) if s.pixels == [px[1], px[0]] => Some((s, true)),
            Some(_) => None,
        })
        .collect();
    let ppm = |s: &EdidScreen| s.pixels[0] as f32 / s.mm[0] as f32;
    let (first, rotated) = *matches.first()?;
    let values: Vec<f32> = matches.iter().map(|(s, _)| ppm(s)).collect();
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    let ambiguous = values.iter().any(|v| (v / mean - 1.0).abs() > 0.005);
    let mut names: Vec<&str> = matches.iter().map(|(s, _)| s.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    // Average size (equal to the single monitor's size when unambiguous).
    let n = matches.len() as u32;
    let avg = |axis: usize| matches.iter().map(|(s, _)| s.mm[axis]).sum::<u32>() / n;
    let [w, h] = if rotated {
        [avg(1), avg(0)]
    } else {
        [avg(0), avg(1)]
    };
    Some(DetectedScreen {
        name: if ambiguous {
            names.join(" / ")
        } else {
            first.name.clone()
        },
        width_mm: w,
        height_mm: h,
        pixels_per_mm: mean,
        ambiguous,
    })
}

/// Reads the EDID of every connected monitor (Linux: `/sys/class/drm`, independent of Wayland
/// or X11) and picks the one with the resolution `monitor_px`.
#[must_use]
pub fn detect_screen(monitor_px: Option<[u32; 2]>) -> Option<DetectedScreen> {
    #[cfg(target_os = "linux")]
    {
        let mut screens = Vec::new();
        for entry in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
            let dir = entry.path();
            let connected =
                std::fs::read_to_string(dir.join("status")).is_ok_and(|s| s.trim() == "connected");
            if !connected {
                continue;
            }
            if let Some(screen) = std::fs::read(dir.join("edid"))
                .ok()
                .and_then(|e| parse_edid(&e))
            {
                screens.push(screen);
            }
        }
        match_screen(&screens, monitor_px)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = monitor_px;
        None
    }
}

/// Screen scale for the real-size zoom: a manual calibration, else the size read from the
/// monitor (EDID), else the nominal 96 points per inch.
#[derive(Debug, Clone)]
pub struct ScreenScale {
    /// Manual calibration: physical screen pixels per millimeter (persisted by the app).
    pub calibration: Option<f32>,
    detected: Option<DetectedScreen>,
    /// Monitor resolution the detection ran for (`None` = not run yet).
    detected_for: Option<Option<[u32; 2]>>,
    /// Length entered in the calibration window.
    measured_mm: f64,
}

impl Default for ScreenScale {
    fn default() -> Self {
        Self {
            calibration: None,
            detected: None,
            detected_for: None,
            measured_mm: 100.0,
        }
    }
}

impl ScreenScale {
    /// With a saved manual calibration (physical screen pixels per millimeter).
    #[must_use]
    pub fn with_calibration(calibration: Option<f32>) -> Self {
        Self {
            calibration,
            ..Self::default()
        }
    }

    /// Detects the monitor again when the window moved to a monitor with another resolution.
    /// Call once per frame.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        let monitor_px = ctx.input(|i| {
            let vp = i.viewport();
            let scale = vp.native_pixels_per_point.unwrap_or(1.0);
            vp.monitor_size
                .map(|s| [(s.x * scale).round() as u32, (s.y * scale).round() as u32])
        });
        if self.detected_for != Some(monitor_px) {
            self.detected = detect_screen(monitor_px);
            self.detected_for = Some(monitor_px);
        }
    }

    /// The monitor detected from its EDID, if any.
    #[must_use]
    pub fn detected(&self) -> Option<&DetectedScreen> {
        self.detected.as_ref()
    }

    /// Physical screen pixels per millimeter in use (calibration, else detection).
    #[must_use]
    pub fn pixels_per_mm(&self) -> Option<f32> {
        self.calibration
            .filter(|v| v.is_finite() && *v > 0.5)
            .or(self.detected.as_ref().map(|d| d.pixels_per_mm))
    }

    /// Screen points per millimeter for `pixels_per_point` (egui points to physical pixels).
    #[must_use]
    pub fn points_per_mm(&self, pixels_per_point: f32) -> f32 {
        self.pixels_per_mm()
            .map_or(NOMINAL_POINTS_PER_MM, |px_per_mm| {
                px_per_mm / pixels_per_point.max(0.1)
            })
    }
}

/// `factor` as a whole percentage (`1.5` → `150 %`).
fn format_percent(factor: f32) -> String {
    format!("{:.0} %", factor * 100.0)
}

/// Zoom of the sheet canvas.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum CanvasZoom {
    /// The sheet fits the window (default).
    #[default]
    Fit,
    /// Factor of the real paper size (`1.0` = 100 % = actual size).
    Real(f32),
}

/// Zoom and pan of the sheet canvas. Call [`CanvasView::layout`] when drawing the canvas and
/// [`CanvasView::handle_input`] after it.
#[derive(Debug, Clone, Copy)]
pub struct CanvasView {
    pub zoom: CanvasZoom,
    /// Offset of the sheet center from the canvas center, in points (only while the sheet is
    /// larger than the canvas).
    pub pan: Vec2,
    /// Screen points per millimeter (from the calibration).
    pub points_per_mm: f32,
    /// Scale of *Fit* in the last layout (points per mm), for the zoom box and zoom steps.
    fit_scale: f32,
    /// Canvas area and sheet rectangle of the last layout.
    last_area: Rect,
    last_sheet: Rect,
}

impl Default for CanvasView {
    fn default() -> Self {
        Self {
            zoom: CanvasZoom::Fit,
            pan: Vec2::ZERO,
            points_per_mm: NOMINAL_POINTS_PER_MM,
            fit_scale: NOMINAL_POINTS_PER_MM,
            last_area: Rect::NOTHING,
            last_sheet: Rect::NOTHING,
        }
    }
}

impl CanvasView {
    /// Scale in points per millimeter for the current zoom.
    #[must_use]
    pub fn scale(&self) -> f32 {
        match self.zoom {
            CanvasZoom::Fit => self.fit_scale,
            CanvasZoom::Real(f) => f * self.points_per_mm,
        }
    }

    /// The current zoom as a factor of the real size (`1.0` = 100 %).
    #[must_use]
    pub fn real_factor(&self) -> f32 {
        self.scale() / self.points_per_mm.max(0.01)
    }

    /// The current zoom relative to *Fit* (`1.0` = fits the window), e.g. for preview quality.
    #[must_use]
    pub fn relative_to_fit(&self) -> f32 {
        self.scale() / self.fit_scale.max(0.01)
    }

    /// Places a sheet of `size_mm` in `area`, leaving `margin` points around it in *Fit*.
    /// Returns the sheet rectangle on screen and the scale (points per mm).
    pub fn layout(&mut self, area: Rect, size_mm: Vec2, margin: f32) -> (Rect, f32) {
        let inner = area.shrink(margin);
        let size_mm = size_mm.max(Vec2::splat(1.0));
        self.fit_scale = (inner.width() / size_mm.x)
            .min(inner.height() / size_mm.y)
            .max(0.05);
        let scale = self.scale();
        let size = size_mm * scale;
        // Pan only along an axis on which the sheet is larger than the canvas.
        let overflow = size - inner.size();
        let clamp = |pan: f32, over: f32| {
            // (Half a point of tolerance: Fit touches the canvas edge along one axis.)
            if over <= 0.5 {
                0.0
            } else {
                pan.clamp(-over * 0.5, over * 0.5)
            }
        };
        self.pan = Vec2::new(clamp(self.pan.x, overflow.x), clamp(self.pan.y, overflow.y));
        let sheet = Rect::from_center_size(area.center() + self.pan, size);
        self.last_area = area;
        self.last_sheet = sheet;
        (sheet, scale)
    }

    /// Sets a zoom factor of the real size, keeping the screen point `anchor` (e.g. the mouse
    /// pointer) over the same spot of the sheet. Without anchor the canvas center stays.
    pub fn set_real(&mut self, factor: f32, anchor: Option<Pos2>) {
        let old_scale = self.scale();
        // Limits, widened around Fit for very small or very large sheets.
        let fit = self.fit_scale / self.points_per_mm.max(0.01);
        let factor = factor.clamp(ZOOM_MIN.min(fit * 0.5), ZOOM_MAX.max(fit * 4.0));
        self.zoom = CanvasZoom::Real(factor);
        let new_scale = self.scale();
        if self.last_sheet.is_positive() && old_scale > 0.0 {
            let anchor = anchor.unwrap_or(self.last_area.center());
            // Sheet position under the anchor stays under the anchor.
            let rel = (anchor - self.last_sheet.center()) / old_scale;
            let new_center = anchor - rel * new_scale;
            self.pan = new_center - self.last_area.center();
        }
    }

    pub fn fit(&mut self) {
        self.zoom = CanvasZoom::Fit;
        self.pan = Vec2::ZERO;
    }

    /// Next larger zoom step.
    pub fn zoom_in(&mut self) {
        let cur = self.real_factor();
        let next = ZOOM_PRESETS
            .into_iter()
            .find(|p| *p > cur * 1.01)
            .unwrap_or(ZOOM_MAX);
        self.set_real(next, None);
    }

    /// Next smaller zoom step.
    pub fn zoom_out(&mut self) {
        let cur = self.real_factor();
        let next = ZOOM_PRESETS
            .into_iter()
            .rev()
            .find(|p| *p < cur * 0.99)
            .unwrap_or(ZOOM_MIN);
        self.set_real(next, None);
    }

    /// `Ctrl + wheel` / pinch zooms around the pointer, the wheel without modifier and the
    /// middle mouse button pan a sheet that is larger than the canvas. `Shift + wheel` is left
    /// to the frames (zoom inside a frame). Returns whether the view changed.
    pub fn handle_input(&mut self, ui: &Ui) -> bool {
        let area = self.last_area;
        let (zoom_delta, ctrl, shift, scroll, raw_y, pointer, middle_drag) = ui.input(|i| {
            (
                i.zoom_delta(),
                i.modifiers.ctrl || i.modifiers.command,
                i.modifiers.shift,
                i.smooth_scroll_delta,
                i.raw_scroll_delta.y,
                i.pointer.hover_pos(),
                if i.pointer.middle_down() {
                    i.pointer.delta()
                } else {
                    Vec2::ZERO
                },
            )
        });
        let Some(pointer) = pointer.filter(|p| area.contains(*p)) else {
            return false;
        };
        let factor = if (zoom_delta - 1.0).abs() > 0.001 {
            zoom_delta
        } else if ctrl && !shift && raw_y.abs() > 0.01 {
            if raw_y > 0.0 {
                WHEEL_STEP
            } else {
                1.0 / WHEEL_STEP
            }
        } else {
            1.0
        };
        if (factor - 1.0).abs() > 0.001 {
            self.set_real(self.real_factor() * factor, Some(pointer));
            return true;
        }
        let pan = if middle_drag != Vec2::ZERO {
            middle_drag
        } else if !ctrl && !shift {
            scroll
        } else {
            Vec2::ZERO
        };
        if pan != Vec2::ZERO {
            self.pan += pan;
            return true;
        }
        false
    }

    /// Text of the zoom box: `Fit (43 %)` or `150 %`.
    #[must_use]
    pub fn label(&self) -> String {
        let percent = format_percent(self.real_factor());
        match self.zoom {
            CanvasZoom::Fit => format!("{} ({percent})", tr!("Fit")),
            CanvasZoom::Real(_) => percent,
        }
    }
}

/// Zoom box for the main toolbar: *Fit* and the zoom steps of the real size. Returns whether
/// the zoom changed.
pub fn zoom_combo(ui: &mut Ui, view: &mut CanvasView) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt("canvas_zoom_combo")
        .selected_text(view.label())
        .width(110.0)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(view.zoom == CanvasZoom::Fit, tr!("Fit"))
                .on_hover_text(tr!("The sheet fits the window (Ctrl+0)"))
                .clicked()
            {
                view.fit();
                changed = true;
            }
            ui.separator();
            for p in ZOOM_PRESETS {
                let selected = view.zoom == CanvasZoom::Real(p);
                let mut text = format_percent(p);
                if (p - 1.0).abs() < f32::EPSILON {
                    text = format!("{text} – {}", tr!("actual size"));
                }
                if ui.selectable_label(selected, text).clicked() {
                    view.set_real(p, None);
                    changed = true;
                }
            }
        })
        .response
        .on_hover_text(tr!(
            "Zoom: 100 % shows the paper in its real size (calibrate the screen under Settings)"
        ));
    changed
}

/// *Zoom in / out*, *Fit* and *Actual size* entries for the *View* menu. Returns whether the
/// zoom changed (the menu is closed then).
pub fn zoom_menu_entries(ui: &mut Ui, view: &mut CanvasView) -> bool {
    let mut changed = false;
    let entry = |ui: &mut Ui, label: &str, shortcut: &str| {
        let clicked = ui
            .add(egui::Button::new(label).shortcut_text(shortcut))
            .clicked();
        if clicked {
            ui.close_menu();
        }
        clicked
    };
    if entry(ui, tr!("🔍+ Zoom in"), "Ctrl++") {
        view.zoom_in();
        changed = true;
    }
    if entry(ui, tr!("🔍− Zoom out"), "Ctrl+-") {
        view.zoom_out();
        changed = true;
    }
    if entry(ui, tr!("Fit to window"), "Ctrl+0") {
        view.fit();
        changed = true;
    }
    if entry(ui, tr!("Actual size (100 %)"), "") {
        view.set_real(1.0, None);
        changed = true;
    }
    changed
}

/// Screen calibration: a bar that should be 100 mm long. The user measures it with a ruler
/// and enters the measured length. Shows the monitor size read from the EDID. Returns whether
/// the calibration changed.
pub fn screen_calibration_controls(ui: &mut Ui, t: &Tokens, screen: &mut ScreenScale) -> bool {
    const BAR_MM: f32 = 100.0;
    let ppp = ui.ctx().pixels_per_point();
    let ppm = screen.points_per_mm(ppp);
    ui.label(tr!(
        "Hold a ruler against the screen and measure the bar below. With a correct calibration it is exactly 100 mm long, and 100 % zoom shows the paper in its real size."
    ));
    ui.add_space(8.0);
    let bar_len = BAR_MM * ppm;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_len, 28.0), egui::Sense::hover());
    let p = ui.painter();
    let y = rect.center().y;
    let stroke = egui::Stroke::new(2.0_f32, t.text);
    p.line_segment(
        [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
        stroke,
    );
    for i in 0..=10 {
        let x = rect.left() + bar_len * i as f32 / 10.0;
        let h = if i % 5 == 0 { 12.0 } else { 6.0 };
        p.line_segment([Pos2::new(x, y - h), Pos2::new(x, y + h)], stroke);
    }
    ui.add_space(8.0);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(tr!("Measured length:"));
        ui.add(
            locale_drag(&mut screen.measured_mm)
                .range(20.0..=400.0)
                .speed(0.2)
                .suffix(" mm"),
        );
        if ui.button(tr!("Apply")).clicked() && screen.measured_mm > 1.0 {
            screen.calibration = Some(bar_len * ppp / screen.measured_mm as f32);
            screen.measured_mm = f64::from(BAR_MM);
            changed = true;
        }
        if ui
            .add_enabled(
                screen.calibration.is_some(),
                egui::Button::new(tr!("Reset")),
            )
            .on_hover_text(tr!("Back to the size reported by the monitor"))
            .clicked()
        {
            screen.calibration = None;
            screen.measured_mm = f64::from(BAR_MM);
            changed = true;
        }
    });
    let dpi = |px_per_mm: f32| format!("{:.0}", px_per_mm * 25.4);
    let detected = match screen.detected() {
        Some(d) => {
            let mut text = tr!(
                "Monitor: {name}, {w} × {h} mm ({dpi} dpi)",
                name = d.name,
                w = d.width_mm,
                h = d.height_mm,
                dpi = dpi(d.pixels_per_mm)
            );
            if d.ambiguous {
                text.push_str(&format!(
                    " – {}",
                    tr!("approximate: several monitors with the same resolution")
                ));
            }
            text
        }
        None => tr!("The monitor reports no size (nominal 96 dpi)").to_string(),
    };
    ui.label(RichText::new(detected).small().color(t.text_dim));
    if let Some(v) = screen.calibration {
        ui.label(
            RichText::new(tr!("Calibrated by hand: {dpi} dpi", dpi = dpi(v)))
                .small()
                .color(t.text_dim),
        );
    }
    changed
}

/// Window around [`screen_calibration_controls`]. Returns whether the calibration changed.
pub fn screen_calibration_window(
    ctx: &egui::Context,
    t: &Tokens,
    open: &mut bool,
    screen: &mut ScreenScale,
) -> bool {
    let mut changed = false;
    egui::Window::new(tr!("Calibrate screen"))
        .id(egui::Id::new("screen_calibration_window"))
        .open(open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.set_max_width(460.0);
            changed = screen_calibration_controls(ui, t, screen);
        });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> CanvasView {
        let mut v = CanvasView {
            points_per_mm: 4.0,
            ..CanvasView::default()
        };
        v.layout(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(500.0, 400.0)),
            Vec2::new(210.0, 297.0),
            0.0,
        );
        v
    }

    #[test]
    fn real_size_uses_calibration() {
        let mut v = view();
        v.set_real(1.0, None);
        let (sheet, scale) = v.layout(v.last_area, Vec2::new(210.0, 297.0), 0.0);
        assert!((scale - 4.0).abs() < 1e-4);
        assert!((sheet.width() - 840.0).abs() < 1e-3);
    }

    #[test]
    fn fit_centers_and_pan_is_clamped() {
        let mut v = view();
        v.pan = Vec2::new(1000.0, 1000.0);
        let (sheet, _) = v.layout(v.last_area, Vec2::new(210.0, 297.0), 0.0);
        // Fit: no overflow, pan reset, sheet centered.
        assert_eq!(v.pan, Vec2::ZERO);
        assert!((sheet.center().x - 250.0).abs() < 1e-3);

        v.set_real(2.0, None);
        v.pan = Vec2::new(1.0e6, -1.0e6);
        let (sheet, _) = v.layout(v.last_area, Vec2::new(210.0, 297.0), 0.0);
        // The sheet still covers the canvas: its edge is at the canvas edge.
        assert!((sheet.left() - 0.0).abs() < 1e-2);
        assert!((sheet.bottom() - 400.0).abs() < 1e-2);
    }

    #[test]
    fn zoom_steps_follow_presets() {
        let mut v = view();
        v.set_real(1.0, None);
        v.zoom_in();
        assert_eq!(v.zoom, CanvasZoom::Real(1.5));
        v.zoom_out();
        v.zoom_out();
        assert_eq!(v.zoom, CanvasZoom::Real(0.75));
    }

    /// EDID block with a preferred mode of `px` and an image size of `mm`.
    fn edid(px: [u32; 2], mm: [u32; 2], name: &str) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        e[21] = (mm[0] / 10) as u8;
        e[22] = (mm[1] / 10) as u8;
        let d = &mut e[54..72];
        d[0] = 0x01;
        d[2] = (px[0] & 0xFF) as u8;
        d[4] = ((px[0] >> 8) << 4) as u8;
        d[5] = (px[1] & 0xFF) as u8;
        d[7] = ((px[1] >> 8) << 4) as u8;
        d[12] = (mm[0] & 0xFF) as u8;
        d[13] = (mm[1] & 0xFF) as u8;
        d[14] = (((mm[0] >> 8) << 4) | (mm[1] >> 8)) as u8;
        let n = &mut e[72..90];
        n[3] = 0xFC;
        for (i, b) in name
            .bytes()
            .chain(std::iter::once(b'\n'))
            .take(13)
            .enumerate()
        {
            n[5 + i] = b;
        }
        e
    }

    #[test]
    fn edid_gives_millimeters_and_name() {
        let s = parse_edid(&edid([3840, 2160], [708, 399], "LEN P32u-10"));
        assert_eq!(
            s,
            Some(EdidScreen {
                name: "LEN P32u-10".into(),
                pixels: [3840, 2160],
                mm: [708, 399],
            })
        );
        // Aspect ratio instead of size is rejected.
        assert_eq!(parse_edid(&edid([1920, 1080], [16, 9], "TV")), None);
        assert_eq!(parse_edid(&[0u8; 64]), None);
    }

    #[test]
    fn screen_is_matched_by_resolution() {
        let screens = [
            parse_edid(&edid([3840, 2160], [708, 399], "A")),
            parse_edid(&edid([2560, 1440], [597, 336], "B")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        let b = match_screen(&screens, Some([2560, 1440]));
        assert_eq!(b.as_ref().map(|d| d.name.as_str()), Some("B"));
        assert!(b.is_some_and(|d| !d.ambiguous && (d.pixels_per_mm - 2560.0 / 597.0).abs() < 1e-4));
        // Rotated monitor: axes swapped.
        let a = match_screen(&screens, Some([2160, 3840]));
        assert!(a.is_some_and(|d| d.width_mm == 399 && d.height_mm == 708));
        assert_eq!(match_screen(&screens, Some([1024, 768])), None);
    }

    #[test]
    fn same_resolution_with_different_size_is_ambiguous() {
        let screens = [
            parse_edid(&edid([3840, 2160], [708, 399], "A")),
            parse_edid(&edid([3840, 2160], [697, 392], "B")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        let d = match_screen(&screens, Some([3840, 2160]));
        assert!(d.is_some_and(|d| d.ambiguous && d.name == "A / B"));
    }

    #[test]
    fn calibration_wins_over_detection() {
        let mut s = ScreenScale::default();
        assert!((s.points_per_mm(2.0) - NOMINAL_POINTS_PER_MM).abs() < 1e-6);
        s.detected = Some(DetectedScreen {
            name: String::new(),
            width_mm: 708,
            height_mm: 399,
            pixels_per_mm: 5.0,
            ambiguous: false,
        });
        assert!((s.points_per_mm(2.0) - 2.5).abs() < 1e-6);
        s.calibration = Some(6.0);
        assert!((s.points_per_mm(2.0) - 3.0).abs() < 1e-6);
    }
}
