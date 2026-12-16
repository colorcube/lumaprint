//! Text boxes in physical units: font lookup in the system fonts, shaping, word wrap,
//! horizontal and vertical alignment, automatic font size, and rasterization at any
//! resolution (screen or print) with **identical line breaks**.
//!
//! The text is laid out once in points (1/72 inch) without hinting; rasterizing only scales the
//! glyph positions. The screen therefore shows exactly the lines that are printed.
#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use std::sync::{Mutex, MutexGuard, OnceLock};

use cosmic_text::{
    Align, Attrs, Buffer, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap,
};
pub use lumaprint_geom::AxisAlign;

/// Points per millimeter.
pub const PT_PER_MM: f32 = 72.0 / 25.4;
/// Smallest and largest font size of [`fit_font_size`].
pub const FIT_MIN_PT: f32 = 4.0;
pub const FIT_MAX_PT: f32 = 400.0;

/// Look of a text box; one style for the whole box.
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    /// Font family name; `Sans`, `Serif` and `Mono` (or an empty name) pick the system default.
    pub family: String,
    pub size_pt: f32,
    /// Line distance as a factor of the font size.
    pub line_spacing: f32,
    /// Left / center / right.
    pub horizontal: AxisAlign,
    /// Top / middle / bottom.
    pub vertical: AxisAlign,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            family: String::from("Sans"),
            size_pt: 10.0,
            line_spacing: 1.2,
            horizontal: AxisAlign::Start,
            vertical: AxisAlign::Start,
        }
    }
}

struct Engine {
    fonts: FontSystem,
    glyphs: SwashCache,
}

/// The shared font system (loads the system fonts once, on first use).
fn engine() -> MutexGuard<'static, Engine> {
    static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            Mutex::new(Engine {
                fonts: FontSystem::new(),
                glyphs: SwashCache::new(),
            })
        })
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn family(name: &str) -> Family<'_> {
    let name = name.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("sans") {
        Family::SansSerif
    } else if name.eq_ignore_ascii_case("serif") {
        Family::Serif
    } else if name.eq_ignore_ascii_case("mono") || name.eq_ignore_ascii_case("monospace") {
        Family::Monospace
    } else {
        Family::Name(name)
    }
}

/// Lays out `text` in points for a box `width_pt` wide.
fn layout(
    fonts: &mut FontSystem,
    text: &str,
    style: &TextStyle,
    width_pt: f32,
    wrap: Wrap,
) -> Buffer {
    let size = style.size_pt.max(0.5);
    let mut buffer = Buffer::new(
        fonts,
        Metrics::new(size, size * style.line_spacing.max(0.5)),
    );
    buffer.set_wrap(wrap);
    buffer.set_size(Some(width_pt.max(1.0)), None);
    let attrs = Attrs::new()
        .family(family(&style.family))
        .cache_key_flags(CacheKeyFlags::DISABLE_HINTING);
    let align = match style.horizontal {
        AxisAlign::Start => Align::Left,
        AxisAlign::Center => Align::Center,
        AxisAlign::End => Align::Right,
    };
    buffer.set_text(text, &attrs, Shaping::Advanced, Some(align));
    buffer.shape_until_scroll(fonts, false);
    buffer
}

/// Height and widest line of a laid-out buffer, in points.
fn extent(buffer: &Buffer) -> (f32, f32) {
    buffer
        .layout_runs()
        .fold((0.0_f32, 0.0_f32), |(h, w), run| {
            (h.max(run.line_top + run.line_height), w.max(run.line_w))
        })
}

/// Size of the text set in a box `width_mm` wide: (widest line, height) in millimeters.
#[must_use]
pub fn measure(text: &str, style: &TextStyle, width_mm: f32) -> (f32, f32) {
    let mut e = engine();
    let buffer = layout(
        &mut e.fonts,
        text,
        style,
        width_mm * PT_PER_MM,
        Wrap::WordOrGlyph,
    );
    let (h, w) = extent(&buffer);
    (w / PT_PER_MM, h / PT_PER_MM)
}

/// Rasterizes `text` into a box of `size_mm` (width, height) at `px_per_mm` pixels per
/// millimeter. `plot(x, y, coverage)` receives every covered pixel relative to the box's
/// top-left corner (coverage `0.0..=1.0`); pixels outside the box are not reported. Text taller
/// than the box starts at the top and is cut off at the bottom.
pub fn rasterize(
    text: &str,
    style: &TextStyle,
    size_mm: (f32, f32),
    px_per_mm: f32,
    mut plot: impl FnMut(i32, i32, f32),
) {
    let (w_mm, h_mm) = size_mm;
    let scale = px_per_mm / PT_PER_MM;
    let mut guard = engine();
    let e = &mut *guard;
    let buffer = layout(
        &mut e.fonts,
        text,
        style,
        w_mm * PT_PER_MM,
        Wrap::WordOrGlyph,
    );
    let (content_h, _) = extent(&buffer);
    let free = (h_mm * PT_PER_MM - content_h).max(0.0);
    let offset_y = free * style.vertical.factor() as f32;
    let (w_px, h_px) = (
        (w_mm * px_per_mm).ceil() as i32,
        (h_mm * px_per_mm).ceil() as i32,
    );
    let black = cosmic_text::Color::rgb(0, 0, 0);
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let physical = glyph.physical((0.0, (run.line_y + offset_y) * scale), scale);
            e.glyphs
                .with_pixels(&mut e.fonts, physical.cache_key, black, |x, y, color| {
                    let (px, py) = (physical.x + x, physical.y + y);
                    if (0..w_px).contains(&px) && (0..h_px).contains(&py) && color.a() > 0 {
                        plot(px, py, f32::from(color.a()) / 255.0);
                    }
                });
        }
    }
}

