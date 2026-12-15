//! Interactive sheet preview of the template studio.

use crate::*;

impl LumaPrintApp {
    pub(crate) fn draw_template_studio_preview(
        &mut self,
        ui: &mut Ui,
        paper_size_mm: SizeMm,
        printable_rect_mm: RectMm,
    ) {
        let t = self.tokens;
        let canvas_rect = ui.max_rect();
        let canvas_resp = ui.interact(
            canvas_rect,
            egui::Id::new("template_studio_preview_canvas"),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(canvas_rect);

        // Dark studio backdrop
        p.rect_filled(
            canvas_rect,
            CornerRadius::same(6),
            Color32::from_rgb(30, 33, 38),
        );

        let pad = 34.0_f32;
        let pw = (paper_size_mm.width_mm as f32).max(10.0);
        let ph = (paper_size_mm.height_mm as f32).max(10.0);
        let scale = ((canvas_rect.width() - 2.0 * pad) / pw)
            .min((canvas_rect.height() - 2.0 * pad) / ph)
            .max(0.2);

        let sheet_size = Vec2::new(pw * scale, ph * scale);
        let sheet_rect =
            Rect::from_center_size(canvas_rect.center() + Vec2::new(6.0, 6.0), sheet_size);

        // Drop shadow + White paper sheet
        p.rect_filled(
            sheet_rect.translate(Vec2::new(4.0, 5.0)),
            CornerRadius::ZERO,
            Color32::from_black_alpha(110),
        );
        p.rect_filled(
            sheet_rect,
            CornerRadius::ZERO,
            Color32::from_rgb(248, 248, 246),
        );
        p.rect_stroke(
            sheet_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, Color32::from_rgb(130, 135, 145)),
            StrokeKind::Middle,
        );

        // Millimeter rulers along top & left of the paper sheet
        self.draw_sheet_rulers(&p, sheet_rect, pw, ph, scale);

        // Printable area dashed border
        let pr_screen = mm_rect_to_screen(printable_rect_mm, sheet_rect.min, scale);
        draw_dashed_rect(
            &p,
            pr_screen,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(120, 150, 190, 120)),
            5.0,
            4.0,
        );

        let sample_caption = |idx: usize, r_mm: RectMm, mode: SlotCaptionMode| -> Option<String> {
            match mode {
                SlotCaptionMode::None => None,
                SlotCaptionMode::Filename => Some(format!("{}_{:02}.tif", tr!("Photo"), idx + 1)),
                SlotCaptionMode::NumberAndFilename => Some(format!(
                    "#{:02}  {}_{:02}.tif",
                    idx + 1,
                    tr!("Photo"),
                    idx + 1
                )),
                SlotCaptionMode::DimensionsAndPpi => Some(format!(
                    "{:.1}×{:.1} mm (360 ppi)",
                    r_mm.width_mm, r_mm.height_mm
                )),
            }
        };

