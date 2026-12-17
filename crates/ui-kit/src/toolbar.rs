//! Toolbar and canvas buttons, rulers and panel sections shared by LumaPrint and LumaZine.

use crate::Tokens;
use crate::guides::draw_dashed_rect;
use egui::{
    Color32, CornerRadius, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui,
    Vec2,
};
use lumaprint_geom::DisplayUnit;

/// Size of the small framed toolbar buttons (undo/redo, guides, rulers).
const TOOLBAR_BUTTON_SIZE: Vec2 = Vec2::new(28.0, 24.0);

/// Allocates a framed toolbar button and paints its background and border.
/// `active`: `Some(on)` for a toggle, `None` for a plain action. Returns the response, the
/// rect and the color for the icon.
fn toolbar_button(
    ui: &mut Ui,
    tokens: &Tokens,
    enabled: bool,
    active: Option<bool>,
) -> (Response, Rect, Color32) {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(TOOLBAR_BUTTON_SIZE, sense);
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let pressed = enabled && resp.is_pointer_button_down_on();
    let (bg, border, fg) =
        tokens.toggle_colors(active == Some(true) || pressed, resp.hovered(), enabled);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, border),
        StrokeKind::Middle,
    );
    (resp, rect, fg)
}

/// Undo (`is_undo`) or redo toolbar button with a curved arrow.
pub fn undo_redo_button(ui: &mut Ui, tokens: &Tokens, is_undo: bool, enabled: bool) -> Response {
    let (resp, rect, fg) = toolbar_button(ui, tokens, enabled, None);
    let p = ui.painter();

    let c = rect.center();
    let stroke = Stroke::new(1.7_f32, fg);
    let dir: f32 = if is_undo { -1.0 } else { 1.0 };
    let p_tip = Pos2::new(c.x + dir * 5.0, c.y - 2.0);
    let shaft_pts = if is_undo {
        [
            Pos2::new(c.x - 2.0, c.y + 4.5),
            Pos2::new(c.x + 4.5, c.y + 4.5),
            Pos2::new(c.x + 6.0, c.y + 3.0),
            Pos2::new(c.x + 6.0, c.y - 0.5),
            Pos2::new(c.x + 4.5, c.y - 2.0),
            Pos2::new(c.x - 5.0, c.y - 2.0),
        ]
    } else {
        [
            Pos2::new(c.x + 2.0, c.y + 4.5),
            Pos2::new(c.x - 4.5, c.y + 4.5),
            Pos2::new(c.x - 6.0, c.y + 3.0),
            Pos2::new(c.x - 6.0, c.y - 0.5),
            Pos2::new(c.x - 4.5, c.y - 2.0),
            Pos2::new(c.x + 5.0, c.y - 2.0),
        ]
    };
    for seg in shaft_pts.windows(2) {
        p.line_segment([seg[0], seg[1]], stroke);
    }
    p.line_segment(
        [p_tip, Pos2::new(p_tip.x - dir * 3.6, p_tip.y - 3.2)],
        stroke,
    );
    p.line_segment(
        [p_tip, Pos2::new(p_tip.x - dir * 3.6, p_tip.y + 3.2)],
        stroke,
    );

    resp
}

/// Toggle button for the dashed frame guides.
pub fn slot_guides_toggle(ui: &mut Ui, tokens: &Tokens, active: bool) -> Response {
    let (resp, rect, fg) = toolbar_button(ui, tokens, true, Some(active));
    let p = ui.painter();

    let inner = Rect::from_center_size(rect.center(), Vec2::new(16.0, 12.0));
    draw_dashed_rect(p, inner, Stroke::new(1.5_f32, fg), 3.0, 2.0);

    resp
}

/// Toggle button for the rulers.
pub fn rulers_toggle(ui: &mut Ui, tokens: &Tokens, active: bool) -> Response {
    let (resp, rect, fg) = toolbar_button(ui, tokens, true, Some(active));
    let p = ui.painter();

    // Crisp horizontal ruler bar with graduation tick marks
    let r_bar = Rect::from_center_size(rect.center(), Vec2::new(18.0, 9.0));
    let stroke = Stroke::new(1.4_f32, fg);
    p.rect_stroke(r_bar, CornerRadius::same(1), stroke, StrokeKind::Middle);
    for (dx, tick_h) in [
        (-6.0_f32, 4.5_f32),
        (-3.0, 2.8),
        (0.0, 4.5),
        (3.0, 2.8),
        (6.0, 4.5),
    ] {
        let x = r_bar.center().x + dx;
        p.line_segment(
            [
                Pos2::new(x, r_bar.min.y),
                Pos2::new(x, r_bar.min.y + tick_h),
            ],
            Stroke::new(1.2_f32, fg),
        );
    }

    resp
}

