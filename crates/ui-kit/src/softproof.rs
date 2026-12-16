//! Soft proof and gamut warning controls (toolbar and *View* menu).

use egui::Ui;
use lumaprint_cms::{SoftproofConfig, ViewingLight};
use lumaprint_i18n::tr;

use crate::menu_checkbox_with_shortcut;

/// Soft proof toggle, paper white and viewing light (while soft proof is on) and gamut warning
/// for the main toolbar. Call inside a horizontal layout. Returns whether `sp` changed.
pub fn softproof_toolbar(ui: &mut Ui, sp: &mut SoftproofConfig) -> bool {
    let mut changed = false;
    if ui
        .selectable_label(sp.enabled, tr!("👁 Soft proof"))
        .on_hover_text(tr!(
            "Simulates the selected paper ICC profile on screen (Ctrl+Shift+S)"
        ))
        .clicked()
    {
        sp.enabled = !sp.enabled;
        changed = true;
    }
    if sp.enabled {
        changed |= ui
            .checkbox(&mut sp.simulate_paper_white, tr!("Paper white"))
            .on_hover_text(tr!("Simulate paper white (Ctrl+Shift+W)"))
            .changed();
        egui::ComboBox::from_id_salt("viewing_light_combo")
            .selected_text(sp.viewing_light.label())
            .width(150.0)
            .show_ui(ui, |ui| {
                for vl in ViewingLight::ALL {
                    changed |= ui
                        .selectable_value(&mut sp.viewing_light, vl, vl.label())
                        .changed();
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
        changed = true;
    }
    changed
}

/// Soft proof, paper white and gamut warning entries for the *View* menu, with their
/// shortcuts. Returns whether `sp` changed.
pub fn softproof_menu_entries(ui: &mut Ui, sp: &mut SoftproofConfig) -> bool {
    let mut changed = false;
    changed |= menu_checkbox_with_shortcut(
        ui,
        true,
        &mut sp.enabled,
        tr!("👁 Soft proof"),
        "Ctrl+Shift+S",
    )
    .changed();
    changed |= menu_checkbox_with_shortcut(
        ui,
        sp.enabled,
        &mut sp.simulate_paper_white,
        tr!("Simulate paper white"),
        "Ctrl+Shift+W",
    )
    .changed();
    changed |= menu_checkbox_with_shortcut(
        ui,
        true,
        &mut sp.gamut_warning,
        tr!("⚠ Gamut warning"),
        "Ctrl+Shift+G",
    )
    .changed();
    changed
}
