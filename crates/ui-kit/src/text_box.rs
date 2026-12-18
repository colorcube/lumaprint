//! Editing a text box directly on the canvas (`lumaprint-text`): keyboard, clipboard and IME
//! input, mouse placement and selection of the caret, drawing of caret and selection, and the
//! format bar for the app's action strip above the canvas. The app keeps text and cursor and
//! maps the changes to its own commands.

use std::sync::OnceLock;

use egui::{
    Color32, CornerRadius, Event, EventFilter, Id, ImeEvent, Key, Painter, Pos2, Rect, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use lumaprint_geom::AxisAlign;
use lumaprint_i18n::tr;
use lumaprint_text::{Motion, TextCursor, TextGeometry};

use crate::{SELECTION_COLOR, Tokens, locale_drag};

/// A text box on screen: its widget id, rectangle and scale (screen points per millimeter).
#[derive(Debug, Clone, Copy)]
pub struct TextBoxOnScreen {
    pub id: Id,
    pub rect: Rect,
    pub points_per_mm: f32,
}

impl TextBoxOnScreen {
    fn screen_rect(&self, r: lumaprint_text::BoxRect) -> Rect {
        Rect::from_min_size(
            self.rect.min + Vec2::new(r.x, r.y) * self.points_per_mm,
            Vec2::new(r.w, r.h) * self.points_per_mm,
        )
    }

    fn hit(&self, geo: &TextGeometry, p: Pos2) -> usize {
        let local = (p - self.rect.min) / self.points_per_mm.max(0.01);
        geo.hit(local.x, local.y)
    }
}

/// What happened in a text box this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextEditOutput {
    /// The text changed.
    pub changed: bool,
    /// Caret or selection moved.
    pub moved: bool,
    /// `Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y`: the app undoes or redoes.
    pub undo: bool,
    pub redo: bool,
    /// `Escape`: editing ends.
    pub done: bool,
}

/// Keeps the keyboard focus on the text box `id` unless another widget (e.g. in the format
/// bar) has it; while focused, egui's own widgets and the app's shortcuts leave the keys alone.
fn keep_focus(ui: &Ui, id: Id) -> bool {
    ui.memory_mut(|m| {
        if m.focused().is_none() || m.has_focus(id) {
            m.request_focus(id);
            m.set_focus_lock_filter(
                id,
                EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            );
        }
        m.has_focus(id)
    })
}

/// Keyboard, clipboard and IME input for the text box `id`. `relayout` lays out a text the way
/// the box shows it (needed for moving up and down).
pub fn text_box_keyboard(
    ui: &Ui,
    id: Id,
    text: &mut String,
    cursor: &mut TextCursor,
    relayout: impl Fn(&str) -> TextGeometry,
) -> TextEditOutput {
    let mut out = TextEditOutput::default();
    if !keep_focus(ui, id) {
        return out;
    }
    cursor.clamp_to(text);
    let events = ui.input(|i| i.events.clone());
    let mut geo: Option<TextGeometry> = None;
    for event in events {
        match event {
            Event::Text(s) | Event::Paste(s) | Event::Ime(ImeEvent::Commit(s)) => {
                let s: String = s
                    .chars()
                    .filter(|c| *c == '\n' || !c.is_control())
                    .collect();
                if !s.is_empty() {
                    cursor.insert(text, &s);
                    out.changed = true;
                    geo = None;
                }
            }
            Event::Copy => {
                if let Some(sel) = cursor.selected(text) {
                    ui.ctx().copy_text(sel.to_owned());
                }
            }
            Event::Cut => {
                if let Some(sel) = cursor.selected(text) {
                    ui.ctx().copy_text(sel.to_owned());
                    cursor.delete_backward(text, false);
                    out.changed = true;
                    geo = None;
                }
            }
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let cmd = modifiers.command || modifiers.ctrl;
                let select = modifiers.shift;
                let motion = match key {
                    Key::ArrowLeft if cmd => Some(Motion::WordLeft),
                    Key::ArrowLeft => Some(Motion::Left),
                    Key::ArrowRight if cmd => Some(Motion::WordRight),
                    Key::ArrowRight => Some(Motion::Right),
                    Key::ArrowUp => Some(Motion::Up),
                    Key::ArrowDown => Some(Motion::Down),
                    Key::Home if cmd => Some(Motion::TextStart),
                    Key::Home => Some(Motion::LineStart),
                    Key::End if cmd => Some(Motion::TextEnd),
                    Key::End => Some(Motion::LineEnd),
                    _ => None,
                };
                if let Some(motion) = motion {
                    let g = geo.get_or_insert_with(|| relayout(text));
                    cursor.move_caret(text, g, motion, select);
                    out.moved = true;
                    continue;
                }
                match key {
                    Key::Backspace => {
                        cursor.delete_backward(text, cmd);
                        out.changed = true;
                        geo = None;
                    }
                    Key::Delete => {
                        cursor.delete_forward(text, cmd);
                        out.changed = true;
                        geo = None;
                    }
                    Key::Enter => {
                        cursor.insert(text, "\n");
                        out.changed = true;
                        geo = None;
                    }
                    Key::A if cmd => {
                        cursor.select_all(text);
                        out.moved = true;
                    }
                    Key::Z if cmd && select => out.redo = true,
                    Key::Z if cmd => out.undo = true,
                    Key::Y if cmd => out.redo = true,
                    Key::Escape => out.done = true,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

/// Mouse in the text box: a click places the caret (`Shift` extends the selection), dragging
/// selects, a double click selects a word. Returns whether the pointer was used.
pub fn text_box_pointer(
    ui: &Ui,
    view: &TextBoxOnScreen,
    text: &str,
    cursor: &mut TextCursor,
    geo: &TextGeometry,
) -> bool {
    let (id, box_rect) = (view.id, view.rect);
    let key = id.with("drag");
    let (pressed, down, pos, shift, double) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
            i.modifiers.shift,
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary),
        )
    });
    let Some(pos) = pos else {
        return false;
    };
    let hit = |p: Pos2| view.hit(geo, p);
    let mut dragging = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let mut used = false;
    if (pressed || double) && ui.rect_contains_pointer(box_rect) {
        let index = hit(pos);
        if double {
            cursor.select_word(text, index);
            dragging = false;
        } else if shift {
            cursor.caret = index;
            cursor.preferred_x = None;
            dragging = true;
        } else {
            *cursor = TextCursor::at(index);
            dragging = true;
        }
        ui.memory_mut(|m| m.request_focus(id));
        used = true;
    } else if dragging && down {
        cursor.caret = hit(pos.clamp(box_rect.min, box_rect.max));
        cursor.preferred_x = None;
        used = true;
    }
    if !down {
        dragging = false;
    }
    ui.data_mut(|d| d.insert_temp(key, dragging));
    used
}