        if !self.template_studio.is_free_mode {
            // --- STAGE 1: Interactive Grid & Bento Preview ---
            let rows = self.template_studio.rows.clamp(1, 10);
            let cols = self.template_studio.cols.clamp(1, 10);

            // Faint underlying grid cells + hit-testing for cell selection / drag selection
            let ptr_pos = canvas_resp.interact_pointer_pos();
            let mut hovered_cell: Option<(usize, usize)> = None;

            for r in 0..rows {
                for c in 0..cols {
                    let cell_mm = self.template_studio.grid_cell_rect_mm(paper_size_mm, r, c);
                    let cell_scr = mm_rect_to_screen(cell_mm, sheet_rect.min, scale);
                    let is_disabled = self.template_studio.disabled_cells.contains(&(r, c));
                    draw_dashed_rect(
                        &p,
                        cell_scr,
                        Stroke::new(
                            1.0_f32,
                            if is_disabled {
                                Color32::from_rgb(205, 175, 175)
                            } else {
                                Color32::from_rgb(205, 210, 218)
                            },
                        ),
                        4.0,
                        4.0,
                    );
                    if let Some(pos) = ptr_pos
                        && cell_scr.contains(pos)
                    {
                        hovered_cell = Some((r, c));
                    }
                }
            }

            // Handle mouse click / drag across grid cells to select a rectangular range `[r0, c0, r1, c1]`
            let shift_held = ui.ctx().input(|i| i.modifiers.shift);
            if canvas_resp.drag_started()
                && let Some(cell) = hovered_cell
            {
                self.template_studio.drag_start_cell = Some(cell);
                self.template_studio.selected_cells = Some([cell.0, cell.1, cell.0, cell.1]);
            } else if canvas_resp.dragged()
                && let (Some(start), Some(cur)) =
                    (self.template_studio.drag_start_cell, hovered_cell)
            {
                let r0 = start.0.min(cur.0);
                let c0 = start.1.min(cur.1);
                let r1 = start.0.max(cur.0);
                let c1 = start.1.max(cur.1);
                self.template_studio.selected_cells = Some([r0, c0, r1, c1]);
            } else if canvas_resp.clicked()
                && let Some(cell) = hovered_cell
            {
                if shift_held && let Some([sr0, sc0, _, _]) = self.template_studio.selected_cells {
                    let r0 = sr0.min(cell.0);
                    let c0 = sc0.min(cell.1);
                    let r1 = sr0.max(cell.0);
                    let c1 = sc0.max(cell.1);
                    self.template_studio.selected_cells = Some([r0, c0, r1, c1]);
                } else {
                    // If clicking inside a merged region, select the whole merged region
                    if let Some(&span) =
                        self.template_studio
                            .merged_regions
                            .iter()
                            .find(|&&[r0, c0, r1, c1]| {
                                cell.0 >= r0 && cell.0 <= r1 && cell.1 >= c0 && cell.1 <= c1
                            })
                    {
                        self.template_studio.selected_cells = Some(span);
                    } else {
                        self.template_studio.selected_cells =
                            Some([cell.0, cell.1, cell.0, cell.1]);
                    }
                }
            }
            if canvas_resp.drag_stopped() {
                self.template_studio.drag_start_cell = None;
            }

            // Draw active Bento slots
            let bento_slots = self.template_studio.compute_bento_slots_mm(paper_size_mm);
            for (idx, (span, slot_mm)) in bento_slots.iter().enumerate() {
                let slot_scr = mm_rect_to_screen(*slot_mm, sheet_rect.min, scale);
                let is_merged = span[2] > span[0] || span[3] > span[1];
                let fill_col = if is_merged {
                    Color32::from_rgba_unmultiplied(0, 130, 215, 42)
                } else {
                    Color32::from_rgba_unmultiplied(60, 130, 200, 26)
                };
                p.rect_filled(slot_scr, CornerRadius::same(2), fill_col);
                p.rect_stroke(
                    slot_scr,
                    CornerRadius::same(2),
                    Stroke::new(1.4_f32, Color32::from_rgb(45, 115, 190)),
                    StrokeKind::Middle,
                );

                if self.template_studio.cut_marks {
                    draw_screen_cut_marks(
                        &p,
                        slot_scr,
                        scale,
                        Stroke::new(1.1_f32, Color32::from_rgb(55, 60, 68)),
                    );
                }

                let label = format!(
                    "#{} ({:.0} × {:.0} mm)",
                    idx + 1,
                    slot_mm.width_mm,
                    slot_mm.height_mm
                );
                p.text(
                    slot_scr.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(11.5),
                    Color32::from_rgb(25, 65, 115),
                );

                if let Some(cap) = sample_caption(idx, *slot_mm, self.template_studio.caption_mode)
                {
                    p.text(
                        Pos2::new(slot_scr.center().x, slot_scr.max.y - 12.0),
                        egui::Align2::CENTER_TOP,
                        cap,
                        FontId::proportional(9.5),
                        Color32::from_rgb(55, 60, 70),
                    );
                }
            }

            // Highlight currently selected cell range `[r0, c0, r1, c1]`
            if let Some(sel_span) = self.template_studio.selected_cells {
                let sel_mm = self
                    .template_studio
                    .grid_span_rect_mm(paper_size_mm, sel_span);
                let sel_scr = mm_rect_to_screen(sel_mm, sheet_rect.min, scale);
                p.rect_stroke(
                    sel_scr,
                    CornerRadius::same(2),
                    Stroke::new(2.4_f32, t.accent),
                    StrokeKind::Middle,
                );
            }
        } else {
            // --- STAGE 2: Interactive Free Slot Editor (Mouse Move / Resize + Magnet Snapping) ---
            let ptr_pos = canvas_resp.interact_pointer_pos();
            let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());
            let press_origin = ui.ctx().input(|i| i.pointer.press_origin()).or(ptr_pos);
            let pos_to_mm = |pos: Pos2| -> (f64, f64) {
                (
                    f64::from((pos.x - sheet_rect.min.x) / scale),
                    f64::from((pos.y - sheet_rect.min.y) / scale),
                )
            };

