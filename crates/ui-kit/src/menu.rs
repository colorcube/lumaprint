//! Menu entries in the style of KDE applications: an icon column on the left (an icon, a check
//! box or a radio mark – or empty, so every text starts at the same place), the text, and the
//! keyboard shortcut right-aligned and dimmed. Submenus and headings line up with them.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, InnerResponse, Response, Stroke, Ui, Widget, WidgetText};

/// Width of the icon column in points.
pub const MENU_ICON_COLUMN: f32 = 22.0;

/// What the icon column of a [`MenuItem`] shows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark<'a> {
    None,
    Icon(&'a str),
    Check(bool),
    Radio(bool),
}

/// One menu entry: icon column, text, right-aligned shortcut. Add it with `ui.add(...)` (or
/// `ui.add_enabled(...)`); a click closes the menu.
#[must_use = "add it with `ui.add`"]
pub struct MenuItem<'a> {
    text: String,
    /// A symbol the text started with (`🗑 Remove`), shown in the icon column.
    leading_icon: Option<String>,
    mark: Mark<'a>,
    shortcut: &'a str,
}

/// Splits a leading symbol off a label: `"🗑 Remove"` → (`Some("🗑")`, `"Remove"`). A first word
/// without letters or digits counts as a symbol.
fn split_leading_icon(text: &str) -> (Option<&str>, &str) {
    match text.split_once(' ') {
        Some((first, rest))
            if !first.is_empty()
                && !rest.trim().is_empty()
                && !first.chars().any(char::is_alphanumeric)
                && !first.starts_with(['(', '-', '+', '·']) =>
        {
            (Some(first), rest.trim_start())
        }
        _ => (None, text),
    }
}

impl<'a> MenuItem<'a> {
    /// An entry with `text`; a symbol at its start (`"🗑 Remove"`) moves to the icon column.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        let full = text.into().text().to_string();
        let (icon, rest) = split_leading_icon(&full);
        Self {
            leading_icon: icon.map(str::to_string),
            text: rest.to_string(),
            mark: Mark::None,
            shortcut: "",
        }
    }

    /// An icon (emoji or symbol) in the icon column.
    pub fn icon(mut self, icon: &'a str) -> Self {
        self.mark = if icon.is_empty() {
            Mark::None
        } else {
            Mark::Icon(icon)
        };
        self
    }

    /// A check box in the icon column (on / off entry).
    pub fn check(mut self, on: bool) -> Self {
        self.mark = Mark::Check(on);
        self
    }

    /// A radio mark in the icon column (one of several choices).
    pub fn radio(mut self, selected: bool) -> Self {
        self.mark = Mark::Radio(selected);
        self
    }

    /// Keyboard shortcut as `Ctrl+Shift+S`; the modifier names are translated (`Strg`).
    pub fn shortcut(mut self, shortcut: &'a str) -> Self {
        self.shortcut = shortcut;
        self
    }
}

impl Widget for MenuItem<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let button = egui::Button::new(indented_text(ui, &self.text))
            .shortcut_text(shortcut_label(self.shortcut));
        let resp = ui.add(button);
        let mark = match (&self.mark, &self.leading_icon) {
            (Mark::None, Some(icon)) => Mark::Icon(icon),
            _ => self.mark,
        };
        paint_mark(ui, &resp, mark);
        if resp.clicked() {
            ui.close_menu();
        }
        resp
    }
}

/// A menu entry with an optional icon (`""` for none) and shortcut (`""` for none); returns
/// whether it was clicked (the menu closes).
pub fn menu_entry(ui: &mut Ui, icon: &str, text: &str, shortcut: &str) -> bool {
    ui.add(MenuItem::new(text).icon(icon).shortcut(shortcut))
        .clicked()
}

/// An on / off menu entry; returns whether it changed `on`.
pub fn menu_check(ui: &mut Ui, on: &mut bool, text: &str, shortcut: &str) -> bool {
    let clicked = ui
        .add(MenuItem::new(text).check(*on).shortcut(shortcut))
        .clicked();
    if clicked {
        *on = !*on;
    }
    clicked
}

/// One choice of several; returns whether it was clicked.
pub fn menu_radio(ui: &mut Ui, selected: bool, text: &str, shortcut: &str) -> bool {
    ui.add(MenuItem::new(text).radio(selected).shortcut(shortcut))
        .clicked()
}

/// A submenu whose title lines up with the entries (icon `""` for none).
pub fn menu_sub<R>(
    ui: &mut Ui,
    icon: &str,
    text: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<Option<R>> {
    let (leading, text) = split_leading_icon(text);
    let icon = if icon.is_empty() {
        leading.unwrap_or_default()
    } else {
        icon
    };
    let job = indented_text(ui, text);
    let inner = ui.menu_button(job, |ui| {
        menu_style(ui);
        add_contents(ui)
    });
    if !icon.is_empty() {
        paint_mark(ui, &inner.response, Mark::Icon(icon));
    }
    inner
}

/// A heading inside a menu (e.g. above a group of choices), in line with the entry texts.
pub fn menu_heading(ui: &mut Ui, text: &str) {
    let mut job = indented_text(ui, text);
    if let Some(section) = job.sections.first_mut() {
        section.format.color = ui.visuals().strong_text_color();
    }
    let padding = ui.spacing().button_padding.x;
    ui.horizontal(|ui| {
        ui.add_space(padding);
        ui.label(job);
    });
}

/// Layout of a menu: entries as wide as the menu, text not wrapped. Call at the top of each
/// menu (submenus of [`menu_sub`] get it already).
pub fn menu_style(ui: &mut Ui) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    ui.spacing_mut().item_spacing.y = 2.0;
}