/// Draws selection and (blinking) caret of a text box and tells the IME where the caret is.
pub fn paint_text_cursor(
    ui: &Ui,
    painter: &Painter,
    view: &TextBoxOnScreen,
    cursor: &TextCursor,
    geo: &TextGeometry,
    caret_color: Color32,
) {
    let (id, box_rect) = (view.id, view.rect);
    let to_screen = |r| view.screen_rect(r);
    if let Some((a, b)) = cursor.selection() {
        for r in geo.selection(a, b) {
            painter.rect_filled(
                to_screen(r),
                CornerRadius::ZERO,
                SELECTION_COLOR.gamma_multiply(0.35),
            );
        }
    }
    let caret = to_screen(geo.caret(cursor.caret));
    let focused = ui.memory(|m| m.has_focus(id));
    if focused {
        let time = ui.input(|i| i.time);
        let phase = time.rem_euclid(1.0);
        if phase < 0.6 {
            painter.line_segment(
                [caret.left_top(), caret.left_bottom()],
                Stroke::new(1.5_f32, caret_color),
            );
        }
        let next = if phase < 0.6 {
            0.6 - phase
        } else {
            1.0 - phase
        };
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f64(next));
        ui.ctx().output_mut(|o| {
            o.ime = Some(egui::output::IMEOutput {
                rect: box_rect,
                cursor_rect: caret.expand2(Vec2::new(1.0, 0.0)),
            });
        });
    }
}

/// Look of a text box as the format bar edits it.
#[derive(Debug, Clone, PartialEq)]
pub struct TextFormat {
    /// Font family; `Sans`, `Serif` and `Mono` are the system defaults.
    pub family: String,
    /// Cut: weight (400 regular, 700 bold …), italic, width (5 normal), see
    /// [`lumaprint_text::font_faces`].
    pub weight: u16,
    pub italic: bool,
    pub stretch: u16,
    pub size_pt: f32,
    pub horizontal: AxisAlign,
    pub vertical: AxisAlign,
    /// The font size follows the frame (largest size that fits).
    pub auto_fit: bool,
    pub color: [u8; 3],
    /// Line distance as a factor of the font size (1.2 normal).
    pub line_spacing: f32,
    /// Extra space between paragraphs in lines (0 none, 0.5 half a line).
    pub paragraph_spacing: f32,
}

fn families() -> &'static [String] {
    static FAMILIES: OnceLock<Vec<String>> = OnceLock::new();
    FAMILIES.get_or_init(lumaprint_text::font_families)
}

/// Cuts of `family`, read once per family.
fn faces(family: &str) -> Vec<lumaprint_text::FontFace> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static FACES: OnceLock<Mutex<HashMap<String, Vec<lumaprint_text::FontFace>>>> = OnceLock::new();
    let mut map = FACES
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    map.entry(family.to_lowercase())
        .or_insert_with(|| lumaprint_text::font_faces(family))
        .clone()
}

/// Name of a width (1 ultra-condensed … 5 normal … 9 ultra-expanded).
fn stretch_label(stretch: u16) -> &'static str {
    match stretch {
        0 | 1 => tr!("Ultra-condensed"),
        2 => tr!("Extra-condensed"),
        3 => tr!("Condensed"),
        4 => tr!("Semi-condensed"),
        5 => tr!("Normal width"),
        6 => tr!("Semi-expanded"),
        7 => tr!("Expanded"),
        8 => tr!("Extra-expanded"),
        _ => tr!("Ultra-expanded"),
    }
}

