//! Menu bar, toolbar, modal dialogs and the user guide.

use crate::*;

pub(crate) const ONLINE_MANUAL_URL_EN: &str = "https://colorcube.github.io/lumaprint/manual/";

pub(crate) const ONLINE_MANUAL_URL_DE: &str = "https://colorcube.github.io/lumaprint/handbuch/";

/// Resolves the local offline HTML user guide (`index.html`) matching `lang` if found under `roots`,
/// otherwise falls back to the online manual URL (`https://colorcube.github.io/lumaprint/manual/` or `/handbuch/`).
pub(crate) fn resolve_user_guide_target_in_roots(
    lang: lumaprint_i18n::Language,
    roots: &[std::path::PathBuf],
) -> String {
    let subdirs: &[&str] = match lang {
        lumaprint_i18n::Language::German => &["handbuch", "manual"],
        lumaprint_i18n::Language::English => &["manual"],
    };
    for sub in subdirs {
        let rel_site = format!("site/{sub}/index.html");
        let rel_direct = format!("{sub}/index.html");
        for root in roots {
            for rel in [&rel_site, &rel_direct] {
                let candidate = root.join(rel);
                if candidate.is_file() {
                    let abs = std::fs::canonicalize(&candidate).unwrap_or(candidate);
                    return format!("file://{}", abs.display());
                }
            }
        }
    }
    match lang {
        lumaprint_i18n::Language::German => String::from(ONLINE_MANUAL_URL_DE),
        lumaprint_i18n::Language::English => String::from(ONLINE_MANUAL_URL_EN),
    }
}

pub(crate) fn resolve_user_guide_target(lang: lumaprint_i18n::Language) -> String {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        roots.push(exe_dir.join("../.."));
        roots.push(exe_dir.join("../share/doc/lumaprint"));
    }
    roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME")
        && !xdg_data.is_empty()
    {
        roots.push(std::path::PathBuf::from(xdg_data).join("doc/lumaprint"));
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.is_empty()
    {
        roots.push(std::path::PathBuf::from(home).join(".local/share/doc/lumaprint"));
    }
    roots.push(std::path::PathBuf::from("/usr/local/share/doc/lumaprint"));
    roots.push(std::path::PathBuf::from("/usr/share/doc/lumaprint"));
    resolve_user_guide_target_in_roots(lang, &roots)
}

