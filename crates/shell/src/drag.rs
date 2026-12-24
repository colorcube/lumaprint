//! Frame drag geometry on the sheet in millimetres: which handle a pointer grabs, the new frame
//! rectangle while moving or resizing, and Shift + handle cropping. Shared by the egui and the
//! KDE shell, so both behave the same.

use lumaprint_doc::{CenteringMode, CropSpec};
use lumaprint_geom::RectMm;
use serde::{Deserialize, Serialize};

/// What a drag on a frame does: move it, or resize it at one of its eight handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreeSlotDragKind {
    Move,
    ResizeN,
    ResizeS,
    ResizeW,
    ResizeE,
    ResizeNW,
    ResizeNE,
    ResizeSW,
    ResizeSE,
}

impl FreeSlotDragKind {
    /// The eight resize handles with their position on a rectangle as fractions of its size.
    pub const HANDLES: [(Self, f64, f64); 8] = [
        (Self::ResizeNW, 0.0, 0.0),
        (Self::ResizeNE, 1.0, 0.0),
        (Self::ResizeSW, 0.0, 1.0),
        (Self::ResizeSE, 1.0, 1.0),
        (Self::ResizeN, 0.5, 0.0),
        (Self::ResizeS, 0.5, 1.0),
        (Self::ResizeW, 0.0, 0.5),
        (Self::ResizeE, 1.0, 0.5),
    ];

    /// The cursor shown for this drag (`"move"`, `"ns"`, `"ew"`, `"nwse"`, `"nesw"`).
    #[must_use]
    pub const fn cursor(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::ResizeN | Self::ResizeS => "ns",
            Self::ResizeE | Self::ResizeW => "ew",
            Self::ResizeNW | Self::ResizeSE => "nwse",
            Self::ResizeNE | Self::ResizeSW => "nesw",
        }
    }
}

/// A frame drag in progress (frame index, kind, pointer start and the frame before the drag).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FreeSlotDragState {
    pub slot_index: usize,
    pub kind: FreeSlotDragKind,
    pub start_pointer_mm: (f64, f64),
    pub initial_rect_mm: RectMm,
}

/// The handle of `r` under `pos`, everything in millimetres: a corner or edge handle within
/// `handle_radius`, else an edge within `edge_band` (corners first).
#[must_use]
pub fn hit_test_handles_mm(
    r: RectMm,
    pos: (f64, f64),
    handle_radius: f64,
    edge_band: f64,
) -> Option<FreeSlotDragKind> {
    let mut best: Option<(f64, FreeSlotDragKind)> = None;
    for (kind, fx, fy) in FreeSlotDragKind::HANDLES {
        let hx = r.x_mm + r.width_mm * fx;
        let hy = r.y_mm + r.height_mm * fy;
        let d = ((pos.0 - hx).powi(2) + (pos.1 - hy).powi(2)).sqrt();
        if d <= handle_radius && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, kind));
        }
    }
    if let Some((_, kind)) = best {
        return Some(kind);
    }
    let inside_expanded = pos.0 >= r.x_mm - edge_band
        && pos.0 <= r.right_mm() + edge_band
        && pos.1 >= r.y_mm - edge_band
        && pos.1 <= r.bottom_mm() + edge_band;
    if !inside_expanded {
        return None;
    }
    let near_left = (pos.0 - r.x_mm).abs() <= edge_band;
    let near_right = (pos.0 - r.right_mm()).abs() <= edge_band;
    let near_top = (pos.1 - r.y_mm).abs() <= edge_band;
    let near_bottom = (pos.1 - r.bottom_mm()).abs() <= edge_band;
    match (near_left, near_right, near_top, near_bottom) {
        (true, _, true, _) => Some(FreeSlotDragKind::ResizeNW),
        (_, true, true, _) => Some(FreeSlotDragKind::ResizeNE),
        (true, _, _, true) => Some(FreeSlotDragKind::ResizeSW),
        (_, true, _, true) => Some(FreeSlotDragKind::ResizeSE),
        (true, _, _, _) => Some(FreeSlotDragKind::ResizeW),
        (_, true, _, _) => Some(FreeSlotDragKind::ResizeE),
        (_, _, true, _) => Some(FreeSlotDragKind::ResizeN),
        (_, _, _, true) => Some(FreeSlotDragKind::ResizeS),
        _ => None,
    }
}