/// Weights of `cuts` at `stretch`, named as the font names its upright normal-width cuts.
fn weights_at(cuts: &[lumaprint_text::FontFace], stretch: u16) -> Vec<(u16, String)> {
    let mut weights: Vec<u16> = cuts
        .iter()
        .filter(|c| c.stretch == stretch)
        .map(|c| c.weight)
        .collect();
    weights.sort_unstable();
    weights.dedup();
    weights
        .into_iter()
        .map(|w| {
            let name = cuts
                .iter()
                .find(|c| c.weight == w && c.stretch == 5 && !c.italic)
                .map_or_else(
                    || lumaprint_text::weight_name(w).to_string(),
                    |c| c.name.clone(),
                );
            (w, name)
        })
        .collect()
}

/// Takes the cut of `cuts` closest to the wanted one into `format`.
fn take_cut(
    cuts: &[lumaprint_text::FontFace],
    format: &mut TextFormat,
    weight: u16,
    italic: bool,
    stretch: u16,
) {
    if let Some(cut) = lumaprint_text::nearest_face(cuts, weight, italic, stretch) {
        format.weight = cut.weight;
        format.italic = cut.italic;
        format.stretch = cut.stretch;
    }
}

/// Cut of the format's family: weight (*Thin* … *Black*) and width (only for families with
/// several). Returns whether the cut changed.
fn cut_controls(ui: &mut Ui, format: &mut TextFormat) -> bool {
    let cuts = faces(&format.family);
    let Some(current) =
        lumaprint_text::nearest_face(&cuts, format.weight, format.italic, format.stretch).cloned()
    else {
        return false;
    };
    let before = (format.weight, format.italic, format.stretch);
    let weights = weights_at(&cuts, current.stretch);
    let weight_label = weights
        .iter()
        .find(|(w, _)| *w == current.weight)
        .map_or_else(String::new, |(_, n)| n.clone());
    egui::ComboBox::from_id_salt("text_font_weight")
        .selected_text(weight_label)
        .width(95.0)
        .height(360.0)
        .show_ui(ui, |ui| {
            for (w, name) in &weights {
                if ui.selectable_label(*w == current.weight, name).clicked() {
                    take_cut(&cuts, format, *w, current.italic, current.stretch);
                }
            }
        })
        .response
        .on_hover_text(tr!("Font weight"));

    let mut stretches: Vec<u16> = cuts.iter().map(|c| c.stretch).collect();
    stretches.sort_unstable();
    stretches.dedup();
    if stretches.len() > 1 {
        egui::ComboBox::from_id_salt("text_font_stretch")
            .selected_text(stretch_label(current.stretch))
            .width(100.0)
            .show_ui(ui, |ui| {
                for s in &stretches {
                    if ui
                        .selectable_label(*s == current.stretch, stretch_label(*s))
                        .clicked()
                    {
                        take_cut(&cuts, format, current.weight, current.italic, *s);
                    }
                }
            })
            .response
            .on_hover_text(tr!("Font width"));
    }
    before != (format.weight, format.italic, format.stretch)
}

/// Bold and italic toggles: the nearest cuts the family has at the current width.
fn bold_italic(ui: &mut Ui, t: &Tokens, format: &mut TextFormat) -> bool {
    let cuts = faces(&format.family);
    let Some(current) =
        lumaprint_text::nearest_face(&cuts, format.weight, format.italic, format.stretch).cloned()
    else {
        return false;
    };
    let before = (format.weight, format.italic, format.stretch);
    // Bold: Regular ↔ Bold (the nearest cuts the family has at this width).
    let bold = current.weight >= 600;
    let target = if bold { 400 } else { 700 };
    let toggled = lumaprint_text::nearest_face(&cuts, target, current.italic, current.stretch)
        .filter(|c| c.stretch == current.stretch && (c.weight >= 600) != bold)
        .cloned();
    if style_toggle(ui, t, bold, toggled.is_some(), StyleToggle::Bold)
        .on_hover_text(tr!("Bold"))
        .clicked()
        && let Some(c) = &toggled
    {
        take_cut(&cuts, format, c.weight, c.italic, c.stretch);
    }
    let slanted =
        lumaprint_text::nearest_face(&cuts, current.weight, !current.italic, current.stretch)
            .filter(|c| c.italic != current.italic && c.stretch == current.stretch)
            .cloned();
    if style_toggle(
        ui,
        t,
        current.italic,
        slanted.is_some(),
        StyleToggle::Italic,
    )
    .on_hover_text(tr!("Italic"))
    .clicked()
        && let Some(c) = &slanted
    {
        take_cut(&cuts, format, c.weight, c.italic, c.stretch);
    }
    before != (format.weight, format.italic, format.stretch)
}

#[derive(Clone, Copy)]
enum StyleToggle {
    Bold,
    Italic,
    /// *Fit to frame*.
    Fit,
}

