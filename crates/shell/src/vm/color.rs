//! View model of the color panel (egui section "3. Color settings", the Advanced B&W controls
//! and the soft proof options of the egui toolbar).
//!
//! Enum values travel as their serde names (`"UseIccProfile"`, `"Perceptual"`, `"Darker"`, …),
//! so the shell stores them as combo keys and sends them back unchanged.

use crate::controller::Controller;
use crate::vm::arg_str;
use lumaprint_cms::{IccProfile, RenderingIntent, ViewingLight, WorkingColorSpace};
use lumaprint_color::{ABW_WHEEL_RANGE, AbwHighlightShift, AbwMidtone, AbwSettings, AbwTonePreset};
use lumaprint_doc::{ColorManagementMode, OutputSharpening, SPOOL_DITHERING_OPTION};
use lumaprint_engine::EngineCommand;
use lumaprint_i18n::tr;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Range of the ABW brightness, contrast and tonality sliders.
const ABW_TONE_RANGE: (i32, i32) = (-25, 25);
/// Range of the ABW maximum optical density slider.
const ABW_DENSITY_RANGE: (i32, i32) = (-50, 0);

/// Serde name of a unit enum value (`""` if it is not a plain string).
fn key_of<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(s)) => s,
        _ => String::new(),
    }
}

/// Parses the serde name in `args[field]` into a unit enum value.
fn parse_key<T: DeserializeOwned>(args: &Value, field: &str) -> Option<T> {
    let key = arg_str(args, field)?;
    serde_json::from_value(Value::String(key.to_owned())).ok()
}

fn arg_bool(args: &Value, field: &str) -> Option<bool> {
    args.get(field).and_then(Value::as_bool)
}

fn arg_i32(args: &Value, field: &str) -> Option<i32> {
    let v = args.get(field)?;
    let n = v.as_i64().or_else(|| {
        v.as_f64()
            .filter(|f| f.is_finite())
            .map(|f| f.round() as i64)
    })?;
    Some(i32::try_from(n.clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or(0))
}

fn option<T: Serialize>(value: &T, label: &str) -> Value {
    json!({ "key": key_of(value), "label": label })
}

/// Shortens `s` to `max_chars` characters with an ellipsis (as the egui panel does).
fn truncate_text(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_owned()
    } else {
        let prefix: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{prefix}…")
    }
}

fn icc_file_display(p: &IccProfile) -> String {
    p.file_path
        .as_ref()
        .map(|pb| pb.display().to_string())
        .unwrap_or_else(|| String::from(tr!("(built-in / synthetic)")))
}

/// Key of a color mode (the serde variant name without payload).
fn mode_key(mode: &ColorManagementMode) -> &'static str {
    match mode {
        ColorManagementMode::UseIccProfile => "UseIccProfile",
        ColorManagementMode::AdvancedBwPhoto => "AdvancedBwPhoto",
        ColorManagementMode::PrinterManagesColor { .. } => "PrinterManagesColor",
        ColorManagementMode::Grayscale => "Grayscale",
        ColorManagementMode::Vibrant => "Vibrant",
        ColorManagementMode::NoColorAdjustment => "NoColorAdjustment",
    }
}

/// Color mode from its key; `PrinterManagesColor` uses `space` (Adobe RGB by default).
fn mode_from_key(key: &str, space: Option<WorkingColorSpace>) -> Option<ColorManagementMode> {
    Some(match key {
        "UseIccProfile" => ColorManagementMode::UseIccProfile,
        "AdvancedBwPhoto" => ColorManagementMode::AdvancedBwPhoto,
        "PrinterManagesColor" => ColorManagementMode::PrinterManagesColor {
            space: space.unwrap_or(WorkingColorSpace::AdobeRgb1998),
        },
        "Grayscale" => ColorManagementMode::Grayscale,
        "Vibrant" => ColorManagementMode::Vibrant,
        "NoColorAdjustment" => ColorManagementMode::NoColorAdjustment,
        _ => return None,
    })
}

fn printer_space_label(space: WorkingColorSpace) -> &'static str {
    match space {
        WorkingColorSpace::Srgb => tr!("sRGB (EPSON standard)"),
        _ => tr!("Adobe RGB (EPL automatic / recommended)"),
    }
}