            // Determine resize handle or edge hit for a slot screen rect
            let hit_test_resize = |r_scr: Rect, pos: Pos2| -> Option<FreeSlotDragKind> {
                let handle_hit = 14.0_f32;
                let handles = [
                    (r_scr.left_top(), FreeSlotDragKind::ResizeNW),
                    (r_scr.right_top(), FreeSlotDragKind::ResizeNE),
                    (r_scr.left_bottom(), FreeSlotDragKind::ResizeSW),
                    (r_scr.right_bottom(), FreeSlotDragKind::ResizeSE),
                    (
                        Pos2::new(r_scr.center().x, r_scr.min.y),
                        FreeSlotDragKind::ResizeN,
                    ),
                    (
                        Pos2::new(r_scr.center().x, r_scr.max.y),
                        FreeSlotDragKind::ResizeS,
                    ),
                    (
                        Pos2::new(r_scr.min.x, r_scr.center().y),
                        FreeSlotDragKind::ResizeW,
                    ),
                    (
                        Pos2::new(r_scr.max.x, r_scr.center().y),
                        FreeSlotDragKind::ResizeE,
                    ),
                ];
                let mut best: Option<(f32, FreeSlotDragKind)> = None;
                for (h_pos, kind) in handles {
                    let d = pos.distance(h_pos);
                    if d <= handle_hit && best.is_none_or(|(best_d, _)| d < best_d) {
                        best = Some((d, kind));
                    }
                }
                if let Some((_, kind)) = best {
                    return Some(kind);
                }

                // Also allow grabbing anywhere along the 4 border edges (±7 px band)
                let edge_hit = 7.0_f32;
                let expanded = r_scr.expand(edge_hit);
                if expanded.contains(pos) {
                    let near_left = (pos.x - r_scr.min.x).abs() <= edge_hit;
                    let near_right = (pos.x - r_scr.max.x).abs() <= edge_hit;
                    let near_top = (pos.y - r_scr.min.y).abs() <= edge_hit;
                    let near_bottom = (pos.y - r_scr.max.y).abs() <= edge_hit;
                    match (near_left, near_right, near_top, near_bottom) {
                        (true, _, true, _) => return Some(FreeSlotDragKind::ResizeNW),
                        (_, true, true, _) => return Some(FreeSlotDragKind::ResizeNE),
                        (true, _, _, true) => return Some(FreeSlotDragKind::ResizeSW),
                        (_, true, _, true) => return Some(FreeSlotDragKind::ResizeSE),
                        (true, _, _, _) => return Some(FreeSlotDragKind::ResizeW),
                        (_, true, _, _) => return Some(FreeSlotDragKind::ResizeE),
                        (_, _, true, _) => return Some(FreeSlotDragKind::ResizeN),
                        (_, _, _, true) => return Some(FreeSlotDragKind::ResizeS),
                        _ => {}
                    }
                }
                None
            };

            let resolve_slot_hit = |pos: Pos2,
                                    selected_slot: Option<usize>,
                                    slots_mm: &[RectMm]|
             -> Option<(usize, FreeSlotDragKind, RectMm)> {
                // 1. Check resize handles/edges of currently selected slot first
                if let Some(sel_idx) = selected_slot
                    && let Some(&r_mm) = slots_mm.get(sel_idx)
                {
                    let r_scr = mm_rect_to_screen(r_mm, sheet_rect.min, scale);
                    if let Some(kind) = hit_test_resize(r_scr, pos) {
                        return Some((sel_idx, kind, r_mm));
                    }
                }
                // 2. Check resize handles/edges of any slot (topmost first)
                for (idx, &r_mm) in slots_mm.iter().enumerate().rev() {
                    let r_scr = mm_rect_to_screen(r_mm, sheet_rect.min, scale);
                    if let Some(kind) = hit_test_resize(r_scr, pos) {
                        return Some((idx, kind, r_mm));
                    }
                }
                // 3. Check slot interior for Move (topmost first)
                for (idx, &r_mm) in slots_mm.iter().enumerate().rev() {
                    let r_scr = mm_rect_to_screen(r_mm, sheet_rect.min, scale);
                    if r_scr.contains(pos) {
                        return Some((idx, FreeSlotDragKind::Move, r_mm));
                    }
                }
                None
            };

