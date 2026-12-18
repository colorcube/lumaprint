//! Slot interaction on the sheet: selection, resize/move, crop and pan by drag.

use crate::*;

/// Hit-tests the 8 resize handles (`14.0 px` catch radius) and 4 border edges (`±7.0 px` band)
/// of `r_scr`, returning the matching `FreeSlotDragKind`.
/// Frame handle under `pos` as a drag kind (shared hit-test from `lumaprint-ui-kit`).
pub(crate) fn hit_test_resize_handles(r_scr: Rect, pos: Pos2) -> Option<FreeSlotDragKind> {
    lumaprint_ui_kit::hit_test_resize_handles(r_scr, pos).map(FreeSlotDragKind::from)
}

/// Computes the updated image `RectMm` in `LayoutMode::Standard` during a Move or Resize handle drag.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_std_free_drag_rect(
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
pub(crate) fn compute_shift_crop_drag(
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

impl LumaPrintApp {
    pub(crate) fn draw_interactive_sheet_slots(
        &mut self,
        ui: &mut Ui,
        page_index: usize,
        solved: &SolvedPageLayout,
        sheet_rect: Rect,
        scale: f32,
    ) {
        let is_active_page = page_index == self.session.doc.active_page_index;
        let active_slot = self.session.doc.active_slot_index;
        let show_guides = self.session.doc.show_slot_guides;
        let mut pending_cmd: Option<EngineCommand> = None;
        let mut open_crop_for_id: Option<u64> = None;

        for slot in &solved.slots {
            let slot_r = mm_rect_to_screen(slot.slot_rect_mm, sheet_rect.min, scale);
            let img_r = mm_rect_to_screen(slot.image_draw_rect_mm, sheet_rect.min, scale);
            let is_active_slot = is_active_page && slot.slot_index == active_slot;
            self.last_slot_screen_rects
                .push((page_index, slot.slot_index, slot_r));

            // Draw dashed light-gray slot boundary lines on the paper when show_slot_guides is active
            if show_guides {
                let guide_col =
                    if is_active_slot && self.slot_selected && slot.assigned_image_id.is_none() {
                        Color32::from_rgb(0, 130, 230)
                    } else {
                        Color32::from_rgb(180, 185, 192)
                    };
                // The guide lies under the photo: edges covered by the image are left out.
                draw_frame_guide(
                    ui.painter(),
                    slot_r.shrink(1.0),
                    slot.assigned_image_id.map(|_| img_r),
                    Stroke::new(1.1_f32, guide_col),
                    6.0,
                    4.0,
                );
            }

            // Draw crisp corner cut marks around the slot / image rectangle when enabled
            if slot.cut_marks {
                let mark_r = if slot.assigned_image_id.is_some() {
                    img_r
                } else {
                    slot_r
                };
                draw_screen_cut_marks(
                    ui.painter(),
                    mark_r,
                    scale,
                    Stroke::new(1.1_f32, Color32::from_rgb(55, 60, 68)),
                );
            }

            // Draw slot caption text beneath the image rectangle when enabled
            if let Some(caption) = &slot.caption_text {
                let cap_y = (img_r.max.y + 1.5 * scale).min(slot_r.max.y - 4.0);
                let font_px = (2.5 * scale).clamp(8.5, 13.0);
                ui.painter().text(
                    Pos2::new(slot_r.center().x, cap_y),
                    egui::Align2::CENTER_TOP,
                    caption,
                    FontId::proportional(font_px),
                    Color32::from_rgb(50, 54, 62),
                );
            }

            if let Some(img_id) = slot.assigned_image_id {
                // Resize handles are active in Standard layout (all CenteringModes) and on the active slot in Sammel (FreeComposer) layout
                let (std_can_resize, std_can_move) = match self.session.doc.page_layout(page_index)
                {
                    LayoutMode::Standard(std_spec) => {
                        let can_resize = !(self.session.doc.printer.borderless
                            && std_spec.fit_to_scale)
                            && self.session.doc.canvas_view_mode == CanvasViewMode::SinglePage;
                        let can_move = can_resize && std_spec.centering != CenteringMode::Center;
                        (can_resize, can_move)
                    }
                    LayoutMode::FreeComposer(_) => {
                        let can_resize = self.session.doc.canvas_view_mode
                            == CanvasViewMode::SinglePage
                            && is_active_slot
                            && self.slot_selected;
                        (can_resize, false)
                    }
                    _ => (false, false),
                };

                let can_shift_crop = self.session.doc.canvas_view_mode
                    == CanvasViewMode::SinglePage
                    && matches!(
                        self.session.doc.page_layout(page_index),
                        LayoutMode::Standard(_)
                            | LayoutMode::Template(_)
                            | LayoutMode::FreeComposer(_)
                    );
                let shift_held = ui.ctx().input(|i| i.modifiers.shift);
                let shift_crop_active_here = self
                    .active_shift_crop_drag
                    .is_some_and(|d| d.page_index == page_index && d.slot_index == slot.slot_index);

                let interact_r = if std_can_resize || can_shift_crop {
                    img_r.expand(14.0)
                } else {
                    img_r
                };
                let resp = ui.interact(
                    interact_r,
                    egui::Id::new(("sheet_slot_interact", page_index, slot.slot_index)),
                    Sense::click_and_drag(),
                );
                if resp.clicked() {
                    if !is_active_page {
                        pending_cmd = Some(EngineCommand::SelectPage { page_index });
                    }
                    self.session.doc.active_slot_index = slot.slot_index;
                    self.slot_selected = true;
                }
                if resp.double_clicked() {
                    self.slot_selected = true;
                    open_crop_for_id = Some(img_id);
                }

                // Draw selection frame (+ 8 resize/crop handles in Standard, Sammel, or when holding Shift for crop)
                let show_handles =
                    std_can_resize || (shift_held && can_shift_crop) || shift_crop_active_here;
                if is_active_slot && self.slot_selected {
                    draw_selection_frame(ui.painter(), img_r);
                    if show_handles {
                        let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());
                        draw_resize_handles(ui.painter(), img_r, hover_pos);
                    }
                }

                // Shift + Mouse Wheel over occupied slot -> zoom image inside slot (`slot_zoom`)
                let pointer_over_slot = ui.ctx().input(|i| {
                    i.pointer
                        .hover_pos()
                        .or(self.last_drag_pos)
                        .is_some_and(|p| slot_r.contains(p))
                });
                if pointer_over_slot {
                    let shift_scroll = ui.ctx().input(|i| {
                        if i.modifiers.shift && !i.modifiers.ctrl && !i.modifiers.command {
                            if i.raw_scroll_delta.y.abs() > 0.01 {
                                i.raw_scroll_delta.y
                            } else if i.smooth_scroll_delta.y.abs() > 0.01 {
                                i.smooth_scroll_delta.y
                            } else {
                                i.raw_scroll_delta.x
                            }
                        } else {
                            0.0
                        }
                    });
                    if shift_scroll.abs() > 0.01
                        && let Some(img) = self.session.doc.images.iter().find(|i| i.id == img_id)
                    {
                        let mut crop = img.crop;
                        let (zoom, (pan_x, pan_y)) = frame_zoom_after_wheel(
                            crop.slot_zoom,
                            (crop.pan_x, crop.pan_y),
                            crop.fill_slot,
                            f64::from(shift_scroll),
                        );
                        crop.slot_zoom = zoom;
                        crop.pan_x = pan_x;
                        crop.pan_y = pan_y;
                        self.slot_selected = true;
                        pending_cmd = Some(EngineCommand::SetImageCrop {
                            image_id: img_id,
                            crop,
                        });
                    }
                }

                // Hover cursor for resize handles (normal or Shift-crop) and Move
                if (std_can_resize && !shift_held)
                    || (shift_held && can_shift_crop)
                    || shift_crop_active_here
                {
                    let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());
                    let active_or_hover_kind = if let Some(drag) = self.active_shift_crop_drag
                        && drag.page_index == page_index
                        && drag.slot_index == slot.slot_index
                    {
                        Some(drag.kind)
                    } else if let Some(drag) = self.active_std_drag {
                        (drag.slot_index == slot.slot_index).then_some(drag.kind)
                    } else if let Some(hpos) = hover_pos
                        && interact_r.contains(hpos)
                    {
                        hit_test_resize_handles(img_r, hpos).or_else(|| {
                            if !shift_held && std_can_move && img_r.contains(hpos) {
                                Some(FreeSlotDragKind::Move)
                            } else {
                                None
                            }
                        })
                    } else {
                        None
                    };
                    if let Some(kind) = active_or_hover_kind {
                        let icon = match kind {
                            FreeSlotDragKind::Move => {
                                if self.active_std_drag.is_some() {
                                    egui::CursorIcon::Grabbing
                                } else {
                                    egui::CursorIcon::Grab
                                }
                            }
                            FreeSlotDragKind::ResizeN | FreeSlotDragKind::ResizeS => {
                                egui::CursorIcon::ResizeVertical
                            }
                            FreeSlotDragKind::ResizeE | FreeSlotDragKind::ResizeW => {
                                egui::CursorIcon::ResizeHorizontal
                            }
                            FreeSlotDragKind::ResizeNW | FreeSlotDragKind::ResizeSE => {
                                egui::CursorIcon::ResizeNwSe
                            }
                            FreeSlotDragKind::ResizeNE | FreeSlotDragKind::ResizeSW => {
                                egui::CursorIcon::ResizeNeSw
                            }
                        };
                        ui.ctx().set_cursor_icon(icon);
                    }
                }

                if resp.drag_started() || resp.dragged() {
                    self.session.doc.active_slot_index = slot.slot_index;
                    self.slot_selected = true;

                    // Start Shift-crop drag when grabbing one of the 8 resize handles while holding Shift
                    if resp.drag_started()
                        && shift_held
                        && can_shift_crop
                        && scale > 0.01
                        && self.active_shift_crop_drag.is_none()
                    {
                        let origin = ui
                            .ctx()
                            .input(|i| i.pointer.press_origin())
                            .or_else(|| resp.interact_pointer_pos());
                        if let Some(orig) = origin
                            && let Some(kind) = hit_test_resize_handles(img_r, orig)
                            && let Some(img) =
                                self.session.doc.images.iter().find(|i| i.id == img_id)
                        {
                            let start_mm = (
                                f64::from((orig.x - sheet_rect.min.x) / scale),
                                f64::from((orig.y - sheet_rect.min.y) / scale),
                            );
                            self.active_shift_crop_drag = Some(ShiftCropDragState {
                                page_index,
                                slot_index: slot.slot_index,
                                image_id: img_id,
                                kind,
                                start_pointer_mm: start_mm,
                                initial_rect_mm: slot.image_draw_rect_mm,
                                initial_crop: img.crop,
                                rotated_90: slot.rotated_90,
                            });
                        }
                    }

                    if let Some(drag) = self.active_shift_crop_drag
                        && drag.page_index == page_index
                        && drag.slot_index == slot.slot_index
                    {
                        if resp.dragged()
                            && scale > 0.01
                            && let Some(cur_pos) = resp.interact_pointer_pos()
                        {
                            let cur_x_mm = f64::from((cur_pos.x - sheet_rect.min.x) / scale);
                            let cur_y_mm = f64::from((cur_pos.y - sheet_rect.min.y) / scale);
                            let dx = cur_x_mm - drag.start_pointer_mm.0;
                            let dy = cur_y_mm - drag.start_pointer_mm.1;
                            let pw = solved.paper_size_mm.width_mm;
                            let ph = solved.paper_size_mm.height_mm;

                            let (next_crop, next_rect) = compute_shift_crop_drag(
                                drag.initial_rect_mm,
                                drag.initial_crop,
                                drag.rotated_90,
                                drag.kind,
                                dx,
                                dy,
                                pw,
                                ph,
                            );

                            if !is_active_page {
                                self.exec(EngineCommand::SelectPage { page_index });
                            }
                            self.exec(EngineCommand::SetImageCrop {
                                image_id: drag.image_id,
                                crop: next_crop,
                            });

                            match self.session.doc.page_layout(page_index).clone() {
                                LayoutMode::Standard(mut std_spec) => {
                                    std_spec.manual_rect_mm = next_rect;
                                    std_spec.margins_mm.left_mm = next_rect.x_mm;
                                    std_spec.margins_mm.top_mm = next_rect.y_mm;
                                    std_spec.margins_mm.right_mm =
                                        (pw - next_rect.right_mm()).max(0.0);
                                    std_spec.margins_mm.bottom_mm =
                                        (ph - next_rect.bottom_mm()).max(0.0);
                                    pending_cmd = Some(EngineCommand::SetLayoutMode(
                                        LayoutMode::Standard(std_spec),
                                    ));
                                }
                                LayoutMode::FreeComposer(_) => {
                                    let new_size = if drag.rotated_90 {
                                        SizeMm {
                                            width_mm: next_rect.height_mm,
                                            height_mm: next_rect.width_mm,
                                        }
                                    } else {
                                        SizeMm {
                                            width_mm: next_rect.width_mm,
                                            height_mm: next_rect.height_mm,
                                        }
                                    };
                                    pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                        page_index,
                                        slot_index: Some(slot.slot_index),
                                        size_mm: new_size,
                                        orient_to_image: false,
                                    });
                                }
                                _ => {}
                            }
                        }
                    } else if shift_held {
                        let delta = resp.drag_delta();
                        let overflows = (
                            slot.uv_rect[2] < 0.999 && img_r.width() > 4.0,
                            slot.uv_rect[3] < 0.999 && img_r.height() > 4.0,
                        );
                        if delta.length_sq() > 0.01
                            && (overflows.0 || overflows.1)
                            && let Some(img) =
                                self.session.doc.images.iter().find(|i| i.id == img_id)
                        {
                            let mut crop = img.crop;
                            let (pan_x, pan_y) = frame_pan_after_drag(
                                (crop.pan_x, crop.pan_y),
                                (
                                    f64::from(delta.x / img_r.width().max(4.0)),
                                    f64::from(delta.y / img_r.height().max(4.0)),
                                ),
                                crop.slot_zoom,
                                overflows,
                            );
                            crop.pan_x = pan_x;
                            crop.pan_y = pan_y;
                            pending_cmd = Some(EngineCommand::SetImageCrop {
                                image_id: img_id,
                                crop,
                            });
                        }
                    } else if std_can_resize && scale > 0.01 {
                        if resp.drag_started() || self.active_std_drag.is_none() {
                            let origin = ui
                                .ctx()
                                .input(|i| i.pointer.press_origin())
                                .or_else(|| resp.interact_pointer_pos());
                            if let Some(orig) = origin {
                                let maybe_kind = hit_test_resize_handles(img_r, orig)
                                    .or(std_can_move.then_some(FreeSlotDragKind::Move));
                                if let Some(kind) = maybe_kind {
                                    let start_mm = (
                                        f64::from((orig.x - sheet_rect.min.x) / scale),
                                        f64::from((orig.y - sheet_rect.min.y) / scale),
                                    );
                                    self.active_std_drag = Some(FreeSlotDragState {
                                        slot_index: slot.slot_index,
                                        kind,
                                        start_pointer_mm: start_mm,
                                        initial_rect_mm: slot.image_draw_rect_mm,
                                    });
                                }
                            }
                        }

                        if let Some(drag) = self.active_std_drag
                            && drag.slot_index == slot.slot_index
                        {
                            if resp.dragged()
                                && let Some(cur_pos) = resp.interact_pointer_pos()
                            {
                                let cur_x_mm = f64::from((cur_pos.x - sheet_rect.min.x) / scale);
                                let cur_y_mm = f64::from((cur_pos.y - sheet_rect.min.y) / scale);
                                let dx = cur_x_mm - drag.start_pointer_mm.0;
                                let dy = cur_y_mm - drag.start_pointer_mm.1;
                                let pw = solved.paper_size_mm.width_mm;
                                let ph = solved.paper_size_mm.height_mm;

                                match self.session.doc.page_layout(page_index).clone() {
                                    LayoutMode::Standard(mut std_spec) => {
                                        let next = compute_std_free_drag_rect(
                                            drag.initial_rect_mm,
                                            drag.kind,
                                            dx,
                                            dy,
                                            pw,
                                            ph,
                                            std_spec.keep_aspect_ratio
                                                && std_spec.criterion != SizingCriterion::Frame,
                                            std_spec.centering,
                                        );

                                        std_spec.manual_rect_mm = next;
                                        std_spec.margins_mm.left_mm = next.x_mm;
                                        std_spec.margins_mm.top_mm = next.y_mm;
                                        std_spec.margins_mm.right_mm =
                                            (pw - next.right_mm()).max(0.0);
                                        std_spec.margins_mm.bottom_mm =
                                            (ph - next.bottom_mm()).max(0.0);

                                        if !is_active_page {
                                            self.exec(EngineCommand::SelectPage { page_index });
                                        }
                                        pending_cmd = Some(EngineCommand::SetLayoutMode(
                                            LayoutMode::Standard(std_spec),
                                        ));
                                    }
                                    LayoutMode::FreeComposer(comp) => {
                                        let next = compute_std_free_drag_rect(
                                            drag.initial_rect_mm,
                                            drag.kind,
                                            dx,
                                            dy,
                                            pw,
                                            ph,
                                            comp.keep_aspect_ratio,
                                            CenteringMode::None,
                                        );
                                        let new_size = if slot.rotated_90 {
                                            SizeMm {
                                                width_mm: next.height_mm,
                                                height_mm: next.width_mm,
                                            }
                                        } else {
                                            SizeMm {
                                                width_mm: next.width_mm,
                                                height_mm: next.height_mm,
                                            }
                                        };
                                        if !is_active_page {
                                            self.exec(EngineCommand::SelectPage { page_index });
                                        }
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: new_size,
                                            orient_to_image: false,
                                        });
                                    }
                                    _ => {}
                                }
                            }
                        } else {
                            // Interior drag in Sammel mode -> allow slot swapping or dragging back to pool
                            let payload = DragPayload::PageSlot {
                                page_index,
                                slot_index: slot.slot_index,
                                image_id: img_id,
                            };
                            self.active_drag = Some(payload);
                            egui::DragAndDrop::set_payload(ui.ctx(), payload);
                        }
                    } else {
                        let payload = DragPayload::PageSlot {
                            page_index,
                            slot_index: slot.slot_index,
                            image_id: img_id,
                        };
                        self.active_drag = Some(payload);
                        egui::DragAndDrop::set_payload(ui.ctx(), payload);
                    }
                }
                if resp.drag_stopped() {
                    self.active_std_drag = None;
                    self.active_shift_crop_drag = None;
                }

                resp.context_menu(|ui| {
                    menu_style(ui);
                    self.session.doc.active_slot_index = slot.slot_index;
                    self.slot_selected = true;

                    let page_layout_clone = self.session.doc.page_layout(page_index).clone();
                    let is_sammel = matches!(page_layout_clone, LayoutMode::FreeComposer(_));
                    let is_std = matches!(page_layout_clone, LayoutMode::Standard(_));

                    if is_sammel || is_std {
                        let img_entry_opt = self
                            .session
                            .doc
                            .images
                            .iter()
                            .find(|i| i.id == img_id)
                            .cloned();
                        let mut cur_size = match &page_layout_clone {
                            LayoutMode::FreeComposer(comp) => img_entry_opt
                                .as_ref()
                                .map(|img| comp.effective_slot_size_mm(slot.slot_index, img))
                                .unwrap_or(SizeMm {
                                    width_mm: slot.slot_rect_mm.width_mm,
                                    height_mm: slot.slot_rect_mm.height_mm,
                                }),
                            _ => SizeMm {
                                width_mm: slot.image_draw_rect_mm.width_mm,
                                height_mm: slot.image_draw_rect_mm.height_mm,
                            },
                        };
                        let img_aspect = img_entry_opt
                            .as_ref()
                            .map(effective_cropped_aspect)
                            .unwrap_or(1.5)
                            .max(0.05);
                        let keep_aspect = match &page_layout_clone {
                            LayoutMode::FreeComposer(comp) => comp.keep_aspect_ratio,
                            LayoutMode::Standard(s) => s.keep_aspect_ratio,
                            _ => true,
                        };

                        menu_sub(
                            ui,
                            "",
                            &tr!(
                                "📏 Image size ({width} × {height} mm)…",
                                width = format!("{:.0}", cur_size.width_mm),
                                height = format!("{:.0}", cur_size.height_mm)
                            ),
                            |ui| {
                                ui.set_min_width(230.0);
                                ui.label(
                                    RichText::new(tr!("Custom size (width × height):"))
                                        .small()
                                        .color(self.tokens.text_dim),
                                );
                                ui.horizontal(|ui| {
                                    let unit = self.session.doc.display_unit;
                                    let w_changed = add_length_drag(
                                        ui,
                                        &mut cur_size.width_mm,
                                        10.0..=800.0,
                                        0.5,
                                        "",
                                        unit,
                                    )
                                    .changed();
                                    ui.label("×");
                                    let h_changed = add_length_drag(
                                        ui,
                                        &mut cur_size.height_mm,
                                        10.0..=800.0,
                                        0.5,
                                        "",
                                        unit,
                                    )
                                    .changed();
                                    if ui
                                        .button("⇄")
                                        .on_hover_text(tr!(
                                            "Swap width and height (portrait/landscape)"
                                        ))
                                        .clicked()
                                    {
                                        std::mem::swap(
                                            &mut cur_size.width_mm,
                                            &mut cur_size.height_mm,
                                        );
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: cur_size,
                                            orient_to_image: false,
                                        });
                                    } else if w_changed {
                                        if keep_aspect {
                                            cur_size.height_mm =
                                                (cur_size.width_mm / img_aspect).clamp(10.0, 800.0);
                                        }
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: cur_size,
                                            orient_to_image: false,
                                        });
                                    } else if h_changed {
                                        if keep_aspect {
                                            cur_size.width_mm = (cur_size.height_mm * img_aspect)
                                                .clamp(10.0, 800.0);
                                        }
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: cur_size,
                                            orient_to_image: false,
                                        });
                                    }
                                });

                                let mut lock_aspect = keep_aspect;
                                if ui
                                    .checkbox(&mut lock_aspect, tr!("🔒 Lock aspect ratio"))
                                    .changed()
                                {
                                    match page_layout_clone.clone() {
                                        LayoutMode::FreeComposer(mut comp) => {
                                            comp.keep_aspect_ratio = lock_aspect;
                                            pending_cmd = Some(EngineCommand::SetLayoutMode(
                                                LayoutMode::FreeComposer(comp),
                                            ));
                                        }
                                        LayoutMode::Standard(mut s) => {
                                            s.keep_aspect_ratio = lock_aspect;
                                            pending_cmd = Some(EngineCommand::SetLayoutMode(
                                                LayoutMode::Standard(s),
                                            ));
                                        }
                                        _ => {}
                                    }
                                }

                                if let Some((orig, dpi)) = img_entry_opt
                                    .as_ref()
                                    .and_then(SourceImageEntry::original_size_mm)
                                {
                                    ui.separator();
                                    let label = tr!(
                                        "Original size ({width} × {height} mm, {dpi} dpi)",
                                        width = fmt_mm(orig.width_mm),
                                        height = fmt_mm(orig.height_mm),
                                        dpi = format!("{dpi:.0}")
                                    );
                                    if ui
                                        .selectable_label(
                                            matches_photo_size_preset(cur_size, orig),
                                            label,
                                        )
                                        .clicked()
                                    {
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: orig,
                                            orient_to_image: false,
                                        });
                                        ui.close_menu();
                                    }
                                }

                                ui.separator();
                                ui.label(
                                    RichText::new(tr!(
                                        "Standard photo sizes (auto portrait/landscape):"
                                    ))
                                    .small()
                                    .color(self.tokens.text_dim),
                                );
                                let unit = self.session.doc.display_unit;
                                let matched_lbl = match_photo_size_preset_label(cur_size, unit);
                                for (group_idx, group) in
                                    photo_size_preset_groups(unit).into_iter().enumerate()
                                {
                                    if group_idx > 0 {
                                        ui.separator();
                                    }
                                    for &(lbl, preset_sz) in group {
                                        let is_match = matched_lbl == Some(lbl);
                                        if ui.selectable_label(is_match, tr(lbl)).clicked() {
                                            pending_cmd =
                                                Some(EngineCommand::SetComposerSlotSize {
                                                    page_index,
                                                    slot_index: Some(slot.slot_index),
                                                    size_mm: preset_sz,
                                                    orient_to_image: true,
                                                });
                                            ui.close_menu();
                                        }
                                    }
                                }

                                if is_sammel {
                                    ui.separator();
                                    if ui
                                        .add(MenuItem::new(tr!(
                                            "📦 Apply size to all images on the sheet"
                                        )))
                                        .clicked()
                                    {
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: None,
                                            size_mm: cur_size,
                                            orient_to_image: true,
                                        });
                                        ui.close_menu();
                                    }
                                }
                            },
                        );

                        if is_sammel
                            && ui
                                .add(MenuItem::new(tr!("➕ Add image to the gang sheet again")))
                                .clicked()
                        {
                            pending_cmd = Some(EngineCommand::PlacePoolImageOnSheet {
                                image_id: img_id,
                                page_index,
                                slot_index: None,
                            });
                            ui.close_menu();
                        }
                        ui.separator();
                    }

                    if ui
                        .add(MenuItem::new(tr!("📐 Fit image (default)")))
                        .clicked()
                    {
                        self.set_image_fit_mode(img_id, false);
                        ui.close_menu();
                    }
                    if ui.add(MenuItem::new(tr!("⬛ Fill area"))).clicked() {
                        self.set_image_fit_mode(img_id, true);
                        ui.close_menu();
                    }
                    if let Some(crop) = self
                        .session
                        .doc
                        .images
                        .iter()
                        .find(|i| i.id == img_id)
                        .map(|i| i.crop)
                    {
                        let mut align = crop.align;
                        let t = self.tokens;
                        if frame_align_menu(ui, &t, &mut align, !crop.fill_slot) {
                            self.set_image_align(img_id, align);
                        }
                    }
                    ui.separator();
                    if ui.add(MenuItem::new(tr!("✂ Crop image…"))).clicked() {
                        open_crop_for_id = Some(img_id);
                        ui.close_menu();
                    }
                    if ui.add(MenuItem::new(tr!("↺ Rotate 90° left"))).clicked() {
                        self.rotate_image_by(img_id, -90);
                        ui.close_menu();
                    }
                    if ui.add(MenuItem::new(tr!("↻ Rotate 90° right"))).clicked() {
                        self.rotate_image_by(img_id, 90);
                        ui.close_menu();
                    }
                    if ui.add(MenuItem::new(tr!("↔ Flip horizontally"))).clicked() {
                        self.toggle_flip_horizontal(img_id);
                        ui.close_menu();
                    }
                    if ui.add(MenuItem::new(tr!("↕ Flip vertically"))).clicked() {
                        self.toggle_flip_vertical(img_id);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .add(MenuItem::new(tr!("🗑 Remove image from this slot")))
                        .clicked()
                    {
                        pending_cmd = Some(EngineCommand::AssignImageToPageSlot {
                            page_index,
                            slot_index: slot.slot_index,
                            image_id: None,
                        });
                        ui.close_menu();
                    }
                });
            } else {
                // Empty Slot Drop Zone placeholder hint
                if show_guides && slot_r.width() > 54.0 && slot_r.height() > 28.0 {
                    let hint = if slot_r.width() > 110.0 {
                        tr!(
                            "+ Drag an image here\n({width} × {height} mm)",
                            width = format!("{:.0}", slot.slot_rect_mm.width_mm),
                            height = format!("{:.0}", slot.slot_rect_mm.height_mm)
                        )
                    } else {
                        format!("Slot {}", slot.slot_index + 1)
                    };
                    ui.painter().text(
                        slot_r.center(),
                        egui::Align2::CENTER_CENTER,
                        hint,
                        FontId::proportional(11.0),
                        Color32::from_rgb(135, 142, 152),
                    );
                }

                let resp = ui.interact(
                    slot_r,
                    egui::Id::new(("sheet_empty_slot", page_index, slot.slot_index)),
                    Sense::click(),
                );
                if resp.clicked() {
                    if !is_active_page {
                        pending_cmd = Some(EngineCommand::SelectPage { page_index });
                    }
                    self.session.doc.active_slot_index = slot.slot_index;
                    self.slot_selected = false;
                }
                resp.context_menu(|ui| {
                    if let Some(pool_img) = self
                        .session
                        .doc
                        .images
                        .get(self.session.doc.active_image_index)
                    {
                        if ui
                            .add(MenuItem::new(tr!(
                                "📥 Place '{name}' here",
                                name = pool_img.display_name
                            )))
                            .clicked()
                        {
                            pending_cmd = Some(EngineCommand::AssignImageToPageSlot {
                                page_index,
                                slot_index: slot.slot_index,
                                image_id: Some(pool_img.id),
                            });
                            ui.close_menu();
                        }
                    } else {
                        ui.label(tr!("The image pool is empty."));
                    }
                });
            }

            // Visual drop highlight when a PoolImage or PageSlot is being dragged over this slot
            if let Some(payload) = self
                .active_drag
                .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p))
            {
                let hovered = ui.ctx().input(|i| {
                    i.pointer
                        .hover_pos()
                        .or(self.last_drag_pos)
                        .is_some_and(|p| slot_r.contains(p))
                });
                if hovered {
                    match payload {
                        DragPayload::PoolImage(_) => {
                            ui.painter().rect_filled(
                                slot_r,
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(0, 145, 255, 45),
                            );
                            ui.painter().rect_stroke(
                                slot_r,
                                CornerRadius::ZERO,
                                Stroke::new(2.5_f32, Color32::from_rgb(0, 145, 255)),
                                StrokeKind::Middle,
                            );
                        }
                        DragPayload::PageSlot {
                            page_index: src_page,
                            slot_index: src_slot,
                            ..
                        } if (src_page, src_slot) != (page_index, slot.slot_index) => {
                            ui.painter().rect_filled(
                                slot_r,
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(60, 200, 120, 45),
                            );
                            ui.painter().rect_stroke(
                                slot_r,
                                CornerRadius::ZERO,
                                Stroke::new(2.5_f32, Color32::from_rgb(60, 200, 120)),
                                StrokeKind::Middle,
                            );
                        }
                        _ => {}
                    }
                }
            }
        }

        if let Some(img_id) = open_crop_for_id
            && let Some(idx) = self.session.doc.images.iter().position(|i| i.id == img_id)
        {
            self.exec(EngineCommand::SelectActiveImage { index: idx });
            self.show_crop_modal = true;
        }
        if let Some(cmd) = pending_cmd {
            self.exec(cmd);
        }
    }
}