fn midtone_label(m: AbwMidtone) -> &'static str {
    match m {
        AbwMidtone::Light => tr!("Light"),
        AbwMidtone::Normal => tr!("Normal"),
        AbwMidtone::Dark => tr!("Dark"),
        AbwMidtone::Darker => tr!("Darker"),
        AbwMidtone::Darkest => tr!("Darkest"),
    }
}

fn highlight_shift_label(h: AbwHighlightShift) -> &'static str {
    match h {
        AbwHighlightShift::Off => tr!("Off"),
        AbwHighlightShift::ImageArea => tr!("On (image area)"),
        AbwHighlightShift::FullPage => tr!("On (full page)"),
    }
}

/// The color panel as JSON.
#[must_use]
pub fn panel(ctrl: &Controller) -> Value {
    let session = &ctrl.session;
    let color = &session.doc.color;
    let advanced = color.advanced_mode;
    let mode = &color.mode;
    let is_icc = matches!(mode, ColorManagementMode::UseIccProfile);
    let is_abw = matches!(mode, ColorManagementMode::AdvancedBwPhoto);
    let is_raw = matches!(mode, ColorManagementMode::NoColorAdjustment);
    let printer_space = match mode {
        ColorManagementMode::PrinterManagesColor { space } => Some(*space),
        _ => None,
    };
    let active = session.active_icc_profile();

    // Mode radios: advanced adds ABW and the calibration mode.
    let abw_in_printer = session.printer_supports_abw();
    let mut mode_list = vec![
        ColorManagementMode::UseIccProfile,
        ColorManagementMode::PrinterManagesColor {
            space: WorkingColorSpace::AdobeRgb1998,
        },
    ];
    if advanced {
        mode_list.push(ColorManagementMode::AdvancedBwPhoto);
        mode_list.push(ColorManagementMode::NoColorAdjustment);
    }
    let modes: Vec<Value> = mode_list
        .iter()
        .map(|m| {
            let label = match m {
                ColorManagementMode::AdvancedBwPhoto if abw_in_printer => {
                    tr!("Black & white (Advanced B&W in the printer)")
                }
                ColorManagementMode::AdvancedBwPhoto => tr!("Black & white (LumaPrint toning)"),
                _ => m.label(),
            };
            json!({ "key": mode_key(m), "label": label })
        })
        .collect();

    // Normal view: one summary row.
    let summary = if advanced {
        json!({ "visible": false })
    } else if is_icc {
        match active {
            Some(prof) => json!({
                "visible": true,
                "label": tr!("Active profile:"),
                "ok": true,
                "text": truncate_text(&prof.description, 40),
                "tooltip": tr!(
                    "Profile: {profile}\nFile: {file}\nApplied automatically: relative colorimetric + black point compensation (BPC)\nPrinter driver: NoColorAdjustment (no double color management)",
                    profile = prof.description,
                    file = icc_file_display(prof)
                ),
                "choose_icc": false,
            }),
            None => json!({
                "visible": true,
                "label": tr!("Active profile:"),
                "ok": false,
                "text": tr!("No profile"),
                "tooltip": tr!("No ICC profile was found for the selected paper yet. Choose an .icc/.icm file."),
                "choose_icc": true,
            }),
        }
    } else if printer_space.is_some() {
        json!({
            "visible": true,
            "label": tr!("Output:"),
            "ok": true,
            "text": tr!("Adobe RGB (automatic)"),
            "tooltip": tr!("Sends the print data in the wide Adobe RGB color space to the printer driver (like Epson Print Layout 'Intent: Automatic', LUT 0x06)."),
            "choose_icc": false,
        })
    } else {
        json!({ "visible": false })
    };

    // Advanced view, printer-managed color: color space and LUT badge.
    let printer_space_vm = match printer_space {
        Some(space) if advanced => {
            let (badge, tip) = match space {
                WorkingColorSpace::Srgb => (
                    tr!("Printer LUT active (sRGB, 0x00)"),
                    tr!(
                        "Sends the image in sRGB with EpsonColorMode=EpsonStandard (LUT 0x00) to the printer driver."
                    ),
                ),
                _ => (
                    tr!("Printer LUT active (Adobe RGB, 0x06)"),
                    tr!(
                        "Converts the image to Adobe RGB (1998) like Epson Print Layout ('Intent: Automatic') and enables EpsonColorMode=EpsonAdobeRGB (LUT 0x06)."
                    ),
                ),
            };
            let current = if space == WorkingColorSpace::Srgb {
                WorkingColorSpace::Srgb
            } else {
                WorkingColorSpace::AdobeRgb1998
            };
            json!({
                "visible": true,
                "current": key_of(&current),
                "options": [
                    option(&WorkingColorSpace::AdobeRgb1998, printer_space_label(WorkingColorSpace::AdobeRgb1998)),
                    option(&WorkingColorSpace::Srgb, printer_space_label(WorkingColorSpace::Srgb)),
                ],
                "badge": badge,
                "badge_tooltip": tip,
            })
        }
        _ => json!({ "visible": false }),
    };

    // Advanced view, ICC mode: automatic/manual profile, intent, BPC.
    let icc = if advanced && is_icc {
        let custom = color.custom_icc_profile_path.clone().unwrap_or_default();
        let mut profiles: Vec<Value> = session
            .available_icc_profile_list()
            .into_iter()
            .map(|(id, desc)| {
                json!({
                    "key": id,
                    "label": truncate_text(&desc, 48),
                    "tooltip": format!("{desc}\n({id})"),
                })
            })
            .collect();
        let listed = profiles
            .iter()
            .any(|p| p.get("key").and_then(Value::as_str) == Some(custom.as_str()));
        if !custom.is_empty() && !listed {
            // A profile loaded from disk under another key: keep it selectable and selected.
            let desc = active
                .map(|p| p.description.clone())
                .unwrap_or_else(|| custom.clone());
            profiles.insert(
                0,
                json!({
                    "key": custom,
                    "label": truncate_text(&desc, 48),
                    "tooltip": format!("{desc}\n({custom})"),
                }),
            );
        }
        let (active_text, active_tip) = match active {
            Some(prof) => (
                truncate_text(&prof.description, 40),
                tr!(
                    "Profile: {profile}\nFile: {file}",
                    profile = prof.description,
                    file = icc_file_display(prof)
                ),
            ),
            None => (
                String::from(tr!("Automatic (from PPD)")),
                String::from(tr!("No separate ICC profile loaded.")),
            ),
        };
        let intents: Vec<Value> = RenderingIntent::ALL
            .iter()
            .map(|it| option(it, it.label()))
            .collect();
        json!({
            "visible": true,
            "auto": color.auto_select_icc_for_media,
            "auto_label": tr!("Automatic"),
            "auto_tooltip": tr!("Select the matching ICC profile automatically from the chosen paper"),
            "manual_label": tr!("Manual"),
            "manual_tooltip": tr!("Choose any installed or custom ICC profile (.icc / .icm)"),
            "profiles": profiles,
            "current": custom,
            "placeholder": tr!("Choose profile…"),
            "active_text": active_text,
            "active_tooltip": active_tip,
            "intent": key_of(&color.rendering_intent),
            "intents": intents,
            "bpc": color.black_point_compensation,
        })
    } else {
        json!({ "visible": false })
    };

    let note = if advanced && is_raw {
        json!({
            "visible": true,
            "text": tr!("Uncorrected raw data (test charts only)"),
            "tooltip": tr!("Sends uncorrected RGB values without color management directly to the printer driver (only for printing calibration test charts for profiling)."),
        })
    } else {
        json!({ "visible": false })
    };

    let driver = if advanced && (is_icc || is_abw || is_raw) {
        if session.driver_handles_abw() {
            json!({
                "visible": true,
                "ok": true,
                "text": tr!("Advanced B&W in the printer"),
                "tooltip": tr!("Sends sRGB with EpsonColorMode=AdvancedBW and the ABW settings (EpsonAbw*) like Epson Print Layout. The printer firmware does the gray conversion and toning; the preview is an approximation."),
            })
        } else {
            let drv = session
                .active_system_printer()
                .map(|sp| sp.capabilities.driver_color_control)
                .unwrap_or_default();
            json!({
                "visible": true,
                "ok": drv.is_known_driver_disable(),
                "text": drv.status_badge(),
                "tooltip": drv.status_tooltip(),
            })
        }
    } else {
        json!({ "visible": false })
    };

    let sharpening: Vec<Value> = OutputSharpening::ALL
        .iter()
        .map(|s| option(s, s.label()))
        .collect();

    let dithering = json!({
        "visible": advanced && SPOOL_DITHERING_OPTION,
        "checked": session.doc.printer.detailed.spool_dithering,
        "label": tr!("16 → 8 bit with dithering"),
        "tooltip": tr!("On (default): prevents banding in fine gradients.\nOff: simple rounding – 8-bit images go to the printer unchanged (like Epson Print Layout), and the print file is much smaller."),
    });

    let abw = abw_vm(&color.abw, advanced && is_abw);
    let softproof = softproof_vm(ctrl);

    let browse_dir = session
        .icc_search_dirs
        .iter()
        .find(|d| d.is_dir())
        .map(|d| d.display().to_string())
        .unwrap_or_default();

    json!({
        "advanced": advanced,
        "normal_tooltip": tr!("Simplified view with optimal defaults (relative colorimetric + black point compensation, or Adobe RGB)."),
        "advanced_tooltip": tr!("Advanced controls for manual ICC profile selection, rendering intent, black & white (ABW) and raw calibration prints."),
        "mode": mode_key(mode),
        "modes": modes,
        "summary": summary,
        "printer_space": printer_space_vm,
        "icc": icc,
        "note": note,
        "driver": driver,
        "sharpening": key_of(&color.output_sharpening),
        "sharpenings": sharpening,
        "dithering": dithering,
        "abw": abw,
        "softproof": softproof,
        "browse_dir": browse_dir,
    })
}