/// Toggle button *B* / *I*, looking like the alignment buttons.
fn style_toggle(
    ui: &mut Ui,
    t: &Tokens,
    selected: bool,
    enabled: bool,
    kind: StyleToggle,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let h = ui.spacing().interact_size.y.max(TEXT_FORMAT_CONTROL_HEIGHT);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(h.max(24.0), h), sense);
    let p = ui.painter();
    let (fill, border, ink) = t.toggle_colors(selected, resp.hovered(), enabled);
    p.rect_filled(rect, CornerRadius::same(t.radius_sm), fill);
    p.rect_stroke(
        rect,
        CornerRadius::same(t.radius_sm),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    let font = egui::FontId::proportional(14.0);
    match kind {
        StyleToggle::Bold => {
            // Bold by painting the letter slightly shifted.
            for dx in [-0.45_f32, 0.0, 0.45] {
                p.text(
                    rect.center() + Vec2::new(dx, 0.0),
                    egui::Align2::CENTER_CENTER,
                    "B",
                    font.clone(),
                    ink,
                );
            }
        }
        StyleToggle::Fit => {
            p.text(rect.center(), egui::Align2::CENTER_CENTER, "⤢", font, ink);
        }
        StyleToggle::Italic => {
            let mut job = egui::text::LayoutJob::default();
            job.append(
                "I",
                0.0,
                egui::TextFormat {
                    font_id: font,
                    color: ink,
                    italics: true,
                    ..Default::default()
                },
            );
            let galley = ui.fonts(|f| f.layout_job(job));
            let pos = rect.center() - galley.size() * 0.5;
            p.galley(pos, galley, ink);
        }
    }
    resp
}

fn family_label(family: &str) -> String {
    match family.trim().to_lowercase().as_str() {
        "" | "sans" => tr!("Sans-serif (system)").to_string(),
        "serif" => tr!("Serif (system)").to_string(),
        "mono" | "monospace" => tr!("Monospace (system)").to_string(),
        _ => family.to_string(),
    }
}

/// How many recently chosen fonts the font list shows first.
pub const RECENT_FONTS_MAX: usize = 6;

/// Puts `family` first in `recent` (the app keeps the list, e.g. in its settings).
pub fn remember_font(recent: &mut Vec<String>, family: &str) {
    recent.retain(|f| !f.eq_ignore_ascii_case(family));
    recent.insert(0, family.to_string());
    recent.truncate(RECENT_FONTS_MAX);
}

/// Font name previews in their own font, rasterized once per family and screen scale.
#[derive(Clone, Default)]
struct FontPreviews(std::sync::Arc<std::sync::Mutex<FontPreviewCache>>);

#[derive(Default)]
struct FontPreviewCache {
    textures: std::collections::HashMap<(String, u32), Option<egui::TextureHandle>>,
    frame: u64,
    built_this_frame: usize,
}

/// New previews per frame: a long font list opens without stalling and fills in quickly.
const PREVIEWS_PER_FRAME: usize = 6;
/// Size of the font names in the list, in UI points.
const PREVIEW_SIZE_PT: f32 = 14.0;

/// `label` set in `family` as a white texture (tint when painting), or `None` while it is not
/// built yet (or the font cannot set it).
fn font_preview(ctx: &egui::Context, family: &str, label: &str) -> Option<egui::TextureHandle> {
    let ppp = ctx.pixels_per_point();
    let previews = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<FontPreviews>(Id::new("lumaprint_ui_kit::font_previews"))
            .clone()
    });
    let mut cache = previews
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let key = (family.to_lowercase(), ppp.to_bits());
    if let Some(done) = cache.textures.get(&key) {
        return done.clone();
    }
    let frame = ctx.cumulative_pass_nr();
    if cache.frame != frame {
        cache.frame = frame;
        cache.built_this_frame = 0;
    }
    if cache.built_this_frame >= PREVIEWS_PER_FRAME {
        ctx.request_repaint();
        return None;
    }
    cache.built_this_frame += 1;
    let texture = rasterize_preview(ctx, family, label, ppp);
    cache.textures.insert(key, texture.clone());
    texture
}

fn rasterize_preview(
    ctx: &egui::Context,
    family: &str,
    label: &str,
    ppp: f32,
) -> Option<egui::TextureHandle> {
    let style = lumaprint_text::TextStyle {
        family: family.to_string(),
        size_pt: PREVIEW_SIZE_PT,
        ..lumaprint_text::TextStyle::default()
    };
    // One typographic point = one UI point.
    let px_per_mm = ppp * 72.0 / 25.4;
    let (w_mm, h_mm) = lumaprint_text::measure(label, &style, 1000.0);
    let w = (w_mm * px_per_mm).ceil() as usize + 2;
    let h = (h_mm * px_per_mm).ceil() as usize + 1;
    if w < 3 || h < 2 || w > 4000 || h > 1000 {
        return None;
    }
    let mut alpha = vec![0.0_f32; w * h];
    lumaprint_text::rasterize(
        label,
        &style,
        (w as f32 / px_per_mm, h as f32 / px_per_mm),
        px_per_mm,
        |x, y, c| {
            if let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y))
                && x < w
                && y < h
            {
                let a = &mut alpha[y * w + x];
                *a = (*a + c).min(1.0);
            }
        },
    );
    let pixels = alpha
        .into_iter()
        .map(|a| Color32::from_white_alpha((a * 255.0).round() as u8))
        .collect();
    let image = egui::ColorImage {
        size: [w, h],
        pixels,
    };
    Some(ctx.load_texture(
        format!("font_preview_{family}"),
        image,
        egui::TextureOptions::LINEAR,
    ))
}

