//! Keyboard shortcuts, image actions and finishing drags between docks and canvas.

use crate::*;

impl LumaPrintApp {
    pub(crate) fn handle_keyboard_shortcuts(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let mut zoom_delta: f32 = 0.0;
        let mut zoom_reset = false;
        let mut do_undo = false;
        let mut do_redo = false;
        let mut toggle_bottom = false;
        let mut toggle_pool = false;
        let mut toggle_settings = false;
        let mut toggle_slot_guides = false;
        let mut toggle_rulers = false;
        let mut set_view_mode: Option<CanvasViewMode> = None;
        let mut toggle_softproof = false;
        let mut toggle_paper_white = false;
        let mut toggle_gamut_warning = false;
        let mut delete_pressed = false;
        let mut open_help = false;
        let mut quit = false;
        // File and sheet shortcuts like the KDE shell.
        let mut add_images = false;
        let mut print = false;
        let mut export = false;
        let mut new_sheet = false;
        let mut pasted_paths: Vec<std::path::PathBuf> = Vec::new();

        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Paste(text) = ev {
                    for line in text.lines() {
                        if let Some(p) = parse_dropped_or_pasted_path(line)
                            && p.exists()
                        {
                            pasted_paths.push(p);
                        }
                    }
                }
            }

            // Function-key dock toggles (F1 = User Guide, F8 = Bottom Dock, F9 = Left Dock / Pool, F10 = Right Setup Dock)
            if !i.modifiers.any() {
                if i.key_pressed(egui::Key::F1) {
                    open_help = true;
                }
                if i.key_pressed(egui::Key::Delete) {
                    delete_pressed = true;
                }
                if i.key_pressed(egui::Key::F8) {
                    toggle_bottom = true;
                }
                if i.key_pressed(egui::Key::F9) {
                    toggle_pool = true;
                }
                if i.key_pressed(egui::Key::F10) {
                    toggle_settings = true;
                }
            }