fn abw_vm(abw: &AbwSettings, visible: bool) -> Value {
    let presets: Vec<Value> = [
        (AbwTonePreset::Neutral, tr!("Neutral")),
        (AbwTonePreset::Cool, tr!("Cool")),
        (AbwTonePreset::Warm, tr!("Warm")),
        (AbwTonePreset::Sepia, tr!("Sepia")),
    ]
    .iter()
    .map(|(p, l)| option(p, l))
    .collect();
    let midtones: Vec<Value> = [
        AbwMidtone::Light,
        AbwMidtone::Normal,
        AbwMidtone::Dark,
        AbwMidtone::Darker,
        AbwMidtone::Darkest,
    ]
    .iter()
    .map(|m| option(m, midtone_label(*m)))
    .collect();
    let shifts: Vec<Value> = [
        AbwHighlightShift::Off,
        AbwHighlightShift::ImageArea,
        AbwHighlightShift::FullPage,
    ]
    .iter()
    .map(|h| option(h, highlight_shift_label(*h)))
    .collect();
    json!({
        "visible": visible,
        "preset": key_of(&abw.preset),
        "presets": presets,
        "midtone": key_of(&abw.midtone),
        "midtones": midtones,
        "circle_x": abw.circle_x,
        "circle_y": abw.circle_y,
        "wheel_range": ABW_WHEEL_RANGE,
        "brightness": abw.brightness,
        "contrast": abw.contrast,
        "shadow_toning": abw.shadow_toning,
        "highlight_toning": abw.highlight_toning,
        "max_optical_density": abw.max_optical_density,
        "tone_range": [ABW_TONE_RANGE.0, ABW_TONE_RANGE.1],
        "density_range": [ABW_DENSITY_RANGE.0, ABW_DENSITY_RANGE.1],
        "highlight_shift": key_of(&abw.highlight_shift),
        "highlight_shifts": shifts,
    })
}