/// Computes the updated image `RectMm` in `LayoutMode::Standard` during a Move or Resize handle drag.
#[allow(clippy::too_many_arguments)]
pub fn compute_std_free_drag_rect(
    init: RectMm,
    kind: FreeSlotDragKind,
    dx: f64,
    dy: f64,
    pw: f64,
    ph: f64,
    keep_aspect: bool,
    centering: CenteringMode,
) -> RectMm {
    let mut next = init;
    let x_centered = matches!(centering, CenteringMode::Center | CenteringMode::Horizontal);
    let y_centered = matches!(centering, CenteringMode::Center | CenteringMode::Vertical);
    let sx = if x_centered { 2.0 } else { 1.0 };
    let sy = if y_centered { 2.0 } else { 1.0 };

    match kind {
        FreeSlotDragKind::Move => {
            let max_x = (pw - init.width_mm).max(0.0);
            let max_y = (ph - init.height_mm).max(0.0);
            next.x_mm = if x_centered {
                (pw - init.width_mm) * 0.5
            } else {
                (init.x_mm + dx).clamp(0.0, max_x)
            };
            next.y_mm = if y_centered {
                (ph - init.height_mm) * 0.5
            } else {
                (init.y_mm + dy).clamp(0.0, max_y)
            };
            return next;
        }
        _ if !keep_aspect => match kind {
            FreeSlotDragKind::ResizeE => {
                let lim_w = if x_centered { pw } else { pw - init.x_mm }.max(12.0);
                next.width_mm = (init.width_mm + dx * sx).clamp(12.0, lim_w);
            }
            FreeSlotDragKind::ResizeS => {
                let lim_h = if y_centered { ph } else { ph - init.y_mm }.max(12.0);
                next.height_mm = (init.height_mm + dy * sy).clamp(12.0, lim_h);
            }
            FreeSlotDragKind::ResizeW => {
                if x_centered {
                    next.width_mm = (init.width_mm - dx * sx).clamp(12.0, pw.max(12.0));
                } else {
                    let new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                    next.width_mm = init.right_mm() - new_x;
                    next.x_mm = new_x;
                }
            }
            FreeSlotDragKind::ResizeN => {
                if y_centered {
                    next.height_mm = (init.height_mm - dy * sy).clamp(12.0, ph.max(12.0));
                } else {
                    let new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                    next.height_mm = init.bottom_mm() - new_y;
                    next.y_mm = new_y;
                }
            }
            FreeSlotDragKind::ResizeSE => {
                let lim_w = if x_centered { pw } else { pw - init.x_mm }.max(12.0);
                let lim_h = if y_centered { ph } else { ph - init.y_mm }.max(12.0);
                next.width_mm = (init.width_mm + dx * sx).clamp(12.0, lim_w);
                next.height_mm = (init.height_mm + dy * sy).clamp(12.0, lim_h);
            }
            FreeSlotDragKind::ResizeNW => {
                if x_centered {
                    next.width_mm = (init.width_mm - dx * sx).clamp(12.0, pw.max(12.0));
                } else {
                    let new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                    next.width_mm = init.right_mm() - new_x;
                    next.x_mm = new_x;
                }
                if y_centered {
                    next.height_mm = (init.height_mm - dy * sy).clamp(12.0, ph.max(12.0));
                } else {
                    let new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                    next.height_mm = init.bottom_mm() - new_y;
                    next.y_mm = new_y;
                }
            }
            FreeSlotDragKind::ResizeNE => {
                let lim_w = if x_centered { pw } else { pw - init.x_mm }.max(12.0);
                next.width_mm = (init.width_mm + dx * sx).clamp(12.0, lim_w);
                if y_centered {
                    next.height_mm = (init.height_mm - dy * sy).clamp(12.0, ph.max(12.0));
                } else {
                    let new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                    next.height_mm = init.bottom_mm() - new_y;
                    next.y_mm = new_y;
                }
            }
            FreeSlotDragKind::ResizeSW => {
                if x_centered {
                    next.width_mm = (init.width_mm - dx * sx).clamp(12.0, pw.max(12.0));
                } else {
                    let new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                    next.width_mm = init.right_mm() - new_x;
                    next.x_mm = new_x;
                }
                let lim_h = if y_centered { ph } else { ph - init.y_mm }.max(12.0);
                next.height_mm = (init.height_mm + dy * sy).clamp(12.0, lim_h);
            }
            FreeSlotDragKind::Move => {}
        },
        _ => {
            let aspect = (init.width_mm / init.height_mm.max(1.0)).max(0.05);
            let lim_x_right = if x_centered { pw } else { pw - init.x_mm };
            let lim_x_left = if x_centered { pw } else { init.right_mm() };
            let lim_y_bot = if y_centered { ph } else { ph - init.y_mm };
            let lim_y_top = if y_centered { ph } else { init.bottom_mm() };

            match kind {
                FreeSlotDragKind::ResizeSE => {
                    let max_w = lim_x_right.min(lim_y_bot * aspect).max(12.0);
                    let raw_w = if (dx * sx).abs() >= (dy * sy * aspect).abs() {
                        init.width_mm + dx * sx
                    } else {
                        (init.height_mm + dy * sy) * aspect
                    };
                    let w = raw_w.clamp(12.0, max_w);
                    let h = w / aspect;
                    next = RectMm::new(init.x_mm, init.y_mm, w, h);
                }
                FreeSlotDragKind::ResizeNW => {
                    let x1 = init.right_mm();
                    let y1 = init.bottom_mm();
                    let max_w = lim_x_left.min(lim_y_top * aspect).max(12.0);
                    let raw_w = if (dx * sx).abs() >= (dy * sy * aspect).abs() {
                        init.width_mm - dx * sx
                    } else {
                        (init.height_mm - dy * sy) * aspect
                    };
                    let w = raw_w.clamp(12.0, max_w);
                    let h = w / aspect;
                    next = RectMm::new(x1 - w, y1 - h, w, h);
                }
                FreeSlotDragKind::ResizeNE => {
                    let x0 = init.x_mm;
                    let y1 = init.bottom_mm();
                    let max_w = lim_x_right.min(lim_y_top * aspect).max(12.0);
                    let raw_w = if (dx * sx).abs() >= (dy * sy * aspect).abs() {
                        init.width_mm + dx * sx
                    } else {
                        (init.height_mm - dy * sy) * aspect
                    };
                    let w = raw_w.clamp(12.0, max_w);
                    let h = w / aspect;
                    next = RectMm::new(x0, y1 - h, w, h);
                }
                FreeSlotDragKind::ResizeSW => {
                    let x1 = init.right_mm();
                    let y0 = init.y_mm;
                    let max_w = lim_x_left.min(lim_y_bot * aspect).max(12.0);
                    let raw_w = if (dx * sx).abs() >= (dy * sy * aspect).abs() {
                        init.width_mm - dx * sx
                    } else {
                        (init.height_mm + dy * sy) * aspect
                    };
                    let w = raw_w.clamp(12.0, max_w);
                    let h = w / aspect;
                    next = RectMm::new(x1 - w, y0, w, h);
                }
                FreeSlotDragKind::ResizeE => {
                    let x0 = init.x_mm;
                    let cy = init.y_mm + init.height_mm * 0.5;
                    let max_w = lim_x_right.min(ph * aspect).max(12.0);
                    let w = (init.width_mm + dx * sx).clamp(12.0, max_w);
                    let h = w / aspect;
                    let y = (cy - h * 0.5).clamp(0.0, (ph - h).max(0.0));
                    next = RectMm::new(x0, y, w, h);
                }
                FreeSlotDragKind::ResizeW => {
                    let x1 = init.right_mm();
                    let cy = init.y_mm + init.height_mm * 0.5;
                    let max_w = lim_x_left.min(ph * aspect).max(12.0);
                    let w = (init.width_mm - dx * sx).clamp(12.0, max_w);
                    let h = w / aspect;
                    let y = (cy - h * 0.5).clamp(0.0, (ph - h).max(0.0));
                    next = RectMm::new(x1 - w, y, w, h);
                }
                FreeSlotDragKind::ResizeS => {
                    let cx = init.x_mm + init.width_mm * 0.5;
                    let y0 = init.y_mm;
                    let max_h = lim_y_bot.min(pw / aspect).max(12.0);
                    let h = (init.height_mm + dy * sy).clamp(12.0, max_h);
                    let w = h * aspect;
                    let x = (cx - w * 0.5).clamp(0.0, (pw - w).max(0.0));
                    next = RectMm::new(x, y0, w, h);
                }
                FreeSlotDragKind::ResizeN => {
                    let cx = init.x_mm + init.width_mm * 0.5;
                    let y1 = init.bottom_mm();
                    let max_h = lim_y_top.min(pw / aspect).max(12.0);
                    let h = (init.height_mm - dy * sy).clamp(12.0, max_h);
                    let w = h * aspect;
                    let x = (cx - w * 0.5).clamp(0.0, (pw - w).max(0.0));
                    next = RectMm::new(x, y1 - h, w, h);
                }
                FreeSlotDragKind::Move => {}
            }
        }
    }

    if x_centered {
        next.x_mm = ((pw - next.width_mm) * 0.5).max(0.0);
    }
    if y_centered {
        next.y_mm = ((ph - next.height_mm) * 0.5).max(0.0);
    }
    next
}

