//! Printer settings section (CUPS queue, media, paper size, source, quality, detailed settings),
//! shared by LumaPrint and LumaZine. It draws and returns what the user changed; the app applies
//! it (see the `PrinterSettings` methods in `lumaprint-doc`).

use crate::{Tokens, truncate_label};
use egui::{RichText, Ui};
use lumaprint_cups::SystemPrinter;
use lumaprint_doc::{
    CustomMediaSpec, DetailedPrinterSettings, MEDIA_TYPES, PaperSource, PrintQuality,
    PrinterSettings, find_media_type,
};
use lumaprint_geom::PAPER_SIZES;
use lumaprint_i18n::tr;

/// What [`printer_settings_section`] shows.
pub struct PrinterSettingsView<'a> {
    pub settings: &'a PrinterSettings,
    /// Installed CUPS queues.
    pub printers: &'a [SystemPrinter],
    /// The user's custom media (listed first, ★).
    pub custom_media: &'a [CustomMediaSpec],
    /// The paper size is given by the document (e.g. LumaZine's sheet): shown as this text
    /// instead of the paper size choice, and without the borderless switch.
    pub fixed_paper: Option<&'a str>,
}

/// A change made in [`printer_settings_section`].
#[derive(Debug, Clone, PartialEq)]
pub enum PrinterSettingsAction {
    SelectQueue(String),
    RefreshPrinters,
    SetMediaKey(String),
    SetPaperSizeKey(String),
    SetInputSlotKey(String),
    SetPaperSource {
        source: PaperSource,
        borderless: bool,
    },
    SetResolutionKey(String),
    SetPrintQuality(PrintQuality),
    SetDetailed(DetailedPrinterSettings),
}

