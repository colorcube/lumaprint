//! Docks: pool/filmstrip, page navigator, dock placement and drag & drop of dock tabs.

use crate::*;

impl LumaPrintApp {
    /// Dock placement and open state, as stored in the document and the app.
    pub(crate) fn dock_layout(&self) -> DockLayout {
        let d = &self.session.doc;
        DockLayout {
            pool: d.filmstrip_position,
            page_list: d.page_list_position,
            left_collapsed: d.left_dock_collapsed,
            bottom_collapsed: d.bottom_dock_collapsed,
            right_collapsed: !d.show_settings_panel || d.right_dock_collapsed,
            left_tab: self.left_dock_tab,
            bottom_tab: self.bottom_dock_tab,
            right_tab: self.right_dock_tab,
            last_visible_pool: self.last_visible_pool_position,
        }
    }

    pub(crate) fn set_dock_layout(&mut self, l: DockLayout) {
        let right_changed = l.right_collapsed != self.dock_layout().right_collapsed;
        let d = &mut self.session.doc;
        d.filmstrip_position = l.pool;
        d.page_list_position = l.page_list;
        d.left_dock_collapsed = l.left_collapsed;
        d.bottom_dock_collapsed = l.bottom_collapsed;
        if right_changed {
            d.right_dock_collapsed = l.right_collapsed;
            if !l.right_collapsed {
                d.show_settings_panel = true;
            }
        }
        self.left_dock_tab = l.left_tab;
        self.bottom_dock_tab = l.bottom_tab;
        self.right_dock_tab = l.right_tab;
        self.last_visible_pool_position = l.last_visible_pool;
    }

    /// Runs `f` on the dock layout and stores the result.
    pub(crate) fn with_dock_layout<R>(&mut self, f: impl FnOnce(&mut DockLayout) -> R) -> R {
        let mut layout = self.dock_layout();
        let result = f(&mut layout);
        self.set_dock_layout(layout);
        result
    }

    pub fn set_pool_position(&mut self, pos: FilmstripPosition) {
        self.with_dock_layout(|l| l.set_pool_position(pos));
    }

    pub fn set_page_list_position(&mut self, pos: PageListPosition) {
        self.with_dock_layout(|l| l.set_page_list_position(pos));
    }

    pub(crate) fn dock_geometry(&self, ctx: &Context) -> DockGeometry {
        DockGeometry {
            screen: ctx.screen_rect(),
            canvas: self.last_canvas_rect,
            pool: self.last_pool_rect,
        }
    }

    pub(crate) fn dock_info(&self) -> DockInfo {
        DockInfo {
            pool_count: self.session.doc.images.len(),
            page_count: self.session.doc.page_count(),
            image_drag_active: matches!(
                self.active_drag,
                Some(DragPayload::PoolImage(_) | DragPayload::PageSlot { .. })
            ),
        }
    }

    /// Takes over the pool area and a started dock-tab drag from a drawn dock.
    pub(crate) fn apply_dock_output(&mut self, ctx: &Context, out: DockOutput) {
        if let Some(rect) = out.pool_rect {
            self.last_pool_rect = rect;
        }
        if let Some(panel) = out.drag {
            let payload = DragPayload::DockPanel(panel);
            self.active_drag = Some(payload);
            egui::DragAndDrop::set_payload(ctx, payload);
        }
    }

    /// Contents of a dock: the pool or the sheet list.
    pub(crate) fn draw_dock_contents(&mut self, ui: &mut Ui, panel: DockPanel, side: DockSide) {
        match panel {
            DockPanel::Pool => self.draw_filmstrip_contents(ui, !side.is_vertical()),
            DockPanel::PageList => self.draw_page_navigator_strip(ui, side.is_vertical()),
        }
    }

    pub(crate) fn ensure_thumbnails(&mut self, ctx: &Context) {
        let valid_ids: Vec<u64> = self.session.doc.images.iter().map(|i| i.id).collect();
        self.thumbnail_textures
            .retain(|id, _| valid_ids.contains(id));

        for img_entry in &self.session.doc.images {
            if self.thumbnail_textures.contains_key(&img_entry.id) {
                continue;
            }
            if let Some((buf16, cs)) = self.session.image_buffers.get(&img_entry.id) {
                let thumb_img = build_thumbnail_color_image(
                    buf16,
                    *cs,
                    self.session.doc.color.resolved_display_space,
                    360,
                    270,
                );
                let tex = ctx.load_texture(
                    format!("thumb_{}", img_entry.id),
                    thumb_img,
                    TextureOptions::LINEAR,
                );
                self.thumbnail_textures.insert(img_entry.id, tex);
            }
        }
    }