fn softproof_vm(ctrl: &Controller) -> Value {
    let sp = ctrl.session.doc.color.softproof;
    let lights: Vec<Value> = ViewingLight::ALL
        .iter()
        .map(|vl| option(vl, vl.label()))
        .collect();
    json!({
        "enabled": sp.enabled,
        "paper_white": sp.simulate_paper_white,
        "gamut_warning": sp.gamut_warning,
        "viewing_light": key_of(&sp.viewing_light),
        "viewing_lights": lights,
        "enabled_tooltip": tr!("Simulates the selected paper ICC profile on screen (Ctrl+Shift+S)"),
        "paper_white_tooltip": tr!("Simulate paper white (Ctrl+Shift+W)"),
        "gamut_warning_tooltip": tr!("Highlights colors that cannot be printed (Ctrl+Shift+G)"),
    })
}

/// Runs `cmd` unless `unchanged` (avoids empty undo steps from echoing widgets).
fn exec_if(ctrl: &mut Controller, unchanged: bool, cmd: EngineCommand) -> bool {
    unchanged || ctrl.exec(cmd)
}

/// Manual ICC selection as egui does: keep the custom path, else the active profile's file,
/// else the first available profile.
fn manual_icc_default(ctrl: &Controller) -> Option<String> {
    let session = &ctrl.session;
    session
        .doc
        .color
        .custom_icc_profile_path
        .clone()
        .or_else(|| {
            session
                .active_icc_profile()
                .and_then(|p| p.file_path.as_ref())
                .map(|pb| pb.display().to_string())
        })
        .or_else(|| {
            session
                .available_icc_profile_list()
                .first()
                .map(|(k, _)| k.clone())
        })
}