/// Printer, media type, paper size, paper source, borderless, print quality and the collapsed
/// detailed settings, with the choices of the selected queue's PPD (built-in lists without one).
pub fn printer_settings_section(
    ui: &mut Ui,
    t: &Tokens,
    view: &PrinterSettingsView<'_>,
) -> Option<PrinterSettingsAction> {
    let mut action = None;
    let settings = view.settings;
    let printers = view.printers;
    let cur_queue = settings.printer_queue.clone();
    let active_printer = printers
        .iter()
        .find(|p| p.queue_name == cur_queue)
        .or_else(|| printers.first())
        .cloned();
    let selected_printer_label = active_printer
        .as_ref()
        .map(|p| p.display_name.clone())
        .unwrap_or_else(|| cur_queue.clone());

    let cur_media_key = settings.media_key.clone();
    let active_custom = view
        .custom_media
        .iter()
        .find(|cm| {
            (!cm.key.is_empty() && cm.key.eq_ignore_ascii_case(&cur_media_key))
                || cm.name.eq_ignore_ascii_case(&cur_media_key)
        })
        .cloned();
    let base_lookup_key = active_custom
        .as_ref()
        .map(|cm| cm.base_media_key.as_str())
        .unwrap_or(cur_media_key.as_str());
    let cur_media = find_media_type(base_lookup_key).unwrap_or(&MEDIA_TYPES[0]);
    let custom_media_list = view.custom_media;
    let cur_size_key = settings.paper_size_key.clone();
    let cur_slot_key = settings.input_slot_key.clone();
    let cur_res_key = settings.resolution_key.clone();
    let mut src = settings.paper_source;
    let mut bl = settings.borderless;
    let mut qual = settings.quality;

    egui::Grid::new("grid_printer_settings")
        .num_columns(2)
        .spacing([14.0, 10.0])
        .min_col_width(130.0)
        .show(ui, |ui| {
            let printer_lbl = ui.label(RichText::new(tr!("Printer:")).color(t.text_dim));
            if let Some(ref ap) = active_printer {
                let tip = if ap.device_uri.is_empty() {
                    tr!(
                        "CUPS queue: {queue} ({state})",
                        queue = ap.queue_name,
                        state = ap.state_message
                    )
                } else {
                    tr!(
                        "CUPS queue: {queue} ({state})\nURI: {uri}",
                        queue = ap.queue_name,
                        state = ap.state_message,
                        uri = ap.device_uri
                    )
                };
                printer_lbl.on_hover_text(tip);
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("printer_queue_combo")
                    .selected_text(truncate_label(&selected_printer_label, 25))
                    .width(205.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for p in printers {
                            if ui
                                .selectable_label(p.queue_name == cur_queue, &p.display_name)
                                .clicked()
                            {
                                action =
                                    Some(PrinterSettingsAction::SelectQueue(p.queue_name.clone()));
                            }
                        }
                    });
                if ui
                    .button("🔄")
                    .on_hover_text(tr!("Reload the installed system printers (CUPS)"))
                    .clicked()
                {
                    action = Some(PrinterSettingsAction::RefreshPrinters);
                }
            });
            ui.end_row();

            ui.label(RichText::new(tr!("Media type:")).color(t.text_dim));
            ui.horizontal(|ui| {
                let media_display = if let Some(ref cm) = active_custom {
                    format!("★ {}", cm.name)
                } else {
                    active_printer
                        .as_ref()
                        .and_then(|ap| {
                            ap.capabilities
                                .media_types
                                .iter()
                                .find(|m| m.code.eq_ignore_ascii_case(&cur_media_key))
                                .map(|m| m.label.clone())
                        })
                        .unwrap_or_else(|| cur_media.name.to_string())
                };
                egui::ComboBox::from_id_salt("media_combo")
                    .selected_text(truncate_label(&media_display, 25))
                    .width(205.0)
                    .height(480.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        if !custom_media_list.is_empty() {
                            for cm in custom_media_list {
                                let cm_key = if cm.key.is_empty() { &cm.name } else { &cm.key };
                                let is_sel = cm_key.eq_ignore_ascii_case(&cur_media_key)
                                    || cm.name.eq_ignore_ascii_case(&cur_media_key);
                                let lbl = if cm.user_media_id > 0 {
                                    format!("★ {} [ID {}]", cm.name, cm.user_media_id)
                                } else {
                                    format!("★ {}", cm.name)
                                };
                                if ui.selectable_label(is_sel, lbl).clicked() {
                                    action =
                                        Some(PrinterSettingsAction::SetMediaKey(cm_key.clone()));
                                }
                            }
                            ui.separator();
                        }
                        let has_ppd_media = active_printer
                            .as_ref()
                            .map(|ap| !ap.capabilities.media_types.is_empty())
                            .unwrap_or(false);
                        if let Some(ref ap) = active_printer
                            && has_ppd_media
                        {
                            for m in &ap.capabilities.media_types {
                                if ui
                                    .selectable_label(
                                        m.code.eq_ignore_ascii_case(&cur_media_key),
                                        &m.label,
                                    )
                                    .clicked()
                                {
                                    action =
                                        Some(PrinterSettingsAction::SetMediaKey(m.code.clone()));
                                }
                            }
                        }
                        if !has_ppd_media {
                            for m in MEDIA_TYPES {
                                if ui
                                    .selectable_label(m.key == cur_media_key, m.name)
                                    .clicked()
                                {
                                    action =
                                        Some(PrinterSettingsAction::SetMediaKey(m.key.to_string()));
                                }
                            }
                        }
                    });
                let ink_badge = if cur_media.uses_matte_black {
                    RichText::new("MK").color(t.warning).strong()
                } else {
                    RichText::new("PK").color(t.accent).strong()
                };
                ui.label(ink_badge);
            });
            ui.end_row();

            ui.label(RichText::new(tr!("Paper size:")).color(t.text_dim));
            if let Some(fixed) = view.fixed_paper {
                ui.label(fixed);
                ui.end_row();
            } else {
                let size_display = active_printer
                    .as_ref()
                    .and_then(|ap| {
                        ap.capabilities
                            .page_sizes
                            .iter()
                            .find(|s| s.code.eq_ignore_ascii_case(&cur_size_key))
                            .map(|s| s.label.clone())
                    })
                    .unwrap_or_else(|| cur_size_key.clone());
                egui::ComboBox::from_id_salt("paper_size_combo")
                    .selected_text(truncate_label(&size_display, 28))
                    .width(240.0)
                    .height(440.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        let has_ppd_sizes = active_printer
                            .as_ref()
                            .map(|ap| !ap.capabilities.page_sizes.is_empty())
                            .unwrap_or(false);
                        if let Some(ref ap) = active_printer
                            && has_ppd_sizes
                        {
                            for s in &ap.capabilities.page_sizes {
                                if ui
                                    .selectable_label(
                                        s.code.eq_ignore_ascii_case(&cur_size_key),
                                        &s.label,
                                    )
                                    .clicked()
                                {
                                    action = Some(PrinterSettingsAction::SetPaperSizeKey(
                                        s.code.clone(),
                                    ));
                                }
                            }
                        }
                        if !has_ppd_sizes {
                            for p in PAPER_SIZES {
                                if ui.selectable_label(p.key == cur_size_key, p.name).clicked() {
                                    action = Some(PrinterSettingsAction::SetPaperSizeKey(
                                        p.key.to_string(),
                                    ));
                                }
                            }
                        }
                    });
                ui.end_row();
            }
            ui.label(RichText::new(tr!("Paper source:")).color(t.text_dim));
            let has_ppd_slots = active_printer
                .as_ref()
                .map(|ap| !ap.capabilities.input_slots.is_empty())
                .unwrap_or(false);
            let slot_display = active_printer
                .as_ref()
                .and_then(|ap| {
                    ap.capabilities
                        .input_slots
                        .iter()
                        .find(|s| s.code.eq_ignore_ascii_case(&cur_slot_key))
                        .map(|s| s.label.clone())
                })
                .unwrap_or_else(|| src.label(bl).to_string());
            egui::ComboBox::from_id_salt("paper_src_combo")
                .selected_text(truncate_label(&slot_display, 28))
                .width(240.0)
                .truncate()
                .show_ui(ui, |ui| {
                    if let Some(ref ap) = active_printer
                        && has_ppd_slots
                    {
                        for s in &ap.capabilities.input_slots {
                            if ui
                                .selectable_label(
                                    s.code.eq_ignore_ascii_case(&cur_slot_key),
                                    &s.label,
                                )
                                .clicked()
                            {
                                action =
                                    Some(PrinterSettingsAction::SetInputSlotKey(s.code.clone()));
                            }
                        }
                    }
                    if !has_ppd_slots {
                        for s in PaperSource::ALL {
                            if ui.selectable_value(&mut src, s, s.label(bl)).changed() {
                                action = Some(PrinterSettingsAction::SetPaperSource {
                                    source: src,
                                    borderless: bl,
                                });
                            }
                        }
                    }
                });
            ui.end_row();

            if view.fixed_paper.is_none() {
                ui.label(RichText::new(tr!("Borderless:")).color(t.text_dim));
                if ui
                    .checkbox(&mut bl, tr!("Enable borderless printing"))
                    .changed()
                {
                    action = Some(PrinterSettingsAction::SetPaperSource {
                        source: src,
                        borderless: bl,
                    });
                }
                ui.end_row();
            }
            ui.label(RichText::new(tr!("Print quality:")).color(t.text_dim));
            let has_ppd_res = active_printer
                .as_ref()
                .map(|ap| !ap.capabilities.resolutions.is_empty())
                .unwrap_or(false);
            let res_display = active_printer
                .as_ref()
                .and_then(|ap| {
                    ap.capabilities
                        .resolutions
                        .iter()
                        .find(|r| r.code.eq_ignore_ascii_case(&cur_res_key))
                        .map(|r| r.label.clone())
                })
                .unwrap_or_else(|| qual.label().to_string());
            egui::ComboBox::from_id_salt("quality_combo")
                .selected_text(truncate_label(&res_display, 28))
                .width(240.0)
                .truncate()
                .show_ui(ui, |ui| {
                    if let Some(ref ap) = active_printer
                        && has_ppd_res
                    {
                        for r in &ap.capabilities.resolutions {
                            if r.code.eq_ignore_ascii_case("CarbonBlack")
                                && !cur_media.supports_carbon_black
                            {
                                continue;
                            }
                            if ui
                                .selectable_label(
                                    r.code.eq_ignore_ascii_case(&cur_res_key),
                                    &r.label,
                                )
                                .clicked()
                            {
                                action =
                                    Some(PrinterSettingsAction::SetResolutionKey(r.code.clone()));
                            }
                        }
                    }
                    if !has_ppd_res {
                        for q in PrintQuality::ALL {
                            if q == PrintQuality::CarbonBlack5760x1440
                                && !cur_media.supports_carbon_black
                            {
                                continue;
                            }
                            if ui.selectable_value(&mut qual, q, q.label()).changed() {
                                action = Some(PrinterSettingsAction::SetPrintQuality(qual));
                            }
                        }
                    }
                });
            ui.end_row();
            if let Some(ref cm) = active_custom {
                ui.label(RichText::new(tr!("Custom media:")).color(t.text_dim));
                let info = tr!(
                    "Base: {base} · slot: {slot} · duty: {duty}% · dry: {dry}s",
                    base = cm.base_media_key,
                    slot = cm.user_media_id,
                    duty = format!("{:+}", cm.ink_duty_percent),
                    dry = format!("{:.0}", cm.drying_time_sec)
                );
                ui.label(RichText::new(info).small().color(t.text_faint));
                ui.end_row();
            }
        });

    ui.add_space(6.0);
    // Detailed Settings (Detaillierte Einstellungen, EPL manual p. 24)
    egui::CollapsingHeader::new(RichText::new(tr!("Detailed settings")).color(t.text_dim))
        .id_salt("detailed_printer_settings")
        .default_open(false)
    .show(ui, |ui| {
        ui.add_space(4.0);
        let mut det = settings.detailed;
        let mut changed = false;
        if ui
            .add_enabled(
                cur_media.supports_black_enhance_overcoat,
                egui::Checkbox::new(
                    &mut det.black_enhance_overcoat,
                    tr!("Black Enhance Overcoat"),
                ),
            )
            .changed()
        {
            changed = true;
        }
        if ui
            .add_enabled(
                cur_media.supports_gloss_smoothing,
                egui::Checkbox::new(&mut det.gloss_smoothing, tr!("Gloss smoothing mode")),
            )
            .changed()
        {
            changed = true;
        }
        if ui
            .checkbox(
                &mut det.bottom_edge_priority,
                tr!("Prioritize print quality at the bottom edge"),
            )
            .on_hover_text(
                tr!("Uses a finer paper feed and more print head passes on the last ~20 mm of the sheet (when the paper leaves the rear main roller) to prevent banding at the bottom edge (slightly slower printing at the end of the sheet)."),
            )
            .changed()
        {
            changed = true;
        }
        if ui
            .checkbox(
                &mut det.apply_app_paper_settings,
                tr!("Apply app paper settings"),
            )
            .changed()
        {
            changed = true;
        }
        if changed {
            action = Some(PrinterSettingsAction::SetDetailed(det));
        }
    });
    action
}