/// Icon variants for the frameless top canvas action strip above the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasActionIcon {
    FitSlot,
    FillSlot,
    /// Position of the image in the frame.
    Align,
    Crop,
    RotateLeft,
    RotateRight,
    FlipHorizontal,
    FlipVertical,
    RemoveFromSlot,
}

/// Paints a larger frameless/buttonless vector action icon (`nur Icons ohne Text, etwas größer, keine Buttons`)
/// for the top canvas action strip.
pub fn canvas_action_icon(
    ui: &mut Ui,
    tokens: &Tokens,
    icon: CanvasActionIcon,
    enabled: bool,
    active: bool,
) -> egui::Response {
    let size = Vec2::new(32.0, 32.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };

    // Always the text colour (also with a grey accent the icons stay equally bright); the active
    // mode is underlined in the accent, hover gets a background, *remove* turns the danger colour.
    let fg = if !enabled {
        tokens.text_faint
    } else if icon == CanvasActionIcon::RemoveFromSlot && resp.hovered() {
        tokens.danger
    } else {
        tokens.text
    };
    if enabled && (resp.hovered() || resp.is_pointer_button_down_on()) {
        let bg = if resp.is_pointer_button_down_on() {
            tokens.pressed
        } else {
            tokens.hover
        };
        ui.painter()
            .rect_filled(rect.shrink(1.0), CornerRadius::same(tokens.radius), bg);
    }

    let p = ui.painter();
    let c = rect.center();
    let stroke = Stroke::new(1.85_f32, fg);

    if active && enabled {
        p.line_segment(
            [
                Pos2::new(rect.min.x + 6.0, rect.max.y - 2.0),
                Pos2::new(rect.max.x - 6.0, rect.max.y - 2.0),
            ],
            Stroke::new(2.0_f32, tokens.accent),
        );
    }

    match icon {
        CanvasActionIcon::FitSlot => {
            let outer = Rect::from_center_size(c, Vec2::new(20.0, 15.0));
            let inner = Rect::from_center_size(c, Vec2::new(11.0, 11.0));
            p.rect_stroke(outer, CornerRadius::same(2), stroke, StrokeKind::Middle);
            p.rect_filled(inner, CornerRadius::same(1), fg.gamma_multiply(0.28));
            p.rect_stroke(inner, CornerRadius::same(1), stroke, StrokeKind::Middle);
        }
        CanvasActionIcon::FillSlot => {
            let outer = Rect::from_center_size(c, Vec2::new(20.0, 15.0));
            p.rect_filled(outer, CornerRadius::same(2), fg.gamma_multiply(0.28));
            p.rect_stroke(outer, CornerRadius::same(2), stroke, StrokeKind::Middle);
            for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let tip = Pos2::new(c.x + sx * 6.8, c.y + sy * 4.6);
                p.line_segment([Pos2::new(c.x + sx * 2.2, c.y + sy * 1.4), tip], stroke);
                p.line_segment([tip, Pos2::new(tip.x - sx * 3.0, tip.y)], stroke);
                p.line_segment([tip, Pos2::new(tip.x, tip.y - sy * 3.0)], stroke);
            }
        }
        CanvasActionIcon::Align => {
            // Frame with the image pushed into its top-left corner.
            let outer = Rect::from_center_size(c, Vec2::new(20.0, 15.0));
            p.rect_stroke(outer, CornerRadius::same(2), stroke, StrokeKind::Middle);
            let inner = Rect::from_min_size(outer.min + Vec2::splat(3.0), Vec2::new(8.0, 6.0));
            p.rect_filled(inner, CornerRadius::same(1), fg);
        }
        CanvasActionIcon::Crop => {
            // Two intersecting L-brackets forming the classic crop mark icon
            p.line_segment(
                [
                    Pos2::new(c.x - 5.5, c.y + 8.5),
                    Pos2::new(c.x - 5.5, c.y - 5.5),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x - 5.5, c.y - 5.5),
                    Pos2::new(c.x + 8.5, c.y - 5.5),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x - 8.5, c.y + 5.5),
                    Pos2::new(c.x + 5.5, c.y + 5.5),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x + 5.5, c.y + 5.5),
                    Pos2::new(c.x + 5.5, c.y - 8.5),
                ],
                stroke,
            );
        }
        CanvasActionIcon::RotateLeft => draw_rotate_arrow(p, c, stroke, false),
        CanvasActionIcon::RotateRight => draw_rotate_arrow(p, c, stroke, true),
        CanvasActionIcon::FlipHorizontal => {
            // Vertical mirror axis + left/right triangles
            p.line_segment(
                [Pos2::new(c.x, c.y - 8.5), Pos2::new(c.x, c.y + 8.5)],
                Stroke::new(1.3_f32, fg.gamma_multiply(0.75)),
            );
            let l_a = Pos2::new(c.x - 2.5, c.y - 6.0);
            let l_b = Pos2::new(c.x - 9.0, c.y);
            let l_c = Pos2::new(c.x - 2.5, c.y + 6.0);
            p.line_segment([l_a, l_b], stroke);
            p.line_segment([l_b, l_c], stroke);
            p.line_segment([l_c, l_a], stroke);

            let r_a = Pos2::new(c.x + 2.5, c.y - 6.0);
            let r_b = Pos2::new(c.x + 9.0, c.y);
            let r_c = Pos2::new(c.x + 2.5, c.y + 6.0);
            p.add(egui::Shape::convex_polygon(
                vec![r_a, r_b, r_c],
                fg.gamma_multiply(0.35),
                stroke,
            ));
        }
        CanvasActionIcon::FlipVertical => {
            // Horizontal mirror axis + top/bottom triangles
            p.line_segment(
                [Pos2::new(c.x - 8.5, c.y), Pos2::new(c.x + 8.5, c.y)],
                Stroke::new(1.3_f32, fg.gamma_multiply(0.75)),
            );
            let t_a = Pos2::new(c.x - 6.0, c.y - 2.5);
            let t_b = Pos2::new(c.x, c.y - 9.0);
            let t_c = Pos2::new(c.x + 6.0, c.y - 2.5);
            p.line_segment([t_a, t_b], stroke);
            p.line_segment([t_b, t_c], stroke);
            p.line_segment([t_c, t_a], stroke);

            let b_a = Pos2::new(c.x - 6.0, c.y + 2.5);
            let b_b = Pos2::new(c.x, c.y + 9.0);
            let b_c = Pos2::new(c.x + 6.0, c.y + 2.5);
            p.add(egui::Shape::convex_polygon(
                vec![b_a, b_b, b_c],
                fg.gamma_multiply(0.35),
                stroke,
            ));
        }
        CanvasActionIcon::RemoveFromSlot => {
            let box_r = Rect::from_center_size(c, Vec2::new(16.0, 16.0));
            p.rect_stroke(box_r, CornerRadius::same(2), stroke, StrokeKind::Middle);
            p.line_segment(
                [
                    Pos2::new(c.x - 4.2, c.y - 4.2),
                    Pos2::new(c.x + 4.2, c.y + 4.2),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x + 4.2, c.y - 4.2),
                    Pos2::new(c.x - 4.2, c.y + 4.2),
                ],
                stroke,
            );
        }
    }

    resp
}

