//! Right settings panel: dock sections, presets and ink levels.

use crate::*;

mod color;

mod layout;
pub(crate) use layout::*;

mod printer;

mod output;
pub(crate) use output::*;

/// Paints the 8 resize handle squares around `r_scr` (`9×9 px`, expanding to `11×11 px` within the `14 px` catch radius).
pub(crate) fn truncate_combo_label(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        let mut s: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

impl LumaPrintApp {
    pub(crate) fn draw_right_settings_panel(&mut self, ctx: &Context) {
        let t = self.tokens;
        let has_right_pool = self.session.doc.filmstrip_position == FilmstripPosition::RightTabbed;
        let is_collapsed =
            !self.session.doc.show_settings_panel || self.session.doc.right_dock_collapsed;

        if is_collapsed {
            egui::SidePanel::right("right_dock_collapsed_strip")
                .exact_width(24.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(t.dock)
                        .inner_margin(egui::Margin::symmetric(2, 6))
                        .stroke(Stroke::NONE),
                )
                .show(ctx, |ui| {
                    let r = ui.max_rect();
                    ui.painter()
                        .vline(r.min.x, r.y_range(), Stroke::new(1.0_f32, t.separator));
                    let tooltip = if has_right_pool {
                        tr!("Expand right dock (print settings & image pool) (F10)")
                    } else {
                        tr!("Expand print settings (F10)")
                    };
                    ui.vertical_centered(|ui| {
                        if ui
                            .button(RichText::new("◀").size(11.0).strong())
                            .on_hover_text(tooltip)
                            .clicked()
                        {
                            self.session.doc.show_settings_panel = true;
                            self.session.doc.right_dock_collapsed = false;
                        }
                        ui.add_space(8.0);
                        ui.label(RichText::new("⚙").size(12.0).color(t.text_dim));
                        if has_right_pool {
                            ui.add_space(4.0);
                            ui.label(RichText::new("🖼").size(12.0).color(t.text_dim));
                        }
                    });
                });
            return;
        }

        let resp = egui::SidePanel::right("right_settings_panel")
            .default_width(430.0)
            .min_width(395.0)
            .max_width(470.0)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(t.dock)
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .stroke(Stroke::new(1.0_f32, t.separator)),
            )
            .show(ctx, |ui| {
                let right_panel_rect = ui.max_rect().expand2(Vec2::new(16.0, 10.0));

                // Dock Header Bar: Tabs (when Pool is docked right) or plain title + Collapse Button
                if has_right_pool {
                    let avail_w = ui.available_width();
                    let collapse_w = 22.0;
                    let tabs_max_w = (avail_w - collapse_w - 8.0).max(60.0);

                    let tab_row_resp = ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let settings_lbl = tr!("⚙ Settings");
                        let pool_lbl = tr!(
                            "🖼 Image pool ({count})",
                            count = self.session.doc.images.len()
                        );
                        let tab_w = measure_tab_width(ui, settings_lbl)
                            .max(measure_tab_width(ui, &pool_lbl))
                            .min((tabs_max_w * 0.5).floor());
                        let is_settings = self.right_dock_tab == RightDockTab::Settings;
                        let s_size = Vec2::new(tab_w, 28.0);
                        let (s_rect, s_resp) = ui.allocate_exact_size(s_size, Sense::click());
                        let s_resp = s_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let p = ui.painter();
                        let fill = if is_settings {
                            t.tab_active_fill()
                        } else if s_resp.hovered() {
                            t.tab_hover_fill()
                        } else {
                            t.tab_inactive_fill()
                        };
                        p.rect_filled(s_rect, CornerRadius::ZERO, fill);
                        p.text(
                            s_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            settings_lbl,
                            FontId::proportional(12.5),
                            if is_settings { t.text } else { t.text_dim },
                        );
                        if s_resp.clicked() {
                            self.right_dock_tab = RightDockTab::Settings;
                        }
                        s_resp.context_menu(|ui| {
                            self.draw_dock_placement_menu(ui);
                        });

                        if self.draggable_dock_tab(
                            ui,
                            DockDragItem::Pool,
                            pool_lbl,
                            self.right_dock_tab == RightDockTab::Pool,
                            tab_w,
                        ) {
                            self.right_dock_tab = RightDockTab::Pool;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_sized(
                                    [collapse_w, 28.0],
                                    egui::Button::new(RichText::new("▶").color(t.text_dim))
                                        .frame(false),
                                )
                                .on_hover_text(tr!("Collapse right dock to the edge (F10)"))
                                .clicked()
                            {
                                self.session.doc.right_dock_collapsed = true;
                            }
                        });
                    });

                    ui.painter().hline(
                        right_panel_rect.x_range(),
                        tab_row_resp.response.rect.max.y,
                        Stroke::new(1.0_f32, t.separator),
                    );
                    ui.add_space(6.0);
                } else {
                    self.right_dock_tab = RightDockTab::Settings;
                    ui.horizontal(|ui| {
                        let lbl_resp = ui.add(
                            egui::Label::new(
                                RichText::new(tr!("⚙ Print settings"))
                                    .strong()
                                    .color(t.text),
                            )
                            .sense(Sense::click()),
                        );
                        lbl_resp.context_menu(|ui| {
                            self.draw_dock_placement_menu(ui);
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("▶").color(t.text_dim))
                                        .frame(false),
                                )
                                .on_hover_text(tr!("Collapse right dock to the edge (F10)"))
                                .clicked()
                            {
                                self.session.doc.right_dock_collapsed = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                }

                if has_right_pool && self.right_dock_tab == RightDockTab::Pool {
                    self.draw_filmstrip_contents(ui, false);
                    return;
                }

                // Sticky Bottom Print & Export Footer inside the Right Dock
                egui::TopBottomPanel::bottom("right_dock_sticky_print_footer")
                    .resizable(false)
                    .frame(
                        egui::Frame::new()
                            .fill(t.dock)
                            .inner_margin(egui::Margin::symmetric(0, 8))
                            .stroke(Stroke::NONE),
                    )
                    .show_inside(ui, |ui| {
                        // Tab Header Bar: [ 🖨 Drucken | 💾 Export ] - equal width sized to widest tab (text + padding)
                        let avail_w = ui.available_width().max(160.0);
                        let print_lbl = tr!("🖨 Print");
                        let export_lbl = "💾 Export";
                        let tab_w = measure_tab_width(ui, print_lbl)
                            .max(measure_tab_width(ui, export_lbl))
                            .min((avail_w * 0.5).floor());
                        let footer_tab_row = ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if draw_footer_tab(
                                ui,
                                &t,
                                self.print_footer_tab == PrintFooterTab::Print,
                                print_lbl,
                                tab_w,
                            )
                            .clicked()
                            {
                                self.print_footer_tab = PrintFooterTab::Print;
                            }
                            if draw_footer_tab(
                                ui,
                                &t,
                                self.print_footer_tab == PrintFooterTab::Export,
                                export_lbl,
                                tab_w,
                            )
                            .clicked()
                            {
                                self.print_footer_tab = PrintFooterTab::Export;
                            }
                        });
                        ui.painter().hline(
                            right_panel_rect.x_range(),
                            footer_tab_row.response.rect.max.y,
                            Stroke::new(1.0_f32, t.separator),
                        );
                        ui.add_space(8.0);

                        match self.print_footer_tab {
                            PrintFooterTab::Print => {
                                self.draw_sticky_print_tab_contents(ui);
                            }
                            PrintFooterTab::Export => {
                                self.draw_sticky_export_tab_contents(ui);
                            }
                        }
                    });

                // Scrollable Settings Sections above the Sticky Footer
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width());
                        self.draw_dock_section(
                            ui,
                            "presets",
                            tr!("★ Presets"),
                            true,
                            true,
                            |app, ui| {
                                app.draw_presets_section(ui);
                            },
                        );

                        self.draw_dock_section(
                            ui,
                            "printer",
                            tr!("1. Printer settings"),
                            true,
                            true,
                            |app, ui| {
                                app.draw_printer_settings_section(ui);
                            },
                        );

                        let layout_title = tr!(
                            "2. Sheet layout (sheet {page}/{total})",
                            page = self.session.doc.active_page_index + 1,
                            total = self.session.doc.page_count()
                        );
                        self.draw_dock_section(
                            ui,
                            "layout",
                            &layout_title,
                            true,
                            true,
                            |app, ui| {
                                app.draw_layout_settings_section(ui);
                            },
                        );

                        self.draw_dock_section(
                            ui,
                            "color",
                            tr!("3. Color settings"),
                            true,
                            true,
                            |app, ui| {
                                app.draw_color_settings_section(ui);
                            },
                        );

                        self.draw_dock_section(
                            ui,
                            "ink",
                            tr!("4. Printer status & ink levels (IPP)"),
                            true,
                            false,
                            |app, ui| {
                                app.draw_ink_levels_section(ui);
                            },
                        );
                    });
            });

        if has_right_pool && self.right_dock_tab == RightDockTab::Pool {
            self.last_pool_rect = resp.response.rect;
        }
    }

    pub(crate) fn draw_dock_section(
        &mut self,
        ui: &mut Ui,
        id_salt: &'static str,
        title: &str,
        default_open: bool,
        with_separator: bool,
        add_body: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let t = self.tokens;
        ui.add_space(4.0);
        // Stable id, so the open state survives a language switch or a changing title.
        let mut header = egui::CollapsingHeader::new(RichText::new(title).strong().color(t.text))
            .id_salt(("dock_section", id_salt))
            .default_open(default_open);
        if let Some(open_list) = self.forced_dock_open {
            header = header.open(Some(open_list.contains(&id_salt)));
        }
        header.show_unindented(ui, |ui| {
            ui.add_space(8.0);
            add_body(self, ui);
        });
        if with_separator {
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
        } else {
            ui.add_space(6.0);
        }
    }

    pub(crate) fn draw_presets_section(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let current_lbl = self
            .session
            .doc
            .active_preset_name
            .clone()
            .unwrap_or_else(|| String::from(tr!("Current settings")));
        let presets = self.session.doc.user_backup.presets.clone();

        egui::Grid::new("grid_presets")
            .num_columns(2)
            .spacing([14.0, 10.0])
            .min_col_width(130.0)
            .show(ui, |ui| {
                ui.label(RichText::new(tr!("Load preset:")).color(t.text_dim));
                egui::ComboBox::from_id_salt("preset_selector")
                    .selected_text(truncate_combo_label(&current_lbl, 28))
                    .width(240.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for p in &presets {
                            let is_sel = self.session.doc.active_preset_name.as_deref()
                                == Some(p.name.as_str());
                            if ui.selectable_label(is_sel, &p.name).clicked() {
                                self.exec(EngineCommand::LoadPreset {
                                    name: p.name.clone(),
                                });
                            }
                        }
                    });
                ui.end_row();

                ui.label(RichText::new(tr!("Save as new:")).color(t.text_dim));
                ui.horizontal(|ui| {
                    let row_h = ui.spacing().interact_size.y;
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_preset_name)
                            .hint_text(tr!("Preset name"))
                            .desired_width(150.0)
                            .min_size(Vec2::new(0.0, row_h))
                            .vertical_align(egui::Align::Center)
                            .clip_text(true),
                    );
                    let name = self.new_preset_name.trim().to_string();
                    if ui
                        .add_enabled(!name.is_empty(), egui::Button::new(tr!("+ Save")))
                        .clicked()
                    {
                        self.exec(EngineCommand::SavePreset { name });
                        self.new_preset_name.clear();
                    }
                });
                ui.end_row();
            });
    }

    pub(crate) fn draw_ink_levels_section(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&self.session.printer_status.state_summary).color(t.text_dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr!("🔄 Refresh IPP")).clicked() {
                    self.session.refresh_printer_status(800);
                }
            });
        });
        ui.add_space(6.0);

        if self.session.printer_status.channels.is_empty() {
            ui.label(
                RichText::new(
                    tr!("No IPP ink levels loaded (query them from the selected printer with '🔄 Refresh IPP')."),
                )
                .small()
                .color(t.text_faint),
            );
            return;
        }

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 8.0);
            for ch in &self.session.printer_status.channels {
                ui.vertical(|ui| {
                    let (bar_rect, _) =
                        ui.allocate_exact_size(Vec2::new(26.0, 52.0), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(bar_rect, CornerRadius::same(3), t.field);
                    let fill_h = (f32::from(ch.level_percent) / 100.0) * (bar_rect.height() - 4.0);
                    let fill_rect = Rect::from_min_max(
                        Pos2::new(bar_rect.min.x + 2.0, bar_rect.max.y - 2.0 - fill_h),
                        Pos2::new(bar_rect.max.x - 2.0, bar_rect.max.y - 2.0),
                    );
                    p.rect_filled(
                        fill_rect,
                        CornerRadius::same(2),
                        Color32::from_rgb(ch.swatch_rgb.r, ch.swatch_rgb.g, ch.swatch_rgb.b),
                    );
                    p.rect_stroke(
                        bar_rect,
                        CornerRadius::same(3),
                        Stroke::new(1.0_f32, t.field_border),
                        StrokeKind::Middle,
                    );
                    ui.label(RichText::new(&ch.code).strong());
                    ui.label(
                        RichText::new(format!("{}%", ch.level_percent))
                            .small()
                            .color(t.text_faint),
                    );
                });
            }
        });
    }
}
