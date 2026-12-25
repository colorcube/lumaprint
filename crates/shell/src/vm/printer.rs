//! View model of the printer panel: presets, printer settings (CUPS queue, media, paper size,
//! paper source, borderless, print quality, detailed settings) and printer status / ink levels.
//! Same choices and visibility rules as the egui sections "★ Presets", "1. Printer settings"
//! (`lumaprint_ui_kit::printer_settings_section`) and "4. Printer status & ink levels".

use crate::controller::Controller;
use crate::vm::arg_str;
use lumaprint_cups::SystemPrinter;
use lumaprint_doc::{
    CustomMediaSpec, MEDIA_TYPES, MediaTypeSpec, PaperSource, PrintQuality, find_media_type,
};
use lumaprint_engine::EngineCommand;
use lumaprint_geom::PAPER_SIZES;
use lumaprint_i18n::tr;
use serde_json::{Value, json};

/// The printer panel as JSON.
#[must_use]
pub fn panel(ctrl: &Controller) -> Value {
    json!({
        "presets": presets(ctrl),
        "printer": printer(ctrl),
        "status": status(ctrl),
    })
}

/// Panel operations `"printer.<name>"` (`None` for unknown names). They change the document only
/// through `ctrl.exec(EngineCommand)`; the answer is `{"ok": bool}`.
///
/// - `select_queue {key}`, `refresh_printers`, `set_media {key}`, `set_paper_size {key}`
/// - `set_source {key}`: a PPD input slot code, or a built-in [`PaperSource`] name
/// - `set_borderless {on}`, `set_quality {key}` (PPD resolution code or [`PrintQuality`] name)
/// - `set_detailed {field, on}` with `field` one of `black_enhance_overcoat`,
///   `gloss_smoothing`, `bottom_edge_priority`, `apply_app_paper_settings`
/// - `load_preset {name}`, `save_preset {name}`, `delete_preset {name}`
/// - `refresh_status`: queries the ink levels of the selected printer via IPP
pub fn handle(ctrl: &mut Controller, name: &str, args: &Value) -> Option<Value> {
    let key = || arg_str(args, "key").map(str::to_string);
    let preset_name = || {
        arg_str(args, "name")
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
    };
    let on = args.get("on").and_then(Value::as_bool);
    let ok = match name {
        "select_queue" => key().is_some_and(|k| ctrl.exec(EngineCommand::SelectPrinterQueue(k))),
        "refresh_printers" => ctrl.exec(EngineCommand::RefreshPrinters),
        "set_media" => key().is_some_and(|k| ctrl.exec(EngineCommand::SetMediaKey(k))),
        "set_paper_size" => key().is_some_and(|k| ctrl.exec(EngineCommand::SetPaperSizeKey(k))),
        "set_source" => key().is_some_and(|k| set_source(ctrl, &k)),
        "set_borderless" => on.is_some_and(|on| {
            let source = ctrl.session.doc.printer.paper_source;
            ctrl.exec(EngineCommand::SetPaperSource {
                source,
                borderless: on,
            })
        }),
        "set_quality" => key().is_some_and(|k| set_quality(ctrl, &k)),
        "set_detailed" => match (arg_str(args, "field"), on) {
            (Some(field), Some(on)) => set_detailed(ctrl, field, on),
            _ => false,
        },
        "load_preset" => {
            preset_name().is_some_and(|n| ctrl.exec(EngineCommand::LoadPreset { name: n }))
        }
        "save_preset" => {
            preset_name().is_some_and(|n| ctrl.exec(EngineCommand::SavePreset { name: n }))
        }
        "delete_preset" => {
            preset_name().is_some_and(|n| ctrl.exec(EngineCommand::DeletePreset { name: n }))
        }
        "refresh_status" => {
            ctrl.refresh_printer_status();
            true
        }
        _ => return None,
    };
    Some(json!({ "ok": ok }))
}

// ------------------------------------------------------------------------ helpers

/// The selected queue, or the first installed one (as the egui shell and the engine do).
fn active_printer(ctrl: &Controller) -> Option<&SystemPrinter> {
    let printers = &ctrl.session.system_printers;
    let queue = &ctrl.session.doc.printer.printer_queue;
    printers
        .iter()
        .find(|p| &p.queue_name == queue)
        .or_else(|| printers.first())
}