/// Computes the updated `(CropSpec, RectMm)` when dragging one of the 8 resize handles while holding `Shift`.
///
/// - Dragging an edge/corner handle **inward** trims (`crops`) that edge in screen space.
/// - Dragging an edge/corner handle **outward** restores (`uncrops`) previously cropped image content up to the
///   original `[0.0..1.0]` source image boundaries and sheet bounds (`paper_w × paper_h`).
/// - Respects any active 90°/180°/270° rotation and horizontal/vertical flip on the image or slot.
#[allow(clippy::too_many_arguments)]
pub fn compute_shift_crop_drag(
    init_rect: RectMm,
    init_crop: CropSpec,
    rotated_90: bool,
    kind: FreeSlotDragKind,
    dx_mm: f64,
    dy_mm: f64,
    paper_w: f64,
    paper_h: f64,
) -> (CropSpec, RectMm) {
    let w0 = init_rect.width_mm.max(1.0);
    let h0 = init_rect.height_mm.max(1.0);
    let nw0 = init_crop.norm_w.clamp(0.05, 1.0);
    let nh0 = init_crop.norm_h.clamp(0.05, 1.0);
    let nx0 = init_crop.norm_x.clamp(0.0, 1.0 - nw0);
    let ny0 = init_crop.norm_y.clamp(0.0, 1.0 - nh0);

    // Allowed range in unrotated initial-crop-relative coordinates `uc, vc` so `nx, ny` stay in `[0.0, 1.0]`
    let uc_min = -nx0 / nw0;
    let uc_max = (1.0 - nx0) / nw0;
    let vc_min = -ny0 / nh0;
    let vc_max = (1.0 - ny0) / nh0;

    let total_rot = (init_crop.rotation_deg + if rotated_90 { 90 } else { 0 }) % 360;
    // Map `uc, vc` bounds back to post-rotation `u_rf, v_rf` bounds
    let (urf_min, urf_max, vrf_min, vrf_max) = match total_rot {
        90 => (1.0 - vc_max, 1.0 - vc_min, uc_min, uc_max),
        180 => (1.0 - uc_max, 1.0 - uc_min, 1.0 - vc_max, 1.0 - vc_min),
        270 => (vc_min, vc_max, 1.0 - uc_max, 1.0 - uc_min),
        _ => (uc_min, uc_max, vc_min, vc_max),
    };
    // Map `u_rf, v_rf` bounds back to screen-space normalized `su, sv` bounds
    let (img_su_min, img_su_max) = if init_crop.flip_horizontal {
        (1.0 - urf_max, 1.0 - urf_min)
    } else {
        (urf_min, urf_max)
    };
    let (img_sv_min, img_sv_max) = if init_crop.flip_vertical {
        (1.0 - vrf_max, 1.0 - vrf_min)
    } else {
        (vrf_min, vrf_max)
    };

    // Also clamp to physical sheet boundaries `[0..paper_w, 0..paper_h]`
    let sheet_su_min = (-init_rect.x_mm / w0).max(img_su_min);
    let sheet_su_max = ((paper_w - init_rect.x_mm) / w0).min(img_su_max);
    let sheet_sv_min = (-init_rect.y_mm / h0).max(img_sv_min);
    let sheet_sv_max = ((paper_h - init_rect.y_mm) / h0).min(img_sv_max);

    let min_su_span = (8.0 / w0).max(0.05 / nw0).min(0.95);
    let min_sv_span = (8.0 / h0).max(0.05 / nh0).min(0.95);

    let mut su0 = 0.0_f64;
    let mut su1 = 1.0_f64;
    let mut sv0 = 0.0_f64;
    let mut sv1 = 1.0_f64;

    if matches!(
        kind,
        FreeSlotDragKind::ResizeW | FreeSlotDragKind::ResizeNW | FreeSlotDragKind::ResizeSW
    ) {
        su0 = (dx_mm / w0).clamp(sheet_su_min, (su1 - min_su_span).max(sheet_su_min));
    }
    if matches!(
        kind,
        FreeSlotDragKind::ResizeE | FreeSlotDragKind::ResizeNE | FreeSlotDragKind::ResizeSE
    ) {
        su1 = (1.0 + dx_mm / w0).clamp((su0 + min_su_span).min(sheet_su_max), sheet_su_max);
    }
    if matches!(
        kind,
        FreeSlotDragKind::ResizeN | FreeSlotDragKind::ResizeNW | FreeSlotDragKind::ResizeNE
    ) {
        sv0 = (dy_mm / h0).clamp(sheet_sv_min, (sv1 - min_sv_span).max(sheet_sv_min));
    }
    if matches!(
        kind,
        FreeSlotDragKind::ResizeS | FreeSlotDragKind::ResizeSW | FreeSlotDragKind::ResizeSE
    ) {
        sv1 = (1.0 + dy_mm / h0).clamp((sv0 + min_sv_span).min(sheet_sv_max), sheet_sv_max);
    }

    // Transform screen `[su0, su1] × [sv0, sv1]` into unrotated source `[nx0..nx1] × [ny0..ny1]`
    let (urf0, urf1) = if init_crop.flip_horizontal {
        (1.0 - su1, 1.0 - su0)
    } else {
        (su0, su1)
    };
    let (vrf0, vrf1) = if init_crop.flip_vertical {
        (1.0 - sv1, 1.0 - sv0)
    } else {
        (sv0, sv1)
    };
    let (uc0, uc1, vc0, vc1) = match total_rot {
        90 => (vrf0, vrf1, 1.0 - urf1, 1.0 - urf0),
        180 => (1.0 - urf1, 1.0 - urf0, 1.0 - vrf1, 1.0 - vrf0),
        270 => (1.0 - vrf1, 1.0 - vrf0, urf0, urf1),
        _ => (urf0, urf1, vrf0, vrf1),
    };

    let new_nx0 = (nx0 + uc0 * nw0).clamp(0.0, 0.95);
    let new_nx1 = (nx0 + uc1 * nw0).clamp(new_nx0 + 0.05, 1.0);
    let new_ny0 = (ny0 + vc0 * nh0).clamp(0.0, 0.95);
    let new_ny1 = (ny0 + vc1 * nh0).clamp(new_ny0 + 0.05, 1.0);

    let mut next_crop = init_crop;
    next_crop.norm_x = new_nx0;
    next_crop.norm_y = new_ny0;
    next_crop.norm_w = (new_nx1 - new_nx0).clamp(0.05, 1.0 - new_nx0);
    next_crop.norm_h = (new_ny1 - new_ny0).clamp(0.05, 1.0 - new_ny0);

    let next_rect = RectMm::new(
        (init_rect.x_mm + su0 * w0).max(0.0),
        (init_rect.y_mm + sv0 * h0).max(0.0),
        ((su1 - su0) * w0).max(8.0),
        ((sv1 - sv0) * h0).max(8.0),
    );

    (next_crop, next_rect)
}
