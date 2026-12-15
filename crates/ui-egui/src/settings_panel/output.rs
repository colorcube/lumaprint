//! Print and export tabs, buttons and print job feedback.

use crate::*;

/// Measures the natural width of a tab label (`Text + horizontal padding`) so tabs
/// are sized to their content, and 2 adjacent tabs can share the width of the wider tab.
pub(crate) fn measure_tab_width(ui: &Ui, label: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(12.5),
        Color32::WHITE,
    );
    (galley.size().x + 28.0).ceil().max(64.0)
}

/// Paints a clean rectangular tab header (`[ 🖨 Drucken | 💾 Export ]`) sitting on the continuous bottom line.
pub(crate) fn draw_footer_tab(
    ui: &mut Ui,
    tokens: &Tokens,
    active: bool,
    label: &str,
    width: f32,
) -> egui::Response {
    let size = Vec2::new(width.max(50.0), 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let p = ui.painter();
    let fill = if active {
        tokens.tab_active_fill()
    } else if resp.hovered() {
        tokens.tab_hover_fill()
    } else {
        tokens.tab_inactive_fill()
    };
    p.rect_filled(rect, CornerRadius::ZERO, fill);

    let fg = if active { tokens.text } else { tokens.text_dim };

    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.5),
        fg,
    );

    resp
}

/// Paints the primary `"Drucken"` action button with a crisp vector printer icon and
/// vertically centered label so there is no emoji font baseline shift.
pub(crate) fn draw_print_button(
    ui: &mut Ui,
    tokens: &Tokens,
    width: f32,
    is_sending: bool,
) -> egui::Response {
    let size = Vec2::new(width.max(148.0), 34.0);
    let sense = if is_sending {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = if is_sending {
        resp
    } else {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    };

    let bg = if is_sending {
        tokens.accent.gamma_multiply(0.60)
    } else if resp.is_pointer_button_down_on() {
        tokens.pressed
    } else if resp.hovered() {
        tokens.accent.gamma_multiply(1.12)
    } else {
        tokens.accent
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(tokens.radius), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(tokens.radius),
        Stroke::new(1.0_f32, tokens.accent_soft),
        StrokeKind::Middle,
    );

    let cy = rect.center().y;
    let label_text = if is_sending {
        tr!("Sending print job…")
    } else {
        tr!("Print")
    };
    // Center icon + label as one group (the label width depends on the language).
    let label_w = ui
        .painter()
        .layout_no_wrap(
            label_text.to_string(),
            FontId::proportional(14.0),
            tokens.accent_text,
        )
        .size()
        .x;
    let icon_cx = rect.center().x - (13.0 + label_w) * 0.5;
    let icon_stroke = Stroke::new(1.4_f32, tokens.accent_text);

    // Vector Printer Icon (top paper tray, main body, bottom output sheet) vertically centered at `cy`
    let top_sheet = Rect::from_center_size(Pos2::new(icon_cx, cy - 5.0), Vec2::new(8.0, 4.0));
    let body = Rect::from_center_size(Pos2::new(icon_cx, cy), Vec2::new(14.0, 7.0));
    let bot_sheet = Rect::from_center_size(Pos2::new(icon_cx, cy + 5.0), Vec2::new(8.0, 4.5));

    p.rect_stroke(
        top_sheet,
        CornerRadius::ZERO,
        icon_stroke,
        StrokeKind::Middle,
    );
    p.rect_filled(body, CornerRadius::same(1), bg);
    p.rect_stroke(body, CornerRadius::same(1), icon_stroke, StrokeKind::Middle);
    p.rect_filled(bot_sheet, CornerRadius::ZERO, tokens.accent_text);

    p.text(
        Pos2::new(icon_cx + 13.0, cy),
        egui::Align2::LEFT_CENTER,
        label_text,
        FontId::proportional(14.0),
        tokens.accent_text,
    );

    resp
}

/// Paints the primary action button inside the `[ 💾 Export ]` tab.
pub(crate) fn draw_export_button(
    ui: &mut Ui,
    tokens: &Tokens,
    width: f32,
    format: ExportFileFormat,
) -> egui::Response {
    let size = Vec2::new(width.max(148.0), 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if resp.is_pointer_button_down_on() {
        tokens.accent.gamma_multiply(0.38)
    } else if resp.hovered() {
        tokens.accent.gamma_multiply(0.28)
    } else {
        tokens.accent.gamma_multiply(0.20)
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(5), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.2_f32, tokens.accent),
        StrokeKind::Middle,
    );

    let label = match format {
        ExportFileFormat::Tiff16 => tr!("💾 Export 16-bit TIFF…"),
        ExportFileFormat::Png16 => tr!("💾 Export 16-bit PNG…"),
    };
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.5),
        tokens.text,
    );

    resp
}

