//! Central canvas: single sheet and all-pages overview, icon strip, rulers.

use crate::menu::draw_source_crop_controls;
use crate::*;

pub(crate) mod slots;

pub(crate) fn mm_rect_to_screen(r: lumaprint_geom::RectMm, sheet_origin: Pos2, scale: f32) -> Rect {
    Rect::from_min_size(
        Pos2::new(
            sheet_origin.x + (r.x_mm as f32) * scale,
            sheet_origin.y + (r.y_mm as f32) * scale,
        ),
        Vec2::new((r.width_mm as f32) * scale, (r.height_mm as f32) * scale),
    )
}

/// Draws fine L-shaped corner cut marks outside the 4 corners of `rect` on screen.
pub(crate) fn draw_screen_cut_marks(
    painter: &egui::Painter,
    rect: Rect,
    scale: f32,
    stroke: Stroke,
) {
    let gap = (0.8 * scale).clamp(2.0, 6.0);
    let len = (3.0 * scale).clamp(5.0, 14.0);
    let x0 = rect.min.x;
    let y0 = rect.min.y;
    let x1 = rect.max.x;
    let y1 = rect.max.y;

    let segments = [
        // Top-left
        (Pos2::new(x0 - gap - len, y0), Pos2::new(x0 - gap, y0)),
        (Pos2::new(x0, y0 - gap - len), Pos2::new(x0, y0 - gap)),
        // Top-right
        (Pos2::new(x1 + gap, y0), Pos2::new(x1 + gap + len, y0)),
        (Pos2::new(x1, y0 - gap - len), Pos2::new(x1, y0 - gap)),
        // Bottom-left
        (Pos2::new(x0 - gap - len, y1), Pos2::new(x0 - gap, y1)),
        (Pos2::new(x0, y1 + gap), Pos2::new(x0, y1 + gap + len)),
        // Bottom-right
        (Pos2::new(x1 + gap, y1), Pos2::new(x1 + gap + len, y1)),
        (Pos2::new(x1, y1 + gap), Pos2::new(x1, y1 + gap + len)),
    ];
    for (a, b) in segments {
        painter.line_segment([a, b], stroke);
    }
}

impl LumaPrintApp {
    pub(crate) fn refresh_preview_if_needed(&mut self, ctx: &Context) {
        let solved_geom = self.session.solve_layout();
        let long_mm = solved_geom
            .paper_size_mm
            .width_mm
            .max(solved_geom.paper_size_mm.height_mm)
            .max(25.4);
        let max_tex_side =
            (ctx.input(|i| i.max_texture_side).saturating_sub(32)).clamp(1024, 4096) as f64;
        let rel_zoom = match self.session.doc.canvas_view_mode {
            CanvasViewMode::SinglePage => self.view.relative_to_fit(),
            CanvasViewMode::AllPagesOverview => self.overview_zoom,
        };
        let target_long_px = (1800.0 * f64::from(rel_zoom.max(1.0)))
            .clamp(1600.0, 2800.0)
            .min(max_tex_side);
        let preview_dpi = ((target_long_px * 25.4 / long_mm).floor() as u32).clamp(72, 600);

        let zoom_needs_higher_dpi = self.page_texture.is_some()
            && preview_dpi > self.last_rendered_preview_dpi.saturating_add(16);

        if !self.dirty_preview && self.page_texture.is_some() && !zoom_needs_higher_dpi {
            return;
        }

        // Render active page at high screen resolution (~1800..2500 px long edge) with live Softproof / ABW / ICC
        if let Ok((buf16, solved)) = self.session.render_page(preview_dpi, true) {
            let rgb8 = buf16.to_rgb8_dithered_vec();
            let img = ColorImage::from_rgb([buf16.width as usize, buf16.height as usize], &rgb8);
            self.page_texture = Some(ctx.load_texture("page_preview", img, TextureOptions::LINEAR));
            self.cached_solved = Some(solved);
            self.last_rendered_preview_dpi = preview_dpi;
        }

        if self.dirty_preview {
            // Render thumbnails & solved layouts for all sheets (for Page Navigator & Overview)
            self.page_thumb_textures.clear();
            self.cached_all_solved.clear();
            let thumb_target_px = match self.session.doc.canvas_view_mode {
                CanvasViewMode::AllPagesOverview => 720.0,
                CanvasViewMode::SinglePage => 360.0,
            };
            let thumb_dpi = ((thumb_target_px * 25.4 / long_mm).round() as u32).clamp(48, 300);
            let total_pages = self.session.doc.page_count();
            for pi in 0..total_pages {
                if let Ok((buf16, solved)) = self.session.render_page_at(pi, thumb_dpi, true) {
                    let rgb8 = buf16.to_rgb8_dithered_vec();
                    let img =
                        ColorImage::from_rgb([buf16.width as usize, buf16.height as usize], &rgb8);
                    let tex =
                        ctx.load_texture(format!("page_thumb_{pi}"), img, TextureOptions::LINEAR);
                    self.page_thumb_textures.insert(pi, tex);
                    self.cached_all_solved.push(solved);
                }
            }
            self.dirty_preview = false;
        }
    }