/// The custom media selected as media type (matched by key or name).
fn active_custom_media(ctrl: &Controller) -> Option<&CustomMediaSpec> {
    let cur = &ctrl.session.doc.printer.media_key;
    ctrl.session.doc.user_backup.custom_media.iter().find(|cm| {
        (!cm.key.is_empty() && cm.key.eq_ignore_ascii_case(cur))
            || cm.name.eq_ignore_ascii_case(cur)
    })
}

/// The built-in media spec of the selected media (the base media for custom media).
fn current_media_spec(ctrl: &Controller) -> &'static MediaTypeSpec {
    let base = active_custom_media(ctrl)
        .map_or(ctrl.session.doc.printer.media_key.as_str(), |cm| {
            cm.base_media_key.as_str()
        });
    find_media_type(base)
        .or_else(|| MEDIA_TYPES.first())
        .unwrap_or(&FALLBACK_MEDIA)
}

/// Only used if the built-in media table were empty.
static FALLBACK_MEDIA: MediaTypeSpec = MediaTypeSpec {
    key: "",
    name: "",
    mac_icc_filename: "",
    win_icc_filename: "",
    uses_matte_black: false,
    supports_carbon_black: false,
    supports_black_enhance_overcoat: false,
    supports_gloss_smoothing: false,
    default_feed: PaperSource::RearFeed,
};

fn option(key: &str, label: &str) -> Value {
    json!({ "key": key, "label": label })
}

/// Combo options plus the key to select: `current` is the matching option's exact key. When no
/// option matches, a disabled entry showing `fallback_label` is put first so the combo still
/// shows the current value (the egui combo shows it as its selected text).
fn choice(
    mut options: Vec<Value>,
    current: &str,
    matches: impl Fn(&str) -> bool,
    fallback_label: &str,
) -> Value {
    let found = options.iter().find_map(|o| {
        o.get("key")
            .and_then(Value::as_str)
            .filter(|k| matches(k))
            .map(str::to_string)
    });
    let current = found.unwrap_or_else(|| {
        let key = current;
        options.insert(
            0,
            json!({ "key": key, "label": fallback_label, "enabled": false }),
        );
        key.to_string()
    });
    json!({ "options": options, "current": current })
}

fn enum_name<T: serde::Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn enum_from_name<T: serde::de::DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_value(Value::String(name.to_string())).ok()
}

fn has_ppd_slots(ctrl: &Controller) -> bool {
    active_printer(ctrl).is_some_and(|p| !p.capabilities.input_slots.is_empty())
}

fn has_ppd_resolutions(ctrl: &Controller) -> bool {
    active_printer(ctrl).is_some_and(|p| !p.capabilities.resolutions.is_empty())
}

fn set_source(ctrl: &mut Controller, key: &str) -> bool {
    if has_ppd_slots(ctrl) {
        return ctrl.exec(EngineCommand::SetInputSlotKey(key.to_string()));
    }
    let Some(source) = enum_from_name::<PaperSource>(key) else {
        return false;
    };
    let borderless = ctrl.session.doc.printer.borderless;
    ctrl.exec(EngineCommand::SetPaperSource { source, borderless })
}

fn set_quality(ctrl: &mut Controller, key: &str) -> bool {
    if has_ppd_resolutions(ctrl) {
        return ctrl.exec(EngineCommand::SetResolutionKey(key.to_string()));
    }
    let Some(quality) = enum_from_name::<PrintQuality>(key) else {
        return false;
    };
    ctrl.exec(EngineCommand::SetPrintQuality(quality))
}

fn set_detailed(ctrl: &mut Controller, field: &str, on: bool) -> bool {
    let mut det = ctrl.session.doc.printer.detailed;
    match field {
        "black_enhance_overcoat" => det.black_enhance_overcoat = on,
        "gloss_smoothing" => det.gloss_smoothing = on,
        "bottom_edge_priority" => det.bottom_edge_priority = on,
        "apply_app_paper_settings" => det.apply_app_paper_settings = on,
        _ => return false,
    }
    ctrl.exec(EngineCommand::SetDetailedPrinterSettings(det))
}

// ------------------------------------------------------------------------ sections

fn presets(ctrl: &Controller) -> Value {
    let doc = &ctrl.session.doc;
    let items: Vec<Value> = doc
        .user_backup
        .presets
        .iter()
        .map(|p| option(&p.name, &p.name))
        .collect();
    let active = doc
        .active_preset_name
        .as_deref()
        .filter(|name| doc.user_backup.presets.iter().any(|p| p.name == *name));
    let combo = choice(
        items,
        active.unwrap_or_default(),
        |k| active == Some(k),
        tr!("Current settings"),
    );
    json!({
        "combo": combo,
        "active": active,
        "has_presets": !doc.user_backup.presets.is_empty(),
    })
}

