//! Dashed frame guides on the sheet.

use egui::{Painter, Pos2, Rect, Stroke};

/// How close (screen px) an image edge must be to a guide edge to count as covering it.
const COVER_TOLERANCE: f32 = 1.5;

/// Draws a dashed line from `a` to `b`.
pub fn draw_dashed_line(painter: &Painter, a: Pos2, b: Pos2, stroke: Stroke, dash: f32, gap: f32) {
    let diff = b - a;
    let len = diff.length();
    if len < 0.5 {
        return;
    }
    let dir = diff / len;
    let step = (dash + gap).max(1.0);
    let mut dist = 0.0_f32;
    while dist < len {
        let end = (dist + dash).min(len);
        painter.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += step;
    }
}

/// Draws a dashed rectangle.
pub fn draw_dashed_rect(painter: &Painter, rect: Rect, stroke: Stroke, dash: f32, gap: f32) {
    draw_frame_guide(painter, rect, None, stroke, dash, gap);
}

/// Draws the dashed guide of a frame as if it lay *under* the photo: the parts of its edges
/// covered by `image` (the on-screen area the photo is drawn in) are left out. A photo that
/// fills its frame hides the guide completely; a fitted (letterboxed) photo leaves the guide
/// visible along the free sides.
pub fn draw_frame_guide(
    painter: &Painter,
    frame: Rect,
    image: Option<Rect>,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    // Each edge: start, end, and the interval along it hidden by the image (if it reaches it).
    let hidden = |reaches: bool, from: f32, to: f32| reaches.then_some((from, to));
    let img = image.filter(|r| r.is_positive());
    let (top, bottom, left, right) = match img {
        Some(r) => (
            hidden(r.min.y <= frame.min.y + COVER_TOLERANCE, r.min.x, r.max.x),
            hidden(r.max.y >= frame.max.y - COVER_TOLERANCE, r.min.x, r.max.x),
            hidden(r.min.x <= frame.min.x + COVER_TOLERANCE, r.min.y, r.max.y),
            hidden(r.max.x >= frame.max.x - COVER_TOLERANCE, r.min.y, r.max.y),
        ),
        None => (None, None, None, None),
    };

    let horizontal = |y: f32, cover: Option<(f32, f32)>| {
        for (x0, x1) in visible_spans(frame.min.x, frame.max.x, cover) {
            draw_dashed_line(
                painter,
                Pos2::new(x0, y),
                Pos2::new(x1, y),
                stroke,
                dash,
                gap,
            );
        }
    };
    let vertical = |x: f32, cover: Option<(f32, f32)>| {
        for (y0, y1) in visible_spans(frame.min.y, frame.max.y, cover) {
            draw_dashed_line(
                painter,
                Pos2::new(x, y0),
                Pos2::new(x, y1),
                stroke,
                dash,
                gap,
            );
        }
    };
    horizontal(frame.min.y, top);
    horizontal(frame.max.y, bottom);
    vertical(frame.min.x, left);
    vertical(frame.max.x, right);
}

/// Parts of `[start, end]` outside the hidden interval `cover`.
fn visible_spans(start: f32, end: f32, cover: Option<(f32, f32)>) -> Vec<(f32, f32)> {
    let Some((c0, c1)) = cover else {
        return vec![(start, end)];
    };
    let mut spans = Vec::with_capacity(2);
    if c0 - start > COVER_TOLERANCE {
        spans.push((start, c0.min(end)));
    }
    if end - c1 > COVER_TOLERANCE {
        spans.push((c1.max(start), end));
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_leave_out_the_covered_interval() {
        assert_eq!(visible_spans(0.0, 100.0, None), vec![(0.0, 100.0)]);
        assert_eq!(visible_spans(0.0, 100.0, Some((0.0, 100.0))), vec![]);
        assert_eq!(
            visible_spans(0.0, 100.0, Some((20.0, 80.0))),
            vec![(0.0, 20.0), (80.0, 100.0)]
        );
    }

    #[test]
    fn filling_image_hides_the_guide_and_fitted_image_leaves_free_sides() {
        let ctx = egui::Context::default();
        let frame = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
        let count = |image: Option<Rect>| {
            let mut n = 0;
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                draw_frame_guide(
                    &painter,
                    frame,
                    image,
                    Stroke::new(1.0_f32, egui::Color32::GRAY),
                    6.0,
                    4.0,
                );
            });
            for clipped in out.shapes {
                if matches!(clipped.shape, egui::Shape::LineSegment { .. }) {
                    n += 1;
                }
            }
            n
        };
        assert_eq!(count(None), 40);
        assert_eq!(count(Some(frame)), 0);
        // 2:1 photo fitted into a square frame touches only the left and right edges.
        let fitted = Rect::from_min_max(Pos2::new(0.0, 25.0), Pos2::new(100.0, 75.0));
        let n = count(Some(fitted));
        assert!(n > 20 && n < 40, "{n}");
    }
}