    pub(crate) fn draw_central_canvas(&mut self, ctx: &Context) {
        let backdrop_rgb = self.session.doc.canvas_backdrop.rgb8();
        let panel_frame = egui::Frame::new()
            .fill(Color32::from_rgb(
                backdrop_rgb.r,
                backdrop_rgb.g,
                backdrop_rgb.b,
            ))
            .inner_margin(egui::Margin::ZERO)
            .stroke(Stroke::NONE);

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                // 1. Optional Bottom Dock inside the Bogen Workspace (separated from the Bogen above by a 1px line, without box)
                self.draw_bottom_dock_panel(ctx, Some(ui));

                // 2. Top Icon Action Strip above the Sheet (only icons without text, larger, no button frames)
                egui::TopBottomPanel::top("canvas_top_icon_action_strip")
                    .resizable(false)
                    .exact_height(IMAGE_ACTION_STRIP_HEIGHT)
                    .show_separator_line(true)
                    .frame(image_action_strip_frame(&self.tokens))
                    .show_inside(ui, |ui| {
                        self.draw_canvas_top_icon_strip(ui);
                    });

                // 3. Main Canvas Area (Single-Page Detail or All-Pages Light-Table Overview)
                let canvas_resp = egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show_inside(ui, |ui| match self.session.doc.canvas_view_mode {
                        CanvasViewMode::SinglePage => self.draw_single_page_canvas(ui),
                        CanvasViewMode::AllPagesOverview => self.draw_all_pages_overview_canvas(ui),
                    });
                self.last_canvas_rect = canvas_resp.response.rect;

                // Handle Ctrl + Mouse Wheel over the Bogen / Canvas to zoom the sheet
                let pointer_in_canvas = ctx.input(|i| {
                    i.pointer
                        .hover_pos()
                        .or(self.last_drag_pos)
                        .is_some_and(|p| self.last_canvas_rect.contains(p))
                });
                // (The single sheet zooms and pans through `self.view`, see `draw_single_page_canvas`.)
                let overview =
                    self.session.doc.canvas_view_mode == CanvasViewMode::AllPagesOverview;
                if pointer_in_canvas && overview {
                    ctx.input(|i| {
                        let z_delta = i.zoom_delta();
                        if (z_delta - 1.0).abs() > 0.001 {
                            self.overview_zoom = (self.overview_zoom * z_delta).clamp(0.4, 2.5);
                        } else if (i.modifiers.ctrl || i.modifiers.command) && !i.modifiers.shift {
                            let sy = if i.raw_scroll_delta.y.abs() > 0.01 {
                                i.raw_scroll_delta.y
                            } else {
                                i.smooth_scroll_delta.y
                            };
                            if sy.abs() > 0.01 {
                                let factor = if sy > 0.0 { 1.12 } else { 1.0 / 1.12 };
                                self.overview_zoom = (self.overview_zoom * factor).clamp(0.4, 2.5);
                            }
                        }
                    });
                }
            });
    }

    /// Popup of the crop icon: the image section in the frame (zoom/pan) and the crop of the
    /// source image. Returns the changed crop.
    fn draw_crop_popup(&self, ui: &mut Ui, crop: CropSpec) -> Option<CropSpec> {
        let t = self.tokens;
        let mut next = crop;
        let mut section = ImageSection {
            zoom: crop.slot_zoom,
            pan_x: crop.pan_x,
            pan_y: crop.pan_y,
        };
        if image_section_controls(ui, &t, &mut section, !crop.fill_slot) {
            next.slot_zoom = section.zoom;
            next.pan_x = section.pan_x;
            next.pan_y = section.pan_y;
        }
        ui.separator();
        draw_source_crop_controls(ui, &t, &mut next);
        (next != crop).then_some(next)
    }

    pub(crate) fn draw_canvas_top_icon_strip(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let active_page = self.session.doc.active_page_index;
        let active_slot = self.session.doc.active_slot_index;

        // Target the image in the active slot only when a slot is currently selected
        let target_slot_and_img: Option<(usize, u64)> = if self.slot_selected {
            self.session
                .doc
                .slot_assignments
                .get(active_slot)
                .copied()
                .flatten()
                .map(|id| (active_slot, id))
        } else {
            None
        };

        let active_crop = target_slot_and_img
            .and_then(|(_, id)| self.session.doc.images.iter().find(|i| i.id == id))
            .map(|i| i.crop);
        let enabled = target_slot_and_img.is_some();
        let crop_popup_id = ui.make_persistent_id("frame_crop_popup");
        let align_popup_id = ui.make_persistent_id("frame_align_popup");

        ui.horizontal(|ui| {
            let state = ImageActionState {
                enabled,
                fit: active_crop.is_some_and(|c| !c.fill_slot && (c.slot_zoom - 1.0).abs() < 0.01),
                fill: active_crop.is_some_and(|c| c.fill_slot),
                flip_horizontal: active_crop.is_some_and(|c| c.flip_horizontal),
                flip_vertical: active_crop.is_some_and(|c| c.flip_vertical),
                crop: true,
                crop_active: ui.memory(|m| m.is_popup_open(crop_popup_id)),
                align: true,
                align_active: ui.memory(|m| m.is_popup_open(align_popup_id)),
            };
            if std::mem::take(&mut self.screenshot_open_crop_popup) {
                ui.memory_mut(|m| m.open_popup(crop_popup_id));
            }
            if std::mem::take(&mut self.screenshot_open_align_popup) {
                ui.memory_mut(|m| m.open_popup(align_popup_id));
            }
            let strip = ui.max_rect();
            self.strip_popup_area = None;
            let strip_area = |popup: Rect| {
                Rect::from_min_max(strip.min, Pos2::new(strip.right(), popup.bottom()))
            };
            let out = image_action_strip(ui, &t, state);
            let action = out.action;
            if let (Some(r), Some((_, img_id)), Some(crop)) = (
                out.align_response.as_ref(),
                target_slot_and_img,
                active_crop,
            ) {
                let mut align = crop.align;
                let shown = egui::popup_below_widget(
                    ui,
                    align_popup_id,
                    r,
                    egui::PopupCloseBehavior::CloseOnClickOutside,
                    |ui| {
                        let changed = frame_align_controls(ui, &t, &mut align, !crop.fill_slot);
                        (changed, ui.min_rect())
                    },
                );
                if let Some((changed, popup_rect)) = shown {
                    self.strip_popup_area = Some(strip_area(popup_rect));
                    if changed {
                        self.set_image_align(img_id, align);
                    }
                }
            }
            if let Some(r) = out.crop_response.as_ref() {
                match (target_slot_and_img, active_crop) {
                    (Some((_, img_id)), Some(crop)) => {
                        let shown = egui::popup_below_widget(
                            ui,
                            crop_popup_id,
                            r,
                            egui::PopupCloseBehavior::CloseOnClickOutside,
                            |ui| (self.draw_crop_popup(ui, crop), ui.min_rect()),
                        );
                        if let Some((_, popup_rect)) = shown {
                            self.strip_popup_area = Some(strip_area(popup_rect));
                        }
                        if let Some((Some(crop), _)) = shown {
                            self.exec(EngineCommand::SetImageCrop {
                                image_id: img_id,
                                crop,
                            });
                        }
                    }
                    _ => {
                        if ui.memory(|m| m.is_popup_open(crop_popup_id)) {
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                }
            }
            if let (Some(action), Some((slot_idx, img_id))) = (action, target_slot_and_img) {
                match action {
                    ImageAction::Fit => self.set_image_fit_mode(img_id, false),
                    ImageAction::Fill => self.set_image_fit_mode(img_id, true),
                    ImageAction::Crop => ui.memory_mut(|m| m.toggle_popup(crop_popup_id)),
                    ImageAction::Align => ui.memory_mut(|m| m.toggle_popup(align_popup_id)),
                    ImageAction::RotateLeft => self.rotate_image_by(img_id, -90),
                    ImageAction::RotateRight => self.rotate_image_by(img_id, 90),
                    ImageAction::FlipHorizontal => self.toggle_flip_horizontal(img_id),
                    ImageAction::FlipVertical => self.toggle_flip_vertical(img_id),
                    ImageAction::RemoveFromFrame => {
                        self.exec(EngineCommand::AssignImageToPageSlot {
                            page_index: active_page,
                            slot_index: slot_idx,
                            image_id: None,
                        })
                    }
                }
            }

            // Right side: display any active layout warning (e.g. low PPI) subtly without needing a footer
            if let Some((first_warn, is_error)) = self.cached_solved.as_ref().and_then(|s| {
                // The only blocking layout error: a gallery wrap that does not fit the paper
                // (checked on the state, not on the warning text).
                let is_error = match &self.session.doc.layout {
                    LayoutMode::GalleryWrap(gw) => {
                        let req = gw.required_paper_size_mm();
                        s.paper_size_mm.width_mm + 0.1 < req.width_mm
                            || s.paper_size_mm.height_mm + 0.1 < req.height_mm
                    }
                    _ => false,
                };
                s.warnings.first().cloned().map(|w| (w, is_error))
            }) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let col = if is_error {
                        Color32::from_rgb(255, 95, 95)
                    } else {
                        Color32::from_rgb(255, 200, 80)
                    };
                    // Shortened to the free space next to the icons; full text on hover.
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("⚠ {first_warn}")).small().color(col),
                        )
                        .truncate(),
                    );
                });
            }
        });
    }

    pub(crate) fn draw_single_page_canvas(&mut self, ui: &mut Ui) {
        let active_page = self.session.doc.active_page_index;

        let avail = ui.available_rect_before_wrap();
        let Some(solved) = self.cached_solved.clone() else {
            return;
        };
        let pw_mm = solved.paper_size_mm.width_mm.max(10.0) as f32;
        let ph_mm = solved.paper_size_mm.height_mm.max(10.0) as f32;

        // Fit (default) or real size; a sheet larger than the canvas pans (wheel, middle drag).
        let (sheet_rect, scale) = self.view.layout(avail, Vec2::new(pw_mm, ph_mm), 34.0);
        if self.view.handle_input(ui) {
            ui.ctx().request_repaint();
        }

        // Background click on the Bogen / Canvas (outside any occupied image) deselects the current image
        let bg_resp = ui.interact(
            avail,
            egui::Id::new("single_page_canvas_bg_click"),
            Sense::click(),
        );

        {
            let painter = ui.painter();
            let shadow_rect = sheet_rect.translate(Vec2::new(5.0, 6.0));
            painter.rect_filled(
                shadow_rect,
                CornerRadius::ZERO,
                Color32::from_black_alpha(110),
            );

            if let Some(tex) = &self.page_texture {
                painter.image(
                    tex.id(),
                    sheet_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.rect_filled(sheet_rect, CornerRadius::ZERO, Color32::WHITE);
            }

            self.draw_sheet_rulers(painter, sheet_rect, pw_mm, ph_mm, scale);

            if let Some(gw) = &solved.gallery_wrap {
                let front_r = mm_rect_to_screen(gw.front_canvas_rect_mm, sheet_rect.min, scale);
                let side_r = mm_rect_to_screen(gw.side_fold_rect_mm, sheet_rect.min, scale);
                painter.rect_stroke(
                    front_r,
                    CornerRadius::ZERO,
                    Stroke::new(1.5_f32, Color32::from_rgb(0, 165, 255)),
                    StrokeKind::Middle,
                );
                painter.rect_stroke(
                    side_r,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, Color32::from_rgb(255, 160, 0)),
                    StrokeKind::Middle,
                );
            }
        }

        // Draw & interact with all page slots (empty drop zones + occupied image slots)
        self.draw_interactive_sheet_slots(ui, active_page, &solved, sheet_rect, scale);

        if bg_resp.clicked() {
            let click_pos = bg_resp.interact_pointer_pos().or(self.last_drag_pos);
            let hit_occupied = click_pos.is_some_and(|p| {
                solved.slots.iter().any(|slot| {
                    slot.assigned_image_id.is_some()
                        && mm_rect_to_screen(slot.image_draw_rect_mm, sheet_rect.min, scale)
                            .expand(14.0)
                            .contains(p)
                })
            });
            if !hit_occupied {
                self.slot_selected = false;
            }
        }

        // Draw Test-Strip overlay rectangle if enabled
        if self.session.doc.test_strip.enabled {
            let [nx, ny, nw, nh] = self.session.doc.test_strip.norm_rect;
            let ts_rect = Rect::from_min_size(
                Pos2::new(
                    sheet_rect.min.x + (nx as f32) * sheet_rect.width(),
                    sheet_rect.min.y + (ny as f32) * sheet_rect.height(),
                ),
                Vec2::new(
                    (nw as f32) * sheet_rect.width(),
                    (nh as f32) * sheet_rect.height(),
                ),
            );
            let painter = ui.painter();
            painter.rect_stroke(
                ts_rect,
                CornerRadius::ZERO,
                Stroke::new(2.0_f32, Color32::from_rgb(50, 230, 110)),
                StrokeKind::Middle,
            );
            painter.text(
                ts_rect.left_top() + Vec2::new(4.0, 2.0),
                egui::Align2::LEFT_TOP,
                tr!("1:1 TEST STRIP"),
                FontId::proportional(11.0),
                Color32::from_rgb(50, 230, 110),
            );
        }
    }

    pub(crate) fn draw_all_pages_overview_canvas(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let total_pages = self.session.doc.page_count();
        let active_page = self.session.doc.active_page_index;

        egui::ScrollArea::vertical()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(12.0);
                let avail_w = (ui.available_width() - 24.0).max(260.0);
                let target_col_w = (320.0 * self.overview_zoom).clamp(180.0, 680.0);
                let cols = ((avail_w / target_col_w).floor() as usize).clamp(1, 5);
                let card_w = ((avail_w - ((cols.saturating_sub(1)) as f32) * 18.0) / (cols as f32))
                    .clamp(160.0, 720.0);
                let card_h = (card_w * 0.82).round();

                let mut page_idx = 0;
                while page_idx <= total_pages {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.spacing_mut().item_spacing.x = 18.0;
                        for _col in 0..cols {
                            if page_idx > total_pages {
                                break;
                            }
                            if page_idx == total_pages {
                                // "+ Neuer Bogen" card at the end of the grid
                                let (card_rect, card_resp) = ui
                                    .allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                self.last_nav_add_rect = Some(card_rect);
                                let p = ui.painter();
                                p.rect_filled(
                                    card_rect,
                                    CornerRadius::same(6),
                                    t.dock.gamma_multiply(0.55),
                                );
                                draw_dashed_rect(
                                    p,
                                    card_rect.shrink(6.0),
                                    Stroke::new(1.5_f32, t.field_border),
                                    8.0,
                                    5.0,
                                );
                                p.text(
                                    card_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    tr!("+ New sheet\n(click or drag an image here)"),
                                    FontId::proportional(13.0),
                                    t.text_dim,
                                );
                                if card_resp.clicked() {
                                    self.exec(EngineCommand::AddPage {
                                        initial_image_id: None,
                                    });
                                }
                            } else {
                                let pi = page_idx;
                                let is_active_page = pi == active_page;
                                let (card_rect, card_resp) = ui
                                    .allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                {
                                    let p = ui.painter();
                                    p.rect_filled(
                                        card_rect,
                                        CornerRadius::same(6),
                                        t.dock.gamma_multiply(0.82),
                                    );
                                    let stroke = if is_active_page {
                                        Stroke::new(2.0_f32, t.accent)
                                    } else {
                                        Stroke::new(1.0_f32, t.separator)
                                    };
                                    p.rect_stroke(
                                        card_rect,
                                        CornerRadius::same(6),
                                        stroke,
                                        StrokeKind::Middle,
                                    );

                                    // Header label inside overview card
                                    let layout_lbl = self.session.doc.page_layout(pi).kind_label();
                                    p.text(
                                        card_rect.left_top() + Vec2::new(10.0, 6.0),
                                        egui::Align2::LEFT_TOP,
                                        tr!(
                                            "Sheet {page} · {layout}",
                                            page = pi + 1,
                                            layout = layout_lbl
                                        ),
                                        FontId::proportional(12.5),
                                        if is_active_page { t.accent } else { t.text },
                                    );
                                }

                                if let Some(solved) = self.cached_all_solved.get(pi).cloned() {
                                    let inner_area = Rect::from_min_max(
                                        Pos2::new(card_rect.min.x + 12.0, card_rect.min.y + 28.0),
                                        Pos2::new(card_rect.max.x - 12.0, card_rect.max.y - 10.0),
                                    );
                                    let pw_mm = solved.paper_size_mm.width_mm.max(10.0) as f32;
                                    let ph_mm = solved.paper_size_mm.height_mm.max(10.0) as f32;
                                    let scale = (inner_area.width() / pw_mm)
                                        .min(inner_area.height() / ph_mm);
                                    let sheet_rect = Rect::from_center_size(
                                        inner_area.center(),
                                        Vec2::new(pw_mm * scale, ph_mm * scale),
                                    );
                                    if let Some(tex) = self.page_thumb_textures.get(&pi) {
                                        ui.painter().image(
                                            tex.id(),
                                            sheet_rect,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        ui.painter().rect_filled(
                                            sheet_rect,
                                            CornerRadius::ZERO,
                                            Color32::WHITE,
                                        );
                                    }
                                    self.draw_interactive_sheet_slots(
                                        ui, pi, &solved, sheet_rect, scale,
                                    );
                                }

                                if card_resp.clicked() {
                                    self.exec(EngineCommand::SelectPage { page_index: pi });
                                    self.slot_selected = false;
                                }
                                if card_resp.double_clicked() {
                                    self.exec(EngineCommand::SelectPage { page_index: pi });
                                    self.exec(EngineCommand::SetCanvasViewMode(
                                        CanvasViewMode::SinglePage,
                                    ));
                                }
                                self.attach_page_context_menu(&card_resp, pi, total_pages);
                            }
                            page_idx += 1;
                        }
                    });
                    ui.add_space(16.0);
                }
            });
    }

    pub(crate) fn draw_sheet_rulers(
        &self,
        painter: &egui::Painter,
        sheet_rect: Rect,
        pw_mm: f32,
        ph_mm: f32,
        scale: f32,
    ) {
        if self.session.doc.show_rulers {
            let unit = self.session.doc.display_unit;
            draw_sheet_rulers(
                painter,
                &self.tokens,
                sheet_rect,
                (pw_mm, ph_mm),
                scale,
                unit,
            );
        }
    }
}