impl LumaPrintApp {
    pub(crate) fn process_pending_print_job(&mut self, ctx: &Context) {
        if let PrintJobUiState::Sending { frames_shown } = self.print_job_ui_state {
            if frames_shown == 0 {
                self.print_job_ui_state = PrintJobUiState::Sending { frames_shown: 1 };
                ctx.request_repaint();
                return;
            }
            match self.session.send_print_job_to_printer(720) {
                Ok(msg) => {
                    self.print_job_ui_state = PrintJobUiState::Success(msg);
                }
                Err(e) => {
                    let err_msg = match e {
                        lumaprint_engine::EngineError::Cups(ce) => ce.to_string(),
                        lumaprint_engine::EngineError::InvalidParam(msg) => msg,
                        other => tr!("Print error: {error}", error = other),
                    };
                    self.session.status_message = err_msg.clone();
                    self.print_job_ui_state = PrintJobUiState::Error(err_msg);
                }
            }
            ctx.request_repaint();
        }
    }

    pub(crate) fn draw_sticky_print_tab_contents(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let page_cnt = self.session.doc.page_count();
        let cur_scope = self.session.doc.print_scope;

        egui::Grid::new("sticky_print_tab_grid")
            .num_columns(2)
            .spacing([12.0, 7.0])
            .min_col_width(95.0)
            .show(ui, |ui| {
                ui.label(RichText::new(tr!("Range:")).color(t.text_dim));
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("print_scope_combo")
                        .selected_text(match cur_scope {
                            PrintScope::AllPages => tr!("All sheets ({count})", count = page_cnt),
                            PrintScope::CurrentPage => tr!(
                                "Current sheet ({page})",
                                page = self.session.doc.active_page_index + 1
                            ),
                        })
                        .width(155.0)
                        .truncate()
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(
                                    cur_scope == PrintScope::AllPages,
                                    tr!("All sheets ({count})", count = page_cnt),
                                )
                                .clicked()
                            {
                                self.exec(EngineCommand::SetPrintScope(PrintScope::AllPages));
                            }
                            if ui
                                .selectable_label(
                                    cur_scope == PrintScope::CurrentPage,
                                    tr!(
                                        "Current sheet only ({page})",
                                        page = self.session.doc.active_page_index + 1
                                    ),
                                )
                                .clicked()
                            {
                                self.exec(EngineCommand::SetPrintScope(PrintScope::CurrentPage));
                            }
                        });

                    let mut copies = self.session.doc.printer.copies;
                    if ui
                        .add(
                            locale_drag(&mut copies)
                                .range(1..=99)
                                .prefix(tr!("Copies: ")),
                        )
                        .changed()
                    {
                        self.exec(EngineCommand::SetCopies(copies));
                    }
                });
                ui.end_row();

                ui.label(RichText::new(tr!("Test strip:")).color(t.text_dim));
                let mut ts_on = self.session.doc.test_strip.enabled;
                if ui
                    .checkbox(&mut ts_on, tr!("Print a 1:1 section"))
                    .on_hover_text(tr!(
                        "Prints only a narrow strip at 1:1 original scale to save paper"
                    ))
                    .changed()
                {
                    let rect = self.session.doc.test_strip.norm_rect;
                    self.exec(EngineCommand::SetTestStrip {
                        enabled: ts_on,
                        norm_rect: rect,
                    });
                }
                ui.end_row();
            });

        self.draw_print_job_feedback_banner(ui);

        ui.add_space(7.0);
        let is_sending = matches!(self.print_job_ui_state, PrintJobUiState::Sending { .. });
        let btn_w = ui.available_width().max(160.0);
        if draw_print_button(ui, &t, btn_w, is_sending)
            .on_hover_text(tr!("Send the job to the selected CUPS printer"))
            .clicked()
            && !is_sending
        {
            self.print_job_ui_state = PrintJobUiState::Sending { frames_shown: 0 };
            ui.ctx().request_repaint();
        }
    }

    pub(crate) fn draw_sticky_export_tab_contents(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let page_cnt = self.session.doc.page_count();
        let cur_scope = self.session.doc.print_scope;
        let cur_exp = self.session.doc.export;

        egui::Grid::new("sticky_export_tab_grid")
            .num_columns(2)
            .spacing([12.0, 7.0])
            .min_col_width(95.0)
            .show(ui, |ui| {
                ui.label(RichText::new(tr!("Range:")).color(t.text_dim));
                egui::ComboBox::from_id_salt("export_scope_combo")
                    .selected_text(match cur_scope {
                        PrintScope::AllPages => tr!("All sheets ({count})", count = page_cnt),
                        PrintScope::CurrentPage => tr!(
                            "Current sheet ({page})",
                            page = self.session.doc.active_page_index + 1
                        ),
                    })
                    .width(235.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                cur_scope == PrintScope::AllPages,
                                tr!("All sheets ({count})", count = page_cnt),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::SetPrintScope(PrintScope::AllPages));
                        }
                        if ui
                            .selectable_label(
                                cur_scope == PrintScope::CurrentPage,
                                tr!(
                                    "Current sheet only ({page})",
                                    page = self.session.doc.active_page_index + 1
                                ),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::SetPrintScope(PrintScope::CurrentPage));
                        }
                    });
                ui.end_row();

                ui.label(RichText::new(tr!("Resolution:")).color(t.text_dim));
                let dpi_label = |d: u32| -> &'static str {
                    match d {
                        300 => tr!("300 dpi (photo lab)"),
                        360 => tr!("360 dpi (standard)"),
                        720 => tr!("720 dpi (Epson native)"),
                        1440 => tr!("1440 dpi (max. detail)"),
                        _ => "720 dpi",
                    }
                };
                egui::ComboBox::from_id_salt("export_dpi_combo")
                    .selected_text(dpi_label(cur_exp.dpi))
                    .width(235.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for d in ExportSettings::DPI_PRESETS {
                            if ui
                                .selectable_label(cur_exp.dpi == d, dpi_label(d))
                                .clicked()
                            {
                                let mut next = cur_exp;
                                next.dpi = d;
                                self.exec(EngineCommand::SetExportSettings(next));
                            }
                        }
                    });
                ui.end_row();

                ui.label(RichText::new(tr!("Color space:")).color(t.text_dim));
                egui::ComboBox::from_id_salt("export_cs_combo")
                    .selected_text(cur_exp.color_space.label())
                    .width(235.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for cs in ExportColorSpace::ALL {
                            if ui
                                .selectable_label(cur_exp.color_space == cs, cs.label())
                                .clicked()
                            {
                                let mut next = cur_exp;
                                next.color_space = cs;
                                self.exec(EngineCommand::SetExportSettings(next));
                            }
                        }
                    });
                ui.end_row();

                ui.label(RichText::new(tr!("File format:")).color(t.text_dim));
                egui::ComboBox::from_id_salt("export_fmt_combo")
                    .selected_text(cur_exp.format.label())
                    .width(235.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for fmt in ExportFileFormat::ALL {
                            if ui
                                .selectable_label(cur_exp.format == fmt, fmt.label())
                                .clicked()
                            {
                                let mut next = cur_exp;
                                next.format = fmt;
                                self.exec(EngineCommand::SetExportSettings(next));
                                let mut p = std::path::PathBuf::from(self.export_path_input.trim());
                                p.set_extension(fmt.extension());
                                self.export_path_input = p.to_string_lossy().into_owned();
                            }
                        }
                    });
                ui.end_row();
            });

        self.draw_print_job_feedback_banner(ui);

        ui.add_space(7.0);
        let btn_w = ui.available_width().max(160.0);
        if draw_export_button(ui, &t, btn_w, cur_exp.format)
            .on_hover_text(tr!("Export the 16-bit sheet to a file"))
            .clicked()
        {
            self.open_native_export_picker();
        }
    }

    pub(crate) fn draw_print_job_feedback_banner(&mut self, ui: &mut Ui) {
        let state = self.print_job_ui_state.clone();
        if matches!(state, PrintJobUiState::Idle) {
            return;
        }

        ui.add_space(6.0);
        let t = self.tokens;
        let (base, prefix, msg, can_dismiss) = match &state {
            PrintJobUiState::Idle => return,
            PrintJobUiState::Sending { .. } => (
                t.accent,
                "⏳",
                tr!("Rendering the sheet at 720 DPI and sending it to CUPS…"),
                false,
            ),
            PrintJobUiState::Success(m) => (t.success, "✓", m.as_str(), true),
            PrintJobUiState::Error(e) => (t.danger, "⚠", e.as_str(), true),
        };
        let (bg, border, text_col) = t.status_box(base);

        let mut dismiss = false;
        egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(CornerRadius::same(4))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.horizontal(|ui| {
                    let msg_w =
                        (ui.available_width() - if can_dismiss { 26.0 } else { 0.0 }).max(80.0);
                    ui.allocate_ui(Vec2::new(msg_w, 18.0), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{prefix} {msg}"))
                                    .size(11.5)
                                    .color(text_col),
                            )
                            .wrap(),
                        );
                    });
                    if can_dismiss {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("✕")
                                .on_hover_text(tr!("Dismiss message"))
                                .clicked()
                            {
                                dismiss = true;
                            }
                        });
                    }
                });
            });
        if dismiss {
            self.print_job_ui_state = PrintJobUiState::Idle;
        }
    }
}