/// Circular arrow of the rotate icons: an open circle (gap at the top right for clockwise,
/// mirrored for counter-clockwise) ending in an arrowhead at the top.
fn draw_rotate_arrow(p: &egui::Painter, c: Pos2, stroke: Stroke, clockwise: bool) {
    let r = 7.0_f32;
    let mirror = if clockwise { 1.0 } else { -1.0 };
    // Screen angles (y down): increasing angle runs clockwise. The arc runs from the right
    // (0°) clockwise over the bottom and the left to just before the top (255°).
    let (start, end) = (0.0_f32.to_radians(), 255.0_f32.to_radians());
    let at = |a: f32| Pos2::new(c.x + mirror * r * a.cos(), c.y + r * a.sin());
    let steps = 24;
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| at(start + (end - start) * i as f32 / steps as f32))
        .collect();
    p.add(egui::Shape::line(points, stroke));
    // Arrowhead at the end, pointing along the direction of rotation.
    let tip = at(end);
    let dir = Vec2::new(-mirror * end.sin(), end.cos()).normalized();
    let normal = Vec2::new(-dir.y, dir.x);
    let tip = tip + dir * 2.0;
    p.add(egui::Shape::line(
        vec![
            tip - dir * 4.5 + normal * 3.6,
            tip,
            tip - dir * 4.5 - normal * 3.6,
        ],
        stroke,
    ));
}