/// Changes one or more ABW fields: `midtone`, `highlight_shift` (keys), `brightness`,
/// `contrast`, `shadow_toning`, `highlight_toning`, `max_optical_density`, `circle_x`,
/// `circle_y` (numbers, clamped). Wheel coordinates switch the preset to `Custom`.
fn patch_abw(abw: &mut AbwSettings, args: &Value) {
    if let Some(m) = parse_key::<AbwMidtone>(args, "midtone") {
        abw.midtone = m;
    }
    if let Some(h) = parse_key::<AbwHighlightShift>(args, "highlight_shift") {
        abw.highlight_shift = h;
    }
    let tone = |v: i32| v.clamp(ABW_TONE_RANGE.0, ABW_TONE_RANGE.1);
    if let Some(v) = arg_i32(args, "brightness") {
        abw.brightness = tone(v);
    }
    if let Some(v) = arg_i32(args, "contrast") {
        abw.contrast = tone(v);
    }
    if let Some(v) = arg_i32(args, "shadow_toning") {
        abw.shadow_toning = tone(v);
    }
    if let Some(v) = arg_i32(args, "highlight_toning") {
        abw.highlight_toning = tone(v);
    }
    if let Some(v) = arg_i32(args, "max_optical_density") {
        abw.max_optical_density = v.clamp(ABW_DENSITY_RANGE.0, ABW_DENSITY_RANGE.1);
    }
    let x = arg_i32(args, "circle_x");
    let y = arg_i32(args, "circle_y");
    if x.is_some() || y.is_some() {
        abw.set_wheel_coords(x.unwrap_or(abw.circle_x), y.unwrap_or(abw.circle_y));
    }
}