fn printer(ctrl: &Controller) -> Value {
    let settings = &ctrl.session.doc.printer;
    let ap = active_printer(ctrl);
    let caps = ap.map(|p| &p.capabilities);
    let media = current_media_spec(ctrl);
    let custom = active_custom_media(ctrl);

    // Printer queue
    let printer_options: Vec<Value> = ctrl
        .session
        .system_printers
        .iter()
        .map(|p| json!({ "key": p.queue_name, "label": p.display_name, "tooltip": printer_tooltip(p) }))
        .collect();
    let queue = &settings.printer_queue;
    let printers = choice(
        printer_options,
        queue,
        |k| k == queue.as_str(),
        ap.map_or(queue.as_str(), |p| p.display_name.as_str()),
    );

    // Media type: custom media first (★ in egui), then the PPD media or the built-in list.
    let cur_media = &settings.media_key;
    let mut media_options: Vec<Value> = Vec::new();
    let custom_list = &ctrl.session.doc.user_backup.custom_media;
    for cm in custom_list {
        let key = if cm.key.is_empty() { &cm.name } else { &cm.key };
        let label = if cm.user_media_id > 0 {
            format!("{} [ID {}]", cm.name, cm.user_media_id)
        } else {
            cm.name.clone()
        };
        media_options.push(json!({
            "key": key,
            "label": label,
            "custom": true,
        }));
    }
    if !custom_list.is_empty() {
        media_options.push(json!({ "separator": true }));
    }
    let ppd_media = caps.map(|c| c.media_types.as_slice()).unwrap_or_default();
    if ppd_media.is_empty() {
        media_options.extend(MEDIA_TYPES.iter().map(|m| option(m.key, m.name)));
    } else {
        media_options.extend(ppd_media.iter().map(|m| option(&m.code, &m.label)));
    }
    let media_display = custom.map_or_else(
        || {
            ppd_media
                .iter()
                .find(|m| m.code.eq_ignore_ascii_case(cur_media))
                .map_or_else(|| media.name.to_string(), |m| m.label.clone())
        },
        |cm| cm.name.clone(),
    );
    // A custom media matches by key or name; the custom entries come first so they win.
    let media_choice = choice(
        media_options,
        cur_media,
        |k| {
            k.eq_ignore_ascii_case(cur_media)
                || custom.is_some_and(|cm| {
                    let ck = if cm.key.is_empty() { &cm.name } else { &cm.key };
                    ck == k
                })
        },
        &media_display,
    );

    // Paper size
    let cur_size = &settings.paper_size_key;
    let ppd_sizes = caps.map(|c| c.page_sizes.as_slice()).unwrap_or_default();
    let size_options: Vec<Value> = if ppd_sizes.is_empty() {
        PAPER_SIZES.iter().map(|p| option(p.key, p.name)).collect()
    } else {
        ppd_sizes
            .iter()
            .map(|s| option(&s.code, &s.label))
            .collect()
    };
    let size_choice = if ppd_sizes.is_empty() {
        choice(size_options, cur_size, |k| k == cur_size.as_str(), cur_size)
    } else {
        choice(
            size_options,
            cur_size,
            |k| k.eq_ignore_ascii_case(cur_size),
            cur_size,
        )
    };

    // Paper source
    let ppd_slots = caps.map(|c| c.input_slots.as_slice()).unwrap_or_default();
    let source_label = settings.paper_source.label(settings.borderless);
    let source_choice = if ppd_slots.is_empty() {
        let options = PaperSource::ALL
            .iter()
            .map(|s| option(&enum_name(*s), s.label(settings.borderless)))
            .collect();
        let cur = enum_name(settings.paper_source);
        choice(options, &cur, |k| k == cur, source_label)
    } else {
        let cur = &settings.input_slot_key;
        let options = ppd_slots
            .iter()
            .map(|s| option(&s.code, &s.label))
            .collect();
        choice(options, cur, |k| k.eq_ignore_ascii_case(cur), source_label)
    };

    // Print quality (CarbonBlack only when the media supports it)
    let ppd_res = caps.map(|c| c.resolutions.as_slice()).unwrap_or_default();
    let quality_label = settings.quality.label();
    let quality_choice = if ppd_res.is_empty() {
        let options = PrintQuality::ALL
            .iter()
            .filter(|q| **q != PrintQuality::CarbonBlack5760x1440 || media.supports_carbon_black)
            .map(|q| option(&enum_name(*q), q.label()))
            .collect();
        let cur = enum_name(settings.quality);
        choice(options, &cur, |k| k == cur, quality_label)
    } else {
        let cur = &settings.resolution_key;
        let options = ppd_res
            .iter()
            .filter(|r| !r.code.eq_ignore_ascii_case("CarbonBlack") || media.supports_carbon_black)
            .map(|r| option(&r.code, &r.label))
            .collect();
        let display = ppd_res
            .iter()
            .find(|r| r.code.eq_ignore_ascii_case(cur))
            .map_or(quality_label, |r| r.label.as_str());
        choice(options, cur, |k| k.eq_ignore_ascii_case(cur), display)
    };

    let custom_info = custom.map(|cm| {
        tr!(
            "Base: {base} · slot: {slot} · duty: {duty}% · dry: {dry}s",
            base = cm.base_media_key,
            slot = cm.user_media_id,
            duty = format!("{:+}", cm.ink_duty_percent),
            dry = format!("{:.0}", cm.drying_time_sec)
        )
    });

    let det = settings.detailed;
    json!({
        "printer_tooltip": ap.map(printer_tooltip),
        "printers": printers,
        "media": media_choice,
        "matte_black": media.uses_matte_black,
        "ink_badge": if media.uses_matte_black { "MK" } else { "PK" },
        "ink_badge_tooltip": if media.uses_matte_black {
            tr!("This media prints with Matte Black ink (MK)")
        } else {
            tr!("This media prints with Photo Black ink (PK)")
        },
        "paper_size": size_choice,
        "paper_source": source_choice,
        "borderless": settings.borderless,
        "quality": quality_choice,
        "custom_media_info": custom_info,
        "detailed": [
            {
                "field": "black_enhance_overcoat",
                "label": tr!("Black Enhance Overcoat"),
                "checked": det.black_enhance_overcoat,
                "enabled": media.supports_black_enhance_overcoat,
                "tooltip": "",
            },
            {
                "field": "gloss_smoothing",
                "label": tr!("Gloss smoothing mode"),
                "checked": det.gloss_smoothing,
                "enabled": media.supports_gloss_smoothing,
                "tooltip": "",
            },
            {
                "field": "bottom_edge_priority",
                "label": tr!("Prioritize print quality at the bottom edge"),
                "checked": det.bottom_edge_priority,
                "enabled": true,
                "tooltip": tr!("Uses a finer paper feed and more print head passes on the last ~20 mm of the sheet (when the paper leaves the rear main roller) to prevent banding at the bottom edge (slightly slower printing at the end of the sheet)."),
            },
            {
                "field": "apply_app_paper_settings",
                "label": tr!("Apply app paper settings"),
                "checked": det.apply_app_paper_settings,
                "enabled": true,
                "tooltip": "",
            },
        ],
    })
}