/// State of the image in the selected frame, for [`image_action_strip`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ImageActionState {
    /// A frame with an image is selected (otherwise all icons are disabled).
    pub enabled: bool,
    pub fit: bool,
    pub fill: bool,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    /// Offer the crop icon.
    pub crop: bool,
    /// Show the crop icon as active (e.g. while its popup is open).
    pub crop_active: bool,
    /// Offer the align icon (position of the image in the frame).
    pub align: bool,
    /// Show the align icon as active (e.g. while its popup is open).
    pub align_active: bool,
}

/// Vertical divider in an action strip, as high as an icon: unlike `ui.separator()` it does not
/// stretch to (and grow) the strip's height.
fn strip_separator(ui: &mut Ui, t: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 24.0), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0_f32, t.separator),
    );
}

/// Result of [`image_action_strip`].
#[derive(Default)]
pub struct ImageActionStripOutput {
    /// Action clicked in this frame.
    pub action: Option<ImageAction>,
    /// Response of the crop icon (when offered), to anchor a popup below it.
    pub crop_response: Option<egui::Response>,
    /// Response of the align icon (when offered), to anchor a popup below it.
    pub align_response: Option<egui::Response>,
}

/// Action chosen in the image action strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageAction {
    Fit,
    Fill,
    Align,
    Crop,
    RotateLeft,
    RotateRight,
    FlipHorizontal,
    FlipVertical,
    RemoveFromFrame,
}

/// Height of the image action strip above the canvas.
pub const IMAGE_ACTION_STRIP_HEIGHT: f32 = 46.0;

/// Background of the action strip above the canvas: the theme's toolbar colour, so icons and
/// controls on it read like on every other bar.
pub fn image_action_strip_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .fill(t.chrome)
        .inner_margin(egui::Margin::symmetric(16, 5))
        .stroke(Stroke::NONE)
}

/// Icon buttons for the image in the selected frame (fit, fill, crop, rotate, flip, remove).
/// Call inside a horizontal layout.
pub fn image_action_strip(ui: &mut Ui, t: &Tokens, s: ImageActionState) -> ImageActionStripOutput {
    use lumaprint_i18n::tr;
    // Without an image there is nothing to act on: the strip stays empty (same height).
    if !s.enabled {
        return ImageActionStripOutput::default();
    }
    let mut action = None;
    let mut crop_response = None;
    let mut align_response = None;
    let mut icon = |ui: &mut Ui, icon, active, tip: &str, a: ImageAction| {
        let r = canvas_action_icon(ui, t, icon, s.enabled, active).on_hover_text(tip);
        if r.clicked() {
            action = Some(a);
        }
        r
    };
    ui.spacing_mut().item_spacing.x = 12.0;
    let _ = icon(
        ui,
        CanvasActionIcon::FitSlot,
        s.fit,
        tr!("Fit image (entire image visible in the slot, default)"),
        ImageAction::Fit,
    );
    let _ = icon(
        ui,
        CanvasActionIcon::FillSlot,
        s.fill,
        tr!("Fill area (fill the slot completely)"),
        ImageAction::Fill,
    );
    if s.align {
        align_response = Some(icon(
            ui,
            CanvasActionIcon::Align,
            s.align_active,
            tr!("Position in the frame…"),
            ImageAction::Align,
        ));
    }
    strip_separator(ui, t);
    if s.crop {
        crop_response = Some(icon(
            ui,
            CanvasActionIcon::Crop,
            s.crop_active,
            tr!("Crop image…"),
            ImageAction::Crop,
        ));
    }
    let _ = icon(
        ui,
        CanvasActionIcon::RotateLeft,
        false,
        tr!("Rotate 90° left (-90°)"),
        ImageAction::RotateLeft,
    );
    let _ = icon(
        ui,
        CanvasActionIcon::RotateRight,
        false,
        tr!("Rotate 90° right (+90°)"),
        ImageAction::RotateRight,
    );
    let _ = icon(
        ui,
        CanvasActionIcon::FlipHorizontal,
        s.flip_horizontal,
        tr!("Flip horizontally"),
        ImageAction::FlipHorizontal,
    );
    let _ = icon(
        ui,
        CanvasActionIcon::FlipVertical,
        s.flip_vertical,
        tr!("Flip vertically"),
        ImageAction::FlipVertical,
    );
    strip_separator(ui, t);
    let _ = icon(
        ui,
        CanvasActionIcon::RemoveFromSlot,
        false,
        tr!("Remove image from this slot (stays in the pool)"),
        ImageAction::RemoveFromFrame,
    );
    ImageActionStripOutput {
        action,
        crop_response,
        align_response,
    }
}

