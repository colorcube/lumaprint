//! View model of the output panel (print and export, the egui sticky footer) and of the crop
//! dialog of a pool image.

use crate::controller::Controller;
use crate::vm::arg_str;
use lumaprint_doc::{CropSpec, ExportColorSpace, ExportFileFormat, ExportSettings, PrintScope};
use lumaprint_engine::EngineCommand;
use lumaprint_i18n::tr;
use serde_json::{Value, json};

/// Copies a print job may have (the egui copies field).
const COPIES_RANGE: (u32, u32) = (1, 99);

/// Step of the crop edges in percent (egui slider step).
const CROP_STEP_PERCENT: f64 = 0.5;

/// Base name of the export file suggested in the save dialog.
const EXPORT_BASE_NAME: &str = "lumaprint_sheet";

/// The output panel as JSON.
#[must_use]
pub fn panel(ctrl: &Controller) -> Value {
    let doc = &ctrl.session.doc;
    let exp = doc.export;
    json!({
        "scope": scope_key(doc.print_scope),
        "scope_options": scope_options(doc.page_count(), doc.active_page_index),
        "copies": doc.printer.copies.clamp(COPIES_RANGE.0, COPIES_RANGE.1),
        "copies_min": COPIES_RANGE.0,
        "copies_max": COPIES_RANGE.1,
        "test_strip": doc.test_strip.enabled,
        "dpi": exp.dpi.to_string(),
        "dpi_options": dpi_options(exp.dpi),
        "color_space": key_of(&exp.color_space),
        "color_space_options": ExportColorSpace::ALL
            .iter()
            .map(|cs| json!({ "key": key_of(cs), "label": cs.label() }))
            .collect::<Vec<_>>(),
        "format": key_of(&exp.format),
        "format_options": ExportFileFormat::ALL
            .iter()
            .map(|f| json!({ "key": key_of(f), "label": f.label() }))
            .collect::<Vec<_>>(),
        "extension": exp.format.extension(),
        "file_filters": file_filters(exp.format),
        "default_file_name": format!("{EXPORT_BASE_NAME}.{}", exp.format.extension()),
        "export_button": export_button_label(exp.format),
    })
}

/// Panel queries and operations `"output.<name>"` (`None` for unknown names). Operations change
/// the document only through `ctrl.exec(EngineCommand)` and answer `{"ok": bool}`.
///
/// - `set_scope {"scope": "AllPages" | "CurrentPage"}`
/// - `set_copies {"copies": n}` (clamped to 1..=99)
/// - `set_test_strip {"enabled": bool}` (keeps the strip rectangle)
/// - `set_export {"dpi"?: "720" | 720, "color_space"?: key, "format"?: key}`
/// - `crop {"image_id": id}`: the crop of a pool image for the crop dialog
/// - `set_crop_edges {"image_id": id, "edges": [left, top, right, bottom]}` in percent
/// - `reset_crop {"image_id": id}`
pub fn handle(ctrl: &mut Controller, name: &str, args: &Value) -> Option<Value> {
    let answer = match name {
        "panel" => panel(ctrl),
        "set_scope" => {
            let scope = arg_str(args, "scope").and_then(parse_key::<PrintScope>);
            ok(scope.is_some_and(|s| ctrl.exec(EngineCommand::SetPrintScope(s))))
        }
        "set_copies" => {
            let copies = args
                .get("copies")
                .and_then(Value::as_i64)
                .map(|c| c.clamp(i64::from(COPIES_RANGE.0), i64::from(COPIES_RANGE.1)))
                .and_then(|c| u32::try_from(c).ok());
            ok(copies.is_some_and(|c| ctrl.exec(EngineCommand::SetCopies(c))))
        }
        "set_test_strip" => {
            let enabled = args.get("enabled").and_then(Value::as_bool);
            let norm_rect = ctrl.session.doc.test_strip.norm_rect;
            ok(enabled.is_some_and(|enabled| {
                ctrl.exec(EngineCommand::SetTestStrip { enabled, norm_rect })
            }))
        }
        "set_export" => match export_from_args(ctrl.session.doc.export, args) {
            Some(next) => ok(ctrl.exec(EngineCommand::SetExportSettings(next))),
            None => ok(false),
        },
        "crop" => crop_info(ctrl, image_id(args)?),
        "set_crop_edges" => {
            let id = image_id(args)?;
            let Some(edges) = edges_from_args(args) else {
                return Some(ok(false));
            };
            ok(set_crop_edges(ctrl, id, edges))
        }
        "reset_crop" => {
            let id = image_id(args)?;
            ok(set_crop_edges(ctrl, id, [0.0; 4]))
        }
        _ => return None,
    };
    Some(answer)
}

fn ok(value: bool) -> Value {
    json!({ "ok": value })
}

/// Serde name of a unit enum variant (`"AllPages"`, `"Tiff16"`, …).
fn key_of<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn parse_key<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_value(Value::String(key.to_string())).ok()
}

fn scope_key(scope: PrintScope) -> String {
    key_of(&scope)
}

