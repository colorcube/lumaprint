//! Cards of the sheet list (page navigator) shared by LumaPrint and LumaZine.

use crate::Tokens;
use crate::guides::draw_dashed_rect;
use egui::{Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

/// Space between two cards.
pub const PAGE_CARD_SPACING: f32 = 10.0;
/// Height of the caption below the thumbnail.
const CAPTION_H: f32 = 20.0;
/// Card height in a side dock.
const VERTICAL_CARD_H: f32 = 96.0;
/// Card height limits in the bottom dock (the card follows the dock height).
const MIN_CARD_H: f32 = 60.0;
const MAX_CARD_H: f32 = 260.0;

/// Where [`paint_page_card`] puts a thumbnail of `thumb_size` in a card at `card_rect` (e.g. to
/// hit-test frames on the thumbnail).
#[must_use]
pub fn page_card_thumb_rect(card_rect: Rect, thumb_size: Vec2) -> Rect {
    let thumb_box = Rect::from_min_max(
        Pos2::new(card_rect.min.x + 8.0, card_rect.min.y + 5.0),
        Pos2::new(card_rect.max.x - 8.0, card_rect.max.y - CAPTION_H),
    );
    let sz = thumb_size.max(Vec2::splat(1.0));
    let sc = (thumb_box.width() / sz.x).min(thumb_box.height() / sz.y);
    Rect::from_center_size(thumb_box.center(), sz * sc)
}

/// Size of a sheet card. In the bottom dock (`horizontal`) the card fills the height
/// `avail.y` and is `thumb_aspect` (width / height of the thumbnail) wide; in a side dock it
/// fills the width.
pub fn page_card_size(avail: Vec2, horizontal: bool, thumb_aspect: f32) -> Vec2 {
    if horizontal {
        let h = (avail.y - 4.0).clamp(MIN_CARD_H, MAX_CARD_H);
        let thumb_h = h - 5.0 - CAPTION_H;
        Vec2::new((thumb_h * thumb_aspect.clamp(0.5, 3.0) + 16.0).round(), h)
    } else {
        Vec2::new((avail.x - 10.0).clamp(110.0, 210.0), VERTICAL_CARD_H)
    }
}

/// Look of one sheet card.
#[derive(Debug, Clone, Copy)]
pub struct PageCard<'a> {
    /// Rendered thumbnail and its pixel size.
    pub thumb: Option<(egui::TextureId, Vec2)>,
    pub caption: &'a str,
    pub active: bool,
    pub hovered: bool,
    /// Border color for a marked sheet (e.g. the center spread of a zine).
    pub marked: Option<Color32>,
    /// Draw a fold line through the middle of the thumbnail (spreads).
    pub fold_line: bool,
}

/// Paints a sheet card into `rect`.
pub fn paint_page_card(p: &Painter, t: &Tokens, rect: Rect, card: &PageCard<'_>) {
    let bg = if card.active {
        t.accent.gamma_multiply(0.22)
    } else if card.hovered {
        t.hover
    } else {
        t.field
    };
    p.rect_filled(rect, CornerRadius::same(4), bg);
    let border = if card.active {
        Stroke::new(2.0_f32, t.accent)
    } else if let Some(c) = card.marked {
        Stroke::new(1.2_f32, c)
    } else {
        Stroke::new(1.0_f32, t.field_border)
    };
    p.rect_stroke(rect, CornerRadius::same(4), border, StrokeKind::Middle);

    if let Some((tex, size)) = card.thumb {
        let r = page_card_thumb_rect(rect, size);
        p.image(
            tex,
            r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        p.rect_stroke(
            r,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, t.field_border),
            StrokeKind::Middle,
        );
        if card.fold_line {
            p.line_segment(
                [
                    Pos2::new(r.center().x, r.top()),
                    Pos2::new(r.center().x, r.bottom()),
                ],
                Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(120, 120, 120, 130)),
            );
        }
    } else {
        let thumb_box = Rect::from_min_max(
            Pos2::new(rect.min.x + 8.0, rect.min.y + 5.0),
            Pos2::new(rect.max.x - 8.0, rect.max.y - CAPTION_H),
        );
        p.rect_filled(thumb_box, CornerRadius::ZERO, Color32::WHITE);
    }

    p.text(
        Pos2::new(rect.center().x, rect.max.y - 9.0),
        egui::Align2::CENTER_CENTER,
        card.caption,
        FontId::proportional(10.5),
        if card.active { t.accent } else { t.text },
    );
}

/// Paints the dashed "add" tile at the end of the sheet list.
pub fn paint_add_card(p: &Painter, t: &Tokens, rect: Rect, label: &str) {
    p.rect_filled(rect, CornerRadius::same(4), t.field.gamma_multiply(0.6));
    draw_dashed_rect(
        p,
        rect.shrink(3.0),
        Stroke::new(1.2_f32, t.field_border),
        6.0,
        4.0,
    );
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        t.text_dim,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottom_cards_follow_the_dock_height_within_limits() {
        let small = page_card_size(Vec2::new(800.0, 80.0), true, 1.4);
        let big = page_card_size(Vec2::new(800.0, 200.0), true, 1.4);
        assert!(big.y > small.y && big.x > small.x);
        assert_eq!(
            page_card_size(Vec2::new(800.0, 10.0), true, 1.4).y,
            MIN_CARD_H
        );
        assert_eq!(
            page_card_size(Vec2::new(800.0, 900.0), true, 1.4).y,
            MAX_CARD_H
        );
        let side = page_card_size(Vec2::new(300.0, 900.0), false, 1.4);
        assert_eq!(side, Vec2::new(210.0, VERTICAL_CARD_H));
    }
}
