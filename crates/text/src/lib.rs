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

pub mod edit;

use std::sync::{Mutex, MutexGuard, OnceLock};

pub use edit::{BoxRect, Motion, TextCursor, TextGeometry, geometry};

use cosmic_text::{
    Align, Attrs, Buffer, CacheKeyFlags, Family, FontSystem, Metrics, Shaping, Stretch, Style,
    SwashCache, Weight, Wrap,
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
    /// Cut of the family: weight (100 thin … 400 regular … 900 black), italic, and width
    /// (1 ultra-condensed … 5 normal … 9 ultra-expanded), see [`font_faces`].
    pub weight: u16,
    pub italic: bool,
    pub stretch: u16,
    /// Line distance as a factor of the font size.
    pub line_spacing: f32,
    /// Extra space between paragraphs (after a line break) in lines: `0.5` adds half a line.
    pub paragraph_spacing: f32,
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
            weight: 400,
            italic: false,
            stretch: 5,
            line_spacing: 1.2,
            paragraph_spacing: 0.0,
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
            let mut fonts = FontSystem::new();
            set_generic_families(fonts.db_mut());
            Mutex::new(Engine {
                fonts,
                glyphs: SwashCache::new(),
            })
        })
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Generic families (`Sans`, `Serif`, `Mono`) as the system configures them (`fc-match`),
/// otherwise the first installed of some common fonts. Without this the font database falls
/// back to *Times New Roman* / *Arial* / *Courier New*, which Linux systems often lack.
fn set_generic_families(db: &mut cosmic_text::fontdb::Database) {
    let installed = |db: &cosmic_text::fontdb::Database, name: &str| {
        db.faces()
            .any(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)))
    };
    let generics: [(&str, &[&str]); 3] = [
        (
            "sans-serif",
            &[
                "Noto Sans",
                "DejaVu Sans",
                "Liberation Sans",
                "Cantarell",
                "Arial",
            ],
        ),
        (
            "serif",
            &[
                "Noto Serif",
                "DejaVu Serif",
                "Liberation Serif",
                "FreeSerif",
                "Times New Roman",
            ],
        ),
        (
            "monospace",
            &[
                "Noto Sans Mono",
                "DejaVu Sans Mono",
                "Liberation Mono",
                "Courier New",
            ],
        ),
    ];
    for (generic, fallbacks) in generics {
        let configured = std::process::Command::new("fc-match")
            .args(["-f", "%{family[0]}", generic])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        let Some(name) = configured.filter(|n| installed(db, n)).or_else(|| {
            fallbacks
                .iter()
                .find(|n| installed(db, n))
                .map(|n| (*n).to_string())
        }) else {
            continue;
        };
        match generic {
            "serif" => db.set_serif_family(name),
            "monospace" => db.set_monospace_family(name),
            _ => db.set_sans_serif_family(name),
        }
    }
}

/// Font family that `name` resolves to (the generic names to the system's font).
#[must_use]
pub fn resolved_family(name: &str) -> String {
    let e = engine();
    e.fonts.db().family_name(&family(name)).to_string()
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

fn stretch(n: u16) -> Stretch {
    match n {
        0 | 1 => Stretch::UltraCondensed,
        2 => Stretch::ExtraCondensed,
        3 => Stretch::Condensed,
        4 => Stretch::SemiCondensed,
        5 => Stretch::Normal,
        6 => Stretch::SemiExpanded,
        7 => Stretch::Expanded,
        8 => Stretch::ExtraExpanded,
        _ => Stretch::UltraExpanded,
    }
}

fn stretch_number(s: Stretch) -> u16 {
    match s {
        Stretch::UltraCondensed => 1,
        Stretch::ExtraCondensed => 2,
        Stretch::Condensed => 3,
        Stretch::SemiCondensed => 4,
        Stretch::Normal => 5,
        Stretch::SemiExpanded => 6,
        Stretch::Expanded => 7,
        Stretch::ExtraExpanded => 8,
        Stretch::UltraExpanded => 9,
    }
}

/// A cut of a font family, e.g. *Light Italic* or *SemiBold Condensed*.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    /// Name of the cut as the font calls it (or built from weight and style).
    pub name: String,
    pub weight: u16,
    pub italic: bool,
    pub stretch: u16,
}

impl FontFace {
    /// Distance to a wanted cut: width first, then italic, then weight.
    fn distance(&self, weight: u16, italic: bool, stretch: u16) -> u32 {
        u32::from(self.stretch.abs_diff(stretch)) * 10_000
            + u32::from(self.italic != italic) * 1_000
            + u32::from(self.weight.abs_diff(weight))
    }
}

/// Usual name of a weight: *Thin* (100) … *Regular* (400) … *Black* (900).
#[must_use]
pub fn weight_name(weight: u16) -> &'static str {
    match weight {
        0..=149 => "Thin",
        150..=249 => "ExtraLight",
        250..=349 => "Light",
        350..=449 => "Regular",
        450..=549 => "Medium",
        550..=649 => "SemiBold",
        650..=749 => "Bold",
        750..=849 => "ExtraBold",
        _ => "Black",
    }
}