fn scope_options(page_count: usize, active_page: usize) -> Value {
    json!([
        {
            "key": scope_key(PrintScope::AllPages),
            "label": tr!("All sheets ({count})", count = page_count),
        },
        {
            "key": scope_key(PrintScope::CurrentPage),
            "label": tr!("Current sheet ({page})", page = active_page.saturating_add(1)),
        },
    ])
}

fn dpi_label(dpi: u32) -> String {
    match dpi {
        300 => tr!("300 dpi (photo lab)").to_string(),
        360 => tr!("360 dpi (standard)").to_string(),
        720 => tr!("720 dpi (Epson native)").to_string(),
        1440 => tr!("1440 dpi (max. detail)").to_string(),
        other => format!("{other} dpi"),
    }
}

/// The DPI presets; a resolution outside the presets (e.g. from an older settings file) is
/// listed too so the combo can show it.
fn dpi_options(current: u32) -> Vec<Value> {
    let mut list: Vec<u32> = ExportSettings::DPI_PRESETS.to_vec();
    if !list.contains(&current) {
        list.push(current);
        list.sort_unstable();
    }
    list.into_iter()
        .map(|d| json!({ "key": d.to_string(), "label": dpi_label(d) }))
        .collect()
}

/// Save-dialog name filters, the chosen format first.
fn file_filters(format: ExportFileFormat) -> Vec<&'static str> {
    const TIFF: &str = "16-Bit TIFF (*.tif *.tiff)";
    const PNG: &str = "16-Bit PNG (*.png)";
    match format {
        ExportFileFormat::Tiff16 => vec![TIFF, PNG],
        ExportFileFormat::Png16 => vec![PNG, TIFF],
    }
}

fn export_button_label(format: ExportFileFormat) -> &'static str {
    match format {
        ExportFileFormat::Tiff16 => tr!("Export 16-bit TIFF…"),
        ExportFileFormat::Png16 => tr!("Export 16-bit PNG…"),
    }
}

