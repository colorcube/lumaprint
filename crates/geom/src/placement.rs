//! Placing an image inside a frame: Fit / Fill, in-frame zoom and pan.
//!
//! Shared by LumaPrint (layout solver, canvas interaction) and LumaZine (renderer, canvas
//! interaction) so both apps place, zoom and pan photos in frames identically.
//!
//! Coordinates of the visible image area (`uv`) are normalized to the image *after* any
//! crop, rotation and flip has been applied, i.e. the image as it appears on the page.

use serde::{Deserialize, Serialize};

use crate::RectMm;

/// Position of an image along one axis of its frame when it is smaller than the frame there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AxisAlign {
    /// Left / top edge.
    Start,
    #[default]
    Center,
    /// Right / bottom edge.
    End,
}

impl AxisAlign {
    pub const ALL: [Self; 3] = [Self::Start, Self::Center, Self::End];

    /// Share of the free space before the image (`0.0`, `0.5`, `1.0`).
    #[must_use]
    pub fn factor(self) -> f64 {
        match self {
            Self::Start => 0.0,
            Self::Center => 0.5,
            Self::End => 1.0,
        }
    }
}

/// Where an image that does not fill its frame sits inside it (default: centered). Aligning
/// to an edge keeps the photo on the layout grid lines of that frame edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FrameAlign {
    #[serde(default)]
    pub horizontal: AxisAlign,
    #[serde(default)]
    pub vertical: AxisAlign,
}

/// Smallest in-frame zoom (`1.0` = Fit or Fill as is).
pub const FRAME_ZOOM_MIN: f64 = 1.0;
/// Largest in-frame zoom.
pub const FRAME_ZOOM_MAX: f64 = 8.0;
/// Zoom factor per mouse-wheel notch (`Shift + wheel`).
pub const FRAME_ZOOM_WHEEL_STEP: f64 = 1.12;

/// Where an image is drawn inside its frame and which part of it is visible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FramePlacement {
    /// Area of the frame the image covers: the whole frame when the image overflows it,
    /// a centered smaller rectangle when it is letterboxed (Fit).
    pub draw_rect: RectMm,
    /// Visible part of the image `[u0, v0, width, height]`, normalized to `0.0..=1.0`.
    pub uv: [f64; 4],
}

impl FramePlacement {
    /// Whether the image overflows the frame horizontally / vertically, i.e. whether
    /// panning along that axis changes the visible area.
    #[must_use]
    pub fn overflows(&self) -> (bool, bool) {
        (self.uv[2] < 0.999, self.uv[3] < 0.999)
    }
}

/// Places an image with aspect ratio `image_aspect` (`width / height`) inside `frame`.
///
/// - `fill = false` (Fit): the whole image is visible, letterboxed and centered.
/// - `fill = true` (Fill): the image covers the whole frame, the overflow is cropped.
/// - `zoom` (`1.0..=8.0`) enlarges the image inside the frame; it never leaves the frame.
/// - `pan` (`-1.0..=1.0` per axis) moves the visible area across the overflow
///   (`-1` = left/top edge, `0` = centered, `1` = right/bottom edge).
/// - `align` places the image inside the frame along an axis on which it is smaller than the
///   frame (Fit); it has no effect on an axis the image overflows.
///
/// The image is never distorted.
#[must_use]
pub fn place_image_in_frame(
    frame: RectMm,
    image_aspect: f64,
    fill: bool,
    zoom: f64,
    pan: (f64, f64),
    align: FrameAlign,
) -> FramePlacement {
    let fitted = frame.fit_aspect(image_aspect);
    let base_scale = if fill {
        let sx = frame.width_mm / fitted.width_mm.max(0.1);
        let sy = frame.height_mm / fitted.height_mm.max(0.1);
        sx.max(sy)
    } else {
        1.0
    };
    let total_scale = base_scale * zoom.clamp(FRAME_ZOOM_MIN, FRAME_ZOOM_MAX);

    let virt_w = (fitted.width_mm * total_scale).max(0.1);
    let virt_h = (fitted.height_mm * total_scale).max(0.1);
    let draw_w = virt_w.min(frame.width_mm);
    let draw_h = virt_h.min(frame.height_mm);
    let draw_rect = RectMm::new(
        frame.x_mm + (frame.width_mm - draw_w) * align.horizontal.factor(),
        frame.y_mm + (frame.height_mm - draw_h) * align.vertical.factor(),
        draw_w,
        draw_h,
    );

    let uw = (draw_w / virt_w).clamp(0.05, 1.0);
    let vh = (draw_h / virt_h).clamp(0.05, 1.0);
    let max_u0 = (1.0 - uw).max(0.0);
    let max_v0 = (1.0 - vh).max(0.0);
    let u0 = (max_u0 * 0.5 * (1.0 + pan.0.clamp(-1.0, 1.0))).clamp(0.0, max_u0);
    let v0 = (max_v0 * 0.5 * (1.0 + pan.1.clamp(-1.0, 1.0))).clamp(0.0, max_v0);

    FramePlacement {
        draw_rect,
        uv: [u0, v0, uw, vh],
    }
}