/// A row of the font list: the name set in its own font (the UI font until the preview is
/// ready).
fn font_row(ui: &mut Ui, t: &Tokens, family: &str, selected: bool) -> egui::Response {
    let label = family_label(family);
    let width = ui.available_width().max(200.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let ink = if selected {
            p.rect_filled(rect, CornerRadius::same(t.radius_sm), t.accent);
            t.accent_text
        } else {
            if resp.hovered() {
                p.rect_filled(rect, CornerRadius::same(t.radius_sm), t.hover);
            }
            t.text
        };
        let inner = rect.shrink2(Vec2::new(6.0, 2.0));
        match font_preview(ui.ctx(), family, &label) {
            Some(tex) => {
                let ppp = ui.ctx().pixels_per_point();
                let size = tex.size_vec2() / ppp;
                // Fonts with tall ascenders are scaled into the row.
                let fit = (inner.height() / size.y).min(1.0);
                let size = size * fit;
                let img = Rect::from_min_size(
                    Pos2::new(inner.left(), inner.center().y - size.y * 0.5),
                    size,
                );
                p.with_clip_rect(rect).image(
                    tex.id(),
                    img,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    ink,
                );
            }
            None => {
                p.text(
                    inner.left_center(),
                    egui::Align2::LEFT_CENTER,
                    &label,
                    egui::FontId::proportional(13.0),
                    ink,
                );
            }
        }
    }
    resp.on_hover_text(label)
}

/// Font choice with a filter field: the recently used fonts first, every name set in its own
/// font. Returns whether the family changed.
fn font_combo(ui: &mut Ui, t: &Tokens, family: &mut String, recent: &[String]) -> bool {
    let mut changed = false;
    let filter_id = Id::new("lumaprint_ui_kit::text_font_filter");
    egui::ComboBox::from_id_salt("text_font_family")
        .selected_text(family_label(family))
        .width(150.0)
        .height(420.0)
        .show_ui(ui, |ui| {
            ui.set_min_width(240.0);
            let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
            ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text(tr!("Search font…"))
                    .desired_width(f32::INFINITY),
            );
            ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
            let needle = filter.to_lowercase();
            let mut row = |ui: &mut Ui, f: &String| {
                if font_row(ui, t, f, family.eq_ignore_ascii_case(f)).clicked() {
                    *family = f.clone();
                    changed = true;
                }
            };
            let heading = |ui: &mut Ui, text: &str| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(text).small().color(t.text_dim));
            };
            if needle.is_empty() && !recent.is_empty() {
                heading(ui, tr!("Recently used"));
                for f in recent {
                    row(ui, f);
                }
                ui.separator();
                heading(ui, tr!("All fonts"));
            } else {
                ui.separator();
            }
            let generic = ["Sans", "Serif", "Mono"].map(String::from);
            for f in generic.iter().chain(families()) {
                if !needle.is_empty() && !family_label(f).to_lowercase().contains(&needle) {
                    continue;
                }
                row(ui, f);
            }
        });
    changed
}

/// Icon button for an alignment: horizontal (`lines`) or vertical (box with a bar).
fn align_button(
    ui: &mut Ui,
    t: &Tokens,
    selected: bool,
    horizontal: bool,
    align: AxisAlign,
) -> egui::Response {
    let h = ui.spacing().interact_size.y.max(TEXT_FORMAT_CONTROL_HEIGHT);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(h.max(24.0), h), Sense::click());
    let p = ui.painter();
    let (fill, border, ink) = t.toggle_colors(selected, resp.hovered(), true);
    p.rect_filled(rect, CornerRadius::same(t.radius_sm), fill);
    p.rect_stroke(
        rect,
        CornerRadius::same(t.radius_sm),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(Vec2::new(6.0, 5.0));
    let stroke = Stroke::new(1.5_f32, ink);
    let f = align.factor() as f32;
    if horizontal {
        for (k, len) in [1.0_f32, 0.6, 0.85, 0.5].into_iter().enumerate() {
            let w = inner.width() * len;
            let x0 = inner.left() + (inner.width() - w) * f;
            let y = inner.top() + inner.height() * k as f32 / 3.0;
            p.line_segment([Pos2::new(x0, y), Pos2::new(x0 + w, y)], stroke);
        }
    } else {
        p.rect_stroke(
            inner,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, ink),
            StrokeKind::Inside,
        );
        let bar_h = 3.0;
        let y = inner.top() + 2.0 + (inner.height() - 4.0 - bar_h) * f;
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(inner.left() + 3.0, y),
                Vec2::new(inner.width() - 6.0, bar_h),
            ),
            CornerRadius::ZERO,
            ink,
        );
    }
    resp
}

/// Smallest height of a format bar control.
pub const TEXT_FORMAT_CONTROL_HEIGHT: f32 = 22.0;

