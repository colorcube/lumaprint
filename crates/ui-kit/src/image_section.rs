//! Popup content for the image section of a frame: in-frame zoom and pan.

use egui::{RichText, Ui};
use lumaprint_geom::{FRAME_ZOOM_MAX, FRAME_ZOOM_MIN};
use lumaprint_i18n::tr;

use crate::{Tokens, locale_slider};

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