fn printer_tooltip(p: &SystemPrinter) -> String {
    if p.device_uri.is_empty() {
        tr!(
            "CUPS queue: {queue} ({state})",
            queue = p.queue_name,
            state = p.state_message
        )
    } else {
        tr!(
            "CUPS queue: {queue} ({state})\nURI: {uri}",
            queue = p.queue_name,
            state = p.state_message,
            uri = p.device_uri
        )
    }
}

fn status(ctrl: &Controller) -> Value {
    let st = &ctrl.session.printer_status;
    let channels: Vec<Value> = st
        .channels
        .iter()
        .map(|ch| {
            json!({
                "code": ch.code,
                "name": ch.name,
                "level": ch.level_percent.min(100),
                "color": ch.swatch_rgb,
            })
        })
        .collect();
    json!({
        "summary": st.state_summary,
        "online": st.online,
        "uri": st.printer_uri,
        "channels": channels,
        "empty_text": tr!("No IPP ink levels loaded (query them from the selected printer with 'Refresh')."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumaprint_cups::{PrinterCapabilities, PrinterOptionChoice};

    fn choice_of(code: &str, label: &str) -> PrinterOptionChoice {
        PrinterOptionChoice {
            code: code.into(),
            label: label.into(),
            is_default: false,
        }
    }

    /// A controller without installed printers (built-in lists).
    fn plain() -> Controller {
        let mut c = Controller::default();
        c.session.system_printers.clear();
        c.session.doc.user_backup.custom_media.clear();
        c.session.doc.user_backup.presets.clear();
        c.session.doc.active_preset_name = None;
        c.session.doc.printer = lumaprint_doc::PrinterSettings::default();
        c
    }

    /// A controller with one PPD printer offering its own options.
    fn with_ppd() -> Controller {
        let mut c = plain();
        let caps = PrinterCapabilities {
            page_sizes: vec![choice_of("A4", "A4 PPD"), choice_of("A3", "A3 PPD")],
            media_types: vec![
                choice_of("PremiumGlossy", "Glossy PPD"),
                choice_of("VelvetFineArt", "Velvet PPD"),
            ],
            input_slots: vec![choice_of("Rear", "Rear PPD"), choice_of("Roll", "Roll PPD")],
            resolutions: vec![
                choice_of("Fine", "Fine PPD"),
                choice_of("CarbonBlack", "CB"),
            ],
            ..PrinterCapabilities::default()
        };
        c.session.system_printers.push(SystemPrinter {
            queue_name: "P900".into(),
            display_name: "SC-P900".into(),
            device_uri: "usb://x".into(),
            is_default: true,
            state_message: "idle".into(),
            capabilities: caps,
        });
        c.session.doc.printer.printer_queue = "P900".into();
        c
    }

    fn keys(v: &Value) -> Vec<String> {
        v["options"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|o| o["key"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn builtin_lists_without_ppd() {
        let c = plain();
        let p = panel(&c);
        let pr = &p["printer"];
        assert_eq!(keys(&pr["media"]).len(), MEDIA_TYPES.len());
        assert_eq!(pr["media"]["current"], "PremiumGlossy");
        assert_eq!(pr["paper_size"]["current"], "A4");
        assert_eq!(pr["paper_source"]["current"], "RearFeed");
        assert_eq!(keys(&pr["paper_source"]).len(), PaperSource::ALL.len());
        assert_eq!(pr["quality"]["current"], "High1440x1440");
        assert_eq!(pr["ink_badge"], "PK");
        assert_eq!(pr["detailed"].as_array().map(Vec::len), Some(4));
    }

    #[test]
    fn carbon_black_only_for_supporting_media() {
        let mut c = plain();
        // A matte media without carbon black support.
        let matte = MEDIA_TYPES
            .iter()
            .find(|m| !m.supports_carbon_black)
            .map(|m| m.key);
        let Some(matte) = matte else { return };
        assert!(handle(&mut c, "set_media", &json!({ "key": matte })).is_some());
        let q = keys(&panel(&c)["printer"]["quality"]);
        assert!(!q.contains(&"CarbonBlack5760x1440".to_string()));

        let mut c = with_ppd();
        handle(&mut c, "set_media", &json!({ "key": matte }));
        let q = keys(&panel(&c)["printer"]["quality"]);
        assert!(!q.iter().any(|k| k == "CarbonBlack"));
        handle(&mut c, "set_media", &json!({ "key": "PremiumGlossy" }));
        let q = keys(&panel(&c)["printer"]["quality"]);
        assert!(q.iter().any(|k| k == "CarbonBlack"));
    }

    #[test]
    fn ppd_options_replace_builtin_lists() {
        let mut c = with_ppd();
        let pr = panel(&c)["printer"].clone();
        assert_eq!(keys(&pr["media"]), vec!["PremiumGlossy", "VelvetFineArt"]);
        assert_eq!(keys(&pr["paper_size"]), vec!["A4", "A3"]);
        assert_eq!(pr["printers"]["current"], "P900");

        assert_eq!(
            handle(&mut c, "set_source", &json!({ "key": "Roll" })),
            Some(json!({ "ok": true }))
        );
        assert_eq!(c.session.doc.printer.input_slot_key, "Roll");
        handle(&mut c, "set_quality", &json!({ "key": "Fine" }));
        assert_eq!(c.session.doc.printer.resolution_key, "Fine");
        assert_eq!(panel(&c)["printer"]["quality"]["current"], "Fine");
    }

    #[test]
    fn unknown_current_value_is_shown_disabled() {
        let mut c = with_ppd();
        c.session.doc.printer.paper_size_key = "Weird".into();
        let size = panel(&c)["printer"]["paper_size"].clone();
        assert_eq!(size["current"], "Weird");
        assert_eq!(size["options"][0]["enabled"], false);
    }

    #[test]
    fn builtin_source_quality_and_borderless() {
        let mut c = plain();
        handle(&mut c, "set_source", &json!({ "key": "RollPaper" }));
        assert_eq!(c.session.doc.printer.paper_source, PaperSource::RollPaper);
        handle(&mut c, "set_borderless", &json!({ "on": true }));
        assert!(c.session.doc.printer.borderless);
        assert_eq!(c.session.doc.printer.paper_source, PaperSource::RollPaper);
        handle(&mut c, "set_quality", &json!({ "key": "Normal720" }));
        assert_eq!(c.session.doc.printer.quality, PrintQuality::Normal720);
        assert_eq!(
            handle(&mut c, "set_quality", &json!({ "key": "Nope" })),
            Some(json!({ "ok": false }))
        );
    }

    #[test]
    fn detailed_settings() {
        let mut c = plain();
        handle(
            &mut c,
            "set_detailed",
            &json!({ "field": "bottom_edge_priority", "on": true }),
        );
        assert!(c.session.doc.printer.detailed.bottom_edge_priority);
        assert_eq!(
            handle(&mut c, "set_detailed", &json!({ "field": "x", "on": true })),
            Some(json!({ "ok": false }))
        );
    }

    #[test]
    fn presets_save_load_delete() {
        let mut c = plain();
        assert_eq!(panel(&c)["presets"]["has_presets"], false);
        assert_eq!(
            handle(&mut c, "save_preset", &json!({ "name": "  Baryta A3 " })),
            Some(json!({ "ok": true }))
        );
        let p = panel(&c)["presets"].clone();
        assert_eq!(p["active"], "Baryta A3");
        assert_eq!(p["combo"]["current"], "Baryta A3");
        // A change leaves the preset: the combo shows "Current settings" (disabled).
        handle(&mut c, "set_borderless", &json!({ "on": true }));
        let p = panel(&c)["presets"].clone();
        assert!(p["active"].is_null());
        assert_eq!(p["combo"]["options"][0]["enabled"], false);
        handle(&mut c, "load_preset", &json!({ "name": "Baryta A3" }));
        assert!(!c.session.doc.printer.borderless);
        assert_eq!(
            handle(&mut c, "save_preset", &json!({ "name": "   " })),
            Some(json!({ "ok": false }))
        );
        handle(&mut c, "delete_preset", &json!({ "name": "Baryta A3" }));
        assert!(c.session.doc.user_backup.presets.is_empty());
        assert!(handle(&mut c, "nope", &Value::Null).is_none());
    }

    #[test]
    fn custom_media_listed_first_with_info() {
        let mut c = plain();
        c.session
            .doc
            .user_backup
            .custom_media
            .push(CustomMediaSpec {
                key: "MyBaryta".into(),
                name: "My Baryta".into(),
                base_media_key: "PremiumGlossy".into(),
                user_media_id: 3,
                icc_profile_path: None,
                thickness_mm: 0.3,
                platen_gap: lumaprint_doc::PlatenGap::default(),
                drying_time_sec: 10.0,
                ink_duty_percent: 5,
                paper_feed_offset_percent: 0.0,
                ..CustomMediaSpec::default()
            });
        c.session.doc.printer.media_key = "MyBaryta".into();
        let pr = panel(&c)["printer"].clone();
        assert_eq!(pr["media"]["options"][0]["key"], "MyBaryta");
        assert_eq!(pr["media"]["options"][0]["label"], "My Baryta [ID 3]");
        assert_eq!(pr["media"]["options"][1]["separator"], true);
        assert_eq!(pr["media"]["current"], "MyBaryta");
        assert!(pr["custom_media_info"].is_string());
    }

    #[test]
    fn ink_channels() {
        let mut c = plain();
        let channel = serde_json::from_value(json!({
            "slot": 0, "code": "PK", "name": "Photo Black", "level_percent": 140,
            "swatch_rgb": { "r": 1, "g": 2, "b": 3 },
        }));
        let Ok(channel) = channel else {
            panic!("ink channel JSON");
        };
        c.session.printer_status.channels.push(channel);
        let st = panel(&c)["status"].clone();
        assert_eq!(st["channels"][0]["level"], 100);
        assert_eq!(st["channels"][0]["color"]["b"], 3);
        assert!(st["empty_text"].is_string());
    }
}