/// Height of every control in the format bar: what a choice box with the UI font needs (text
/// plus padding), at least [`TEXT_FORMAT_CONTROL_HEIGHT`]. Fields and the painted buttons take
/// it too, so all controls are equally high.
#[must_use]
pub fn bar_control_height(ui: &Ui) -> f32 {
    let text = ui.text_style_height(&egui::TextStyle::Button);
    (text + 2.0 * ui.spacing().button_padding.y)
        .ceil()
        .max(TEXT_FORMAT_CONTROL_HEIGHT)
}

/// Spacing of a format bar group: controls close together and all equally high.
pub fn bar_spacing(ui: &mut Ui) {
    let h = bar_control_height(ui);
    ui.spacing_mut().item_spacing.x = 4.0;
    ui.spacing_mut().interact_size.y = h;
}

/// A group of format bar controls: one row exactly [`bar_control_height`] high with its controls
/// centered in it, so groups line up in any parent (and wrap as a whole).
pub fn bar_group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), bar_control_height(ui)),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            bar_spacing(ui);
            add(ui)
        },
    )
    .inner
}

/// Format bar of a text box with the quick changes of one box: bold / italic, size and
/// *Fit to frame*, horizontal and vertical alignment, color, and *Aa…*, which opens all format
/// controls ([`text_format_grid_rows`]: font, cut, spacing …). `fitted_size_pt` is the size
/// *Fit to frame* currently gives. Returns whether the format changed. Call inside a horizontal
/// layout: one row in an action strip, or `horizontal_wrapped` in a narrow panel (the groups
/// wrap as a whole). `recent_fonts` are shown first in the font list; a chosen font moves to its
/// front ([`remember_font`]).
pub fn text_format_bar(
    ui: &mut Ui,
    t: &Tokens,
    format: &mut TextFormat,
    fitted_size_pt: Option<f32>,
    recent_fonts: &mut Vec<String>,
) -> bool {
    let mut changed = false;
    bar_group(ui, |ui| {
        changed |= bold_italic(ui, t, format);
        ui.add_space(4.0);
        changed |= format_size(ui, t, format, fitted_size_pt);
    });
    bar_group(ui, |ui| {
        changed |= format_alignment(ui, t, format);
        ui.add_space(4.0);
        changed |= format_vertical(ui, t, format);
    });
    bar_group(ui, |ui| {
        changed |= format_color(ui, format);
        ui.add_space(4.0);
        changed |= more_format_button(ui, t, format, fitted_size_pt, recent_fonts);
    });
    changed
}

/// All format controls as labelled rows of an [`egui::Grid`] with two columns (font, cut, size,
/// line and paragraph spacing, alignment, vertical position, colour), e.g. for editing a format
/// style in a dock. `fitted_size_pt` as in [`text_format_bar`]. Call inside the grid; the caller
/// may add rows before or after.
pub fn text_format_grid_rows(
    ui: &mut Ui,
    t: &Tokens,
    format: &mut TextFormat,
    fitted_size_pt: Option<f32>,
    recent_fonts: &mut Vec<String>,
) -> bool {
    let mut changed = false;
    ui.label(tr!("Font:"));
    bar_group(ui, |ui| changed |= format_font(ui, t, format, recent_fonts));
    ui.end_row();
    ui.label(tr!("Font style:"));
    bar_group(ui, |ui| {
        changed |= cut_controls(ui, format);
        changed |= bold_italic(ui, t, format);
    });
    ui.end_row();
    ui.label(tr!("Font size:"));
    bar_group(ui, |ui| {
        changed |= format_size(ui, t, format, fitted_size_pt);
    });
    ui.end_row();
    ui.label(tr!("Line spacing:"));
    bar_group(ui, |ui| changed |= format_line_spacing(ui, format));
    ui.end_row();
    ui.label(tr!("Paragraph spacing:"));
    bar_group(ui, |ui| changed |= format_paragraph_spacing(ui, format));
    ui.end_row();
    ui.label(tr!("Alignment:"));
    bar_group(ui, |ui| changed |= format_alignment(ui, t, format));
    ui.end_row();
    ui.label(tr!("Vertical position:"));
    bar_group(ui, |ui| changed |= format_vertical(ui, t, format));
    ui.end_row();
    ui.label(tr!("Color:"));
    bar_group(ui, |ui| changed |= format_color(ui, format));
    ui.end_row();
    changed
}

/// Line distance as a factor of the font size.
fn format_line_spacing(ui: &mut Ui, format: &mut TextFormat) -> bool {
    ui.add(
        locale_drag(&mut format.line_spacing)
            .range(0.6..=4.0)
            .speed(0.01)
            .max_decimals(2)
            .suffix(" ×"),
    )
    .on_hover_text(tr!(
        "Line distance as a multiple of the font size (1.2 is normal)"
    ))
    .changed()
}

/// Extra space between paragraphs, in lines.
fn format_paragraph_spacing(ui: &mut Ui, format: &mut TextFormat) -> bool {
    let suffix = format!(" {}", tr!("lines"));
    ui.add(
        locale_drag(&mut format.paragraph_spacing)
            .range(0.0..=5.0)
            .speed(0.01)
            .max_decimals(2)
            .suffix(suffix),
    )
    .on_hover_text(tr!("Extra space after each paragraph, in lines"))
    .changed()
}