/// `text` moved right by the icon column, in the button font and the widget's text colour.
fn indented_text(ui: &Ui, text: &str) -> LayoutJob {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = LayoutJob::default();
    job.append(
        text,
        MENU_ICON_COLUMN,
        TextFormat::simple(font, Color32::PLACEHOLDER),
    );
    job
}

/// `Ctrl+Shift+S` with the modifier names of the UI language (`Strg+Umschalt+S`).
#[must_use]
pub fn shortcut_label(shortcut: &str) -> String {
    let (mods, key) = match shortcut.rsplit_once('+') {
        // `Ctrl++`: the key itself is a plus.
        Some((m, "")) if m.ends_with('+') => (&m[..m.len() - 1], "+"),
        Some((m, k)) => (m, k),
        None => return shortcut.to_string(),
    };
    let mut parts: Vec<&str> = mods
        .split('+')
        .map(|part| match part {
            "Ctrl" => lumaprint_i18n::tr!("Ctrl"),
            "Shift" => lumaprint_i18n::tr!("Shift"),
            "Alt" => lumaprint_i18n::tr!("Alt"),
            other => other,
        })
        .collect();
    parts.push(key);
    parts.join("+")
}

/// Paints the icon column of an entry.
fn paint_mark(ui: &Ui, resp: &Response, mark: Mark<'_>) {
    if mark == Mark::None || !ui.is_rect_visible(resp.rect) {
        return;
    }
    let visuals = if ui.is_enabled() {
        ui.style().interact(resp)
    } else {
        &ui.style().visuals.widgets.noninteractive
    };
    let ink = if ui.is_enabled() {
        visuals.text_color()
    } else {
        ui.visuals().weak_text_color()
    };
    let x = resp.rect.left() + ui.spacing().button_padding.x + MENU_ICON_COLUMN * 0.5 - 2.0;
    let center = egui::pos2(x, resp.rect.center().y);
    let painter = ui.painter();
    match mark {
        Mark::None => {}
        Mark::Icon(icon) => {
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                icon,
                egui::TextStyle::Button.resolve(ui.style()),
                ink,
            );
        }
        Mark::Check(on) => {
            let r = egui::Rect::from_center_size(center, egui::vec2(12.0, 12.0));
            painter.rect_stroke(r, 2.0, Stroke::new(1.0_f32, ink), egui::StrokeKind::Inside);
            if on {
                let pts = [
                    r.left_center() + egui::vec2(2.5, 0.0),
                    egui::pos2(r.center().x - 1.0, r.bottom() - 3.0),
                    egui::pos2(r.right() - 2.5, r.top() + 2.5),
                ];
                painter.line(pts.to_vec(), Stroke::new(1.6_f32, ink));
            }
        }
        Mark::Radio(selected) => {
            painter.circle_stroke(center, 6.0, Stroke::new(1.0_f32, ink));
            if selected {
                painter.circle_filled(center, 3.0, ink);
            }
        }
    }
}

/// An entry that only shows text in line with the others (no click), e.g. a status line.
pub fn menu_note(ui: &mut Ui, text: impl Into<egui::RichText>) {
    let padding = ui.spacing().button_padding.x;
    ui.horizontal(|ui| {
        ui.add_space(padding + MENU_ICON_COLUMN);
        ui.label(text.into());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_keep_a_plus_key() {
        // Modifier names depend on the UI language (Ctrl / Strg).
        assert!(shortcut_label("Ctrl++").ends_with("++"));
        assert!(!shortcut_label("Ctrl++").ends_with("+++"));
        assert!(shortcut_label("Ctrl+-").ends_with("+-"));
        assert_eq!(shortcut_label("Ctrl+Shift+S").matches('+').count(), 2);
        assert_eq!(shortcut_label("F9"), "F9");
        assert_eq!(shortcut_label(""), "");
    }

    #[test]
    fn a_leading_symbol_becomes_the_icon() {
        assert_eq!(
            split_leading_icon("🗑 Remove sheet"),
            (Some("🗑"), "Remove sheet")
        );
        assert_eq!(split_leading_icon("◀ Move left"), (Some("◀"), "Move left"));
        assert_eq!(split_leading_icon("Add +4 pages"), (None, "Add +4 pages"));
        assert_eq!(
            split_leading_icon("90 % (compact)"),
            (None, "90 % (compact)")
        );
        assert_eq!(split_leading_icon("+4 pages"), (None, "+4 pages"));
        assert_eq!(split_leading_icon("🧪"), (None, "🧪"));
    }

    #[test]
    fn entries_draw_and_report_clicks() {
        let ctx = egui::Context::default();
        let mut on = false;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(!menu_entry(ui, "💾", "Save", "Ctrl+S"));
                assert!(!menu_check(ui, &mut on, "Rulers", "Ctrl+R"));
                assert!(!menu_radio(ui, true, "Mm", ""));
                menu_heading(ui, "Theme");
                menu_note(ui, "note");
            });
        });
        assert!(!on);
    }
}
