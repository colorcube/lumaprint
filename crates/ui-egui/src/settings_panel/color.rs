//! Color management section and Advanced B&W controls.

use crate::*;

impl LumaPrintApp {
    pub(crate) fn draw_color_settings_section(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let cur_mode = self.session.doc.color.mode.clone();
        let advanced = self.session.doc.color.advanced_mode;
        let mut sharp = self.session.doc.color.output_sharpening;

        fn truncate_text(s: &str, max_chars: usize) -> String {
            let count = s.chars().count();
            if count <= max_chars {
                s.to_string()
            } else {
                let prefix: String = s.chars().take(max_chars.saturating_sub(1)).collect();
                format!("{prefix}…")
            }
        }

        fn icc_file_display(p: &lumaprint_cms::IccProfile) -> String {
            p.file_path
                .as_ref()
                .map(|pb| pb.display().to_string())
                .unwrap_or_else(|| String::from(tr!("(built-in / synthetic)")))
        }

        egui::Grid::new("grid_color_top")
            .num_columns(2)
            .spacing([14.0, 10.0])
            .min_col_width(130.0)
            .show(ui, |ui| {
                ui.label(RichText::new(tr!("View:")).color(t.text_dim));
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(!advanced, "Normal")
                        .on_hover_text(
                            tr!("Simplified view with optimal defaults (relative colorimetric + black point compensation, or Adobe RGB)."),
                        )
                        .clicked()
                        && advanced
                    {
                        self.exec(EngineCommand::SetColorAdvancedMode(false));
                    }
                    if ui
                        .selectable_label(advanced, tr!("Advanced"))
                        .on_hover_text(
                            tr!("Advanced controls for manual ICC profile selection, rendering intent, black & white (ABW) and raw calibration prints."),
                        )
                        .clicked()
                        && !advanced
                    {
                        self.exec(EngineCommand::SetColorAdvancedMode(true));
                    }
                });
                ui.end_row();

                ui.label(RichText::new(tr!("Color mode:")).color(t.text_dim));
                // Radio list instead of a combo box: with only 2–4 modes there is no need for a popup,
                // which egui clips at the bottom screen edge (only two rows visible).
                let abw_in_printer = self.session.printer_supports_abw();
                ui.vertical(|ui| {
                    let modes: &[ColorManagementMode] = if advanced {
                        &[
                            ColorManagementMode::UseIccProfile,
                            ColorManagementMode::PrinterManagesColor {
                                space: lumaprint_cms::WorkingColorSpace::AdobeRgb1998,
                            },
                            ColorManagementMode::AdvancedBwPhoto,
                            ColorManagementMode::NoColorAdjustment,
                        ]
                    } else {
                        &[
                            ColorManagementMode::UseIccProfile,
                            ColorManagementMode::PrinterManagesColor {
                                space: lumaprint_cms::WorkingColorSpace::AdobeRgb1998,
                            },
                        ]
                    };
                    for m in modes {
                        let is_sel =
                            std::mem::discriminant(m) == std::mem::discriminant(&cur_mode);
                        let label = match m {
                            ColorManagementMode::AdvancedBwPhoto if abw_in_printer => {
                                tr!("Black & white (Advanced B&W in the printer)")
                            }
                            ColorManagementMode::AdvancedBwPhoto => {
                                tr!("Black & white (LumaPrint toning)")
                            }
                            _ => m.label(),
                        };
                        if ui.radio(is_sel, label).clicked() && !is_sel {
                            self.exec(EngineCommand::SetColorMode(m.clone()));
                        }
                    }
                });
                ui.end_row();

                if !advanced {
                    // Normal mode: clean, self-explanatory summary rows
                    match &self.session.doc.color.mode {
                        ColorManagementMode::UseIccProfile => {
                            ui.label(RichText::new(tr!("Active profile:")).color(t.text_dim));
                            if let Some(prof) = self.session.active_icc_profile() {
                                let short_desc = truncate_text(&prof.description, 31);
                                let tip = tr!(
                                    "Profile: {profile}\nFile: {file}\nApplied automatically: relative colorimetric + black point compensation (BPC)\nPrinter driver: NoColorAdjustment (no double color management)",
                                    profile = prof.description,
                                    file = icc_file_display(prof)
                                );
                                ui.label(
                                    RichText::new(format!("✓ {short_desc}"))
                                        .color(t.success)
                                        .strong(),
                                )
                                .on_hover_text(tip);
                            } else {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(tr!("⚠ No profile"))
                                            .small()
                                            .color(t.warning),
                                    )
                                    .on_hover_text(
                                        tr!("No ICC profile was found for the selected paper yet. Choose an .icc/.icm file."),
                                    );
                                    if ui
                                        .small_button(tr!("📂 Choose ICC…"))
                                        .on_hover_text(tr!("Load your own .icc / .icm profile file"))
                                        .clicked()
                                    {
                                        self.open_native_icc_picker();
                                    }
                                });
                            }
                            ui.end_row();
                        }
                        ColorManagementMode::PrinterManagesColor { .. } => {
                            ui.label(RichText::new(tr!("Output:")).color(t.text_dim));
                            ui.label(
                                RichText::new(tr!("✓ Adobe RGB (automatic)"))
                                    .small()
                                    .color(t.success),
                            )
                            .on_hover_text(
                                tr!("Sends the print data in the wide Adobe RGB color space to the printer driver (like Epson Print Layout 'Intent: Automatic', LUT 0x06)."),
                            );
                            ui.end_row();
                        }
                        _ => {}
                    }
                } else {
                    // Erweitert mode: full manual controls
                    if let ColorManagementMode::PrinterManagesColor { space } =
                        self.session.doc.color.mode
                    {
                        ui.label(RichText::new(tr!("Intent / color space:")).color(t.text_dim));
                        let space_label = match space {
                            lumaprint_cms::WorkingColorSpace::Srgb => tr!("sRGB (EPSON standard)"),
                            _ => tr!("Adobe RGB (EPL automatic / recommended)"),
                        };
                        egui::ComboBox::from_id_salt("printer_color_space_combo")
                            .selected_text(truncate_text(space_label, 34))
                            .width(245.0)
                            .show_ui(ui, |ui| {
                                for (sp, lbl) in [
                                    (
                                        lumaprint_cms::WorkingColorSpace::AdobeRgb1998,
                                        tr!("Adobe RGB (EPL automatic / recommended)"),
                                    ),
                                    (
                                        lumaprint_cms::WorkingColorSpace::Srgb,
                                        tr!("sRGB (EPSON standard)"),
                                    ),
                                ] {
                                    if ui.selectable_label(space == sp, lbl).clicked() {
                                        self.exec(EngineCommand::SetColorMode(
                                            ColorManagementMode::PrinterManagesColor { space: sp },
                                        ));
                                    }
                                }
                            });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Driver status:")).color(t.text_dim));
                        let (lut_badge, lut_tip) = match space {
                            lumaprint_cms::WorkingColorSpace::Srgb => (
                                tr!("✓ Printer LUT active (sRGB, 0x00)"),
                                tr!("Sends the image in sRGB with EpsonColorMode=EpsonStandard (LUT 0x00) to the printer driver."),
                            ),
                            _ => (
                                tr!("✓ Printer LUT active (Adobe RGB, 0x06)"),
                                tr!("Converts the image to Adobe RGB (1998) like Epson Print Layout ('Intent: Automatic') and enables EpsonColorMode=EpsonAdobeRGB (LUT 0x06)."),
                            ),
                        };
                        ui.label(
                            RichText::new(lut_badge)
                                .small()
                                .color(t.success),
                        )
                        .on_hover_text(lut_tip);
                        ui.end_row();
                    }

                    if matches!(
                        self.session.doc.color.mode,
                        ColorManagementMode::UseIccProfile
                    ) {
                        let auto_icc = self.session.doc.color.auto_select_icc_for_media;
                        ui.label(RichText::new(tr!("ICC profile:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            if ui
                                .radio(auto_icc, tr!("Automatic"))
                                .on_hover_text(tr!("Select the matching ICC profile automatically from the chosen paper"))
                                .clicked()
                                && !auto_icc
                            {
                                self.exec(EngineCommand::SetIccProfileSelection {
                                    auto_select: true,
                                    custom_path: None,
                                });
                            }
                            if ui
                                .radio(!auto_icc, tr!("Manual"))
                                .on_hover_text(tr!("Choose any installed or custom ICC profile (.icc / .icm)"))
                                .clicked()
                                && auto_icc
                            {
                                let current_id = self
                                    .session
                                    .doc
                                    .color
                                    .custom_icc_profile_path
                                    .clone()
                                    .or_else(|| {
                                        self.session
                                            .active_icc_profile()
                                            .and_then(|p| p.file_path.as_ref())
                                            .map(|pb| pb.display().to_string())
                                    })
                                    .or_else(|| {
                                        self.session
                                            .available_icc_profile_list()
                                            .first()
                                            .map(|(k, _)| k.clone())
                                    });
                                self.exec(EngineCommand::SetIccProfileSelection {
                                    auto_select: false,
                                    custom_path: current_id,
                                });
                            }
                        });
                        ui.end_row();

                        if !auto_icc {
                            ui.label(RichText::new(tr!("Manual ICC:")).color(t.text_dim));
                            let avail = self.session.available_icc_profile_list();
                            let cur_sel_label = self
                                .session
                                .active_icc_profile()
                                .map(|p| p.description.clone())
                                .or_else(|| self.session.doc.color.custom_icc_profile_path.clone())
                                .unwrap_or_else(|| String::from(tr!("Choose profile…")));
                            ui.horizontal(|ui| {
                                egui::ComboBox::from_id_salt("manual_icc_combo")
                                    .selected_text(truncate_text(&cur_sel_label, 26))
                                    .width(205.0)
                                    .height(440.0)
                                    .show_ui(ui, |ui| {
                                        for (id, desc) in &avail {
                                            let is_sel = self
                                                .session
                                                .doc
                                                .color
                                                .custom_icc_profile_path
                                                .as_deref()
                                                == Some(id.as_str());
                                            if ui
                                                .selectable_label(is_sel, truncate_text(desc, 48))
                                                .on_hover_text(format!("{desc}\n({id})"))
                                                .clicked()
                                            {
                                                self.exec(EngineCommand::SetIccProfileSelection {
                                                    auto_select: false,
                                                    custom_path: Some(id.clone()),
                                                });
                                            }
                                        }
                                    });
                                if ui
                                    .button("📂")
                                    .on_hover_text(tr!("Load an ICC profile file (.icc / .icm) from disk…"))
                                    .clicked()
                                {
                                    self.open_native_icc_picker();
                                }
                            });
                            ui.end_row();
                        }

                        let (active_icc_short, active_icc_tip) =
                            if let Some(prof) = self.session.active_icc_profile() {
                                (
                                    truncate_text(&prof.description, 32),
                                    tr!(
                                        "Profile: {profile}\nFile: {file}",
                                        profile = prof.description,
                                        file = icc_file_display(prof)
                                    ),
                                )
                            } else {
                                (
                                    String::from(tr!("Automatic (from PPD)")),
                                    String::from(tr!("No separate ICC profile loaded.")),
                                )
                            };
                        ui.label(RichText::new(tr!("Active profile:")).color(t.text_dim));
                        ui.label(RichText::new(active_icc_short).color(t.accent).strong())
                            .on_hover_text(active_icc_tip);
                        ui.end_row();

                        let mut intent = self.session.doc.color.rendering_intent;
                        ui.label(RichText::new("Rendering Intent:").color(t.text_dim));
                        egui::ComboBox::from_id_salt("intent_combo")
                            .selected_text(intent.label())
                            .width(245.0)
                            .show_ui(ui, |ui| {
                                for it in RenderingIntent::ALL {
                                    if ui
                                        .selectable_value(&mut intent, it, it.label())
                                        .changed()
                                    {
                                        self.exec(EngineCommand::SetRenderingIntent(intent));
                                    }
                                }
                            });
                        ui.end_row();

                        let mut bpc = self.session.doc.color.black_point_compensation;
                        ui.label(RichText::new(tr!("Black point comp.:")).color(t.text_dim));
                        if ui.checkbox(&mut bpc, tr!("Enabled (BPC)")).changed() {
                            self.exec(EngineCommand::SetBlackPointCompensation(bpc));
                        }
                        ui.end_row();
                    }

                    if matches!(
                        self.session.doc.color.mode,
                        ColorManagementMode::NoColorAdjustment
                    ) {
                        ui.label(RichText::new(tr!("Note:")).color(t.text_dim));
                        ui.label(
                            RichText::new(tr!("⚠ Uncorrected raw data (test charts only)"))
                                .small()
                                .color(t.warning),
                        )
                        .on_hover_text(
                            tr!("Sends uncorrected RGB values without color management directly to the printer driver (only for printing calibration test charts for profiling)."),
                        );
                        ui.end_row();
                    }

                    if matches!(
                        self.session.doc.color.mode,
                        ColorManagementMode::UseIccProfile
                            | ColorManagementMode::AdvancedBwPhoto
                            | ColorManagementMode::NoColorAdjustment
                    ) {
                        let drv_ctrl = self
                            .session
                            .active_system_printer()
                            .map(|sp| sp.capabilities.driver_color_control)
                            .unwrap_or_default();
                        ui.label(RichText::new(tr!("Driver status:")).color(t.text_dim));
                        if self.session.driver_handles_abw() {
                            ui.label(
                                RichText::new(tr!("✓ Advanced B&W in the printer"))
                                    .small()
                                    .color(t.success),
                            )
                            .on_hover_text(
                                tr!("Sends sRGB with EpsonColorMode=AdvancedBW and the ABW settings (EpsonAbw*) like Epson Print Layout. The printer firmware does the gray conversion and toning; the preview is an approximation."),
                            );
                        } else {
                            let (prefix, badge_col) = if drv_ctrl.is_known_driver_disable() {
                                ("✓", t.success)
                            } else {
                                ("⚠", t.warning)
                            };
                            ui.label(
                                RichText::new(format!("{prefix} {}", drv_ctrl.status_badge()))
                                    .small()
                                    .color(badge_col),
                            )
                            .on_hover_text(drv_ctrl.status_tooltip());
                        }
                        ui.end_row();
                    }
                }

                ui.label(RichText::new(tr!("Output sharpening:")).color(t.text_dim));
                egui::ComboBox::from_id_salt("output_sharp_combo")
                    .selected_text(sharp.label())
                    .width(245.0)
                    .show_ui(ui, |ui| {
                        for s in OutputSharpening::ALL {
                            if ui.selectable_value(&mut sharp, s, s.label()).changed() {
                                self.exec(EngineCommand::SetOutputSharpening(sharp));
                            }
                        }
                    });
                ui.end_row();

                if advanced && SPOOL_DITHERING_OPTION {
                    let mut detailed = self.session.doc.printer.detailed;
                    ui.label(RichText::new("Dithering:").color(t.text_dim));
                    if ui
                        .checkbox(&mut detailed.spool_dithering, tr!("16 → 8 bit with dithering"))
                        .on_hover_text(
                            tr!("On (default): prevents banding in fine gradients.\nOff: simple rounding – 8-bit images go to the printer unchanged (like Epson Print Layout), and the print file is much smaller."),
                        )
                        .changed()
                    {
                        self.exec(EngineCommand::SetDetailedPrinterSettings(detailed));
                    }
                    ui.end_row();
                }
            });

        if advanced
            && matches!(
                self.session.doc.color.mode,
                ColorManagementMode::AdvancedBwPhoto
            )
        {
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            self.draw_abw_controls_ui(ui);
        }
    }

    pub(crate) fn draw_abw_controls_ui(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let mut abw = self.session.doc.color.abw.clone();
        let mut changed = false;

        egui::Grid::new("grid_abw_settings")
            .num_columns(2)
            .spacing([14.0, 10.0])
            .min_col_width(130.0)
            .show(ui, |ui| {
                ui.label(RichText::new(tr!("Tone:")).color(t.text_dim));
                ui.horizontal(|ui| {
                    for (preset, lbl) in [
                        (AbwTonePreset::Neutral, "Neutral"),
                        (AbwTonePreset::Cool, tr!("Cool")),
                        (AbwTonePreset::Warm, "Warm"),
                        (AbwTonePreset::Sepia, "Sepia"),
                    ] {
                        if ui.selectable_label(abw.preset == preset, lbl).clicked() {
                            abw.apply_preset(preset);
                            changed = true;
                        }
                    }
                });
                ui.end_row();

                ui.label(RichText::new(tr!("Midtone:")).color(t.text_dim));
                egui::ComboBox::from_id_salt("abw_midtone_combo")
                    .selected_text(match abw.midtone {
                        AbwMidtone::Light => tr!("Light"),
                        AbwMidtone::Normal => "Normal",
                        AbwMidtone::Dark => tr!("Dark"),
                        AbwMidtone::Darker => tr!("Darker"),
                        AbwMidtone::Darkest => tr!("Darkest"),
                    })
                    .width(245.0)
                    .show_ui(ui, |ui| {
                        for (mt, lbl) in [
                            (AbwMidtone::Light, tr!("Light")),
                            (AbwMidtone::Normal, "Normal"),
                            (AbwMidtone::Dark, tr!("Dark")),
                            (AbwMidtone::Darker, tr!("Darker")),
                            (AbwMidtone::Darkest, tr!("Darkest")),
                        ] {
                            if ui.selectable_value(&mut abw.midtone, mt, lbl).changed() {
                                changed = true;
                            }
                        }
                    });
                ui.end_row();

                ui.label(RichText::new(tr!("2D color wheel:")).color(t.text_dim));
                ui.vertical(|ui| {
                    let (wheel_rect, wheel_resp) =
                        ui.allocate_exact_size(Vec2::new(136.0, 136.0), Sense::click_and_drag());
                    let center = wheel_rect.center();
                    let radius = 60.0f32;
                    let painter = ui.painter();
                    painter.circle_filled(center, radius, t.field);
                    painter.circle_stroke(center, radius, Stroke::new(1.5_f32, t.field_border));
                    painter.line_segment(
                        [
                            Pos2::new(center.x - radius, center.y),
                            Pos2::new(center.x + radius, center.y),
                        ],
                        Stroke::new(1.0_f32, t.separator),
                    );
                    painter.line_segment(
                        [
                            Pos2::new(center.x, center.y - radius),
                            Pos2::new(center.x, center.y + radius),
                        ],
                        Stroke::new(1.0_f32, t.separator),
                    );

                    if wheel_resp.clicked() || wheel_resp.dragged() {
                        if let Some(pos) = wheel_resp.interact_pointer_pos() {
                            let dx = ((pos.x - center.x) / radius * ABW_WHEEL_RANGE as f32).round()
                                as i32;
                            let dy = ((center.y - pos.y) / radius * ABW_WHEEL_RANGE as f32).round()
                                as i32;
                            abw.set_wheel_coords(dx, dy);
                            changed = true;
                        }
                    }

                    let dot_pos = Pos2::new(
                        center.x + (abw.circle_x as f32 / ABW_WHEEL_RANGE as f32) * radius,
                        center.y - (abw.circle_y as f32 / ABW_WHEEL_RANGE as f32) * radius,
                    );
                    painter.circle_filled(dot_pos, 5.5, t.accent);
                    painter.circle_stroke(dot_pos, 5.5, Stroke::new(1.5_f32, Color32::WHITE));

                    ui.horizontal(|ui| {
                        ui.label("H:");
                        if ui
                            .add(
                                locale_drag(&mut abw.circle_x)
                                    .range(-ABW_WHEEL_RANGE..=ABW_WHEEL_RANGE),
                            )
                            .changed()
                        {
                            abw.preset = AbwTonePreset::Custom;
                            changed = true;
                        }
                        ui.label("V:");
                        if ui
                            .add(
                                locale_drag(&mut abw.circle_y)
                                    .range(-ABW_WHEEL_RANGE..=ABW_WHEEL_RANGE),
                            )
                            .changed()
                        {
                            abw.preset = AbwTonePreset::Custom;
                            changed = true;
                        }
                    });
                });
                ui.end_row();

                ui.label(RichText::new(tr!("Brightness:")).color(t.text_dim));
                changed |= ui
                    .add(egui::Slider::new(&mut abw.brightness, -25..=25))
                    .changed();
                ui.end_row();

                ui.label(RichText::new(tr!("Contrast:")).color(t.text_dim));
                changed |= ui
                    .add(egui::Slider::new(&mut abw.contrast, -25..=25))
                    .changed();
                ui.end_row();

                ui.label(RichText::new(tr!("Shadow tonality:")).color(t.text_dim));
                changed |= ui
                    .add(egui::Slider::new(&mut abw.shadow_toning, -25..=25))
                    .changed();
                ui.end_row();

                ui.label(RichText::new(tr!("Highlight tonality:")).color(t.text_dim));
                changed |= ui
                    .add(egui::Slider::new(&mut abw.highlight_toning, -25..=25))
                    .changed();
                ui.end_row();

                ui.label(RichText::new(tr!("Max. optical density:")).color(t.text_dim));
                changed |= ui
                    .add(egui::Slider::new(&mut abw.max_optical_density, -50..=0))
                    .changed();
                ui.end_row();

                ui.label(RichText::new(tr!("Highlight point shift:")).color(t.text_dim));
                egui::ComboBox::from_id_salt("abw_hl_shift_combo")
                    .selected_text(match abw.highlight_shift {
                        AbwHighlightShift::Off => tr!("Off"),
                        AbwHighlightShift::ImageArea => tr!("On (image area)"),
                        AbwHighlightShift::FullPage => tr!("On (full page)"),
                    })
                    .width(245.0)
                    .show_ui(ui, |ui| {
                        for (hs, lbl) in [
                            (AbwHighlightShift::Off, tr!("Off")),
                            (AbwHighlightShift::ImageArea, tr!("On (image area)")),
                            (AbwHighlightShift::FullPage, tr!("On (full page)")),
                        ] {
                            if ui
                                .selectable_value(&mut abw.highlight_shift, hs, lbl)
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    });
                ui.end_row();
            });

        if changed {
            self.exec(EngineCommand::SetAbwSettings(abw));
        }
    }
}