/// New `(zoom, pan)` after a `Shift + wheel` step over a frame (`scroll > 0` zooms in).
///
/// Returning to zoom `1.0` in Fit mode re-centers the image, since nothing overflows then.
#[must_use]
pub fn frame_zoom_after_wheel(
    zoom: f64,
    pan: (f64, f64),
    fill: bool,
    scroll: f64,
) -> (f64, (f64, f64)) {
    if scroll.abs() <= f64::EPSILON {
        return (zoom, pan);
    }
    let factor = if scroll > 0.0 {
        FRAME_ZOOM_WHEEL_STEP
    } else {
        1.0 / FRAME_ZOOM_WHEEL_STEP
    };
    let next = (zoom * factor).clamp(FRAME_ZOOM_MIN, FRAME_ZOOM_MAX);
    let next_pan = if (next - 1.0).abs() < 0.01 && !fill {
        (0.0, 0.0)
    } else {
        pan
    };
    (next, next_pan)
}

/// New pan after dragging the image (`Shift + drag`) by `drag_fraction` of the frame size
/// (`delta_px / frame_px` per axis). The image follows the pointer. Axes on which the image
/// does not overflow the frame (`overflows`, see [`FramePlacement::overflows`]) keep their
/// pan, so no invisible offset builds up that would make the image jump on a later zoom.
#[must_use]
pub fn frame_pan_after_drag(
    pan: (f64, f64),
    drag_fraction: (f64, f64),
    zoom: f64,
    overflows: (bool, bool),
) -> (f64, f64) {
    let sens = 2.0 / zoom.max(FRAME_ZOOM_MIN);
    let x = if overflows.0 {
        (pan.0 - drag_fraction.0 * sens).clamp(-1.0, 1.0)
    } else {
        pan.0
    };
    let y = if overflows.1 {
        (pan.1 - drag_fraction.1 * sens).clamp(-1.0, 1.0)
    } else {
        pan.1
    };
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn fit_letterboxes_and_shows_whole_image() {
        let frame = RectMm::new(10.0, 20.0, 100.0, 100.0);
        let p = place_image_in_frame(frame, 1.5, false, 1.0, (0.0, 0.0), FrameAlign::default());
        assert!(close(p.draw_rect.width_mm, 100.0));
        assert!(close(p.draw_rect.height_mm, 100.0 / 1.5));
        assert!(close(p.draw_rect.y_mm, 20.0 + (100.0 - 100.0 / 1.5) * 0.5));
        assert_eq!(p.uv, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(p.overflows(), (false, false));
    }

    #[test]
    fn fill_covers_frame_and_pan_moves_visible_area() {
        let frame = RectMm::new(0.0, 0.0, 100.0, 100.0);
        let centered =
            place_image_in_frame(frame, 1.5, true, 1.0, (0.0, 0.0), FrameAlign::default());
        assert_eq!(centered.draw_rect, frame);
        assert!(close(centered.uv[2], 2.0 / 3.0));
        assert!(close(centered.uv[0], 1.0 / 6.0));
        assert_eq!(centered.overflows(), (true, false));

        let right = place_image_in_frame(frame, 1.5, true, 1.0, (1.0, 0.0), FrameAlign::default());
        assert!(close(right.uv[0], 1.0 / 3.0));
        let left = place_image_in_frame(frame, 1.5, true, 1.0, (-1.0, 0.0), FrameAlign::default());
        assert!(close(left.uv[0], 0.0));
    }

    #[test]
    fn zoom_in_fit_grows_image_up_to_frame_then_crops() {
        let frame = RectMm::new(0.0, 0.0, 100.0, 100.0);
        let p = place_image_in_frame(frame, 2.0, false, 4.0, (0.0, 0.0), FrameAlign::default());
        assert_eq!(p.draw_rect, frame);
        // 2:1 image fitted to 100 × 50 mm, × 4 = 400 × 200 mm: a quarter of its width and
        // half of its height fit into the frame.
        assert!(close(p.uv[2], 0.25));
        assert!(close(p.uv[3], 0.5));
    }

    #[test]
    fn align_moves_fitted_image_to_frame_edges() {
        let frame = RectMm::new(10.0, 20.0, 100.0, 100.0);
        let top_left = FrameAlign {
            horizontal: AxisAlign::Start,
            vertical: AxisAlign::Start,
        };
        let p = place_image_in_frame(frame, 1.5, false, 1.0, (0.0, 0.0), top_left);
        assert!(close(p.draw_rect.y_mm, 20.0));
        let bottom = FrameAlign {
            horizontal: AxisAlign::Start,
            vertical: AxisAlign::End,
        };
        let p = place_image_in_frame(frame, 1.5, false, 1.0, (0.0, 0.0), bottom);
        assert!(close(p.draw_rect.y_mm + p.draw_rect.height_mm, 120.0));
        // The overflowing axis (here: none, width fills the frame) is unaffected.
        assert!(close(p.draw_rect.x_mm, 10.0));
        // Fill covers the frame whatever the alignment.
        let p = place_image_in_frame(frame, 1.5, true, 1.0, (0.0, 0.0), bottom);
        assert_eq!(p.draw_rect, frame);
    }

    #[test]
    fn wheel_zoom_steps_clamps_and_recenters_fit() {
        let (z, pan) = frame_zoom_after_wheel(1.0, (0.3, 0.0), false, 1.0);
        assert!(close(z, FRAME_ZOOM_WHEEL_STEP));
        assert_eq!(pan, (0.3, 0.0));
        let (z, pan) = frame_zoom_after_wheel(1.05, (0.3, 0.2), false, -1.0);
        assert!(close(z, 1.0));
        assert_eq!(pan, (0.0, 0.0));
        let (_, pan) = frame_zoom_after_wheel(1.05, (0.3, 0.2), true, -1.0);
        assert_eq!(pan, (0.3, 0.2));
        let (z, _) = frame_zoom_after_wheel(7.9, (0.0, 0.0), true, 1.0);
        assert!(close(z, FRAME_ZOOM_MAX));
    }

    #[test]
    fn drag_pans_only_overflowing_axes() {
        let frame = RectMm::new(0.0, 0.0, 100.0, 100.0);
        let p = place_image_in_frame(frame, 1.5, true, 1.0, (0.0, 0.0), FrameAlign::default());
        let pan = frame_pan_after_drag((0.0, 0.0), (0.1, 0.1), 1.0, p.overflows());
        assert!(close(pan.0, -0.2));
        assert!(close(pan.1, 0.0));
    }
}
