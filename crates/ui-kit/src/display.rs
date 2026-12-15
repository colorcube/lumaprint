//! Monitor color space: Wayland `wp_color_manager_v1` sync and display-space thumbnails.
//!
//! The Wayland part needs LumaPrint's patched winit (`vendor/winit`). Every workspace that
//! builds this crate must carry `[patch.crates-io] winit = { path = ".../vendor/winit" }`.

use egui::ColorImage;
use lumaprint_cms::WorkingColorSpace;
use lumaprint_color::{ImageBuffer16, Rgb16};

/// Requests a surface color space from the compositor and returns the color space the screen
/// preview must be converted to.
///
/// `requested = None` follows the monitor (Wayland `Auto`). When the compositor supports
/// `wp_color_manager_v1`, the result is the color space the surface actually carries (if the
/// compositor rejects the image description, the surface stays sRGB and the preview must not
/// be converted to a wide-gamut space it cannot display). Without protocol support, the
/// user's explicit choice is trusted and `None` falls back to sRGB.
pub fn sync_wayland_display_space(requested: Option<WorkingColorSpace>) -> WorkingColorSpace {
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::{
            WaylandSurfaceColorSpace, set_wayland_surface_color_space,
            wayland_color_management_status,
        };
        let wayland_mode = match requested {
            None => WaylandSurfaceColorSpace::Auto,
            Some(WorkingColorSpace::DisplayP3) => WaylandSurfaceColorSpace::DisplayP3,
            Some(WorkingColorSpace::AdobeRgb1998) => WaylandSurfaceColorSpace::AdobeRgb,
            Some(_) => WaylandSurfaceColorSpace::Srgb,
        };
        set_wayland_surface_color_space(wayland_mode);
        let status = wayland_color_management_status();
        if status.protocol_supported {
            return match status.active_surface_color_space {
                WaylandSurfaceColorSpace::DisplayP3 => WorkingColorSpace::DisplayP3,
                WaylandSurfaceColorSpace::AdobeRgb => WorkingColorSpace::AdobeRgb1998,
                WaylandSurfaceColorSpace::Srgb | WaylandSurfaceColorSpace::Auto => {
                    WorkingColorSpace::Srgb
                }
            };
        }
    }
    match requested {
        Some(space @ (WorkingColorSpace::DisplayP3 | WorkingColorSpace::AdobeRgb1998)) => space,
        _ => WorkingColorSpace::Srgb,
    }
}

/// Downsamples a 16-bit image (box filter, up to 3×3 taps per output pixel) to fit
/// `max_w × max_h` and converts it from `src_space` into the monitor's `display_space`.
#[must_use]
pub fn build_thumbnail_color_image(
    buf: &ImageBuffer16,
    src_space: WorkingColorSpace,
    display_space: WorkingColorSpace,
    max_w: u32,
    max_h: u32,
) -> ColorImage {
    let src_w = buf.width.max(1);
    let src_h = buf.height.max(1);
    let scale = (max_w as f32 / src_w as f32)
        .min(max_h as f32 / src_h as f32)
        .min(1.0);
    let dst_w = ((src_w as f32 * scale).round() as u32).max(1);
    let dst_h = ((src_h as f32 * scale).round() as u32).max(1);

    let mut rgb8 = Vec::with_capacity((dst_w as usize) * (dst_h as usize) * 3);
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

            let mut r_acc = 0u64;
            let mut g_acc = 0u64;
            let mut b_acc = 0u64;
            let mut count = 0u64;
            let mut sy = sy0;
            while sy < sy1 {
                let mut sx = sx0;
                while sx < sx1 {
                    if let Some(p) = buf.get_pixel(sx, sy) {
                        r_acc += u64::from(p.r);
                        g_acc += u64::from(p.g);
                        b_acc += u64::from(p.b);
                        count += 1;
                    }
                    sx += step_x;
                }
                sy += step_y;
            }
            let div = count.max(1);
            let avg = Rgb16 {
                r: (r_acc / div) as u16,
                g: (g_acc / div) as u16,
                b: (b_acc / div) as u16,
            };
            let px = src_space.convert_pixel_to(avg, display_space);
            rgb8.push(((u32::from(px.r) + 128) / 257) as u8);
            rgb8.push(((u32::from(px.g) + 128) / 257) as u8);
            rgb8.push(((u32::from(px.b) + 128) / 257) as u8);
        }
    }
    ColorImage::from_rgb([dst_w as usize, dst_h as usize], &rgb8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_fits_box_and_converts_to_display_space() {
        let buf = ImageBuffer16::new_solid(400, 200, Rgb16::new(0, 65535, 0)).expect("buffer");
        let srgb = build_thumbnail_color_image(
            &buf,
            WorkingColorSpace::Srgb,
            WorkingColorSpace::Srgb,
            100,
            100,
        );
        assert_eq!(srgb.size, [100, 50]);
        assert_eq!(srgb.pixels[0].g(), 255);
        let p3 = build_thumbnail_color_image(
            &buf,
            WorkingColorSpace::Srgb,
            WorkingColorSpace::DisplayP3,
            100,
            100,
        );
        // sRGB green lies inside P3, so it is encoded less saturated there.
        assert!(p3.pixels[0].g() < 255);
        assert!(p3.pixels[0].r() > 0);
    }

    #[test]
    fn explicit_wide_gamut_choice_is_kept_without_compositor_support() {
        assert_eq!(sync_wayland_display_space(None), WorkingColorSpace::Srgb);
        assert_eq!(
            sync_wayland_display_space(Some(WorkingColorSpace::AdobeRgb1998)),
            WorkingColorSpace::AdobeRgb1998
        );
    }
}