    pub(crate) fn draw_left_dock(&mut self, ctx: &Context) {
        let t = self.tokens;
        let info = self.dock_info();
        let mut layout = self.dock_layout();
        let out = left_dock(ctx, &t, &mut layout, &info, |ui, panel, side| {
            self.draw_dock_contents(ui, panel, side);
        });
        self.set_dock_layout(layout);
        self.apply_dock_output(ctx, out);
    }

    /// Bottom dock across the full width (`in_canvas: None`) or inside the canvas area.
    pub(crate) fn draw_bottom_dock_panel(&mut self, ctx: &Context, in_canvas: Option<&mut Ui>) {
        let t = self.tokens;
        let info = self.dock_info();
        let mut layout = self.dock_layout();
        let out = bottom_dock(ctx, in_canvas, &t, &mut layout, &info, |ui, panel, side| {
            self.draw_dock_contents(ui, panel, side);
        });
        self.set_dock_layout(layout);
        self.apply_dock_output(ctx, out);
    }

    pub(crate) fn draw_filmstrip_contents(&mut self, ui: &mut Ui, is_horizontal: bool) {
        let doc = &self.session.doc;
        let entries: Vec<PoolEntry> = doc
            .images
            .iter()
            .enumerate()
            .map(|(idx, img)| {
                let (usage_count, usage_pages) = doc.image_usage_summary(img.id);
                PoolEntry {
                    id: img.id,
                    name: img.display_name.clone(),
                    detail: tr!(
                        "{width}×{height} · {bits}-bit",
                        width = img.meta.width,
                        height = img.meta.height,
                        bits = img.meta.bit_depth_per_channel
                    ),
                    pixel_size: (img.meta.width, img.meta.height),
                    texture: self.thumbnail_textures.get(&img.id).map(|t| t.id()),
                    usage_count,
                    usage_pages,
                    selected: idx == doc.active_image_index,
                }
            })
            .collect();
        let dragging_slot_image = matches!(
            self.active_drag
                .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p)),
            Some(DragPayload::PageSlot { .. })
        );
        let pointer_in_pool = ui.ctx().input(|i| {
            i.pointer
                .hover_pos()
                .or(self.last_drag_pos)
                .is_some_and(|p| self.prev_pool_rect.contains(p))
        });
        let cfg = PoolConfig {
            horizontal: is_horizontal,
            add_hover: tr!(
                "Choose images or folders to add to the image pool (or drag and drop them here)"
            )
            .to_owned(),
            distribute_hover: tr!(
                "Automatically distributes pool images onto free slots and adds new sheets when needed"
            )
            .to_owned(),
            item_hover: tr!(
                "Drag onto the sheet or a slot (double-click to place, right-click for actions)"
            )
            .to_owned(),
            put_on_active: tr!(
                "📥 Put on sheet {page} · slot {slot}",
                page = doc.active_page_index + 1,
                slot = doc.active_slot_index + 1
            ),
            put_on_new_page: Some(tr!("📄 Put on a new sheet").to_owned()),
            crop: true,
            drop_back_highlight: dragging_slot_image && pointer_in_pool,
        };
        let t = self.tokens;
        let mut unplaced_only = self.session.doc.pool_filter_unassigned_only;
        let out = image_pool(ui, &t, &entries, &mut unplaced_only, &cfg);
        self.session.doc.pool_filter_unassigned_only = unplaced_only;

        let index_of = |doc: &PrintJobDocument, id: u64| doc.images.iter().position(|i| i.id == id);
        let active_page = self.session.doc.active_page_index;
        let active_slot = self.session.doc.active_slot_index;
        for action in out.actions {
            match action {
                PoolAction::Add => self.open_native_add_picker(),
                PoolAction::AutoDistribute => self.exec(EngineCommand::AutoDistributePoolImages {
                    only_unassigned: true,
                }),
                PoolAction::Select(id) => {
                    if let Some(index) = index_of(&self.session.doc, id) {
                        self.exec(EngineCommand::SelectActiveImage { index });
                        self.pool_selected = true;
                        self.slot_selected = false;
                    }
                }
                PoolAction::Place(image_id) => self.exec(EngineCommand::PlacePoolImageOnSheet {
                    image_id,
                    page_index: active_page,
                    slot_index: None,
                }),
                PoolAction::Dragging(id) => {
                    let payload = DragPayload::PoolImage(id);
                    self.active_drag = Some(payload);
                    egui::DragAndDrop::set_payload(ui.ctx(), payload);
                }
                PoolAction::PutOnActiveSlot(image_id) => {
                    self.exec(EngineCommand::AssignImageToPageSlot {
                        page_index: active_page,
                        slot_index: active_slot,
                        image_id: Some(image_id),
                    });
                }
                PoolAction::PutOnNewPage(image_id) => self.exec(EngineCommand::AddPage {
                    initial_image_id: Some(image_id),
                }),
                PoolAction::Crop(id) => {
                    if let Some(index) = index_of(&self.session.doc, id) {
                        self.exec(EngineCommand::SelectActiveImage { index });
                        self.show_crop_modal = true;
                    }
                }
                PoolAction::Rotate(id, quarter_turns) => {
                    self.rotate_image_by(id, i32::from(quarter_turns) * 90);
                }
                PoolAction::FlipHorizontal(id) => self.toggle_flip_horizontal(id),
                PoolAction::FlipVertical(id) => self.toggle_flip_vertical(id),
                PoolAction::Remove(image_id) => {
                    self.exec(EngineCommand::RemoveImage { image_id });
                }
            }
        }
    }

    pub(crate) fn draw_page_navigator_strip(&mut self, ui: &mut Ui, vertical: bool) {
        let mut pending_cmd: Option<EngineCommand> = None;

        if vertical {
            let card_w = (ui.available_width() - 10.0).clamp(110.0, 210.0);
            let card_size = Vec2::new(card_w, 96.0);
            egui::ScrollArea::vertical()
                .drag_to_scroll(false)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        self.paint_and_interact_page_cards(ui, card_size, &mut pending_cmd);
                    });
                });
        } else {
            let card_size = Vec2::new(98.0, 76.0);
            egui::ScrollArea::horizontal()
                .drag_to_scroll(false)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        self.paint_and_interact_page_cards(ui, card_size, &mut pending_cmd);
                    });
                });
        }

        if let Some(cmd) = pending_cmd {
            self.exec(cmd);
        }
    }

    pub(crate) fn paint_and_interact_page_cards(
        &mut self,
        ui: &mut Ui,
        card_size: Vec2,
        pending_cmd: &mut Option<EngineCommand>,
    ) {
        let t = self.tokens;
        let total_pages = self.session.doc.page_count();
        let active_page = self.session.doc.active_page_index;

        for pi in 0..total_pages {
            let is_active = pi == active_page;
            let (card_rect, card_resp) = ui.allocate_exact_size(card_size, Sense::click_and_drag());
            self.last_nav_card_rects.push((pi, card_rect));

            let p = ui.painter();
            let bg = if is_active {
                t.accent.gamma_multiply(0.22)
            } else if card_resp.hovered() {
                t.hover
            } else {
                t.field
            };
            p.rect_filled(card_rect, CornerRadius::same(4), bg);
            let border = if is_active {
                Stroke::new(2.0_f32, t.accent)
            } else {
                Stroke::new(1.0_f32, t.field_border)
            };
            p.rect_stroke(card_rect, CornerRadius::same(4), border, StrokeKind::Middle);

            // Miniature rendered page thumbnail inside navigator card
            let thumb_box = Rect::from_min_max(
                Pos2::new(card_rect.min.x + 8.0, card_rect.min.y + 5.0),
                Pos2::new(card_rect.max.x - 8.0, card_rect.max.y - 20.0),
            );
            if let Some(tex) = self.page_thumb_textures.get(&pi) {
                let sz = tex.size_vec2().max(Vec2::splat(1.0));
                let sc = (thumb_box.width() / sz.x).min(thumb_box.height() / sz.y);
                let r = Rect::from_center_size(thumb_box.center(), sz * sc);
                p.image(
                    tex.id(),
                    r,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                p.rect_stroke(
                    r,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, t.field_border),
                    StrokeKind::Middle,
                );
            } else {
                p.rect_filled(thumb_box, CornerRadius::ZERO, Color32::WHITE);
            }

            let assigned_cnt = self
                .session
                .doc
                .page_slots(pi)
                .iter()
                .filter(|s| s.is_some())
                .count();
            let total_slots = self.session.doc.page_slots(pi).len().max(1);
            p.text(
                Pos2::new(card_rect.center().x, card_rect.max.y - 9.0),
                egui::Align2::CENTER_CENTER,
                tr!(
                    "Sheet {page} ({assigned}/{total})",
                    page = pi + 1,
                    assigned = assigned_cnt,
                    total = total_slots
                ),
                FontId::proportional(10.5),
                if is_active { t.accent } else { t.text },
            );

            if card_resp.clicked() {
                *pending_cmd = Some(EngineCommand::SelectPage { page_index: pi });
            }
            if card_resp.drag_started() || card_resp.dragged() {
                let payload = DragPayload::ReorderPage(pi);
                self.active_drag = Some(payload);
                egui::DragAndDrop::set_payload(ui.ctx(), payload);
            }

            // Highlight on hover during drag
            if let Some(payload) = self
                .active_drag
                .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p))
            {
                let hovered = ui.ctx().input(|i| {
                    i.pointer
                        .hover_pos()
                        .or(self.last_drag_pos)
                        .is_some_and(|pos| card_rect.contains(pos))
                });
                if hovered {
                    match payload {
                        DragPayload::PoolImage(_) => {
                            ui.painter().rect_stroke(
                                card_rect,
                                CornerRadius::same(4),
                                Stroke::new(2.0_f32, t.accent),
                                StrokeKind::Middle,
                            );
                        }
                        DragPayload::ReorderPage(from_idx) if from_idx != pi => {
                            ui.painter().rect_stroke(
                                card_rect,
                                CornerRadius::same(4),
                                Stroke::new(2.0_f32, Color32::from_rgb(80, 210, 130)),
                                StrokeKind::Middle,
                            );
                        }
                        _ => {}
                    }
                }
            }

            self.attach_page_context_menu(&card_resp, pi, total_pages);
        }

        // "+ Neuer Bogen" tile at the end of the strip
        let (add_rect, add_resp) = ui.allocate_exact_size(card_size, Sense::click());
        self.last_nav_add_rect = Some(add_rect);
        let p = ui.painter();
        p.rect_filled(add_rect, CornerRadius::same(4), t.field.gamma_multiply(0.6));
        draw_dashed_rect(
            p,
            add_rect.shrink(3.0),
            Stroke::new(1.2_f32, t.field_border),
            6.0,
            4.0,
        );
        p.text(
            add_rect.center(),
            egui::Align2::CENTER_CENTER,
            tr!("+ New\nsheet"),
            FontId::proportional(11.5),
            t.text_dim,
        );
        if add_resp
            .on_hover_text(tr!(
                "Add an empty sheet (or drag an image from the pool here)"
            ))
            .clicked()
        {
            *pending_cmd = Some(EngineCommand::AddPage {
                initial_image_id: None,
            });
        }
        if let Some(DragPayload::PoolImage(_)) = self
            .active_drag
            .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p))
        {
            let hovered = ui.ctx().input(|i| {
                i.pointer
                    .hover_pos()
                    .or(self.last_drag_pos)
                    .is_some_and(|pos| add_rect.contains(pos))
            });
            if hovered {
                ui.painter().rect_stroke(
                    add_rect,
                    CornerRadius::same(4),
                    Stroke::new(2.0_f32, t.accent),
                    StrokeKind::Middle,
                );
            }
        }
    }

    pub(crate) fn attach_page_context_menu(
        &mut self,
        resp: &egui::Response,
        page_index: usize,
        total_pages: usize,
    ) {
        resp.context_menu(|ui| {
            ui.label(RichText::new(tr!("Sheet {page}", page = page_index + 1)).strong());
            ui.separator();
            if ui
                .add_enabled(page_index > 0, egui::Button::new(tr!("◀ Move left")))
                .clicked()
            {
                self.exec(EngineCommand::MovePage {
                    from_index: page_index,
                    to_index: page_index - 1,
                });
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    page_index + 1 < total_pages,
                    egui::Button::new(tr!("▶ Move right")),
                )
                .clicked()
            {
                self.exec(EngineCommand::MovePage {
                    from_index: page_index,
                    to_index: page_index + 1,
                });
                ui.close_menu();
            }
            ui.separator();
            if ui.button(tr!("⧉ Duplicate sheet")).clicked() {
                self.exec(EngineCommand::DuplicatePage { page_index });
                ui.close_menu();
            }
            if ui.button(tr!("🧹 Clear all slots")).clicked() {
                self.exec(EngineCommand::ClearPageSlots { page_index });
                ui.close_menu();
            }
            if ui
                .button(tr!("🗑 Remove sheet (images stay in the pool)"))
                .clicked()
            {
                self.exec(EngineCommand::RemovePage { page_index });
                ui.close_menu();
            }
        });
    }
}
