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

/// Cut choice (*Light*, *Regular*, *SemiBold Italic* …) of the format's family. Returns whether
/// the cut changed.
fn face_combo(ui: &mut Ui, format: &mut TextFormat) -> bool {
    let cuts = faces(&format.family);
    let current = lumaprint_text::nearest_face(&cuts, format.weight, format.italic, format.stretch);
    let mut changed = false;
    egui::ComboBox::from_id_salt("text_font_face")
        .selected_text(current.map_or_else(String::new, |c| c.name.clone()))
        .width(130.0)
        .height(360.0)
        .show_ui(ui, |ui| {
            for cut in &cuts {
                if ui
                    .selectable_label(current == Some(cut), &cut.name)
                    .clicked()
                {
                    format.weight = cut.weight;
                    format.italic = cut.italic;
                    format.stretch = cut.stretch;
                    changed = true;
                }
            }
        })
        .response
        .on_hover_text(tr!("Font style"));
    changed
}

fn family_label(family: &str) -> String {
    match family.trim().to_lowercase().as_str() {
        "" | "sans" => tr!("Sans-serif (system)").to_string(),
        "serif" => tr!("Serif (system)").to_string(),
        "mono" | "monospace" => tr!("Monospace (system)").to_string(),
        _ => family.to_string(),
    }
}

/// Font choice with a filter field. Returns whether the family changed.
fn font_combo(ui: &mut Ui, family: &mut String) -> bool {
    let mut changed = false;
    let filter_id = Id::new("lumaprint_ui_kit::text_font_filter");
    egui::ComboBox::from_id_salt("text_font_family")
        .selected_text(family_label(family))
        .width(170.0)
        .height(360.0)
        .show_ui(ui, |ui| {
            let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
            ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text(tr!("Search font…"))
                    .desired_width(160.0),
            );
            ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
            let needle = filter.to_lowercase();
            ui.separator();
            let generic = ["Sans", "Serif", "Mono"].map(String::from);
            for f in generic.iter().chain(families()) {
                let label = family_label(f);
                if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                    continue;
                }
                if ui
                    .selectable_label(family.eq_ignore_ascii_case(f), label)
                    .clicked()
                {
                    *family = f.clone();
                    changed = true;
                }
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(24.0, 22.0), Sense::click());
    let p = ui.painter();
    let (fill, border, ink) = if selected {
        (SELECTION_COLOR, SELECTION_COLOR, Color32::WHITE)
    } else if resp.hovered() {
        (t.hover, SELECTION_COLOR, t.text)
    } else {
        (t.field, t.field_border, t.text_dim)
    };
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

/// Format bar of a text box: font, cut, size, *Fit to frame*, horizontal and vertical alignment,
/// color. `fitted_size_pt` is the size *Fit to frame* currently gives. Returns whether the
/// format changed. Call inside a horizontal layout: one row in an action strip, or
/// `horizontal_wrapped` in a narrow panel (the groups wrap as a whole).
pub fn text_format_bar(
    ui: &mut Ui,
    t: &Tokens,
    format: &mut TextFormat,
    fitted_size_pt: Option<f32>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if font_combo(ui, &mut format.family) {
            // The new family's cut closest to the current one.
            let cuts = faces(&format.family);
            if let Some(cut) =
                lumaprint_text::nearest_face(&cuts, format.weight, format.italic, format.stretch)
            {
                format.weight = cut.weight;
                format.italic = cut.italic;
                format.stretch = cut.stretch;
            }
            changed = true;
        }
        changed |= face_combo(ui, format);
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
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
        if ui
            .selectable_label(format.auto_fit, tr!("⤢ Fit"))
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
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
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
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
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
        ui.add_space(6.0);
        changed |= egui::color_picker::color_edit_button_srgb(ui, &mut format.color)
            .on_hover_text(tr!("Text color"))
            .changed();
    });
    changed
}