/// Name of a cut from its weight and style, for fonts without names.
fn face_name(weight: u16, italic: bool) -> String {
    match (weight_name(weight), italic) {
        ("Regular", true) => "Italic".to_string(),
        (w, true) => format!("{w} Italic"),
        (w, false) => w.to_string(),
    }
}

/// The cuts a face offers: a static face is one cut; a variable face offers its named
/// instances that differ only in weight (other axes cannot be rendered).
fn faces_of(face: &cosmic_text::fontdb::FaceInfo, data: &[u8], index: u32) -> Vec<FontFace> {
    use skrifa::MetadataProvider;
    use skrifa::string::StringId;
    let italic_face = face.style != Style::Normal;
    let stretch = stretch_number(face.stretch);
    let Ok(font) = skrifa::FontRef::from_index(data, index) else {
        return Vec::new();
    };
    let english = |id: StringId| {
        font.localized_strings(id)
            .english_or_first()
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
    };
    let axes = font.axes();
    let wght = axes
        .iter()
        .position(|a| a.tag() == skrifa::Tag::new(b"wght"));
    if let Some(wght) = wght {
        let mut cuts = Vec::new();
        for inst in font.named_instances().iter() {
            let coords: Vec<f32> = inst.user_coords().collect();
            // Only instances that change the weight (and italic) can be rendered.
            let other_axis_moved = axes.iter().zip(&coords).enumerate().any(|(i, (a, v))| {
                i != wght
                    && a.tag() != skrifa::Tag::new(b"ital")
                    && (v - a.default_value()).abs() > 0.01
            });
            if other_axis_moved {
                continue;
            }
            let weight = coords.get(wght).map_or(400.0, |v| *v).round() as u16;
            let ital = axes
                .iter()
                .zip(&coords)
                .any(|(a, v)| a.tag() == skrifa::Tag::new(b"ital") && *v > 0.5);
            let italic = italic_face || ital;
            let name =
                english(inst.subfamily_name_id()).unwrap_or_else(|| face_name(weight, italic));
            cuts.push(FontFace {
                name,
                weight,
                italic,
                stretch,
            });
        }
        if !cuts.is_empty() {
            return cuts;
        }
    }
    let name = english(StringId::TYPOGRAPHIC_SUBFAMILY_NAME)
        .or_else(|| english(StringId::SUBFAMILY_NAME))
        .unwrap_or_else(|| face_name(face.weight.0, italic_face));
    vec![FontFace {
        name,
        weight: face.weight.0,
        italic: italic_face,
        stretch,
    }]
}

/// The cuts of a font family (`Sans`, `Serif`, `Mono` for the system defaults): normal width
/// first, then by width, weight and italic. Empty when the family is not installed.
#[must_use]
pub fn font_faces(family_name: &str) -> Vec<FontFace> {
    let mut e = engine();
    let db = e.fonts.db_mut();
    let wanted = db.family_name(&family(family_name)).to_lowercase();
    let ids: Vec<_> = db
        .faces()
        .filter(|f| {
            f.families
                .iter()
                .any(|(name, _)| name.to_lowercase() == wanted)
        })
        .map(|f| (f.id, f.clone()))
        .collect();
    let mut cuts: Vec<FontFace> = Vec::new();
    for (id, info) in ids {
        if let Some(found) = db.with_face_data(id, |data, index| faces_of(&info, data, index)) {
            for cut in found {
                if !cuts.iter().any(|c| {
                    c.weight == cut.weight && c.italic == cut.italic && c.stretch == cut.stretch
                }) {
                    cuts.push(cut);
                }
            }
        }
    }
    // Normal width first, then the narrower and wider widths.
    cuts.sort_by_key(|c| (c.stretch != 5, c.stretch, c.weight, c.italic));
    cuts
}

