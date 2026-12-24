//! Template studio: grid/bento wizard (stage 1) and free slot editor (stage 2).

use crate::*;
pub use lumaprint_shell::studio::TemplateStudioState;

mod preview;

impl LumaPrintApp {
    pub(crate) fn studio_paper_and_printable_mm(
        &self,
        orientation: Orientation,
    ) -> (SizeMm, RectMm) {
        lumaprint_shell::studio::studio_paper_and_printable_mm(&self.session.doc, orientation)
    }

    pub(crate) fn open_current_template_in_free_studio(&mut self, tpl_spec: &TemplateLayoutSpec) {
        self.template_studio =
            lumaprint_shell::studio::studio_for_current_template(&self.session.doc, tpl_spec);
        self.show_template_builder_modal = true;
    }

    pub(crate) fn draw_template_studio_modal(&mut self, ctx: &Context) {
        let t = self.tokens;
        let mut save_and_close = false;
        let mut cancel_close = false;

        let (paper_size_mm, printable_rect_mm) =
            self.studio_paper_and_printable_mm(self.template_studio.orientation);

        let slot_count = if self.template_studio.is_free_mode {
            self.template_studio.free_slots_mm.len()
        } else {
            self.template_studio
                .compute_bento_slots_mm(paper_size_mm)
                .len()
        };

        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("lumaprint_template_studio_viewport"),
            egui::ViewportBuilder::default()
                .with_title(tr!(
                    "LumaPrint – template studio (bento wizard & free slot editor)"
                ))
                .with_inner_size([1160.0, 780.0])
                .with_min_inner_size([840.0, 540.0])
                .with_resizable(true),
            |vp_ctx, class| {
                if class == egui::ViewportClass::Embedded {
                    // Fallback when multi-viewport is unavailable (e.g. headless unit tests):
                    // Render inside a movable, freely resizable egui::Window
                    let mut open = self.show_template_builder_modal;
                    egui::Window::new(tr!("📐 Template studio – bento wizard & free slot editor"))
                        .id(egui::Id::new("template_studio_window"))
                        .order(egui::Order::Foreground)
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(true)
                        .default_size(Vec2::new(1080.0, 700.0))
                        .min_size(Vec2::new(820.0, 520.0))
                        .frame(
                            egui::Frame::window(&vp_ctx.style())
                                .fill(t.dock)
                                .stroke(Stroke::new(1.5_f32, t.accent.gamma_multiply(0.75)))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::same(10)),
                        )
                        .show(vp_ctx, |ui| {
                            self.draw_template_studio_contents(
                                ui,
                                paper_size_mm,
                                printable_rect_mm,
                                slot_count,
                                &mut save_and_close,
                                &mut cancel_close,
                            );
                        });
                    if !open {
                        cancel_close = true;
                    }
                } else {
                    // Dedicated, freely resizable native OS window (X11 / Wayland)
                    vp_ctx.options_mut(|opt| {
                        opt.zoom_with_keyboard = false;
                    });
                    if vp_ctx.input(|i| {
                        i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)
                    }) {
                        cancel_close = true;
                    }
                    egui::CentralPanel::default()
                        .frame(
                            egui::Frame::new()
                                .fill(t.dock)
                                .inner_margin(egui::Margin::same(10)),
                        )
                        .show(vp_ctx, |ui| {
                            self.draw_template_studio_contents(
                                ui,
                                paper_size_mm,
                                printable_rect_mm,
                                slot_count,
                                &mut save_and_close,
                                &mut cancel_close,
                            );
                        });
                }
            },
        );

        if save_and_close {
            let studio_ori = self.template_studio.orientation;
            let (paper_size_mm, printable_rect_mm) = self.studio_paper_and_printable_mm(studio_ori);
            let tpl = self
                .template_studio
                .build_layout_template(paper_size_mm, printable_rect_mm);
            self.exec(EngineCommand::SaveCustomTemplate(tpl));
            self.exec(EngineCommand::SetOrientation(studio_ori));
            self.show_template_builder_modal = false;
        } else if cancel_close {
            self.show_template_builder_modal = false;
        }
    }

    pub(crate) fn draw_template_studio_contents(
        &mut self,
        ui: &mut Ui,
        paper_size_mm: SizeMm,
        printable_rect_mm: RectMm,
        slot_count: usize,
        save_and_close: &mut bool,
        cancel_close: &mut bool,
    ) {
        let t = self.tokens;

        // Pin Top Header Bar first
        egui::TopBottomPanel::top("studio_modal_top_bar")
            .resizable(false)
            .exact_height(38.0)
            .frame(
                egui::Frame::new()
                    .fill(t.card)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .corner_radius(CornerRadius::same(5)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("Template name:")).color(t.text_dim));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.template_studio.name)
                            .desired_width(195.0),
                    );
                    ui.separator();
                    ui.label(RichText::new(tr!("Orientation:")).color(t.text_dim));
                    let prev_ori = self.template_studio.orientation;
                    ui.selectable_value(
                        &mut self.template_studio.orientation,
                        Orientation::Portrait,
                        tr!("Portrait"),
                    );
                    ui.selectable_value(
                        &mut self.template_studio.orientation,
                        Orientation::Landscape,
                        tr!("Landscape"),
                    );
                    if self.template_studio.orientation != prev_ori
                        && self.template_studio.is_free_mode
                    {
                        for r in &mut self.template_studio.free_slots_mm {
                            std::mem::swap(&mut r.x_mm, &mut r.y_mm);
                            std::mem::swap(&mut r.width_mm, &mut r.height_mm);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let badge = if !self.template_studio.is_free_mode {
                            RichText::new(tr!("● Step 1: grid & bento wizard"))
                                .color(t.accent)
                                .strong()
                        } else {
                            RichText::new(tr!("● Step 2: free slot editor (one-way)"))
                                .color(Color32::from_rgb(245, 175, 60))
                                .strong()
                        };
                        ui.label(badge);
                    });
                });
            });

        // Pin Bottom Action Bar second so it is ALWAYS visible and never pushed down!
        egui::TopBottomPanel::bottom("studio_modal_bottom_bar")
            .resizable(false)
            .exact_height(46.0)
            .frame(
                egui::Frame::new()
                    .fill(t.card)
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .corner_radius(CornerRadius::same(5)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr!(
                            "Paper size: {paper} ({width} × {height} mm)  ·  {count} active slots",
                            paper = self.session.doc.printer.paper_size_key,
                            width = format!("{:.1}", paper_size_mm.width_mm),
                            height = format!("{:.1}", paper_size_mm.height_mm),
                            count = slot_count
                        ))
                        .color(t.text_dim),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can_save =
                            !self.template_studio.name.trim().is_empty() && slot_count > 0;
                        if ui
                            .add_enabled(
                                can_save,
                                egui::Button::new(
                                    RichText::new(tr!("✓ Save template & apply to sheet"))
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(0, 122, 215))
                                .min_size(Vec2::new(260.0, 30.0)),
                            )
                            .clicked()
                        {
                            *save_and_close = true;
                        }
                        ui.add_space(6.0);
                        if ui
                            .add(egui::Button::new(tr!("Cancel")).min_size(Vec2::new(105.0, 30.0)))
                            .clicked()
                        {
                            *cancel_close = true;
                        }
                    });
                });
            });

        // Left Inspector Column with structured cards (resizable splitter)
        egui::SidePanel::left("studio_modal_left_inspector")
            .resizable(true)
            .default_width(370.0)
            .width_range(310.0..=520.0)
            .frame(
                egui::Frame::new()
                    .fill(t.dock)
                    .inner_margin(egui::Margin::symmetric(4, 6)),
            )
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("studio_left_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if !self.template_studio.is_free_mode {
                            self.draw_studio_stage1_controls(ui, paper_size_mm);
                        } else {
                            self.draw_studio_stage2_controls(ui, paper_size_mm);
                        }

                        ui.add_space(6.0);
                        card_frame(&t).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new(tr!("✂ Cut marks & caption"))
                                    .strong()
                                    .color(t.accent),
                            );
                            ui.add_space(4.0);
                            ui.checkbox(
                                &mut self.template_studio.cut_marks,
                                tr!("Corner cut marks around each slot"),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(tr!("Caption:")).color(t.text_dim));
                                egui::ComboBox::from_id_salt("studio_caption_combo")
                                    .selected_text(self.template_studio.caption_mode.label())
                                    .width(210.0)
                                    .show_ui(ui, |ui| {
                                        for cm in SlotCaptionMode::ALL {
                                            ui.selectable_value(
                                                &mut self.template_studio.caption_mode,
                                                cm,
                                                cm.label(),
                                            );
                                        }
                                    });
                            });
                        });
                    });
            });

        // Right Central Area: Large Interactive Sheet Preview
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(28, 31, 36))
                    .inner_margin(egui::Margin::same(6))
                    .corner_radius(CornerRadius::same(6)),
            )
            .show_inside(ui, |ui| {
                self.draw_template_studio_preview(ui, paper_size_mm, printable_rect_mm);
            });
    }

    pub(crate) fn draw_studio_stage1_controls(&mut self, ui: &mut Ui, paper_size_mm: SizeMm) {
        let t = self.tokens;

        // Card 1: Grid & Margins
        card_frame(&t).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(tr!("1. Base grid & margins (mm)"))
                    .strong()
                    .color(t.accent),
            );
            ui.add_space(4.0);

            let mut grid_changed = false;
            egui::Grid::new("studio_stage1_grid")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .min_col_width(105.0)
                .show(ui, |ui| {
                    ui.label(RichText::new(tr!("Rows × columns:")).color(t.text_dim));
                    ui.horizontal(|ui| {
                        grid_changed |= ui
                            .add(
                                locale_drag(&mut self.template_studio.rows)
                                    .range(1..=10)
                                    .prefix("Z: "),
                            )
                            .changed();
                        ui.label("×");
                        grid_changed |= ui
                            .add(
                                locale_drag(&mut self.template_studio.cols)
                                    .range(1..=10)
                                    .prefix("S: "),
                            )
                            .changed();
                    });
                    ui.end_row();

                    ui.label(RichText::new(tr!("Outer margins:")).color(t.text_dim));
                    ui.checkbox(
                        &mut self.template_studio.uniform_margins,
                        tr!("🔗 Link all 4 sides"),
                    );
                    ui.end_row();

                    let unit = self.session.doc.display_unit;
                    if self.template_studio.uniform_margins {
                        ui.label(RichText::new(tr!("Margin all round:")).color(t.text_dim));
                        let mut m = self.template_studio.margins_mm.top_mm;
                        if add_length_drag(ui, &mut m, 0.0..=80.0, 0.5, "", unit).changed() {
                            self.template_studio.margins_mm = MarginsMm::uniform(m);
                        }
                        ui.end_row();
                    } else {
                        ui.label(RichText::new(tr!("Top / bottom:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            add_length_drag(
                                ui,
                                &mut self.template_studio.margins_mm.top_mm,
                                0.0..=80.0,
                                0.5,
                                "",
                                unit,
                            );
                            ui.label("×");
                            add_length_drag(
                                ui,
                                &mut self.template_studio.margins_mm.bottom_mm,
                                0.0..=80.0,
                                0.5,
                                "",
                                unit,
                            );
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Left / right:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            add_length_drag(
                                ui,
                                &mut self.template_studio.margins_mm.left_mm,
                                0.0..=80.0,
                                0.5,
                                "",
                                unit,
                            );
                            ui.label("×");
                            add_length_drag(
                                ui,
                                &mut self.template_studio.margins_mm.right_mm,
                                0.0..=80.0,
                                0.5,
                                "",
                                unit,
                            );
                        });
                        ui.end_row();
                    }

                    ui.label(RichText::new(tr!("Gutter H / V:")).color(t.text_dim));
                    ui.horizontal(|ui| {
                        add_length_drag(
                            ui,
                            &mut self.template_studio.gap_h_mm,
                            0.0..=50.0,
                            0.5,
                            "H: ",
                            unit,
                        );
                        add_length_drag(
                            ui,
                            &mut self.template_studio.gap_v_mm,
                            0.0..=50.0,
                            0.5,
                            "V: ",
                            unit,
                        );
                    });
                    ui.end_row();
                });

            if grid_changed {
                self.template_studio.sanitize_grid_bounds();
            }
        });

        ui.add_space(6.0);

        // Card 2: Bento Cell Merge & Presets
        card_frame(&t).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(tr!("2. Merge cells (bento layout)"))
                    .strong()
                    .color(t.accent),
            );
            ui.label(
                RichText::new(tr!(
                    "Click cells in the sheet on the right, or drag across several cells:"
                ))
                .small()
                .color(t.text_faint),
            );
            ui.add_space(4.0);

            let can_merge = self
                .template_studio
                .selected_cells
                .is_some_and(|[r0, c0, r1, c1]| r1 > r0 || c1 > c0);
            let has_selection = self.template_studio.selected_cells.is_some();

            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(can_merge, egui::Button::new(tr!("⊞ Merge cells")))
                    .clicked()
                {
                    self.template_studio.merge_selected_cells();
                }
                if ui
                    .add_enabled(has_selection, egui::Button::new(tr!("⊟ Split")))
                    .clicked()
                {
                    self.template_studio.unmerge_selected_cells();
                }
                if ui
                    .add_enabled(
                        has_selection,
                        egui::Button::new(tr!("⬜ Cell empty / active")),
                    )
                    .clicked()
                {
                    self.template_studio.toggle_selected_cells_disabled();
                }
            });

            ui.add_space(4.0);
            ui.label(
                RichText::new(tr!("Quick templates:"))
                    .small()
                    .color(t.text_dim),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.small_button(tr!("Standard grid")).clicked() {
                    self.template_studio.merged_regions.clear();
                    self.template_studio.disabled_cells.clear();
                }
                if ui.small_button(tr!("1 large top + 3 below")).clicked() {
                    self.template_studio.rows = 3;
                    self.template_studio.cols = 3;
                    self.template_studio.merged_regions = vec![[0, 0, 1, 2]];
                    self.template_studio.disabled_cells.clear();
                    self.template_studio.selected_cells = Some([0, 0, 1, 2]);
                }
                if ui.small_button(tr!("1 large left + 2 right")).clicked() {
                    self.template_studio.rows = 2;
                    self.template_studio.cols = 3;
                    self.template_studio.merged_regions = vec![[0, 0, 1, 1]];
                    self.template_studio.disabled_cells.clear();
                    self.template_studio.selected_cells = Some([0, 0, 1, 1]);
                }
                if ui.small_button(tr!("Panorama + 2 below")).clicked() {
                    self.template_studio.rows = 2;
                    self.template_studio.cols = 2;
                    self.template_studio.merged_regions = vec![[0, 0, 0, 1]];
                    self.template_studio.disabled_cells.clear();
                    self.template_studio.selected_cells = Some([0, 0, 0, 1]);
                }
            });
        });

        ui.add_space(6.0);

        // Card 3: One-Way Switch to Stage 2
        card_frame(&t).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(tr!("3. Free slot editor (one-way)"))
                    .strong()
                    .color(Color32::from_rgb(245, 175, 60)),
            );
            ui.label(
                RichText::new(
                    tr!("For free mouse placement & exact millimeter sizes. You cannot go back to the grid afterwards."),
                )
                .small()
                .color(t.text_faint),
            );
            ui.add_space(4.0);
            if ui
                .button(
                    RichText::new(tr!("🔓 Switch to free mode (no way back)"))
                        .strong()
                        .color(Color32::from_rgb(255, 195, 85)),
                )
                .clicked()
            {
                self.template_studio.enter_free_mode(paper_size_mm);
            }
        });
    }

    pub(crate) fn draw_studio_stage2_controls(&mut self, ui: &mut Ui, paper_size_mm: SizeMm) {
        let t = self.tokens;

        // Card 1: Free Mode Stamps & Magnet Snap
        card_frame(&t).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                RichText::new(tr!("1. Add slots & snapping"))
                    .strong()
                    .color(Color32::from_rgb(245, 175, 60)),
            );
            ui.add_space(4.0);
            ui.checkbox(
                &mut self.template_studio.snap_enabled,
                tr!("🧲 Magnetic snapping (edges, center & slots)"),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr!("Fixed-size stamps:"))
                    .small()
                    .color(t.text_dim),
            );
            ui.horizontal_wrapped(|ui| {
                let stamps: &[(&str, f64, f64)] = &[
                    (tr!("+ Free slot"), 80.0, 80.0),
                    ("+ 9×13 cm", 89.0, 127.0),
                    ("+ 10×15 cm", 102.0, 152.0),
                    ("+ 13×18 cm", 127.0, 178.0),
                    ("+ 15×20 cm", 152.0, 203.0),
                    ("+ 20×30 cm", 203.0, 305.0),
                ];
                for &(lbl, w, h) in stamps {
                    if ui.small_button(lbl).clicked() {
                        let offset = (self.template_studio.free_slots_mm.len() as f64 * 6.0) % 40.0;
                        let w_clamped = w.min(paper_size_mm.width_mm - 10.0).max(15.0);
                        let h_clamped = h.min(paper_size_mm.height_mm - 10.0).max(15.0);
                        let x = ((paper_size_mm.width_mm - w_clamped) * 0.5 + offset)
                            .clamp(0.0, (paper_size_mm.width_mm - w_clamped).max(0.0));
                        let y = ((paper_size_mm.height_mm - h_clamped) * 0.5 + offset)
                            .clamp(0.0, (paper_size_mm.height_mm - h_clamped).max(0.0));
                        self.template_studio
                            .free_slots_mm
                            .push(RectMm::new(x, y, w_clamped, h_clamped));
                        self.template_studio.selected_free_slot =
                            Some(self.template_studio.free_slots_mm.len() - 1);
                    }
                }
            });
        });

        ui.add_space(6.0);

        // Card 2: Selected Slot Millimeter Inspector
        card_frame(&t).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(sel_idx) = self.template_studio.selected_free_slot
                && sel_idx < self.template_studio.free_slots_mm.len()
            {
                ui.label(
                    RichText::new(tr!("2. Slot #{slot} (manual size)", slot = sel_idx + 1))
                        .strong()
                        .color(t.accent),
                );
                ui.add_space(4.0);

                let mut slot = self.template_studio.free_slots_mm[sel_idx];
                let max_w = paper_size_mm.width_mm.max(20.0);
                let max_h = paper_size_mm.height_mm.max(20.0);

                let unit = self.session.doc.display_unit;
                egui::Grid::new("studio_stage2_inspector")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .min_col_width(105.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Position X / Y:").color(t.text_dim));
                        ui.horizontal(|ui| {
                            add_length_drag(
                                ui,
                                &mut slot.x_mm,
                                0.0..=(max_w - 10.0),
                                0.5,
                                "X: ",
                                unit,
                            );
                            add_length_drag(
                                ui,
                                &mut slot.y_mm,
                                0.0..=(max_h - 10.0),
                                0.5,
                                "Y: ",
                                unit,
                            );
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Width / height:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            add_length_drag(ui, &mut slot.width_mm, 10.0..=max_w, 0.5, "W: ", unit);
                            add_length_drag(
                                ui,
                                &mut slot.height_mm,
                                10.0..=max_h,
                                0.5,
                                "H: ",
                                unit,
                            );
                        });
                        ui.end_row();
                    });

                self.template_studio.free_slots_mm[sel_idx] = slot;

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button(tr!("🔄 Swap W ↔ H")).clicked() {
                        let s = &mut self.template_studio.free_slots_mm[sel_idx];
                        std::mem::swap(&mut s.width_mm, &mut s.height_mm);
                    }
                    if ui.small_button(tr!("↔ Center horiz.")).clicked() {
                        let s = &mut self.template_studio.free_slots_mm[sel_idx];
                        s.x_mm = ((paper_size_mm.width_mm - s.width_mm) * 0.5).max(0.0);
                    }
                    if ui.small_button(tr!("↕ Center vert.")).clicked() {
                        let s = &mut self.template_studio.free_slots_mm[sel_idx];
                        s.y_mm = ((paper_size_mm.height_mm - s.height_mm) * 0.5).max(0.0);
                    }
                    if ui.small_button(tr!("⧉ Duplicate")).clicked() {
                        let s = self.template_studio.free_slots_mm[sel_idx];
                        let dup = RectMm::new(
                            (s.x_mm + 8.0).min(paper_size_mm.width_mm - s.width_mm),
                            (s.y_mm + 8.0).min(paper_size_mm.height_mm - s.height_mm),
                            s.width_mm,
                            s.height_mm,
                        );
                        self.template_studio.free_slots_mm.push(dup);
                        self.template_studio.selected_free_slot =
                            Some(self.template_studio.free_slots_mm.len() - 1);
                    }
                    if ui
                        .add_enabled(
                            self.template_studio.free_slots_mm.len() > 1,
                            egui::Button::new(tr!("🗑 Delete")).small(),
                        )
                        .clicked()
                    {
                        self.template_studio.free_slots_mm.remove(sel_idx);
                        self.template_studio.selected_free_slot =
                            if self.template_studio.free_slots_mm.is_empty() {
                                None
                            } else {
                                Some(sel_idx.saturating_sub(1))
                            };
                    }
                });
            } else {
                ui.label(
                    RichText::new(tr!(
                        "Click a slot in the sheet on the right to edit its exact millimeter size."
                    ))
                    .small()
                    .color(t.text_faint),
                );
            }
        });
    }
}