/// `current` with the fields given in `args` replaced; `None` if a given field is invalid.
fn export_from_args(current: ExportSettings, args: &Value) -> Option<ExportSettings> {
    let mut next = current;
    if let Some(dpi) = args.get("dpi") {
        let dpi = dpi
            .as_u64()
            .or_else(|| dpi.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
            .and_then(|d| u32::try_from(d).ok())
            .filter(|d| (72..=4800).contains(d))?;
        next.dpi = dpi;
    }
    if let Some(cs) = args.get("color_space") {
        next.color_space = cs.as_str().and_then(parse_key)?;
    }
    if let Some(format) = args.get("format") {
        next.format = format.as_str().and_then(parse_key)?;
    }
    Some(next)
}

fn image_id(args: &Value) -> Option<u64> {
    args.get("image_id").and_then(Value::as_u64)
}

/// `[left, top, right, bottom]` in percent from `args["edges"]`.
fn edges_from_args(args: &Value) -> Option<[f64; 4]> {
    let list = args.get("edges")?.as_array()?;
    let mut edges = [0.0; 4];
    if list.len() != edges.len() {
        return None;
    }
    for (slot, v) in edges.iter_mut().zip(list) {
        let e = v.as_f64()?;
        if !e.is_finite() {
            return None;
        }
        *slot = e;
    }
    Some(edges)
}

fn crop_of(ctrl: &Controller, id: u64) -> Option<CropSpec> {
    ctrl.session
        .doc
        .images
        .iter()
        .find(|img| img.id == id)
        .map(|img| img.crop)
}

/// Sets the crop edges (percent, clamped to `0..=MAX_EDGE_CROP`) of image `id`.
fn set_crop_edges(ctrl: &mut Controller, id: u64, edges_percent: [f64; 4]) -> bool {
    let Some(mut crop) = crop_of(ctrl, id) else {
        return false;
    };
    let before = crop.edges();
    crop.set_edges(edges_percent.map(|e| e / 100.0));
    if crop.edges() == before {
        return true;
    }
    ctrl.exec(EngineCommand::SetImageCrop { image_id: id, crop })
}

/// The crop of a pool image for the crop dialog: edges in percent, the cropped rectangle
/// normalized to the (unrotated) source image, and the source size.
fn crop_info(ctrl: &Controller, id: u64) -> Value {
    let Some(img) = ctrl.session.doc.images.iter().find(|img| img.id == id) else {
        return json!({ "found": false });
    };
    let edges = img.crop.edges().map(|e| round_to_step(e * 100.0));
    json!({
        "found": true,
        "image_id": img.id,
        "name": img.display_name,
        "width": img.meta.width,
        "height": img.meta.height,
        "edges": edges,
        "rect": img.crop.source_rect(),
        "max": CropSpec::MAX_EDGE_CROP * 100.0,
        "step": CROP_STEP_PERCENT,
        "cropped": edges.iter().any(|e| *e > 0.0),
        "rotation_deg": img.crop.rotation_deg,
        "flip_horizontal": img.crop.flip_horizontal,
        "flip_vertical": img.crop.flip_vertical,
    })
}

/// Rounds a percentage to 1/1000 % so float noise from `1.0 - x - w` does not show.
fn round_to_step(percent: f64) -> f64 {
    (percent * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Controller {
        let mut c = Controller::default();
        c.exec(EngineCommand::AddDemoImages);
        c
    }

    fn first_id(c: &Controller) -> u64 {
        c.session
            .doc
            .images
            .first()
            .map(|i| i.id)
            .expect("demo image")
    }

    #[test]
    fn panel_lists_options_and_current_values() {
        let c = demo();
        let p = panel(&c);
        assert_eq!(p["scope"], "AllPages");
        assert_eq!(p["scope_options"].as_array().map(Vec::len), Some(2));
        assert_eq!(p["dpi"], "720");
        assert_eq!(p["dpi_options"].as_array().map(Vec::len), Some(4));
        assert_eq!(p["color_space_options"].as_array().map(Vec::len), Some(4));
        assert_eq!(p["format"], "Tiff16");
        assert_eq!(p["extension"], "tif");
        assert_eq!(p["default_file_name"], "lumaprint_sheet.tif");
        assert_eq!(p["file_filters"][0], "16-Bit TIFF (*.tif *.tiff)");
        assert_eq!(p["copies_max"], 99);
    }

    #[test]
    fn scope_copies_and_test_strip_go_through_commands() {
        let mut c = demo();
        let r = handle(&mut c, "set_scope", &json!({ "scope": "CurrentPage" }));
        assert_eq!(r, Some(json!({ "ok": true })));
        assert_eq!(c.session.doc.print_scope, PrintScope::CurrentPage);
        assert_eq!(
            handle(&mut c, "set_scope", &json!({ "scope": "Nope" })),
            Some(json!({ "ok": false }))
        );

        handle(&mut c, "set_copies", &json!({ "copies": 500 }));
        assert_eq!(c.session.doc.printer.copies, 99);
        handle(&mut c, "set_copies", &json!({ "copies": 3 }));
        assert_eq!(c.session.doc.printer.copies, 3);

        let rect = c.session.doc.test_strip.norm_rect;
        handle(&mut c, "set_test_strip", &json!({ "enabled": true }));
        assert!(c.session.doc.test_strip.enabled);
        assert_eq!(c.session.doc.test_strip.norm_rect, rect);
        assert!(c.session.can_undo());
    }

    #[test]
    fn export_settings_change_per_field() {
        let mut c = demo();
        handle(&mut c, "set_export", &json!({ "dpi": "1440" }));
        assert_eq!(c.session.doc.export.dpi, 1440);
        handle(&mut c, "set_export", &json!({ "format": "Png16" }));
        assert_eq!(c.session.doc.export.format, ExportFileFormat::Png16);
        assert_eq!(c.session.doc.export.dpi, 1440);
        handle(&mut c, "set_export", &json!({ "color_space": "Srgb" }));
        assert_eq!(c.session.doc.export.color_space, ExportColorSpace::Srgb);
        let bad = handle(&mut c, "set_export", &json!({ "dpi": "abc" }));
        assert_eq!(bad, Some(json!({ "ok": false })));
        let p = panel(&c);
        assert_eq!(p["default_file_name"], "lumaprint_sheet.png");
        assert_eq!(p["file_filters"][0], "16-Bit PNG (*.png)");
    }

    #[test]
    fn unusual_dpi_is_listed() {
        let opts = dpi_options(600);
        assert_eq!(opts.len(), 5);
        assert!(opts.iter().any(|o| o["key"] == "600"));
    }

    #[test]
    fn crop_edges_round_trip_and_clamp() {
        let mut c = demo();
        let id = first_id(&c);
        let info = handle(&mut c, "crop", &json!({ "image_id": id })).expect("crop");
        assert_eq!(info["found"], true);
        assert_eq!(info["cropped"], false);
        assert_eq!(info["max"], 45.0);

        let r = handle(
            &mut c,
            "set_crop_edges",
            &json!({ "image_id": id, "edges": [10.0, 5.5, 80.0, 0.0] }),
        );
        assert_eq!(r, Some(json!({ "ok": true })));
        let info = handle(&mut c, "crop", &json!({ "image_id": id })).expect("crop");
        assert_eq!(info["edges"], json!([10.0, 5.5, 45.0, 0.0]));
        assert_eq!(info["cropped"], true);

        handle(&mut c, "reset_crop", &json!({ "image_id": id }));
        let info = handle(&mut c, "crop", &json!({ "image_id": id })).expect("crop");
        assert_eq!(info["cropped"], false);

        let missing = handle(&mut c, "crop", &json!({ "image_id": 9_999 })).expect("crop");
        assert_eq!(missing["found"], false);
        let bad = handle(
            &mut c,
            "set_crop_edges",
            &json!({ "image_id": id, "edges": [1.0] }),
        );
        assert_eq!(bad, Some(json!({ "ok": false })));
        assert_eq!(handle(&mut c, "unknown", &Value::Null), None);
    }
}
