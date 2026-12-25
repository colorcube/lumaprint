//! Menu bar, toolbar, modal dialogs and the user guide.

use crate::*;

pub(crate) use lumaprint_shell::guide::resolve_user_guide_target;

impl LumaPrintApp {
    pub(crate) fn draw_top_menu_and_toolbar(&mut self, ctx: &Context) {
        let t = self.tokens;
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(t.chrome)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .stroke(Stroke::new(1.0_f32, t.separator)),
            )
            .show(ctx, |ui| {
                // A: Menu bar, same structure as the KDE shell:
                // File | Edit | View | Sheet | Image | Settings | Help
                egui::menu::bar(ui, |ui| {
                    ui.menu_button(tr!("File"), |ui| {
                        menu_style(ui);
                        if menu_entry(ui, "", tr!("Add images or folders…"), "Ctrl+O") {
                            self.open_native_add_picker();
                        }
                        ui.separator();
                        let busy = self.jobs.output_running();
                        if ui
                            .add_enabled(!busy, MenuItem::new(tr!("Print")).shortcut("Ctrl+P"))
                            .clicked()
                        {
                            self.start_print_job();
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                !busy,
                                MenuItem::new(tr!("Export 16-bit sheet…")).shortcut("Ctrl+E"),
                            )
                            .clicked()
                        {
                            self.open_native_export_picker();
                            ui.close_menu();
                        }
                        ui.separator();
                        if menu_entry(ui, "", tr!("Quit"), "Ctrl+Q") {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });

                    ui.menu_button(tr!("Edit"), |ui| {
                        menu_style(ui);
                        if ui
                            .add_enabled(
                                self.session.can_undo(),
                                MenuItem::new(tr!("Undo")).shortcut("Ctrl+Z"),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::Undo);
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                self.session.can_redo(),
                                MenuItem::new(tr!("Redo")).shortcut("Ctrl+Y"),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::Redo);
                            ui.close_menu();
                        }
                        ui.separator();
                        if menu_entry(ui, "", tr!("Delete selection"), "Del") {
                            self.delete_selected_image();
                        }
                    });

                    ui.menu_button(tr!("View"), |ui| {
                        menu_style(ui);
                        let view_mode = self.session.doc.canvas_view_mode;
                        if menu_radio(
                            ui,
                            view_mode == CanvasViewMode::SinglePage,
                            tr!("Single sheet"),
                            "Ctrl+1",
                        ) {
                            self.exec(EngineCommand::SetCanvasViewMode(CanvasViewMode::SinglePage));
                        }
                        if menu_radio(
                            ui,
                            view_mode == CanvasViewMode::AllPagesOverview,
                            tr!("All sheets"),
                            "Ctrl+2",
                        ) {
                            self.exec(EngineCommand::SetCanvasViewMode(
                                CanvasViewMode::AllPagesOverview,
                            ));
                        }
                        if self.session.doc.canvas_view_mode == CanvasViewMode::SinglePage {
                            ui.separator();
                            zoom_menu_entries(ui, &mut self.view);
                        }

                        ui.separator();
                        menu_check(
                            ui,
                            &mut self.session.doc.show_slot_guides,
                            tr!("Slot frames"),
                            "Ctrl+G",
                        );
                        menu_check(
                            ui,
                            &mut self.session.doc.show_rulers,
                            tr!("Rulers"),
                            "Ctrl+R",
                        );

                        ui.separator();
                        let mut sp = self.session.doc.color.softproof;
                        if softproof_menu_entries(ui, &mut sp) {
                            self.exec(EngineCommand::SetSoftproof(sp));
                        }

                        ui.separator();
                        menu_sub(ui, "", tr!("Unit of measurement"), |ui| {
                            for unit in [DisplayUnit::Mm, DisplayUnit::Inch] {
                                let lbl = match unit {
                                    DisplayUnit::Mm => tr!("Millimeters (mm)"),
                                    DisplayUnit::Inch => tr!("Inches (inch)"),
                                };
                                if menu_radio(ui, self.session.doc.display_unit == unit, lbl, "") {
                                    self.session.doc.display_unit = unit;
                                }
                            }
                        });
                        menu_sub(ui, "", tr!("Workspace background"), |ui| {
                            for tone in CanvasBackdropTone::ALL {
                                let lbl = match tone {
                                    CanvasBackdropTone::DarkGray => tr!("Dark gray (default)"),
                                    CanvasBackdropTone::MediumGray => tr!("Medium gray"),
                                    CanvasBackdropTone::LightGray => tr!("Light gray"),
                                    CanvasBackdropTone::White => tr!("White"),
                                };
                                if menu_radio(ui, self.session.doc.canvas_backdrop == tone, lbl, "")
                                {
                                    self.session.doc.canvas_backdrop = tone;
                                }
                            }
                        });
                        // Panels: show/hide (F8–F10) and where they sit.
                        menu_sub(ui, "", tr!("Panels"), |ui| {
                            self.with_dock_layout(|l| {
                                l.view_menu_entries(ui, tr!("Print settings"));
                                ui.separator();
                                l.placement_menu(ui);
                            });
                        });
                    });

                    ui.menu_button(tr!("Sheet"), |ui| {
                        menu_style(ui);
                        let pi = self.session.doc.active_page_index;
                        if menu_entry(ui, "", tr!("New sheet"), "Ctrl+N") {
                            self.exec(EngineCommand::AddPage {
                                initial_image_id: None,
                            });
                        }
                        if menu_entry(ui, "", tr!("Duplicate sheet"), "") {
                            self.exec(EngineCommand::DuplicatePage { page_index: pi });
                        }
                        if menu_entry(ui, "", tr!("Clear sheet"), "") {
                            self.exec(EngineCommand::ClearPageSlots { page_index: pi });
                        }
                        if ui
                            .add_enabled(
                                self.session.doc.page_count() > 1,
                                MenuItem::new(tr!("Remove sheet (images stay in the pool)")),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::RemovePage { page_index: pi });
                            ui.close_menu();
                        }
                        ui.separator();
                        if menu_entry(ui, "", tr!("Distribute pool onto sheets"), "") {
                            self.exec(EngineCommand::AutoDistributePoolImages {
                                only_unassigned: true,
                            });
                        }
                    });

                    ui.menu_button(tr!("Image"), |ui| {
                        menu_style(ui);
                        self.image_menu_entries(ui);
                    });

                    ui.menu_button(tr!("Settings"), |ui| {
                        menu_style(ui);
                        menu_sub(ui, "", tr!("Appearance"), |ui| {
                            menu_heading(ui, tr!("UI theme"));
                            for tk in ThemeKind::ALL {
                                if menu_radio(ui, self.theme_kind == tk, tk.label(), "") {
                                    self.theme_kind = tk;
                                }
                            }
                            ui.separator();
                            menu_heading(
                                ui,
                                &tr!(
                                    "Font & scaling (KDE: {font} {size} pt)",
                                    font = self.kde_typography.family_name,
                                    size = format!("{:.0}", self.kde_typography.point_size)
                                ),
                            );
                            for (scale, lbl) in [
                                (0.90_f32, tr!("90 % (compact)")),
                                (1.00_f32, tr!("100 % (KDE default)")),
                                (1.10_f32, tr!("110 % (larger)")),
                                (1.25_f32, tr!("125 % (large)")),
                            ] {
                                if menu_radio(ui, (self.ui_scale - scale).abs() < 0.02, lbl, "") {
                                    self.ui_scale = scale;
                                }
                            }
                        });
                        menu_sub(
                            ui,
                            "",
                            tr!("Monitor color management (Wayland / KWin)"),
                            |ui| {
                                let cur_disp = self.session.doc.color.display_color_space;
                                for dm in DisplayColorSpaceMode::ALL {
                                    if menu_radio(ui, cur_disp == dm, dm.label(), "") {
                                        self.exec(EngineCommand::SetDisplayColorSpace(dm));
                                        self.sync_wayland_color_management();
                                    }
                                }
                            },
                        );
                        #[cfg(target_os = "linux")]
                        {
                            let wl_status = wayland_color_management_status();
                            let (badge_text, badge_col) = if wl_status.protocol_supported {
                                let mon_str = match wl_status.monitor_detected_gamut {
                                    WaylandDetectedGamut::AdobeRgb => {
                                        tr!("Adobe RGB monitor detected")
                                    }
                                    WaylandDetectedGamut::DisplayP3 => {
                                        tr!("Wide gamut (Display P3) detected")
                                    }
                                    WaylandDetectedGamut::Srgb => tr!("Standard sRGB detected"),
                                    WaylandDetectedGamut::Unknown => {
                                        tr!("wp_color_manager_v1 active")
                                    }
                                };
                                let icc_str = if wl_status.monitor_has_icc_profile {
                                    " + ICC"
                                } else {
                                    ""
                                };
                                let active_str =
                                    self.session.doc.color.resolved_display_space.name();
                                (format!("{mon_str}{icc_str} → {active_str}"), t.success)
                            } else {
                                (String::from(tr!("sRGB (standard surface)")), t.text_dim)
                            };
                            menu_note(ui, RichText::new(badge_text).small().color(badge_col));
                        }
                        if menu_entry(ui, "", tr!("Calibrate screen…"), "") {
                            self.show_screen_calibration = true;
                        }
                        ui.separator();
                        if menu_entry(ui, "", tr!("Reset all settings"), "") {
                            self.exec(EngineCommand::ResetToDefaults);
                        }
                    });

                    ui.menu_button(tr!("Help"), |ui| {
                        menu_style(ui);
                        if menu_entry(ui, "", tr!("User guide"), "F1") {
                            self.open_user_guide();
                        }
                        ui.separator();
                        if menu_entry(ui, "", tr!("About LumaPrint…"), "") {
                            self.show_about_modal = true;
                        }
                    });
                });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                // B: Strictly Global Toolbar (Undo/Redo with vector icons, View Mode, Slot Frame Icon, Global Softproof/Gamut)
                ui.horizontal_wrapped(|ui| {
                    if undo_redo_button(ui, &t, true, self.session.can_undo())
                        .on_hover_text(tr!("Undo (Ctrl+Z)"))
                        .clicked()
                    {
                        self.exec(EngineCommand::Undo);
                    }
                    if undo_redo_button(ui, &t, false, self.session.can_redo())
                        .on_hover_text(tr!("Redo (Ctrl+Y)"))
                        .clicked()
                    {
                        self.exec(EngineCommand::Redo);
                    }

                    ui.separator();

                    // Canvas View Mode Switcher: Single Sheet vs. All Sheets Overview
                    let view_mode = self.session.doc.canvas_view_mode;
                    let page_cnt = self.session.doc.page_count();
                    if ui
                        .selectable_label(
                            view_mode == CanvasViewMode::SinglePage,
                            tr!("Single sheet"),
                        )
                        .on_hover_text(tr!("Detail view of the active sheet (Ctrl+1)"))
                        .clicked()
                    {
                        self.exec(EngineCommand::SetCanvasViewMode(CanvasViewMode::SinglePage));
                    }
                    if ui
                        .selectable_label(
                            view_mode == CanvasViewMode::AllPagesOverview,
                            tr!("All sheets ({count})", count = page_cnt),
                        )
                        .on_hover_text(tr!(
                            "Light-table overview of all sheets side by side (Ctrl+2)"
                        ))
                        .clicked()
                    {
                        self.exec(EngineCommand::SetCanvasViewMode(
                            CanvasViewMode::AllPagesOverview,
                        ));
                    }

                    if slot_guides_toggle(ui, &t, self.session.doc.show_slot_guides)
                        .on_hover_text(tr!("Show slot frames (dashed line) (Ctrl+G)"))
                        .clicked()
                    {
                        self.session.doc.show_slot_guides = !self.session.doc.show_slot_guides;
                    }
                    if rulers_toggle(ui, &t, self.session.doc.show_rulers)
                        .on_hover_text(tr!("Show rulers (Ctrl+R)"))
                        .clicked()
                    {
                        self.session.doc.show_rulers = !self.session.doc.show_rulers;
                    }

                    ui.separator();

                    // Zoom (single sheet: Fit or real size)
                    if self.session.doc.canvas_view_mode == CanvasViewMode::SinglePage {
                        zoom_combo(ui, &mut self.view);
                        ui.separator();
                    }

                    // Global Softproof & Gamut Warning
                    let mut sp = self.session.doc.color.softproof;
                    let sp_changed = softproof_toolbar(ui, &mut sp);
                    if sp_changed {
                        self.exec(EngineCommand::SetSoftproof(sp));
                    }
                });
            });
    }

    /// The Image menu: actions on the image of the selected frame (like the KDE shell);
    /// disabled while no frame with an image is selected.
    fn image_menu_entries(&mut self, ui: &mut Ui) {
        let doc = &self.session.doc;
        let target = if self.slot_selected {
            doc.slot_assignments
                .get(doc.active_slot_index)
                .copied()
                .flatten()
                .map(|id| (doc.active_page_index, doc.active_slot_index, id))
        } else {
            None
        };
        let crop =
            target.and_then(|(_, _, id)| doc.images.iter().find(|i| i.id == id).map(|i| i.crop));
        let on = target.is_some();
        let item = |ui: &mut Ui, label: &str| ui.add_enabled(on, MenuItem::new(label)).clicked();
        let Some((page_index, slot_index, img_id)) = target else {
            for label in [
                tr!("Fit image"),
                tr!("Fill area"),
                tr!("Crop image…"),
                tr!("Rotate 90° left"),
                tr!("Rotate 90° right"),
                tr!("Flip horizontally"),
                tr!("Flip vertically"),
                tr!("Remove image from this slot"),
            ] {
                let _ = item(ui, label);
            }
            return;
        };
        let fill = crop.is_some_and(|c| c.fill_slot);
        if menu_radio(ui, !fill, tr!("Fit image"), "") {
            self.set_image_fit_mode(img_id, false);
        }
        if menu_radio(ui, fill, tr!("Fill area"), "") {
            self.set_image_fit_mode(img_id, true);
        }
        if let Some(crop) = crop {
            let mut align = crop.align;
            let t = self.tokens;
            if frame_align_menu(ui, &t, &mut align, !crop.fill_slot) {
                self.set_image_align(img_id, align);
            }
        }
        ui.separator();
        if item(ui, tr!("Crop image…")) {
            if let Some(idx) = self.session.doc.images.iter().position(|i| i.id == img_id) {
                self.exec(EngineCommand::SelectActiveImage { index: idx });
                self.show_crop_modal = true;
            }
            ui.close_menu();
        }
        if item(ui, tr!("Rotate 90° left")) {
            self.rotate_image_by(img_id, -90);
            ui.close_menu();
        }
        if item(ui, tr!("Rotate 90° right")) {
            self.rotate_image_by(img_id, 90);
            ui.close_menu();
        }
        if item(ui, tr!("Flip horizontally")) {
            self.toggle_flip_horizontal(img_id);
            ui.close_menu();
        }
        if item(ui, tr!("Flip vertically")) {
            self.toggle_flip_vertical(img_id);
            ui.close_menu();
        }
        ui.separator();
        if item(ui, tr!("Remove image from this slot")) {
            self.exec(EngineCommand::AssignImageToPageSlot {
                page_index,
                slot_index,
                image_id: None,
            });
            ui.close_menu();
        }
    }

    pub(crate) fn draw_modals(&mut self, ctx: &Context) {
        if self.show_screen_calibration {
            let t = self.tokens;
            screen_calibration_window(ctx, &t, &mut self.show_screen_calibration, &mut self.screen);
        }

        // 1. Bildbeschnitt (Crop) Modal (EPL manual p. 15, 43)
        if self.show_crop_modal {
            let mut open = self.show_crop_modal;
            let t = self.tokens;
            egui::Window::new(tr!("Crop image"))
                .id(egui::Id::new("crop_modal"))
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    if let Some(img) = self
                        .session
                        .doc
                        .images
                        .get(self.session.doc.active_image_index)
                        .cloned()
                    {
                        let mut crop = img.crop;
                        if draw_source_crop_controls(ui, &t, &mut crop) {
                            self.exec(EngineCommand::SetImageCrop {
                                image_id: img.id,
                                crop,
                            });
                        }
                    }
                });
            self.show_crop_modal = open;
        }

        // 2. 2-Stufiges Vorlagen-Studio (Stufe 1: Raster & Bento-Wizard -> Stufe 2: Freier Slot-Editor)
        if self.show_template_builder_modal {
            self.draw_template_studio_modal(ctx);
        }

        // 3. Ordner-Import Sicherheitsabfrage (> 50 Bilder)
        if let Some(paths) = self.pending_folder_import.clone() {
            let mut close_modal = false;
            let mut confirm_import = false;
            egui::Window::new(tr!("Import a large folder into the image pool?"))
                .id(egui::Id::new("folder_import_modal"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(tr!(
                            "The selected folder contains {count} images.\nDo you really want to load all {count} images into the image pool?",
                            count = paths.len()
                        ))
                        .strong(),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button(
                                RichText::new(tr!("Yes, import {count} images", count = paths.len()))
                                    .strong(),
                            )
                            .clicked()
                        {
                            confirm_import = true;
                            close_modal = true;
                        }
                        if ui.button(tr!("Cancel")).clicked() {
                            close_modal = true;
                        }
                    });
                });
            if confirm_import {
                self.start_import(paths, None);
            }
            if close_modal {
                self.pending_folder_import = None;
            }
        }

        // 4. "Über LumaPrint" Info-Dialog (Hilfe -> Über LumaPrint…)
        if self.show_about_modal {
            let icon_tex = self
                .app_icon_texture
                .get_or_insert_with(|| {
                    let icon = app_icon_data();
                    let w = usize::try_from(icon.width).unwrap_or(128);
                    let h = usize::try_from(icon.height).unwrap_or(128);
                    let img = if icon.rgba.len() == w.saturating_mul(h).saturating_mul(4) && w > 0 {
                        ColorImage::from_rgba_unmultiplied([w, h], &icon.rgba)
                    } else {
                        ColorImage::new([1, 1], Color32::TRANSPARENT)
                    };
                    ctx.load_texture("lumaprint_app_icon", img, TextureOptions::LINEAR)
                })
                .clone();
            let mut open = self.show_about_modal;
            egui::Window::new(tr!("ℹ About LumaPrint"))
                .id(egui::Id::new("about_modal"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(420.0)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.image((icon_tex.id(), Vec2::splat(48.0)));
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("LumaPrint – Fine-Art Print & Layout Studio")
                                    .size(16.0)
                                    .strong()
                                    .color(self.tokens.accent),
                            );
                            ui.label(
                                RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                                    .small()
                                    .color(self.tokens.text_dim),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(tr!(
                        "LumaPrint is a vendor-independent 16-bit fine-art layout, soft proof \
                         and printing tool for Linux/CUPS (inspired by Epson Print Layout)."
                    ));
                    ui.add_space(6.0);
                    ui.label(tr!("Key features:"));
                    ui.label(tr!("• 16-bit color pipeline with ICC soft proof, paper white simulation & gamut warning"));
                    ui.label(tr!("• Advanced black & white (ABW) with 2D color wheel and tone curves"));
                    ui.label(tr!("• Multi-sheet layout (standard, templates, gallery wrap, free composer)"));
                    ui.label(tr!("• Automatic CUPS PPD detection & custom media support (.emx)"));
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("Documentation:")).strong());
                        if ui.button(tr!("Open user guide")).clicked() {
                            self.open_user_guide();
                        }
                    });
                });
            self.show_about_modal = open;
        }
    }

    pub(crate) fn open_user_guide(&mut self) {
        let target = resolve_user_guide_target(lumaprint_i18n::language());
        match std::process::Command::new("xdg-open").arg(&target).spawn() {
            Ok(_) => {}
            Err(_) => {
                self.notices.error(tr!(
                    "Could not open browser (xdg-open): {target}",
                    target = target
                ));
            }
        }
    }
}