            let cmd = i.modifiers.command || i.modifiers.ctrl;
            if !cmd {
                return;
            }
            if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                zoom_delta += 0.15;
            }
            if i.key_pressed(egui::Key::Minus) {
                zoom_delta -= 0.15;
            }
            if i.key_pressed(egui::Key::Num0) {
                zoom_reset = true;
            }
            for ev in &i.events {
                if let egui::Event::Text(txt) = ev {
                    if txt == "+" || txt == "=" {
                        zoom_delta = 0.15;
                    } else if txt == "-" {
                        zoom_delta = -0.15;
                    }
                }
            }

            // View Mode shortcuts (KDE Gwenview / digiKam / Dolphin convention: Ctrl+1 / Ctrl+2)
            if !i.modifiers.shift && i.key_pressed(egui::Key::Num1) {
                set_view_mode = Some(CanvasViewMode::SinglePage);
            }
            if !i.modifiers.shift && i.key_pressed(egui::Key::Num2) {
                set_view_mode = Some(CanvasViewMode::AllPagesOverview);
            }

            // Guides & Rulers (KDE Krita / Calligra / Inkscape convention: Ctrl+G = Guides, Ctrl+R = Rulers)
            if !i.modifiers.shift && i.key_pressed(egui::Key::G) {
                toggle_slot_guides = true;
            }
            if !i.modifiers.shift && i.key_pressed(egui::Key::R) {
                toggle_rulers = true;
            }

            // Softproof & Gamut Warning (Krita convention: Ctrl+Shift+S / Ctrl+Shift+W / Ctrl+Shift+G)
            if i.modifiers.shift && i.key_pressed(egui::Key::S) {
                toggle_softproof = true;
            }
            if i.modifiers.shift && i.key_pressed(egui::Key::W) {
                toggle_paper_white = true;
            }
            if i.modifiers.shift && i.key_pressed(egui::Key::G) {
                toggle_gamut_warning = true;
            }

            if i.key_pressed(egui::Key::Z) {
                if i.modifiers.shift {
                    do_redo = true;
                } else {
                    do_undo = true;
                }
            }
            if i.key_pressed(egui::Key::Y) {
                do_redo = true;
            }
            if !i.modifiers.shift && i.key_pressed(egui::Key::Q) {
                quit = true;
            }
            if !i.modifiers.shift {
                add_images |= i.key_pressed(egui::Key::O);
                print |= i.key_pressed(egui::Key::P);
                export |= i.key_pressed(egui::Key::E);
                new_sheet |= i.key_pressed(egui::Key::N);
            }
        });

        if add_images {
            self.open_native_add_picker();
        }
        if (print || export) && !self.jobs.output_running() {
            if print {
                self.start_print_job();
            } else {
                self.open_native_export_picker();
            }
        }
        if new_sheet {
            self.exec(EngineCommand::AddPage {
                initial_image_id: None,
            });
        }

        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        if !pasted_paths.is_empty() {
            let pos = ctx
                .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
                .or(self.last_drag_pos);
            self.process_os_dropped_paths(pasted_paths, pos);
        }

        if open_help {
            self.open_user_guide();
        }
        if delete_pressed {
            self.delete_selected_image();
        }
        if let Some(vm) = set_view_mode {
            self.exec(EngineCommand::SetCanvasViewMode(vm));
        }
        if toggle_bottom {
            self.with_dock_layout(DockLayout::toggle_bottom);
        }
        if toggle_pool {
            self.with_dock_layout(DockLayout::toggle_left);
        }
        if toggle_settings {
            self.session.doc.show_settings_panel = !self.session.doc.show_settings_panel;
            self.session.doc.right_dock_collapsed = !self.session.doc.show_settings_panel;
        }
        if toggle_slot_guides {
            self.session.doc.show_slot_guides = !self.session.doc.show_slot_guides;
        }
        if toggle_rulers {
            self.session.doc.show_rulers = !self.session.doc.show_rulers;
        }
        if toggle_softproof || toggle_paper_white || toggle_gamut_warning {
            let mut sp = self.session.doc.color.softproof;
            if toggle_softproof {
                sp.enabled = !sp.enabled;
            }
            if toggle_paper_white && sp.enabled {
                sp.simulate_paper_white = !sp.simulate_paper_white;
            }
            if toggle_gamut_warning {
                sp.gamut_warning = !sp.gamut_warning;
            }
            self.exec(EngineCommand::SetSoftproof(sp));
        }

        if self.session.doc.canvas_view_mode == CanvasViewMode::AllPagesOverview {
            if zoom_reset {
                self.overview_zoom = 1.0;
            } else if zoom_delta.abs() > 0.001 {
                self.overview_zoom = (self.overview_zoom + zoom_delta).clamp(0.4, 2.5);
            }
        } else if zoom_reset {
            self.view.fit();
        } else if zoom_delta > 0.001 {
            self.view.zoom_in();
        } else if zoom_delta < -0.001 {
            self.view.zoom_out();
        }
        if do_undo && self.session.can_undo() {
            self.exec(EngineCommand::Undo);
        } else if do_redo && self.session.can_redo() {
            self.exec(EngineCommand::Redo);
        }
    }

    /// Delete key: removes the image from the selected slot (it stays in the pool), or, if the
    /// last click selected a pool image, removes that image from the pool. Both can be undone.
    pub(crate) fn delete_selected_image(&mut self) {
        let doc = &self.session.doc;
        let slot = doc.active_slot_index;
        if self.slot_selected && doc.slot_assignments.get(slot).copied().flatten().is_some() {
            let page_index = doc.active_page_index;
            self.exec(EngineCommand::AssignImageToPageSlot {
                page_index,
                slot_index: slot,
                image_id: None,
            });
        } else if self.pool_selected
            && let Some(image_id) = doc.images.get(doc.active_image_index).map(|i| i.id)
        {
            self.exec(EngineCommand::RemoveImage { image_id });
            self.pool_selected = false;
        }
    }

    pub(crate) fn rotate_image_by(&mut self, image_id: u64, delta_deg: i32) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.rotation_deg = (i32::from(crop.rotation_deg) + delta_deg).rem_euclid(360) as u16;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    pub(crate) fn toggle_flip_horizontal(&mut self, image_id: u64) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.flip_horizontal = !crop.flip_horizontal;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    pub(crate) fn toggle_flip_vertical(&mut self, image_id: u64) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.flip_vertical = !crop.flip_vertical;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    /// Position of a fitted image that does not fill its slot.
    pub(crate) fn set_image_align(&mut self, image_id: u64, align: FrameAlign) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.align = align;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    pub(crate) fn set_image_fit_mode(&mut self, image_id: u64, fill_slot: bool) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.fill_slot = fill_slot;
            crop.slot_zoom = 1.0;
            crop.pan_x = 0.0;
            crop.pan_y = 0.0;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    pub(crate) fn finish_active_drag_if_released(&mut self, ctx: &Context) {
        let Some(payload) = self
            .active_drag
            .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ctx).map(|p| *p))
        else {
            return;
        };
        let released = ctx.input(|i| i.pointer.any_released() || !i.pointer.any_down());
        if !released {
            return;
        }
        self.active_drag = None;
        let _ = egui::DragAndDrop::take_payload::<DragPayload>(ctx);

        let Some(drop_pos) = ctx
            .input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()))
            .or(self.last_drag_pos)
        else {
            return;
        };

        // 0. Check if a Dock header/tab was dragged onto a Dock Drop Zone (KDE / IDEA style)
        if let DragPayload::DockPanel(item) = payload {
            let geometry = self.dock_geometry(ctx);
            self.with_dock_layout(|l| l.drop_at(&geometry, item, drop_pos));
            return;
        }

        // 1. Check if dropped directly onto a specific sheet slot
        if let Some(&(pi, si, _)) = self
            .last_slot_screen_rects
            .iter()
            .find(|(_, _, r)| r.contains(drop_pos))
        {
            match payload {
                DragPayload::PoolImage(img_id) => {
                    let is_sammel = matches!(
                        self.session.doc.page_layout(pi),
                        LayoutMode::FreeComposer(_)
                    );
                    let alt_held = ctx.input(|i| i.modifiers.alt);
                    if is_sammel && !alt_held {
                        self.exec(EngineCommand::PlacePoolImageOnSheet {
                            image_id: img_id,
                            page_index: pi,
                            slot_index: None,
                        });
                    } else {
                        self.exec(EngineCommand::AssignImageToPageSlot {
                            page_index: pi,
                            slot_index: si,
                            image_id: Some(img_id),
                        });
                    }
                    return;
                }
                DragPayload::PageSlot {
                    page_index: src_p,
                    slot_index: src_s,
                    ..
                } if (src_p, src_s) != (pi, si) => {
                    self.exec(EngineCommand::SwapPageSlots {
                        page_a: src_p,
                        slot_a: src_s,
                        page_b: pi,
                        slot_b: si,
                    });
                    return;
                }
                _ => {}
            }
        }

        // 2. Check if dropped onto the "+ Neuer Bogen" card in the Page Navigator
        if self.last_nav_add_rect.is_some_and(|r| r.contains(drop_pos))
            && let DragPayload::PoolImage(img_id) = payload
        {
            self.exec(EngineCommand::AddPage {
                initial_image_id: Some(img_id),
            });
            return;
        }

        // 3. Check if dropped onto a Page Navigator card
        if let Some(&(pi, _)) = self
            .last_nav_card_rects
            .iter()
            .find(|(_, r)| r.contains(drop_pos))
        {
            match payload {
                DragPayload::PoolImage(img_id) => {
                    self.exec(EngineCommand::PlacePoolImageOnSheet {
                        image_id: img_id,
                        page_index: pi,
                        slot_index: None,
                    });
                    return;
                }
                DragPayload::ReorderPage(from_idx) if from_idx != pi => {
                    self.exec(EngineCommand::MovePage {
                        from_index: from_idx,
                        to_index: pi,
                    });
                    return;
                }
                _ => {}
            }
        }

        // 4. Check if a placed slot image was dragged back into the Pool to unassign it
        if self.last_pool_rect.contains(drop_pos)
            && let DragPayload::PageSlot {
                page_index,
                slot_index,
                ..
            } = payload
        {
            self.exec(EngineCommand::AssignImageToPageSlot {
                page_index,
                slot_index,
                image_id: None,
            });
            return;
        }

        // 5. Check if a Pool image was dropped anywhere in the central Bogen / Canvas area
        if self.last_canvas_rect.contains(drop_pos)
            && let DragPayload::PoolImage(img_id) = payload
        {
            let active_page = self.session.doc.active_page_index;
            self.exec(EngineCommand::PlacePoolImageOnSheet {
                image_id: img_id,
                page_index: active_page,
                slot_index: None,
            });
        }
    }

    pub(crate) fn draw_drag_tooltip(&self, ctx: &Context) {
        let os_hovered_count = ctx.input(|i| {
            i.raw
                .hovered_files
                .iter()
                .filter(|hf| hf.path.as_deref().is_some_and(is_supported_drop_path))
                .count()
        });
        if os_hovered_count > 0 {
            egui::Area::new(egui::Id::new("lumaprint_os_dnd_banner"))
                .order(egui::Order::Tooltip)
                .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 56.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(self.tokens.chrome)
                        .stroke(Stroke::new(2.0_f32, self.tokens.accent))
                        .inner_margin(egui::Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(tr!(
                                    "Drop {count} file(s): on the image pool at the left, or directly onto the sheet to place them",
                                    count = os_hovered_count
                                ))
                                .strong()
                                .color(self.tokens.text),
                            );
                        });
                });
        }

        let Some(payload) = self
            .active_drag
            .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ctx).map(|p| *p))
        else {
            return;
        };
        let Some(pos) = ctx
            .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
            .or(self.last_drag_pos)
        else {
            return;
        };
        if let DragPayload::DockPanel(item) = payload {
            let t = self.tokens;
            let geometry = self.dock_geometry(ctx);
            self.dock_layout()
                .draw_drop_zones(ctx, &t, &geometry, item, pos);
            return;
        }
        let label = match payload {
            DragPayload::PoolImage(id) => {
                let name = self
                    .session
                    .doc
                    .images
                    .iter()
                    .find(|i| i.id == id)
                    .map(|i| i.display_name.as_str())
                    .unwrap_or(tr!("Image"));
                tr!("{name} → drag onto the sheet or a slot", name = name)
            }
            DragPayload::PageSlot {
                page_index,
                slot_index,
                ..
            } => tr!(
                "Sheet {page} · slot {slot} (drag onto another slot or back into the pool)",
                page = page_index + 1,
                slot = slot_index + 1
            ),
            DragPayload::ReorderPage(pi) => tr!("Move sheet {page}", page = pi + 1),
            DragPayload::DockPanel(_) => String::new(),
        };
        egui::Area::new(egui::Id::new("lumaprint_dnd_floating_badge"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos + Vec2::new(14.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(self.tokens.chrome)
                    .stroke(Stroke::new(1.5_f32, self.tokens.accent))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(RichText::new(label).strong().color(self.tokens.text));
                    });
            });
    }
}
