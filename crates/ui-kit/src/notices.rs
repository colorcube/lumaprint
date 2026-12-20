//! Notices: short messages shown over the bottom centre of the work area (LumaPrint, LumaZine).
//!
//! The app owns a [`Notices`] list and adds to it ([`Notices::info`], [`Notices::error`]);
//! [`notices_overlay`] draws it once per frame over the work area. Information fades out after
//! [`INFO_SECONDS`] (not while the pointer rests on it); errors stay until closed and can be
//! copied. At most [`MAX_NOTICES`] are shown, the newest at the bottom; the same message twice in
//! a row is counted instead of repeated.

use crate::Tokens;
use egui::{Align2, Color32, Context, CornerRadius, Margin, Rect, RichText, Stroke, Vec2};
use lumaprint_i18n::tr;

/// Seconds an information notice stays visible.
pub const INFO_SECONDS: f64 = 4.0;
/// Notices shown at once; the oldest information (else the oldest error) gives way.
pub const MAX_NOTICES: usize = 3;
/// Widest notice in points.
const MAX_WIDTH: f32 = 520.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    /// An outcome worth knowing (saved, imported, settings switched); fades out.
    Info,
    /// Something failed; stays until closed.
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
    /// How often the same message came in a row.
    pub count: u32,
    /// Time it was last shown fresh (first drawn, repeated or hovered); `None` until drawn.
    shown_at: Option<f64>,
    id: u64,
}

/// The notices of an app, oldest first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Notices {
    items: Vec<Notice>,
    next_id: u64,
}

impl Notices {
    /// Adds an information notice.
    pub fn info(&mut self, text: impl Into<String>) {
        self.push(NoticeKind::Info, text.into());
    }

    /// Adds an error notice.
    pub fn error(&mut self, text: impl Into<String>) {
        self.push(NoticeKind::Error, text.into());
    }

    pub fn push(&mut self, kind: NoticeKind, text: String) {
        if text.trim().is_empty() {
            return;
        }
        if let Some(last) = self.items.last_mut()
            && last.kind == kind
            && last.text == text
        {
            last.count += 1;
            last.shown_at = None;
            return;
        }
        self.items.push(Notice {
            kind,
            text,
            count: 1,
            shown_at: None,
            id: self.next_id,
        });
        self.next_id += 1;
        while self.items.len() > MAX_NOTICES {
            let oldest_info = self.items.iter().position(|n| n.kind == NoticeKind::Info);
            self.items.remove(oldest_info.unwrap_or(0));
        }
    }

    /// The notices shown, oldest first.
    #[must_use]
    pub fn items(&self) -> &[Notice] {
        &self.items
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Drops information notices older than [`INFO_SECONDS`] at time `now`.
    fn expire(&mut self, now: f64) {
        for n in &mut self.items {
            n.shown_at.get_or_insert(now);
        }
        self.items.retain(|n| {
            n.kind == NoticeKind::Error || n.shown_at.is_none_or(|t| now - t < INFO_SECONDS)
        });
    }
}

/// Draws `notices` over the bottom centre of `area` (the work area), newest at the bottom.
/// Closing (✕) removes a notice; *Copy* puts an error's text on the clipboard.
pub fn notices_overlay(ctx: &Context, t: &Tokens, area: Rect, notices: &mut Notices) {
    let now = ctx.input(|i| i.time);
    notices.expire(now);
    if notices.items.is_empty() {
        return;
    }
    let mut close = None;
    let mut hovered = Vec::new();
    egui::Area::new(egui::Id::new("lumaprint_ui_kit_notices"))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(egui::pos2(area.center().x, area.bottom() - 14.0))
        .interactable(true)
        .show(ctx, |ui| {
            ui.set_max_width(MAX_WIDTH.min(area.width() - 24.0).max(160.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            for n in &notices.items {
                let (mark, mark_color) = match n.kind {
                    NoticeKind::Info => ("ℹ", t.accent),
                    NoticeKind::Error => ("⚠", t.danger),
                };
                let frame = egui::Frame::new()
                    .fill(t.card)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if n.kind == NoticeKind::Error {
                            t.danger
                        } else {
                            t.card_border
                        },
                    ))
                    .corner_radius(CornerRadius::same(t.radius))
                    .inner_margin(Margin::symmetric(12, 8))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 3],
                        blur: 12,
                        spread: 0,
                        color: Color32::from_black_alpha(90),
                    });
                let resp = frame
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(mark).color(mark_color).strong());
                            let text = if n.count > 1 {
                                format!("{} (×{})", n.text, n.count)
                            } else {
                                n.text.clone()
                            };
                            let buttons = if n.kind == NoticeKind::Error {
                                70.0
                            } else {
                                24.0
                            };
                            ui.add(
                                egui::Label::new(RichText::new(text).color(t.text))
                                    .wrap_mode(egui::TextWrapMode::Wrap),
                            )
                            .on_hover_cursor(egui::CursorIcon::Default);
                            ui.allocate_space(Vec2::new(
                                (ui.available_width() - buttons).max(0.0),
                                0.0,
                            ));
                            if n.kind == NoticeKind::Error
                                && ui
                                    .small_button(tr!("Copy"))
                                    .on_hover_text(tr!("Copy message"))
                                    .clicked()
                            {
                                ui.ctx().copy_text(n.text.clone());
                            }
                            if ui.small_button("✕").on_hover_text(tr!("Close")).clicked() {
                                close = Some(n.id);
                            }
                        });
                    })
                    .response;
                if resp.contains_pointer() {
                    hovered.push(n.id);
                }
            }
        });
    if let Some(id) = close {
        notices.items.retain(|n| n.id != id);
    }
    // Resting on a notice keeps it.
    for n in &mut notices.items {
        if hovered.contains(&n.id) {
            n.shown_at = Some(now);
        }
    }
    if notices.items.iter().any(|n| n.kind == NoticeKind::Info) {
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_message_in_a_row_is_counted() {
        let mut n = Notices::default();
        n.info("Saved");
        n.info("Saved");
        n.error("Saved");
        assert_eq!(n.items().len(), 2);
        assert_eq!(n.items()[0].count, 2);
        n.info("");
        assert_eq!(n.items().len(), 2);
    }

    #[test]
    fn information_gives_way_before_errors() {
        let mut n = Notices::default();
        n.error("e1");
        n.info("i1");
        n.error("e2");
        n.info("i2");
        let texts: Vec<_> = n.items().iter().map(|n| n.text.as_str()).collect();
        assert_eq!(texts, ["e1", "e2", "i2"]);
    }

    #[test]
    fn information_fades_errors_stay() {
        let mut n = Notices::default();
        n.info("i");
        n.error("e");
        n.expire(10.0); // first shown
        n.expire(10.0 + INFO_SECONDS - 0.1);
        assert_eq!(n.items().len(), 2);
        n.expire(10.0 + INFO_SECONDS + 0.1);
        assert_eq!(n.items().len(), 1);
        assert_eq!(n.items()[0].kind, NoticeKind::Error);
    }

    #[test]
    fn notices_draw_over_the_work_area() {
        let ctx = Context::default();
        let t = crate::Tokens::for_kind(crate::ThemeKind::default());
        let mut n = Notices::default();
        n.error("Could not save");
        let area = Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(800.0, 600.0));
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            notices_overlay(ctx, &t, area, &mut n);
        });
        assert_eq!(n.items().len(), 1);
    }
}