            // Start drag or selection using press_origin so dragging away from a handle never misses it!
            if (canvas_resp.drag_started() || canvas_resp.clicked())
                && let Some(origin_pos) = press_origin
            {
                let start_mm = pos_to_mm(origin_pos);
                if let Some((hit_idx, kind, r_mm)) = resolve_slot_hit(
                    origin_pos,
                    self.template_studio.selected_free_slot,
                    &self.template_studio.free_slots_mm,
                ) {
                    self.template_studio.selected_free_slot = Some(hit_idx);
                    if canvas_resp.drag_started() {
                        self.template_studio.active_free_drag = Some(FreeSlotDragState {
                            slot_index: hit_idx,
                            kind,
                            start_pointer_mm: start_mm,
                            initial_rect_mm: r_mm,
                        });
                    }
                } else {
                    self.template_studio.selected_free_slot = None;
                    if canvas_resp.drag_started() {
                        self.template_studio.active_free_drag = None;
                    }
                }
            }

            // Update cursor icon for clear visual feedback on hover / active drag
            let active_or_hover_kind = if let Some(drag) = self.template_studio.active_free_drag {
                Some(drag.kind)
            } else if let Some(hpos) = hover_pos
                && canvas_rect.contains(hpos)
            {
                resolve_slot_hit(
                    hpos,
                    self.template_studio.selected_free_slot,
                    &self.template_studio.free_slots_mm,
                )
                .map(|(_, kind, _)| kind)
            } else {
                None
            };
            if let Some(kind) = active_or_hover_kind {
                let icon = match kind {
                    FreeSlotDragKind::Move => {
                        if self.template_studio.active_free_drag.is_some() {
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

            // Update active slot drag (Move or Resize with optional Magnet Snapping)
            self.template_studio.snap_guide_x_mm = None;
            self.template_studio.snap_guide_y_mm = None;
            if canvas_resp.dragged()
                && let (Some(drag), Some(cur_pos)) =
                    (self.template_studio.active_free_drag, ptr_pos)
                && drag.slot_index < self.template_studio.free_slots_mm.len()
            {
                let (cur_x_mm, cur_y_mm) = pos_to_mm(cur_pos);
                let dx = cur_x_mm - drag.start_pointer_mm.0;
                let dy = cur_y_mm - drag.start_pointer_mm.1;
                let init = drag.initial_rect_mm;
                let mut next = init;

                match drag.kind {
                    FreeSlotDragKind::Move => {
                        next.x_mm = (init.x_mm + dx)
                            .clamp(0.0, (paper_size_mm.width_mm - init.width_mm).max(0.0));
                        next.y_mm = (init.y_mm + dy)
                            .clamp(0.0, (paper_size_mm.height_mm - init.height_mm).max(0.0));

                        if self.template_studio.snap_enabled {
                            next.x_mm = next.x_mm.round();
                            next.y_mm = next.y_mm.round();
                            let snap_tol = 2.5_f64;

                            // Snap X (left, center, right) to paper center, margins, or neighbor slots
                            let mut x_targets = vec![
                                printable_rect_mm.x_mm,
                                printable_rect_mm.right_mm(),
                                paper_size_mm.width_mm * 0.5,
                            ];
                            let mut y_targets = vec![
                                printable_rect_mm.y_mm,
                                printable_rect_mm.bottom_mm(),
                                paper_size_mm.height_mm * 0.5,
                            ];
                            for (i, other) in self.template_studio.free_slots_mm.iter().enumerate()
                            {
                                if i != drag.slot_index {
                                    x_targets.push(other.x_mm);
                                    x_targets.push(other.right_mm());
                                    x_targets.push(other.x_mm + other.width_mm * 0.5);
                                    y_targets.push(other.y_mm);
                                    y_targets.push(other.bottom_mm());
                                    y_targets.push(other.y_mm + other.height_mm * 0.5);
                                }
                            }

                            for tx in x_targets {
                                if (next.x_mm - tx).abs() <= snap_tol {
                                    next.x_mm = tx;
                                    self.template_studio.snap_guide_x_mm = Some(tx);
                                    break;
                                } else if (next.right_mm() - tx).abs() <= snap_tol {
                                    next.x_mm = tx - next.width_mm;
                                    self.template_studio.snap_guide_x_mm = Some(tx);
                                    break;
                                } else if ((next.x_mm + next.width_mm * 0.5) - tx).abs() <= snap_tol
                                {
                                    next.x_mm = tx - next.width_mm * 0.5;
                                    self.template_studio.snap_guide_x_mm = Some(tx);
                                    break;
                                }
                            }

                            for ty in y_targets {
                                if (next.y_mm - ty).abs() <= snap_tol {
                                    next.y_mm = ty;
                                    self.template_studio.snap_guide_y_mm = Some(ty);
                                    break;
                                } else if (next.bottom_mm() - ty).abs() <= snap_tol {
                                    next.y_mm = ty - next.height_mm;
                                    self.template_studio.snap_guide_y_mm = Some(ty);
                                    break;
                                } else if ((next.y_mm + next.height_mm * 0.5) - ty).abs()
                                    <= snap_tol
                                {
                                    next.y_mm = ty - next.height_mm * 0.5;
                                    self.template_studio.snap_guide_y_mm = Some(ty);
                                    break;
                                }
                            }
                        }
                    }
                    FreeSlotDragKind::ResizeE => {
                        next.width_mm =
                            (init.width_mm + dx).clamp(12.0, paper_size_mm.width_mm - init.x_mm);
                        if self.template_studio.snap_enabled {
                            next.width_mm = next.width_mm.round();
                        }
                    }
                    FreeSlotDragKind::ResizeS => {
                        next.height_mm =
                            (init.height_mm + dy).clamp(12.0, paper_size_mm.height_mm - init.y_mm);
                        if self.template_studio.snap_enabled {
                            next.height_mm = next.height_mm.round();
                        }
                    }
                    FreeSlotDragKind::ResizeW => {
                        let mut new_x = (init.x_mm + dx).clamp(0.0, init.right_mm() - 12.0);
                        if self.template_studio.snap_enabled {
                            new_x = new_x.round();
                        }
                        next.width_mm = init.right_mm() - new_x;
                        next.x_mm = new_x;
                    }
                    FreeSlotDragKind::ResizeN => {
                        let mut new_y = (init.y_mm + dy).clamp(0.0, init.bottom_mm() - 12.0);
                        if self.template_studio.snap_enabled {
                            new_y = new_y.round();
                        }
                        next.height_mm = init.bottom_mm() - new_y;
                        next.y_mm = new_y;
                    }
                    FreeSlotDragKind::ResizeSE => {
                        next.width_mm =
                            (init.width_mm + dx).clamp(12.0, paper_size_mm.width_mm - init.x_mm);
                        next.height_mm =
                            (init.height_mm + dy).clamp(12.0, paper_size_mm.height_mm - init.y_mm);
                        if self.template_studio.snap_enabled {
                            next.width_mm = next.width_mm.round();
                            next.height_mm = next.height_mm.round();
                        }
                    }
                    FreeSlotDragKind::ResizeNW => {
                        let mut new_x = (init.x_mm + dx).clamp(0.0, init.right_mm() - 12.0);
                        let mut new_y = (init.y_mm + dy).clamp(0.0, init.bottom_mm() - 12.0);
                        if self.template_studio.snap_enabled {
                            new_x = new_x.round();
                            new_y = new_y.round();
                        }
                        next.width_mm = init.right_mm() - new_x;
                        next.height_mm = init.bottom_mm() - new_y;
                        next.x_mm = new_x;
                        next.y_mm = new_y;
                    }
                    FreeSlotDragKind::ResizeNE => {
                        let mut new_y = (init.y_mm + dy).clamp(0.0, init.bottom_mm() - 12.0);
                        next.width_mm =
                            (init.width_mm + dx).clamp(12.0, paper_size_mm.width_mm - init.x_mm);
                        if self.template_studio.snap_enabled {
                            new_y = new_y.round();
                            next.width_mm = next.width_mm.round();
                        }
                        next.height_mm = init.bottom_mm() - new_y;
                        next.y_mm = new_y;
                    }
                    FreeSlotDragKind::ResizeSW => {
                        let mut new_x = (init.x_mm + dx).clamp(0.0, init.right_mm() - 12.0);
                        next.height_mm =
                            (init.height_mm + dy).clamp(12.0, paper_size_mm.height_mm - init.y_mm);
                        if self.template_studio.snap_enabled {
                            new_x = new_x.round();
                            next.height_mm = next.height_mm.round();
                        }
                        next.width_mm = init.right_mm() - new_x;
                        next.x_mm = new_x;
                    }
                }

                self.template_studio.free_slots_mm[drag.slot_index] = next;
            }
            if canvas_resp.drag_stopped() {
                self.template_studio.active_free_drag = None;
            }

            // Draw magnet snap alignment lines if active
            if let Some(gx_mm) = self.template_studio.snap_guide_x_mm {
                let x = sheet_rect.min.x + (gx_mm as f32) * scale;
                p.line_segment(
                    [
                        Pos2::new(x, sheet_rect.min.y),
                        Pos2::new(x, sheet_rect.max.y),
                    ],
                    Stroke::new(1.2_f32, Color32::from_rgb(0, 195, 255)),
                );
            }
            if let Some(gy_mm) = self.template_studio.snap_guide_y_mm {
                let y = sheet_rect.min.y + (gy_mm as f32) * scale;
                p.line_segment(
                    [
                        Pos2::new(sheet_rect.min.x, y),
                        Pos2::new(sheet_rect.max.x, y),
                    ],
                    Stroke::new(1.2_f32, Color32::from_rgb(0, 195, 255)),
                );
            }

            // Draw all Free Slots + prominent resize handles on the selected slot
            for (idx, &slot_mm) in self.template_studio.free_slots_mm.iter().enumerate() {
                let slot_scr = mm_rect_to_screen(slot_mm, sheet_rect.min, scale);
                let is_sel = self.template_studio.selected_free_slot == Some(idx);

                let fill_col = if is_sel {
                    Color32::from_rgba_unmultiplied(0, 135, 230, 48)
                } else {
                    Color32::from_rgba_unmultiplied(70, 130, 190, 26)
                };
                p.rect_filled(slot_scr, CornerRadius::same(2), fill_col);
                p.rect_stroke(
                    slot_scr,
                    CornerRadius::same(2),
                    Stroke::new(
                        if is_sel { 2.0_f32 } else { 1.3_f32 },
                        if is_sel {
                            t.accent
                        } else {
                            Color32::from_rgb(55, 115, 180)
                        },
                    ),
                    StrokeKind::Middle,
                );

                if self.template_studio.cut_marks {
                    draw_screen_cut_marks(
                        &p,
                        slot_scr,
                        scale,
                        Stroke::new(1.1_f32, Color32::from_rgb(55, 60, 68)),
                    );
                }

                let label = format!(
                    "#{} ({:.1} × {:.1} mm)\nX={:.1}, Y={:.1}",
                    idx + 1,
                    slot_mm.width_mm,
                    slot_mm.height_mm,
                    slot_mm.x_mm,
                    slot_mm.y_mm
                );
                p.text(
                    slot_scr.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(11.0),
                    Color32::from_rgb(20, 60, 110),
                );

                if let Some(cap) = sample_caption(idx, slot_mm, self.template_studio.caption_mode) {
                    p.text(
                        Pos2::new(slot_scr.center().x, slot_scr.max.y - 12.0),
                        egui::Align2::CENTER_TOP,
                        cap,
                        FontId::proportional(9.5),
                        Color32::from_rgb(55, 60, 70),
                    );
                }

                if is_sel {
                    let handle_pts = [
                        slot_scr.left_top(),
                        slot_scr.right_top(),
                        slot_scr.left_bottom(),
                        slot_scr.right_bottom(),
                        Pos2::new(slot_scr.center().x, slot_scr.min.y),
                        Pos2::new(slot_scr.center().x, slot_scr.max.y),
                        Pos2::new(slot_scr.min.x, slot_scr.center().y),
                        Pos2::new(slot_scr.max.x, slot_scr.center().y),
                    ];
                    for hp in handle_pts {
                        let is_hovered = hover_pos.is_some_and(|h| h.distance(hp) <= 14.0);
                        let sz = if is_hovered { 11.0 } else { 9.0 };
                        let hr = Rect::from_center_size(hp, Vec2::splat(sz));
                        p.rect_filled(
                            hr,
                            CornerRadius::same(2),
                            if is_hovered { t.accent } else { Color32::WHITE },
                        );
                        p.rect_stroke(
                            hr,
                            CornerRadius::same(2),
                            Stroke::new(
                                1.8_f32,
                                if is_hovered { Color32::WHITE } else { t.accent },
                            ),
                            StrokeKind::Middle,
                        );
                    }
                }
            }
        }
    }
}