/// The cut of `cuts` closest to `weight`, `italic`, `stretch` (e.g. after changing the family).
#[must_use]
pub fn nearest_face(
    cuts: &[FontFace],
    weight: u16,
    italic: bool,
    stretch: u16,
) -> Option<&FontFace> {
    cuts.iter()
        .min_by_key(|c| c.distance(weight, italic, stretch))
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
        .weight(Weight(style.weight.clamp(1, 1000)))
        .style(if style.italic {
            Style::Italic
        } else {
            Style::Normal
        })
        .stretch(stretch(style.stretch))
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

/// Extra space in points above the `paragraph`-th paragraph (counted from 0) of `style`.
pub(crate) fn paragraph_offset(style: &TextStyle, paragraph: usize) -> f32 {
    let line = style.size_pt.max(0.5) * style.line_spacing.max(0.5);
    paragraph as f32 * line * style.paragraph_spacing.max(0.0)
}

/// Height and widest line of a laid-out buffer, in points.
fn extent(buffer: &Buffer, style: &TextStyle) -> (f32, f32) {
    buffer
        .layout_runs()
        .fold((0.0_f32, 0.0_f32), |(h, w), run| {
            let top = run.line_top + paragraph_offset(style, run.line_i);
            (
                h.max(top + run.line_height),
                w.max(visible_line_width(&run)),
            )
        })
}

/// Width of a laid-out line without the white space it ends with (`line_w` counts the space
/// after the last word of a wrapped line, which then looks wider than the box).
fn visible_line_width(run: &cosmic_text::LayoutRun<'_>) -> f32 {
    run.glyphs
        .iter()
        .filter(|g| {
            run.text
                .get(g.start..g.end)
                .is_some_and(|t| !t.chars().all(char::is_whitespace))
        })
        .map(|g| g.x + g.w)
        .fold(None, |end: Option<f32>, x| {
            Some(end.map_or(x, |e| e.max(x)))
        })
        .map_or(0.0, |end| {
            // Glyph positions include the alignment offset; the line starts at its first glyph.
            let start = run.glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
            (end - start).max(0.0)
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
    let (h, w) = extent(&buffer, style);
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
    let (content_h, _) = extent(&buffer, style);
    let free = (h_mm * PT_PER_MM - content_h).max(0.0);
    let offset_y = free * style.vertical.factor() as f32;
    let (w_px, h_px) = (
        (w_mm * px_per_mm).ceil() as i32,
        (h_mm * px_per_mm).ceil() as i32,
    );
    let black = cosmic_text::Color::rgb(0, 0, 0);
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let y = run.line_y + paragraph_offset(style, run.line_i) + offset_y;
            let physical = glyph.physical((0.0, y * scale), scale);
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
        let (h, w) = extent(&buffer, &trial);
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
    fn measured_width_does_not_depend_on_the_alignment() {
        if !fonts_available() {
            return;
        }
        let text = "Word Word Word Word Word Word Word Word";
        let width = |horizontal| {
            let style = TextStyle {
                horizontal,
                ..TextStyle::default()
            };
            measure(text, &style, 30.0).0
        };
        let start = width(AxisAlign::Start);
        for align in [AxisAlign::Center, AxisAlign::End] {
            assert!(
                (width(align) - start).abs() < 0.01,
                "{align:?}: {} vs {start}",
                width(align)
            );
        }
        assert!(start <= 30.0 + 0.01);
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

    #[test]
    fn faces_have_names_and_bold_is_darker() {
        if !fonts_available() {
            return;
        }
        let cuts = font_faces("Sans");
        assert!(!cuts.is_empty());
        assert!(cuts.iter().all(|c| !c.name.trim().is_empty()));
        let Some(regular) = nearest_face(&cuts, 400, false, 5).cloned() else {
            panic!("no regular cut");
        };
        let Some(bold) = nearest_face(&cuts, 700, false, 5).cloned() else {
            panic!("no bold cut");
        };
        if bold.weight <= regular.weight {
            return; // a family without a bold cut
        }
        let ink = |weight: u16| {
            let style = TextStyle {
                weight,
                size_pt: 24.0,
                ..TextStyle::default()
            };
            let mut sum = 0.0_f32;
            rasterize("Weight", &style, (80.0, 20.0), 10.0, |_, _, c| sum += c);
            sum
        };
        assert!(ink(bold.weight) > ink(regular.weight) * 1.15);
    }

    #[test]
    fn nearest_face_prefers_width_then_italic_then_weight() {
        let cut = |weight, italic, stretch| FontFace {
            name: String::new(),
            weight,
            italic,
            stretch,
        };
        let cuts = [
            cut(300, false, 5),
            cut(700, false, 5),
            cut(400, true, 5),
            cut(400, false, 3),
        ];
        assert_eq!(nearest_face(&cuts, 400, false, 5), Some(&cuts[0]));
        assert_eq!(nearest_face(&cuts, 400, true, 5), Some(&cuts[2]));
        assert_eq!(nearest_face(&cuts, 400, false, 3), Some(&cuts[3]));
        assert_eq!(nearest_face(&[], 400, false, 5), None);
    }

    #[test]
    fn generic_families_resolve_to_installed_fonts() {
        if !fonts_available() {
            return;
        }
        let names: Vec<String> = font_families();
        for generic in ["Sans", "Serif", "Mono"] {
            let resolved = resolved_family(generic);
            let installed = names.iter().any(|n| n.eq_ignore_ascii_case(&resolved));
            // Only when the system has a font of that kind at all.
            let kind = generic.to_lowercase();
            if names.iter().any(|n| n.to_lowercase().contains(&kind)) {
                assert!(
                    installed,
                    "{generic} resolves to {resolved}, which is not installed"
                );
            }
        }
    }
}