/// *Aa…*: a panel below the button with all format controls ([`text_format_grid_rows`]). It
/// stays open while its choice lists are used and closes on a click outside, *Escape* or the
/// button.
fn more_format_button(
    ui: &mut Ui,
    t: &Tokens,
    format: &mut TextFormat,
    fitted_size_pt: Option<f32>,
    recent_fonts: &mut Vec<String>,
) -> bool {
    let id = more_format_panel_id();
    let mut open = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let resp = text_toggle(ui, t, open, "Aa…").on_hover_text(tr!("All format settings"));
    if resp.clicked() {
        open = !open;
    }
    let mut changed = false;
    if open {
        let area = egui::Area::new(id.with("panel"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(resp.rect.right_bottom() + Vec2::new(0.0, 4.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    egui::Grid::new(id.with("grid"))
                        .num_columns(2)
                        .spacing(Vec2::new(10.0, 6.0))
                        .show(ui, |ui| {
                            changed =
                                text_format_grid_rows(ui, t, format, fitted_size_pt, recent_fonts);
                        });
                });
            });
        // A choice list or colour picker of the panel is a popup of its own: a click there is
        // not outside.
        let pressed_outside = ui.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !area.response.rect.contains(p) && !resp.rect.contains(p))
        }) && !ui.memory(|m| m.any_popup_open());
        if pressed_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, open));
    changed
}

/// Memory id of the *Aa…* panel state (one format bar is shown at a time).
fn more_format_panel_id() -> egui::Id {
    egui::Id::new("lumaprint_text_format_more")
}

/// Opens or closes the *Aa…* panel of the format bar (e.g. for a screenshot).
pub fn set_more_format_panel_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(more_format_panel_id(), open));
}

/// A toggle button with a short text, looking like the other format buttons.
fn text_toggle(ui: &mut Ui, t: &Tokens, selected: bool, text: &str) -> egui::Response {
    let h = ui.spacing().interact_size.y.max(TEXT_FORMAT_CONTROL_HEIGHT);
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, egui::Color32::PLACEHOLDER);
    let w = (galley.size().x + 12.0).max(h);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let p = ui.painter();
    let (fill, border, ink) = t.toggle_colors(selected, resp.hovered(), true);
    p.rect_filled(rect, CornerRadius::same(t.radius_sm), fill);
    p.rect_stroke(
        rect,
        CornerRadius::same(t.radius_sm),
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    p.galley_with_override_text_color(rect.center() - galley.size() * 0.5, galley, ink);
    resp
}

/// Font family choice; a new family takes its cut closest to the current one.
fn format_font(
    ui: &mut Ui,
    t: &Tokens,
    format: &mut TextFormat,
    recent_fonts: &mut Vec<String>,
) -> bool {
    if !font_combo(ui, t, &mut format.family, recent_fonts) {
        return false;
    }
    remember_font(recent_fonts, &format.family);
    let cuts = faces(&format.family);
    if let Some(cut) =
        lumaprint_text::nearest_face(&cuts, format.weight, format.italic, format.stretch)
    {
        format.weight = cut.weight;
        format.italic = cut.italic;
        format.stretch = cut.stretch;
    }
    true
}

/// Font size and the *fit to frame* toggle (`fitted_size_pt`: the size shown while fitting).
fn format_size(
    ui: &mut Ui,
    t: &Tokens,
    format: &mut TextFormat,
    fitted_size_pt: Option<f32>,
) -> bool {
    let mut changed = false;
    let mut size = if format.auto_fit {
        fitted_size_pt.unwrap_or(format.size_pt)
    } else {
        format.size_pt
    };
    let resp = ui
        .add_enabled(
            !format.auto_fit,
            locale_drag(&mut size)
                .range(4.0..=400.0)
                .speed(0.2)
                .max_decimals(1)
                .suffix(" pt"),
        )
        .on_hover_text(tr!("Font size"));
    if resp.changed() {
        format.size_pt = size;
        changed = true;
    }
    if style_toggle(ui, t, format.auto_fit, true, StyleToggle::Fit)
        .on_hover_text(tr!(
            "Fit to frame: the largest font size at which the text fits"
        ))
        .clicked()
    {
        format.auto_fit = !format.auto_fit;
        if !format.auto_fit
            && let Some(fitted) = fitted_size_pt
        {
            format.size_pt = fitted;
        }
        changed = true;
    }
    changed
}

/// Horizontal alignment buttons.
fn format_alignment(ui: &mut Ui, t: &Tokens, format: &mut TextFormat) -> bool {
    let mut changed = false;
    for (align, tip) in [
        (AxisAlign::Start, tr!("Align left")),
        (AxisAlign::Center, tr!("Center")),
        (AxisAlign::End, tr!("Align right")),
    ] {
        if align_button(ui, t, format.horizontal == align, true, align)
            .on_hover_text(tip)
            .clicked()
        {
            format.horizontal = align;
            changed = true;
        }
    }
    changed
}

