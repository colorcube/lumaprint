//! Pixel buffers for a native shell: the colour-managed sheet preview for the canvas surface
//! and small sRGB thumbnails for the docks and dialogs.
//!
//! Two colour contexts, as in LumaView: the canvas is a separate surface tagged with the
//! display colour space (`doc.color.resolved_display_space`), so the preview stays in that
//! space at 16 bit. Everything shown inside ordinary widgets (pool, sheet list, crop dialog)
//! is sRGB like the rest of the GUI.

use crate::controller::Controller;
use lumaprint_cms::WorkingColorSpace;
use lumaprint_color::{ImageBuffer16, Rgb16};

/// An image of `width × height` pixels with 4 interleaved channels (`RGBA`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba<T> {
    pub width: u32,
    pub height: u32,
    pub data: Vec<T>,
}

/// Renders sheet `page_index` at `dpi` for the canvas: 16 bit RGBA in the display colour
/// space, with soft proof, ABW and ICC as in the egui preview.
#[must_use]
pub fn sheet_preview(ctrl: &Controller, page_index: usize, dpi: u32) -> Option<Rgba<u16>> {
    let dpi = dpi.clamp(24, 600);
    let (buf, _) = ctrl.session.render_page_at(page_index, dpi, true).ok()?;
    let mut data = Vec::with_capacity(buf.data.len() / 3 * 4);
    for px in buf.data.as_chunks::<3>().0 {
        data.extend_from_slice(px);
        data.push(u16::MAX);
    }
    Some(Rgba {
        width: buf.width,
        height: buf.height,
        data,
    })
}

/// Renders sheet `page_index` with a long edge of about `long_px` pixels as 8 bit sRGB RGBA
/// for the sheet list.
#[must_use]
pub fn sheet_thumbnail(ctrl: &Controller, page_index: usize, long_px: u32) -> Option<Rgba<u8>> {
    let solved = ctrl.solved(page_index);
    let long_mm = solved
        .paper_size_mm
        .width_mm
        .max(solved.paper_size_mm.height_mm)
        .max(25.4);
    let dpi = ((f64::from(long_px.clamp(32, 2048)) * 25.4 / long_mm).round() as u32).clamp(8, 300);
    let (buf, _) = ctrl.session.render_page_at(page_index, dpi, true).ok()?;
    let space = ctrl.session.doc.color.resolved_display_space;
    Some(scaled_rgba8(
        &buf,
        space,
        WorkingColorSpace::Srgb,
        buf.width,
        buf.height,
    ))
}

/// A thumbnail of pool image `image_id` that fits `max_w × max_h`, as 8 bit sRGB RGBA.
#[must_use]
pub fn image_thumbnail(
    ctrl: &Controller,
    image_id: u64,
    max_w: u32,
    max_h: u32,
) -> Option<Rgba<u8>> {
    let (buf, space) = ctrl.session.image_buffers.get(&image_id)?;
    Some(scaled_rgba8(
        buf,
        *space,
        WorkingColorSpace::Srgb,
        max_w.max(1),
        max_h.max(1),
    ))
}

/// Box-filtered downscale of `buf` into `max_w × max_h` (aspect kept, never enlarged),
/// converted from `src` to `dst`.
#[must_use]
pub fn scaled_rgba8(
    buf: &ImageBuffer16,
    src: WorkingColorSpace,
    dst: WorkingColorSpace,
    max_w: u32,
    max_h: u32,
) -> Rgba<u8> {
    let src_w = buf.width.max(1);
    let src_h = buf.height.max(1);
    let scale = (f64::from(max_w) / f64::from(src_w))
        .min(f64::from(max_h) / f64::from(src_h))
        .min(1.0);
    let dst_w = ((f64::from(src_w) * scale).round() as u32).max(1);
    let dst_h = ((f64::from(src_h) * scale).round() as u32).max(1);
    let mut data = Vec::with_capacity(dst_w as usize * dst_h as usize * 4);
    for dy in 0..dst_h {
        let sy0 = ((u64::from(dy) * u64::from(src_h)) / u64::from(dst_h)) as u32;
        let sy1 = (((u64::from(dy + 1) * u64::from(src_h)) / u64::from(dst_h)) as u32)
            .max(sy0 + 1)
            .min(src_h);
        let step_y = ((sy1 - sy0) / 3).max(1);
        for dx in 0..dst_w {
            let sx0 = ((u64::from(dx) * u64::from(src_w)) / u64::from(dst_w)) as u32;
            let sx1 = (((u64::from(dx + 1) * u64::from(src_w)) / u64::from(dst_w)) as u32)
                .max(sx0 + 1)
                .min(src_w);
            let step_x = ((sx1 - sx0) / 3).max(1);
            let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
            let mut sy = sy0;
            while sy < sy1 {
                let mut sx = sx0;
                while sx < sx1 {
                    if let Some(p) = buf.get_pixel(sx, sy) {
                        r += u64::from(p.r);
                        g += u64::from(p.g);
                        b += u64::from(p.b);
                        n += 1;
                    }
                    sx += step_x;
                }
                sy += step_y;
            }
            let n = n.max(1);
            let avg = Rgb16 {
                r: (r / n) as u16,
                g: (g / n) as u16,
                b: (b / n) as u16,
            };
            let px = if src == dst {
                avg
            } else {
                src.convert_pixel_to(avg, dst)
            };
            data.push(((u32::from(px.r) + 128) / 257) as u8);
            data.push(((u32::from(px.g) + 128) / 257) as u8);
            data.push(((u32::from(px.b) + 128) / 257) as u8);
            data.push(255);
        }
    }
    Rgba {
        width: dst_w,
        height: dst_h,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_fits_and_converts() {
        let buf = ImageBuffer16::new_solid(400, 200, Rgb16::new(0, 65535, 0)).expect("buffer");
        let srgb = scaled_rgba8(
            &buf,
            WorkingColorSpace::Srgb,
            WorkingColorSpace::Srgb,
            100,
            100,
        );
        assert_eq!((srgb.width, srgb.height), (100, 50));
        assert_eq!(srgb.data.len(), 100 * 50 * 4);
        assert_eq!(&srgb.data[0..4], &[0, 255, 0, 255]);
        // P3 green lies outside sRGB: converted to sRGB it is clipped but stays green.
        let from_p3 = scaled_rgba8(
            &buf,
            WorkingColorSpace::DisplayP3,
            WorkingColorSpace::Srgb,
            100,
            100,
        );
        assert!(from_p3.data[1] > 200);
    }

    #[test]
    fn preview_is_16_bit_rgba() {
        let mut ctrl = Controller::default();
        ctrl.exec(lumaprint_engine::EngineCommand::AddDemoImages);
        let img = sheet_preview(&ctrl, 0, 30).expect("preview");
        assert_eq!(img.data.len(), img.width as usize * img.height as usize * 4);
        assert!(img.data.as_chunks::<4>().0.iter().all(|p| p[3] == u16::MAX));
        let thumb = sheet_thumbnail(&ctrl, 0, 120).expect("thumbnail");
        assert!(thumb.width.max(thumb.height) <= 140);
        let id = ctrl
            .session
            .doc
            .images
            .first()
            .map(|i| i.id)
            .expect("image");
        let it = image_thumbnail(&ctrl, id, 64, 64).expect("image thumbnail");
        assert!(it.width <= 64 && it.height <= 64);
    }
}