/// Crop of the source image, as the share cut away per edge. Cropping changes the image's
/// aspect ratio for every use (print size in single-image layouts); the image is never
/// distorted. Returns whether `crop` changed.
pub(crate) fn draw_source_crop_controls(ui: &mut Ui, t: &Tokens, crop: &mut CropSpec) -> bool {
    ui.label(RichText::new(tr!("Crop source image")).strong());
    ui.add_space(4.0);
    let max = CropSpec::MAX_EDGE_CROP * 100.0;
    let mut edges = crop.edges().map(|e| e * 100.0);
    let mut changed = false;
    for (value, label) in
        edges
            .iter_mut()
            .zip([tr!("Left"), tr!("Top"), tr!("Right"), tr!("Bottom")])
    {
        changed |= ui
            .add(
                locale_slider(value, 0.0..=max)
                    .step_by(0.5)
                    .suffix(" %")
                    .text(label),
            )
            .changed();
    }
    let cropped = edges.iter().any(|e| *e > 0.0);
    if ui
        .add_enabled(cropped, egui::Button::new(tr!("Reset crop")))
        .clicked()
    {
        edges = [0.0; 4];
        changed = true;
    }
    ui.label(
        RichText::new(tr!(
            "Applies to every use of the image and changes its aspect ratio."
        ))
        .small()
        .color(t.text_dim),
    );
    if changed {
        crop.set_edges(edges.map(|e| e / 100.0));
    }
    changed
}
