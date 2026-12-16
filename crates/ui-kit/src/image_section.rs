//! Popup content for the image section of a frame: in-frame zoom and pan.

use egui::{CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use lumaprint_geom::{AxisAlign, FRAME_ZOOM_MAX, FRAME_ZOOM_MIN, FrameAlign};
use lumaprint_i18n::tr;

use crate::{SELECTION_COLOR, Tokens, locale_slider};

/// Minimum width of the image section popup below the crop icon.
pub const IMAGE_SECTION_POPUP_WIDTH: f32 = 240.0;

/// In-frame zoom (`1.0..=8.0`) and pan (`-1.0..=1.0` per axis) of a photo, see
/// `lumaprint_geom::place_image_in_frame`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageSection {
    pub zoom: f64,
    pub pan_x: f64,
    pub pan_y: f64,
}

impl ImageSection {
    fn is_reset(&self) -> bool {
        (self.zoom - 1.0).abs() < 0.001 && self.pan_x == 0.0 && self.pan_y == 0.0
    }
}

/// Zoom and pan sliders, a reset button and a hint on the canvas shortcuts. `fit_mode` tells
/// whether the frame fits the whole image (then panning only works after zooming in).
/// Returns whether `section` changed.
pub fn image_section_controls(
    ui: &mut Ui,
    t: &Tokens,
    section: &mut ImageSection,
    fit_mode: bool,
) -> bool {
    ui.set_min_width(IMAGE_SECTION_POPUP_WIDTH);
    ui.label(RichText::new(tr!("Image section")).strong());
    ui.add_space(4.0);
    let mut changed = false;
    changed |= ui
        .add(locale_slider(&mut section.zoom, FRAME_ZOOM_MIN..=FRAME_ZOOM_MAX).text("Zoom"))
        .changed();
    changed |= ui
        .add(locale_slider(&mut section.pan_x, -1.0..=1.0).text(tr!("Pan X")))
        .changed();
    changed |= ui
        .add(locale_slider(&mut section.pan_y, -1.0..=1.0).text(tr!("Pan Y")))
        .changed();
    if fit_mode && (section.zoom - 1.0).abs() < 0.01 {
        ui.label(
            RichText::new(tr!(
                "Fit shows the whole image: zoom in or fill the frame to choose a section."
            ))
            .small()
            .color(t.text_dim),
        );
    }
    if ui
        .add_enabled(!section.is_reset(), egui::Button::new(tr!("Reset section")))
        .clicked()
    {
        *section = ImageSection {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        };
        changed = true;
    }
    ui.label(
        RichText::new(tr!(
            "In the frame: Shift + wheel zooms, Shift + drag moves the image."
        ))
        .small()
        .color(t.text_dim),
    );
    changed
}

/// Label and 3 × 3 picker for the position of a fitted image in its frame, for the popup of
/// the align icon and the frame's context menu. `enabled` is `false` when the image fills the
/// frame (Fill), where the position has no effect. Returns whether `align` changed.
pub fn frame_align_controls(
    ui: &mut Ui,
    t: &Tokens,
    align: &mut FrameAlign,
    enabled: bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(tr!("Position in the frame:"));
        ui.add_space(8.0);
        changed = frame_align_picker(ui, t, align, enabled);
    });
    let hint = if enabled {
        tr!(
            "Where a fitted image sits when it does not fill the frame (e.g. on the top grid line)."
        )
    } else {
        tr!("Only for fitted images: a filled frame has no free space.")
    };
    ui.label(RichText::new(hint).small().color(t.text_dim));
    changed
}

/// 3 × 3 picker for the position of an image in its frame. Returns whether `align` changed.
pub fn frame_align_picker(ui: &mut Ui, t: &Tokens, align: &mut FrameAlign, enabled: bool) -> bool {
    const CELL: f32 = 14.0;
    const GAP: f32 = 3.0;
    const PAD: f32 = 4.0;
    let size = Vec2::splat(CELL * 3.0 + GAP * 2.0 + PAD * 2.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(rect.expand(1.0));
    p.rect_filled(rect, CornerRadius::same(t.radius_sm), t.field);
    p.rect_stroke(
        rect,
        CornerRadius::same(t.radius_sm),
        Stroke::new(1.0_f32, t.field_border),
        StrokeKind::Inside,
    );
    let mut changed = false;
    for (row, vertical) in AxisAlign::ALL.into_iter().enumerate() {
        for (col, horizontal) in AxisAlign::ALL.into_iter().enumerate() {
            let min =
                rect.min + Vec2::splat(PAD) + Vec2::new(col as f32, row as f32) * (CELL + GAP);
            let cell = Rect::from_min_size(min, Vec2::splat(CELL));
            let id = ui.id().with(("frame_align", row, col));
            let sense = if enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let r = ui.interact(cell, id, sense);
            let selected = align.horizontal == horizontal && align.vertical == vertical;
            let (fill, border) = if selected && enabled {
                (SELECTION_COLOR, SELECTION_COLOR)
            } else if selected {
                (t.text_faint, t.text_faint)
            } else if r.hovered() && enabled {
                (t.hover, SELECTION_COLOR)
            } else {
                (t.card, t.field_border)
            };
            p.rect_filled(cell, CornerRadius::same(2), fill);
            p.rect_stroke(
                cell,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, border),
                StrokeKind::Inside,
            );
            if r.clicked() && !selected {
                *align = FrameAlign {
                    horizontal,
                    vertical,
                };
                changed = true;
            }
        }
    }
    changed
}

/// Context menu entry *Position in the frame* with the picker as a submenu. Returns whether
/// `align` changed (the menu is closed then).
pub fn frame_align_menu(ui: &mut Ui, t: &Tokens, align: &mut FrameAlign, enabled: bool) -> bool {
    let mut changed = false;
    ui.menu_button(tr!("⊞ Position in the frame"), |ui| {
        changed = frame_align_controls(ui, t, align, enabled);
        if changed {
            ui.close_menu();
        }
    });
    changed
}