/// Paints a toolbar Undo (`is_undo = true`) or Redo (`is_undo = false`) button using crisp vector
/// geometry so the icon never depends on missing system font glyphs.
pub(crate) fn draw_undo_redo_button(
    ui: &mut Ui,
    tokens: &Tokens,
    is_undo: bool,
    enabled: bool,
) -> egui::Response {
    let size = Vec2::new(28.0, 24.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    let bg = if !enabled {
        tokens.field.gamma_multiply(0.45)
    } else if resp.is_pointer_button_down_on() {
        tokens.accent.gamma_multiply(0.35)
    } else if resp.hovered() {
        tokens.hover
    } else {
        tokens.field
    };
    let border_col = if enabled && resp.hovered() {
        tokens.accent
    } else {
        tokens.field_border
    };
    let fg = if enabled {
        tokens.text
    } else {
        tokens.text_faint
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Middle,
    );

    let c = rect.center();
    let stroke = Stroke::new(1.7_f32, fg);
    let dir: f32 = if is_undo { -1.0 } else { 1.0 };

    // Curved U-turn shaft: bottom -> side -> top -> arrowhead tip
    let p_bottom = Pos2::new(c.x - dir * 1.0, c.y + 4.5);
    let p_side_bot = Pos2::new(c.x - dir * 5.5, c.y + 4.5);
    let p_side_top = Pos2::new(c.x - dir * 5.5, c.y - 2.0);
    let p_tip = Pos2::new(c.x + dir * 5.0, c.y - 2.0);

    // For undo, the arrow points left (`dir = -1.0` -> tip at left `c.x - 5.0`, curve on right `c.x + 5.5`)
    let shaft_pts = if is_undo {
        [
            Pos2::new(c.x - 2.0, c.y + 4.5),
            Pos2::new(c.x + 4.5, c.y + 4.5),
            Pos2::new(c.x + 6.0, c.y + 3.0),
            Pos2::new(c.x + 6.0, c.y - 0.5),
            Pos2::new(c.x + 4.5, c.y - 2.0),
            Pos2::new(c.x - 5.0, c.y - 2.0),
        ]
    } else {
        [
            Pos2::new(c.x + 2.0, c.y + 4.5),
            Pos2::new(c.x - 4.5, c.y + 4.5),
            Pos2::new(c.x - 6.0, c.y + 3.0),
            Pos2::new(c.x - 6.0, c.y - 0.5),
            Pos2::new(c.x - 4.5, c.y - 2.0),
            Pos2::new(c.x + 5.0, c.y - 2.0),
        ]
    };
    let _ = (p_bottom, p_side_bot, p_side_top);
    for seg in shaft_pts.windows(2) {
        p.line_segment([seg[0], seg[1]], stroke);
    }

    // Arrowhead at `p_tip`
    p.line_segment(
        [p_tip, Pos2::new(p_tip.x - dir * 3.6, p_tip.y - 3.2)],
        stroke,
    );
    p.line_segment(
        [p_tip, Pos2::new(p_tip.x - dir * 3.6, p_tip.y + 3.2)],
        stroke,
    );

    resp
}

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
                // A: Main Menu Bar: Datei | Ansicht | Bearbeiten | Einstellungen | Hilfe
                egui::menu::bar(ui, |ui| {
                    ui.menu_button(tr!("File"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        if ui.button(tr!("➕ Add images / folders…")).clicked() {
                            self.open_native_add_picker();
                            ui.close_menu();
                        }
                        if ui.button(tr!("💾 Export 16-bit sheet…")).clicked() {
                            self.open_native_export_picker();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr!("🪄 Distribute pool onto sheets")).clicked() {
                            self.exec(EngineCommand::AutoDistributePoolImages {
                                only_unassigned: true,
                            });
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr!("Reset all settings")).clicked() {
                            self.exec(EngineCommand::ResetToDefaults);
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr!("View"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        let view_mode = self.session.doc.canvas_view_mode;
                        let page_cnt = self.session.doc.page_count();
                        if menu_radio_with_shortcut(
                            ui,
                            view_mode == CanvasViewMode::SinglePage,
                            tr!("▢ Single sheet"),
                            "Ctrl+1",
                        )
                        .clicked()
                        {
                            self.exec(EngineCommand::SetCanvasViewMode(CanvasViewMode::SinglePage));
                            ui.close_menu();
                        }
                        if menu_radio_with_shortcut(
                            ui,
                            view_mode == CanvasViewMode::AllPagesOverview,
                            tr!("⊞ All sheets ({count})", count = page_cnt),
                            "Ctrl+2",
                        )
                        .clicked()
                        {
                            self.exec(EngineCommand::SetCanvasViewMode(
                                CanvasViewMode::AllPagesOverview,
                            ));
                            ui.close_menu();
                        }

                        ui.separator();
                        if self.session.doc.filmstrip_position != FilmstripPosition::Hidden {
                            self.last_visible_pool_position = self.session.doc.filmstrip_position;
                        }
                        let mut show_left = !self.session.doc.left_dock_collapsed
                            && self.session.doc.filmstrip_position != FilmstripPosition::Hidden;
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut show_left,
                            tr!("Image pool"),
                            "F9",
                        )
                        .changed()
                        {
                            if show_left {
                                if self.session.doc.filmstrip_position == FilmstripPosition::Hidden
                                {
                                    self.session.doc.filmstrip_position =
                                        self.last_visible_pool_position;
                                }
                                self.session.doc.left_dock_collapsed = false;
                            } else {
                                self.session.doc.left_dock_collapsed = true;
                            }
                        }
                        let mut show_right = self.session.doc.show_settings_panel
                            && !self.session.doc.right_dock_collapsed;
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut show_right,
                            tr!("Print settings"),
                            "F10",
                        )
                        .changed()
                        {
                            self.session.doc.show_settings_panel = show_right;
                            self.session.doc.right_dock_collapsed = !show_right;
                        }
                        let mut show_bottom = !self.session.doc.bottom_dock_collapsed;
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut show_bottom,
                            tr!("Sheet list"),
                            "F8",
                        )
                        .changed()
                        {
                            self.session.doc.bottom_dock_collapsed = !show_bottom;
                        }

                        ui.menu_button(tr!("◫ Arrange docks"), |ui| {
                            self.draw_dock_placement_menu(ui);
                        });

                        ui.separator();
                        let _ = menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut self.session.doc.show_slot_guides,
                            tr!("Slot frames"),
                            "Ctrl+G",
                        );
                        let _ = menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut self.session.doc.show_rulers,
                            tr!("Rulers"),
                            "Ctrl+R",
                        );

                        ui.separator();
                        let mut sp = self.session.doc.color.softproof;
                        let mut sp_changed = false;
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut sp.enabled,
                            tr!("👁 Soft proof"),
                            "Ctrl+Shift+S",
                        )
                        .changed()
                        {
                            sp_changed = true;
                        }
                        if menu_checkbox_with_shortcut(
                            ui,
                            sp.enabled,
                            &mut sp.simulate_paper_white,
                            tr!("Simulate paper white"),
                            "Ctrl+Shift+W",
                        )
                        .changed()
                        {
                            sp_changed = true;
                        }
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut sp.gamut_warning,
                            tr!("⚠ Gamut warning"),
                            "Ctrl+Shift+G",
                        )
                        .changed()
                        {
                            sp_changed = true;
                        }
                        if sp_changed {
                            self.exec(EngineCommand::SetSoftproof(sp));
                        }

                        ui.separator();
                        if ui
                            .add(egui::Button::new(tr!("🔍+ Zoom in")).shortcut_text("Ctrl++"))
                            .clicked()
                        {
                            self.zoom = (self.zoom + 0.15).min(2.5);
                            ui.close_menu();
                        }
                        if ui
                            .add(egui::Button::new(tr!("🔍− Zoom out")).shortcut_text("Ctrl+-"))
                            .clicked()
                        {
                            self.zoom = (self.zoom - 0.15).max(0.4);
                            ui.close_menu();
                        }
                        if ui
                            .add(egui::Button::new(tr!("🔍 Reset zoom")).shortcut_text("Ctrl+0"))
                            .clicked()
                        {
                            self.zoom = 1.0;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr!("Edit"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        if ui
                            .add_enabled(
                                self.session.can_undo(),
                                egui::Button::new(tr!("Undo")).shortcut_text("Ctrl+Z"),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::Undo);
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                self.session.can_redo(),
                                egui::Button::new(tr!("Redo")).shortcut_text("Ctrl+Y"),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::Redo);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr!("New sheet")).clicked() {
                            self.exec(EngineCommand::AddPage {
                                initial_image_id: None,
                            });
                            ui.close_menu();
                        }
                        if ui.button(tr!("Duplicate sheet")).clicked() {
                            let pi = self.session.doc.active_page_index;
                            self.exec(EngineCommand::DuplicatePage { page_index: pi });
                            ui.close_menu();
                        }
                        if ui.button(tr!("Clear sheet")).clicked() {
                            let pi = self.session.doc.active_page_index;
                            self.exec(EngineCommand::ClearPageSlots { page_index: pi });
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr!("Settings"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                        ui.menu_button(tr!("Appearance"), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                            ui.label(RichText::new(tr!("UI theme")).strong());
                            for tk in ThemeKind::ALL {
                                if ui.radio(self.theme_kind == tk, tk.label()).clicked() {
                                    self.theme_kind = tk;
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            ui.label(
                                RichText::new(tr!(
                                    "Font & scaling (KDE: {font} {size} pt)",
                                    font = self.kde_typography.family_name,
                                    size = format!("{:.0}", self.kde_typography.point_size)
                                ))
                                .strong(),
                            );
                            for (scale, lbl) in [
                                (0.90_f32, tr!("90 % (compact)")),
                                (1.00_f32, tr!("100 % (KDE default)")),
                                (1.10_f32, tr!("110 % (larger)")),
                                (1.25_f32, tr!("125 % (large)")),
                            ] {
                                if ui
                                    .radio((self.ui_scale - scale).abs() < 0.02, lbl)
                                    .clicked()
                                {
                                    self.ui_scale = scale;
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.menu_button(tr!("Language"), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                            let current = lumaprint_i18n::language();
                            if ui
                                .radio(self.language.is_none(), tr!("System default"))
                                .clicked()
                            {
                                self.set_ui_language(None);
                                ui.close_menu();
                            }
                            for lang in lumaprint_i18n::Language::ALL {
                                if ui
                                    .radio(self.language.is_some() && current == lang, lang.label())
                                    .clicked()
                                {
                                    self.set_ui_language(Some(lang));
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        ui.menu_button(tr!("Arrange docks"), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                            self.draw_dock_placement_menu(ui);
                        });
                        ui.separator();
                        ui.label(RichText::new(tr!("Unit of measurement")).strong());
                        for unit in [DisplayUnit::Mm, DisplayUnit::Inch] {
                            if ui
                                .radio(
                                    self.session.doc.display_unit == unit,
                                    match unit {
                                        DisplayUnit::Mm => tr!("Millimeters (mm)"),
                                        DisplayUnit::Inch => tr!("Inches (inch)"),
                                    },
                                )
                                .clicked()
                            {
                                self.session.doc.display_unit = unit;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label(RichText::new(tr!("Workspace background")).strong());
                        for tone in CanvasBackdropTone::ALL {
                            let lbl = match tone {
                                CanvasBackdropTone::DarkGray => tr!("Dark gray (default)"),
                                CanvasBackdropTone::MediumGray => tr!("Medium gray"),
                                CanvasBackdropTone::LightGray => tr!("Light gray"),
                                CanvasBackdropTone::White => tr!("White"),
                            };
                            if ui
                                .radio(self.session.doc.canvas_backdrop == tone, lbl)
                                .clicked()
                            {
                                self.session.doc.canvas_backdrop = tone;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label(
                            RichText::new(tr!("Monitor color management (Wayland / KWin)"))
                                .strong(),
                        );
                        let cur_disp = self.session.doc.color.display_color_space;
                        for dm in DisplayColorSpaceMode::ALL {
                            if ui.radio(cur_disp == dm, dm.label()).clicked() {
                                self.exec(EngineCommand::SetDisplayColorSpace(dm));
                                self.sync_wayland_color_management();
                                ui.close_menu();
                            }
                        }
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
                                (format!("✓ {mon_str}{icc_str} → {active_str}"), t.success)
                            } else {
                                (String::from(tr!("sRGB (standard surface)")), t.text_dim)
                            };
                            ui.label(RichText::new(badge_text).small().color(badge_col));
                        }
                    });

                    ui.menu_button(tr!("Help"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        if ui
                            .add(egui::Button::new(tr!("📖 User guide")).shortcut_text("F1"))
                            .clicked()
                        {
                            self.open_user_guide();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr!("ℹ About LumaPrint…")).clicked() {
                            self.show_about_modal = true;
                            ui.close_menu();
                        }
                    });
                });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                // B: Strictly Global Toolbar (Undo/Redo with vector icons, View Mode, Slot Frame Icon, Global Softproof/Gamut)
                ui.horizontal_wrapped(|ui| {
                    if draw_undo_redo_button(ui, &t, true, self.session.can_undo())
                        .on_hover_text(tr!("Undo (Ctrl+Z)"))
                        .clicked()
                    {
                        self.exec(EngineCommand::Undo);
                    }
                    if draw_undo_redo_button(ui, &t, false, self.session.can_redo())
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
                            tr!("▢ Single sheet"),
                        )
                        .on_hover_text(tr!("Detail view of the active sheet (Ctrl+1)"))
                        .clicked()
                    {
                        self.exec(EngineCommand::SetCanvasViewMode(CanvasViewMode::SinglePage));
                    }
                    if ui
                        .selectable_label(
                            view_mode == CanvasViewMode::AllPagesOverview,
                            tr!("⊞ All sheets ({count})", count = page_cnt),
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

                    if draw_slot_guides_toolbar_button(ui, &t, self.session.doc.show_slot_guides)
                        .on_hover_text(tr!("Show slot frames (dashed line) (Ctrl+G)"))
                        .clicked()
                    {
                        self.session.doc.show_slot_guides = !self.session.doc.show_slot_guides;
                    }
                    if draw_rulers_toolbar_button(ui, &t, self.session.doc.show_rulers)
                        .on_hover_text(tr!("Show rulers (Ctrl+R)"))
                        .clicked()
                    {
                        self.session.doc.show_rulers = !self.session.doc.show_rulers;
                    }

                    ui.separator();

                    // Global Softproof & Gamut Warning
                    let mut sp = self.session.doc.color.softproof;
                    let mut sp_changed = false;
                    if ui
                        .selectable_label(sp.enabled, tr!("👁 Soft proof"))
                        .on_hover_text(tr!(
                            "Simulates the selected paper ICC profile on screen (Ctrl+Shift+S)"
                        ))
                        .clicked()
                    {
                        sp.enabled = !sp.enabled;
                        sp_changed = true;
                    }
                    if sp.enabled {
                        if ui
                            .checkbox(&mut sp.simulate_paper_white, tr!("Paper white"))
                            .on_hover_text(tr!("Simulate paper white (Ctrl+Shift+W)"))
                            .changed()
                        {
                            sp_changed = true;
                        }
                        egui::ComboBox::from_id_salt("viewing_light_combo")
                            .selected_text(sp.viewing_light.label())
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for vl in ViewingLight::ALL {
                                    if ui
                                        .selectable_value(&mut sp.viewing_light, vl, vl.label())
                                        .changed()
                                    {
                                        sp_changed = true;
                                    }
                                }
                            });
                    }
                    if ui
                        .selectable_label(sp.gamut_warning, tr!("⚠ Gamut warning"))
                        .on_hover_text(tr!(
                            "Highlights colors that cannot be printed (Ctrl+Shift+G)"
                        ))
                        .clicked()
                    {
                        sp.gamut_warning = !sp.gamut_warning;
                        sp_changed = true;
                    }
                    if sp_changed {
                        self.exec(EngineCommand::SetSoftproof(sp));
                    }
                });
            });
    }

    pub(crate) fn draw_modals(&mut self, ctx: &Context) {
        // 1. Bildbeschnitt (Crop) Modal (EPL manual p. 15, 43)
        if self.show_crop_modal {
            let mut open = self.show_crop_modal;
            egui::Window::new(tr!("✂ Crop image (EPL crop view)"))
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
                        let mut changed = false;
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut crop.norm_x, 0.0..=0.8)
                                    .text(tr!("Left (X)")),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut crop.norm_y, 0.0..=0.8).text(tr!("Top (Y)")),
                            )
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut crop.norm_w, 0.1..=1.0).text(tr!("Width")))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut crop.norm_h, 0.1..=1.0).text(tr!("Height")))
                            .changed();
                        if changed {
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
            egui::Window::new(tr!("📁 Import a large folder into the image pool?"))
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
                                RichText::new(tr!("✓ Yes, import {count} images", count = paths.len()))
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
                self.exec(EngineCommand::ImportImageFiles { paths });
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
                        ui.label(RichText::new(tr!("📖 Documentation:")).strong());
                        if ui.button(tr!("📖 Open user guide  (F1)")).clicked() {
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
            Ok(_) => {
                self.session.status_message = tr!("Opened user guide: {target}", target = target);
            }
            Err(_) => {
                self.session.status_message = tr!(
                    "Could not open browser (xdg-open): {target}",
                    target = target
                );
            }
        }
    }
}