/// Vertical position buttons: top, middle, bottom.
fn format_vertical(ui: &mut Ui, t: &Tokens, format: &mut TextFormat) -> bool {
    let mut changed = false;
    for (align, tip) in [
        (AxisAlign::Start, tr!("Top")),
        (AxisAlign::Center, tr!("Middle")),
        (AxisAlign::End, tr!("Bottom")),
    ] {
        if align_button(ui, t, format.vertical == align, false, align)
            .on_hover_text(tip)
            .clicked()
        {
            format.vertical = align;
            changed = true;
        }
    }
    changed
}

fn format_color(ui: &mut Ui, format: &mut TextFormat) -> bool {
    egui::color_picker::color_edit_button_srgb(ui, &mut format.color)
        .on_hover_text(tr!("Text color"))
        .changed()
}

#[cfg(test)]
mod more_panel_tests {
    use super::*;

    #[test]
    fn the_more_panel_stays_open_for_clicks_inside_and_closes_outside() {
        let ctx = egui::Context::default();
        let t = Tokens::for_kind(crate::ThemeKind::default());
        let mut format = TextFormat {
            family: String::from("Sans"),
            weight: 400,
            italic: false,
            stretch: 5,
            size_pt: 10.0,
            horizontal: AxisAlign::Start,
            vertical: AxisAlign::Start,
            auto_fit: false,
            color: [0, 0, 0],
            line_spacing: 1.2,
            paragraph_spacing: 0.0,
        };
        let mut recent = Vec::new();
        let mut run = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(1200.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        text_format_bar(ui, &t, &mut format, None, &mut recent);
                    });
                });
            });
        };
        let is_open = |ctx: &egui::Context| {
            ctx.data(|d| d.get_temp::<bool>(more_format_panel_id()).unwrap_or(false))
        };
        let press = |pos: egui::Pos2| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        set_more_format_panel_open(&ctx, true);
        run(vec![]);
        run(vec![]);
        let Some(panel) = ctx.memory(|m| m.area_rect(more_format_panel_id().with("panel"))) else {
            panic!("panel shown");
        };
        run(press(panel.left_bottom() + Vec2::new(4.0, -4.0)));
        assert!(is_open(&ctx), "a click inside keeps it open");
        run(press(egui::pos2(1190.0, 790.0)));
        assert!(!is_open(&ctx), "a click outside closes it");
    }
}

#[cfg(test)]
mod font_list_tests {
    use super::*;

    #[test]
    fn recent_fonts_move_to_the_front_without_duplicates() {
        let mut recent = vec!["Serif".to_string(), "Noto Sans".to_string()];
        remember_font(&mut recent, "noto sans");
        assert_eq!(recent, ["noto sans", "Serif"]);
        for i in 0..10 {
            remember_font(&mut recent, &format!("Font {i}"));
        }
        assert_eq!(recent.len(), RECENT_FONTS_MAX);
        assert_eq!(recent[0], "Font 9");
    }

    #[test]
    fn weights_list_each_weight_once_with_the_fonts_names() {
        let cut = |name: &str, weight, italic, stretch| lumaprint_text::FontFace {
            name: name.to_string(),
            weight,
            italic,
            stretch,
        };
        let cuts = [
            cut("Book", 350, false, 5),
            cut("Book Italic", 350, true, 5),
            cut("Bold", 700, false, 5),
            cut("Bold Italic", 700, true, 5),
            cut("Condensed Bold", 700, false, 3),
            cut("Condensed Thin", 100, false, 3),
        ];
        assert_eq!(
            weights_at(&cuts, 5),
            [(350, "Book".to_string()), (700, "Bold".to_string())]
        );
        // Condensed: the upright normal-width name, else the usual weight name.
        assert_eq!(
            weights_at(&cuts, 3),
            [(100, "Thin".to_string()), (700, "Bold".to_string())]
        );
        // Changing the weight keeps italic where the family has it.
        let mut format = TextFormat {
            family: String::new(),
            weight: 350,
            italic: true,
            stretch: 5,
            size_pt: 10.0,
            horizontal: AxisAlign::Start,
            vertical: AxisAlign::Start,
            auto_fit: false,
            color: [0, 0, 0],
            line_spacing: 1.2,
            paragraph_spacing: 0.0,
        };
        take_cut(&cuts, &mut format, 700, true, 5);
        assert_eq!(
            (format.weight, format.italic, format.stretch),
            (700, true, 5)
        );
        take_cut(&cuts, &mut format, 700, true, 3);
        assert_eq!(
            (format.weight, format.italic, format.stretch),
            (700, false, 3)
        );
    }

    #[test]
    fn font_previews_are_built_a_few_per_frame() {
        if lumaprint_text::font_families().is_empty() {
            return; // no fonts installed
        }
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            let built: Vec<_> = (0..PREVIEWS_PER_FRAME + 3)
                .map(|i| font_preview(ctx, &format!("Sans {i}"), "Sans"))
                .collect();
            assert!(built[..PREVIEWS_PER_FRAME].iter().all(Option::is_some));
            assert!(built[PREVIEWS_PER_FRAME..].iter().all(Option::is_none));
        });
        // The next frame continues.
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            assert!(font_preview(ctx, "Sans 0", "Sans").is_some(), "cached");
            assert!(font_preview(ctx, &format!("Sans {PREVIEWS_PER_FRAME}"), "Sans").is_some());
        });
    }
}