/// Largest font size (in points, [`FIT_MIN_PT`]..=[`FIT_MAX_PT`]) at which `text` fits into a
/// box of `size_mm` without breaking a word, e.g. for a title that fills its frame.
#[must_use]
pub fn fit_font_size(text: &str, style: &TextStyle, size_mm: (f32, f32)) -> f32 {
    let (w_pt, h_pt) = (size_mm.0 * PT_PER_MM, size_mm.1 * PT_PER_MM);
    if text.trim().is_empty() {
        return style.size_pt;
    }
    let mut e = engine();
    let mut fits = |size_pt: f32| {
        let trial = TextStyle {
            size_pt,
            ..style.clone()
        };
        let buffer = layout(&mut e.fonts, text, &trial, w_pt, Wrap::Word);
        let (h, w) = extent(&buffer);
        h <= h_pt + 0.01 && w <= w_pt + 0.01
    };
    let (mut lo, mut hi) = (FIT_MIN_PT, FIT_MAX_PT);
    if !fits(lo) {
        return lo;
    }
    // Font sizes in 0.1 pt are precise enough for print.
    while hi - lo > 0.1 {
        let mid = 0.5 * (lo + hi);
        if fits(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo * 10.0).floor() / 10.0
}

/// Font families installed on the system, sorted by name.
#[must_use]
pub fn font_families() -> Vec<String> {
    let e = engine();
    let mut names: Vec<String> = e
        .fonts
        .db()
        .faces()
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts_available() -> bool {
        !font_families().is_empty()
    }

    /// Ink rectangle (min x, min y, max x, max y) in pixels.
    fn ink(text: &str, style: &TextStyle, size_mm: (f32, f32), px_per_mm: f32) -> Option<[i32; 4]> {
        let mut b: Option<[i32; 4]> = None;
        rasterize(text, style, size_mm, px_per_mm, |x, y, c| {
            if c > 0.5 {
                let r = b.get_or_insert([x, y, x, y]);
                *r = [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)];
            }
        });
        b
    }

    #[test]
    fn long_text_wraps_into_the_box_width() {
        if !fonts_available() {
            return;
        }
        let style = TextStyle::default();
        let (_, one_line) = measure("Word", &style, 100.0);
        let (w, h) = measure(&"Word ".repeat(40), &style, 40.0);
        assert!(w <= 40.0 + 0.01, "line wider than the box: {w}");
        assert!(h > one_line * 3.0, "expected several lines, height {h}");
    }

    #[test]
    fn line_breaks_do_not_depend_on_the_resolution() {
        if !fonts_available() {
            return;
        }
        let style = TextStyle::default();
        let text = "Fine art zine with a text that is long enough to wrap a few times.";
        let low = ink(text, &style, (30.0, 60.0), 4.0);
        let high = ink(text, &style, (30.0, 60.0), 40.0);
        let (Some(low), Some(high)) = (low, high) else {
            panic!("no ink");
        };
        // The same lines at ten times the resolution: ink height scales by ten (±2 px low-res).
        let low_h = (low[3] - low[1]) as f32 * 10.0;
        let high_h = (high[3] - high[1]) as f32;
        assert!((low_h - high_h).abs() <= 25.0, "{low_h} vs {high_h}");
    }

    #[test]
    fn alignment_moves_the_ink() {
        if !fonts_available() {
            return;
        }
        let mut style = TextStyle::default();
        let size = (60.0, 30.0);
        let left = ink("Title", &style, size, 10.0);
        style.horizontal = AxisAlign::End;
        style.vertical = AxisAlign::End;
        let right_bottom = ink("Title", &style, size, 10.0);
        let (Some(l), Some(rb)) = (left, right_bottom) else {
            panic!("no ink");
        };
        assert!(rb[0] > l[0] + 100, "right aligned: {rb:?} vs {l:?}");
        assert!(rb[3] > l[3] + 100, "bottom aligned: {rb:?} vs {l:?}");
        assert!(rb[2] < 600 && rb[3] < 300, "inside the box: {rb:?}");
    }

    #[test]
    fn fitted_size_fills_the_box_without_overflow() {
        if !fonts_available() {
            return;
        }
        let style = TextStyle::default();
        let size = (80.0, 30.0);
        let pt = fit_font_size("Zine", &style, size);
        assert!(pt > 30.0, "a short title in a big box gets large: {pt}");
        let fitted = TextStyle {
            size_pt: pt,
            ..style.clone()
        };
        let (w, h) = measure("Zine", &fitted, size.0);
        assert!(w <= size.0 + 0.01 && h <= size.1 + 0.01, "{w} × {h}");
        let bigger = TextStyle {
            size_pt: pt + 1.0,
            ..style
        };
        let (w, h) = measure("Zine", &bigger, size.0 * 2.0);
        assert!(w > size.0 || h > size.1, "1 pt more no longer fits");
    }
}
