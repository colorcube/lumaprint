//! Selected frames on the sheet: selection outline and the 8 resize handles (drawing,
//! hit-testing, cursors).
//!
//! The selection uses one fixed blue in every theme and both apps (it sits on paper white
//! and photo content, not on the theme's panels).

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};

/// Selection blue (`#007AFF`, the macOS/iOS system blue): outline, handle rims, hover fill.
pub const SELECTION_COLOR: Color32 = Color32::from_rgb(0, 122, 255);
/// Handle fill (and hover rim).
pub const SELECTION_HANDLE_FILL: Color32 = Color32::WHITE;

/// Catch radius around each handle in screen pixels.
pub const HANDLE_HIT_RADIUS: f32 = 14.0;
/// Catch band on each side of a frame edge in screen pixels.
pub const EDGE_HIT_BAND: f32 = 7.0;

/// One of the 8 resize handles of a frame (corners and edge midpoints).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResizeHandle {
    Nw,
    Ne,
    Sw,
    Se,
    N,
    S,
    W,
    E,
}

impl ResizeHandle {
    pub const ALL: [Self; 8] = [
        Self::Nw,
        Self::Ne,
        Self::Sw,
        Self::Se,
        Self::N,
        Self::S,
        Self::W,
        Self::E,
    ];

    /// Screen position of this handle on `r`.
    #[must_use]
    pub fn position(self, r: Rect) -> Pos2 {
        match self {
            Self::Nw => r.left_top(),
            Self::Ne => r.right_top(),
            Self::Sw => r.left_bottom(),
            Self::Se => r.right_bottom(),
            Self::N => Pos2::new(r.center().x, r.min.y),
            Self::S => Pos2::new(r.center().x, r.max.y),
            Self::W => Pos2::new(r.min.x, r.center().y),
            Self::E => Pos2::new(r.max.x, r.center().y),
        }
    }

    /// Mouse cursor shown while hovering or dragging this handle.
    #[must_use]
    pub fn cursor(self) -> egui::CursorIcon {
        match self {
            Self::Nw | Self::Se => egui::CursorIcon::ResizeNwSe,
            Self::Ne | Self::Sw => egui::CursorIcon::ResizeNeSw,
            Self::N | Self::S => egui::CursorIcon::ResizeVertical,
            Self::W | Self::E => egui::CursorIcon::ResizeHorizontal,
        }
    }
}

/// Finds the handle of frame `r` under `pos`: the nearest handle within
/// [`HANDLE_HIT_RADIUS`], otherwise a corner or edge within [`EDGE_HIT_BAND`] of the border.
#[must_use]
pub fn hit_test_resize_handles(r: Rect, pos: Pos2) -> Option<ResizeHandle> {
    let mut best: Option<(f32, ResizeHandle)> = None;
    for handle in ResizeHandle::ALL {
        let d = pos.distance(handle.position(r));
        if d <= HANDLE_HIT_RADIUS && best.is_none_or(|(best_d, _)| d < best_d) {
            best = Some((d, handle));
        }
    }
    if let Some((_, handle)) = best {
        return Some(handle);
    }

    if !r.expand(EDGE_HIT_BAND).contains(pos) {
        return None;
    }
    let near_left = (pos.x - r.min.x).abs() <= EDGE_HIT_BAND;
    let near_right = (pos.x - r.max.x).abs() <= EDGE_HIT_BAND;
    let near_top = (pos.y - r.min.y).abs() <= EDGE_HIT_BAND;
    let near_bottom = (pos.y - r.max.y).abs() <= EDGE_HIT_BAND;
    match (near_left, near_right, near_top, near_bottom) {
        (true, _, true, _) => Some(ResizeHandle::Nw),
        (_, true, true, _) => Some(ResizeHandle::Ne),
        (true, _, _, true) => Some(ResizeHandle::Sw),
        (_, true, _, true) => Some(ResizeHandle::Se),
        (true, _, _, _) => Some(ResizeHandle::W),
        (_, true, _, _) => Some(ResizeHandle::E),
        (_, _, true, _) => Some(ResizeHandle::N),
        (_, _, _, true) => Some(ResizeHandle::S),
        _ => None,
    }
}

/// Draws the selection outline of frame `r` (1.5 px, centered on the frame border).
pub fn draw_selection_frame(p: &Painter, r: Rect) {
    p.rect_stroke(
        r,
        CornerRadius::ZERO,
        Stroke::new(1.5_f32, SELECTION_COLOR),
        StrokeKind::Middle,
    );
}

/// Draws the 8 handles of frame `r`: white with a blue rim; the one under `hover_pos` is
/// enlarged and inverted (blue with a white rim).
pub fn draw_resize_handles(p: &Painter, r: Rect, hover_pos: Option<Pos2>) {
    for handle in ResizeHandle::ALL {
        let hp = handle.position(r);
        let is_hovered = hover_pos.is_some_and(|h| h.distance(hp) <= HANDLE_HIT_RADIUS);
        let sz = if is_hovered { 11.0 } else { 9.0 };
        let (fill, rim) = if is_hovered {
            (SELECTION_COLOR, SELECTION_HANDLE_FILL)
        } else {
            (SELECTION_HANDLE_FILL, SELECTION_COLOR)
        };
        let hr = Rect::from_center_size(hp, Vec2::splat(sz));
        p.rect_filled(hr, CornerRadius::same(2), fill);
        p.rect_stroke(
            hr,
            CornerRadius::same(2),
            Stroke::new(1.8_f32, rim),
            StrokeKind::Middle,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_win_over_edges_and_edges_have_a_band() {
        let r = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(300.0, 200.0));
        assert_eq!(
            hit_test_resize_handles(r, Pos2::new(110.0, 108.0)),
            Some(ResizeHandle::Nw)
        );
        assert_eq!(
            hit_test_resize_handles(r, Pos2::new(200.0, 95.0)),
            Some(ResizeHandle::N)
        );
        assert_eq!(
            hit_test_resize_handles(r, Pos2::new(150.0, 205.0)),
            Some(ResizeHandle::S)
        );
        assert_eq!(
            hit_test_resize_handles(r, Pos2::new(305.0, 130.0)),
            Some(ResizeHandle::E)
        );
        assert_eq!(hit_test_resize_handles(r, Pos2::new(200.0, 150.0)), None);
        assert_eq!(hit_test_resize_handles(r, Pos2::new(320.0, 150.0)), None);
    }
}