/// Panel queries and operations `"color.<name>"` (`None` for unknown names). Operations change
/// the document only through `ctrl.exec(EngineCommand)` and answer `{"ok": bool}`:
///
/// - `set_advanced {value}`, `set_mode {key, space?}`, `set_printer_space {key}`
/// - `set_icc_auto {value}`, `set_icc_profile {path}`, `set_intent {key}`, `set_bpc {value}`
/// - `set_sharpening {key}`, `set_dithering {value}`
/// - `abw_preset {key}`, `abw_wheel {x, y}`, `abw {field: value, …}` (see [`patch_abw`])
/// - `softproof {enabled?, paper_white?, gamut_warning?, viewing_light?}`
pub fn handle(ctrl: &mut Controller, name: &str, args: &Value) -> Option<Value> {
    let color = ctrl.session.doc.color.clone();
    let ok = match name {
        "panel" => return Some(panel(ctrl)),
        "set_advanced" => match arg_bool(args, "value") {
            Some(v) => exec_if(
                ctrl,
                v == color.advanced_mode,
                EngineCommand::SetColorAdvancedMode(v),
            ),
            None => false,
        },
        "set_mode" => {
            let space = parse_key::<WorkingColorSpace>(args, "space");
            match arg_str(args, "key").and_then(|k| mode_from_key(k, space)) {
                Some(mode) => {
                    let same = mode_key(&mode) == mode_key(&color.mode);
                    exec_if(ctrl, same, EngineCommand::SetColorMode(mode))
                }
                None => false,
            }
        }
        "set_printer_space" => match parse_key::<WorkingColorSpace>(args, "key") {
            Some(space) => {
                let mode = ColorManagementMode::PrinterManagesColor { space };
                exec_if(ctrl, mode == color.mode, EngineCommand::SetColorMode(mode))
            }
            None => false,
        },
        "set_icc_auto" => match arg_bool(args, "value") {
            Some(true) => exec_if(
                ctrl,
                color.auto_select_icc_for_media,
                EngineCommand::SetIccProfileSelection {
                    auto_select: true,
                    custom_path: None,
                },
            ),
            Some(false) => {
                let custom_path = manual_icc_default(ctrl);
                exec_if(
                    ctrl,
                    !color.auto_select_icc_for_media,
                    EngineCommand::SetIccProfileSelection {
                        auto_select: false,
                        custom_path,
                    },
                )
            }
            None => false,
        },
        "set_icc_profile" => match arg_str(args, "path").filter(|p| !p.trim().is_empty()) {
            Some(path) => {
                let same = !color.auto_select_icc_for_media
                    && color.custom_icc_profile_path.as_deref() == Some(path);
                exec_if(
                    ctrl,
                    same,
                    EngineCommand::SetIccProfileSelection {
                        auto_select: false,
                        custom_path: Some(path.to_owned()),
                    },
                )
            }
            None => false,
        },
        "set_intent" => match parse_key::<RenderingIntent>(args, "key") {
            Some(it) => exec_if(
                ctrl,
                it == color.rendering_intent,
                EngineCommand::SetRenderingIntent(it),
            ),
            None => false,
        },
        "set_bpc" => match arg_bool(args, "value") {
            Some(v) => exec_if(
                ctrl,
                v == color.black_point_compensation,
                EngineCommand::SetBlackPointCompensation(v),
            ),
            None => false,
        },
        "set_sharpening" => match parse_key::<OutputSharpening>(args, "key") {
            Some(s) => exec_if(
                ctrl,
                s == color.output_sharpening,
                EngineCommand::SetOutputSharpening(s),
            ),
            None => false,
        },
        "set_dithering" => match arg_bool(args, "value") {
            Some(v) => {
                let mut detailed = ctrl.session.doc.printer.detailed;
                let same = detailed.spool_dithering == v;
                detailed.spool_dithering = v;
                exec_if(
                    ctrl,
                    same,
                    EngineCommand::SetDetailedPrinterSettings(detailed),
                )
            }
            None => false,
        },
        "abw_preset" => match parse_key::<AbwTonePreset>(args, "key") {
            Some(p) => {
                let mut next = color.abw.clone();
                next.apply_preset(p);
                exec_if(ctrl, next == color.abw, EngineCommand::SetAbwPreset(p))
            }
            None => false,
        },
        "abw_wheel" => match (arg_i32(args, "x"), arg_i32(args, "y")) {
            (Some(x), Some(y)) => {
                let mut next = color.abw.clone();
                next.set_wheel_coords(x, y);
                exec_if(
                    ctrl,
                    next == color.abw,
                    EngineCommand::SetAbwWheel {
                        x: next.circle_x,
                        y: next.circle_y,
                    },
                )
            }
            _ => false,
        },
        "abw" => {
            let mut next = color.abw.clone();
            patch_abw(&mut next, args);
            let same = next == color.abw;
            exec_if(ctrl, same, EngineCommand::SetAbwSettings(next))
        }
        "softproof" => {
            let mut sp = color.softproof;
            if let Some(v) = arg_bool(args, "enabled") {
                sp.enabled = v;
            }
            if let Some(v) = arg_bool(args, "paper_white") {
                sp.simulate_paper_white = v;
            }
            if let Some(v) = arg_bool(args, "gamut_warning") {
                sp.gamut_warning = v;
            }
            if let Some(vl) = parse_key::<ViewingLight>(args, "viewing_light") {
                sp.viewing_light = vl;
            }
            exec_if(ctrl, sp == color.softproof, EngineCommand::SetSoftproof(sp))
        }
        _ => return None,
    };
    Some(json!({ "ok": ok }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(c: &mut Controller, name: &str, args: Value) -> bool {
        handle(c, name, &args)
            .and_then(|v| v.get("ok").and_then(Value::as_bool))
            .expect("known op")
    }

    fn keys(list: &Value) -> Vec<String> {
        list.as_array()
            .expect("array")
            .iter()
            .filter_map(|o| o.get("key").and_then(Value::as_str).map(str::to_owned))
            .collect()
    }

    #[test]
    fn normal_view_offers_two_modes_and_a_summary() {
        let c = Controller::default();
        let p = panel(&c);
        assert_eq!(p["advanced"], false);
        assert_eq!(keys(&p["modes"]), ["UseIccProfile", "PrinterManagesColor"]);
        assert_eq!(p["mode"], "UseIccProfile");
        assert_eq!(p["summary"]["visible"], true);
        assert_eq!(p["icc"]["visible"], false);
        assert_eq!(p["abw"]["visible"], false);
        assert_eq!(keys(&p["sharpenings"]).len(), 4);
        assert_eq!(p["dithering"]["visible"], false);
    }

    #[test]
    fn advanced_view_adds_abw_and_calibration_modes() {
        let mut c = Controller::default();
        assert!(op(&mut c, "set_advanced", json!({"value": true})));
        let p = panel(&c);
        assert_eq!(
            keys(&p["modes"]),
            [
                "UseIccProfile",
                "PrinterManagesColor",
                "AdvancedBwPhoto",
                "NoColorAdjustment"
            ]
        );
        assert_eq!(p["summary"]["visible"], false);
        assert_eq!(p["icc"]["visible"], true);
        assert_eq!(p["icc"]["auto"], true);
        assert_eq!(keys(&p["icc"]["intents"]).len(), 4);
        assert_eq!(p["driver"]["visible"], true);

        assert!(op(&mut c, "set_mode", json!({"key": "NoColorAdjustment"})));
        let p = panel(&c);
        assert_eq!(p["note"]["visible"], true);
        assert_eq!(p["icc"]["visible"], false);
    }

    #[test]
    fn printer_space_switches_lut() {
        let mut c = Controller::default();
        op(&mut c, "set_advanced", json!({"value": true}));
        assert!(op(
            &mut c,
            "set_mode",
            json!({"key": "PrinterManagesColor"})
        ));
        assert_eq!(panel(&c)["printer_space"]["current"], "AdobeRgb1998");
        assert!(op(&mut c, "set_printer_space", json!({"key": "Srgb"})));
        assert_eq!(
            c.session.doc.color.mode,
            ColorManagementMode::PrinterManagesColor {
                space: WorkingColorSpace::Srgb
            }
        );
        let p = panel(&c);
        assert_eq!(p["printer_space"]["visible"], true);
        assert_eq!(p["printer_space"]["current"], "Srgb");
        // Re-selecting the current mode keeps the color space.
        op(&mut c, "set_mode", json!({"key": "PrinterManagesColor"}));
        assert_eq!(panel(&c)["printer_space"]["current"], "Srgb");
    }

    #[test]
    fn intent_bpc_and_sharpening_round_trip() {
        let mut c = Controller::default();
        op(&mut c, "set_advanced", json!({"value": true}));
        assert!(op(&mut c, "set_intent", json!({"key": "Perceptual"})));
        assert!(op(&mut c, "set_bpc", json!({"value": false})));
        assert!(op(&mut c, "set_sharpening", json!({"key": "High"})));
        let p = panel(&c);
        assert_eq!(p["icc"]["intent"], "Perceptual");
        assert_eq!(p["icc"]["bpc"], false);
        assert_eq!(p["sharpening"], "High");
        assert!(!op(&mut c, "set_intent", json!({"key": "Bogus"})));
        assert_eq!(
            c.session.doc.color.rendering_intent,
            RenderingIntent::Perceptual
        );
        assert!(c.exec(EngineCommand::Undo));
        assert_eq!(panel(&c)["sharpening"], "Off");
    }

    #[test]
    fn manual_icc_profile_is_listed_and_selected() {
        let mut c = Controller::default();
        op(&mut c, "set_advanced", json!({"value": true}));
        assert!(op(
            &mut c,
            "set_icc_profile",
            json!({"path": "/nonexistent/test-profile.icc"})
        ));
        let p = panel(&c);
        assert_eq!(p["icc"]["auto"], false);
        assert_eq!(p["icc"]["current"], "/nonexistent/test-profile.icc");
        assert!(keys(&p["icc"]["profiles"]).contains(&"/nonexistent/test-profile.icc".to_owned()));
        assert!(op(&mut c, "set_icc_auto", json!({"value": true})));
        assert_eq!(panel(&c)["icc"]["auto"], true);
        assert!(!op(&mut c, "set_icc_profile", json!({"path": "  "})));
    }

    #[test]
    fn abw_preset_wheel_and_sliders() {
        let mut c = Controller::default();
        op(&mut c, "set_advanced", json!({"value": true}));
        assert!(op(&mut c, "set_mode", json!({"key": "AdvancedBwPhoto"})));
        let p = panel(&c);
        assert_eq!(p["abw"]["visible"], true);
        assert_eq!(p["abw"]["wheel_range"], ABW_WHEEL_RANGE);

        assert!(op(&mut c, "abw_preset", json!({"key": "Cool"})));
        let abw = &c.session.doc.color.abw;
        assert_eq!((abw.circle_x, abw.circle_y), (-8, -45));

        assert!(op(&mut c, "abw_wheel", json!({"x": 500, "y": -3})));
        let abw = &c.session.doc.color.abw;
        assert_eq!((abw.circle_x, abw.circle_y), (ABW_WHEEL_RANGE, -3));
        assert_eq!(abw.preset, AbwTonePreset::Custom);

        assert!(op(
            &mut c,
            "abw",
            json!({"brightness": 40, "max_optical_density": 7, "midtone": "Light", "highlight_shift": "FullPage"})
        ));
        let abw = &c.session.doc.color.abw;
        assert_eq!(abw.brightness, 25);
        assert_eq!(abw.max_optical_density, 0);
        assert_eq!(abw.midtone, AbwMidtone::Light);
        assert_eq!(abw.highlight_shift, AbwHighlightShift::FullPage);

        assert!(op(&mut c, "abw", json!({"circle_y": 10})));
        assert_eq!(c.session.doc.color.abw.circle_y, 10);
        assert_eq!(c.session.doc.color.abw.circle_x, ABW_WHEEL_RANGE);
    }

    #[test]
    fn unchanged_values_add_no_undo_step() {
        let mut c = Controller::default();
        assert!(!c.session.can_undo());
        assert!(op(&mut c, "set_sharpening", json!({"key": "Off"})));
        assert!(op(&mut c, "softproof", json!({"gamut_warning": false})));
        assert!(!c.session.can_undo());
    }

    #[test]
    fn softproof_fields_patch() {
        let mut c = Controller::default();
        assert!(op(
            &mut c,
            "softproof",
            json!({"enabled": true, "gamut_warning": true, "viewing_light": "D65", "paper_white": false})
        ));
        let sp = c.session.doc.color.softproof;
        assert!(sp.enabled && sp.gamut_warning && !sp.simulate_paper_white);
        assert_eq!(sp.viewing_light, ViewingLight::D65);
        let p = panel(&c);
        assert_eq!(p["softproof"]["viewing_light"], "D65");
        assert_eq!(keys(&p["softproof"]["viewing_lights"]).len(), 3);
    }

    #[test]
    fn unknown_names_are_not_handled() {
        let mut c = Controller::default();
        assert!(handle(&mut c, "bogus", &Value::Null).is_none());
        assert!(handle(&mut c, "panel", &Value::Null).is_some());
        assert!(!op(&mut c, "set_mode", json!({"key": "Nope"})));
    }
}