/// Rulers along the top and left edge of a sheet drawn at `sheet_rect` (`size_mm` wide/high,
/// `scale` px per mm): a tick every 20 mm or every inch, labelled in `unit`.
pub fn draw_sheet_rulers(
    painter: &egui::Painter,
    tokens: &Tokens,
    sheet_rect: Rect,
    (pw_mm, ph_mm): (f32, f32),
    scale: f32,
    unit: DisplayUnit,
) {
    let (step_mm, unit_lbl): (f32, &str) = match unit {
        DisplayUnit::Mm => (20.0, "mm"),
        DisplayUnit::Inch => (25.4, "in"),
    };
    let col = tokens.text_dim;

    painter.text(
        Pos2::new(sheet_rect.min.x - 4.0, sheet_rect.min.y - 16.0),
        egui::Align2::RIGHT_TOP,
        unit_lbl,
        FontId::proportional(9.0),
        col,
    );

    let mut x_mm = 0.0f32;
    while x_mm <= pw_mm + 0.01 {
        let x = sheet_rect.min.x + x_mm * scale;
        painter.line_segment(
            [
                Pos2::new(x, sheet_rect.min.y - 14.0),
                Pos2::new(x, sheet_rect.min.y - 3.0),
            ],
            Stroke::new(1.0_f32, col),
        );
        let val = unit.from_mm(f64::from(x_mm));
        painter.text(
            Pos2::new(x + 2.0, sheet_rect.min.y - 16.0),
            egui::Align2::LEFT_TOP,
            format!("{val:.0}"),
            FontId::proportional(9.5),
            col,
        );
        x_mm += step_mm;
    }

    let mut y_mm = 0.0f32;
    while y_mm <= ph_mm + 0.01 {
        let y = sheet_rect.min.y + y_mm * scale;
        painter.line_segment(
            [
                Pos2::new(sheet_rect.min.x - 14.0, y),
                Pos2::new(sheet_rect.min.x - 3.0, y),
            ],
            Stroke::new(1.0_f32, col),
        );
        let val = unit.from_mm(f64::from(y_mm));
        painter.text(
            Pos2::new(sheet_rect.min.x - 16.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{val:.0}"),
            FontId::proportional(9.5),
            col,
        );
        y_mm += step_mm;
    }
}

/// Frame of a card in a settings panel or dialog.
pub fn card_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::new()
        .fill(t.card)
        .stroke(Stroke::new(1.0_f32, t.card_border))
        .corner_radius(CornerRadius::same(t.radius))
        .inner_margin(egui::Margin::same(10))
}

/// Collapsible section of a dock panel. `id_salt` keeps the open state stable across a
/// language switch; `force_open` overrides it (e.g. for scripted screenshots).
#[allow(clippy::too_many_arguments)]
pub fn dock_section(
    ui: &mut Ui,
    t: &Tokens,
    id_salt: &'static str,
    title: &str,
    default_open: bool,
    force_open: Option<bool>,
    with_separator: bool,
    add_body: impl FnOnce(&mut Ui),
) {
    ui.add_space(4.0);
    let mut header = egui::CollapsingHeader::new(RichText::new(title).strong().color(t.text))
        .id_salt(("dock_section", id_salt))
        .default_open(default_open);
    if force_open.is_some() {
        header = header.open(force_open);
    }
    header.show_unindented(ui, |ui| {
        ui.add_space(8.0);
        add_body(ui);
    });
    if with_separator {
        ui.add_space(10.0);
        ui.separator();
    }
    ui.add_space(6.0);
}
