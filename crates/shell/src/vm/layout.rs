//! View model of the layout panel (egui section "2. Sheet layout"): layout type, the settings of
//! each layout kind, frame lines and the gang sheet size presets.
//!
//! [`panel`] returns everything the panel shows (texts translated, numbers in millimetres).
//! [`handle`] answers the operations `"layout.<name>"`; each one changes the document only through
//! engine commands or shell actions, exactly as the egui panel does.

use crate::controller::{Controller, ShellAction, layout_key};
use crate::presets::{FRAME_GRAY_PRESETS, match_photo_size_preset_label, photo_size_preset_groups};
use lumaprint_color::Rgb8;
use lumaprint_doc::{
    CenteringMode, FreeComposerSpec, GalleryWrapEffect, GalleryWrapSpec, LayoutMode,
    PanoramaLayoutSpec, SizingCriterion, SlotCaptionMode, StandardLayoutSpec, TemplateLayoutSpec,
};
use lumaprint_engine::EngineCommand;
use lumaprint_geom::{DisplayUnit, SizeMm};
use lumaprint_i18n::{localize_decimal, tr, tr_dyn};
use lumaprint_layout::{builtin_templates, effective_cropped_aspect};
use serde_json::{Map, Value, json};

use super::arg_str;

/// The layout panel as JSON.
#[must_use]
pub fn panel(ctrl: &Controller) -> Value {
    let doc = &ctrl.session.doc;
    let unit = doc.display_unit;
    let page_count = doc.page_count();
    let mut out = json!({
        "kind": layout_key(&doc.layout),
        "kind_label": doc.layout.kind_label(),
        "unit": unit,
        "borderless": doc.printer.borderless,
        "page_count": page_count,
        "active_page": doc.active_page_index,
        "types": layout_types(),
        "apply_all_label": tr!(
            "Apply this sheet's layout to all {count} sheets",
            count = page_count
        ),
        "spec": serde_json::to_value(&doc.layout).ok().and_then(inner_spec).unwrap_or(Value::Null),
    });
    let extra = match &doc.layout {
        LayoutMode::Standard(spec) => standard(ctrl, spec),
        LayoutMode::Template(spec) => template(ctrl, spec),
        LayoutMode::GalleryWrap(spec) => gallery(spec, unit),
        LayoutMode::Panorama(_) => json!({}),
        LayoutMode::FreeComposer(spec) => gang(ctrl, spec),
    };
    if let (Some(o), Value::Object(e)) = (out.as_object_mut(), extra) {
        o.extend(e);
    }
    out
}

/// Panel queries and operations `"layout.<name>"` (`None` for unknown names). Operations change
/// the document only through `ctrl.exec(EngineCommand)` or `ctrl.action(ShellAction)`; they
/// answer `{"ok": bool}`.
pub fn handle(ctrl: &mut Controller, name: &str, args: &Value) -> Option<Value> {
    let ok = match name {
        "panel" => return Some(panel(ctrl)),
        "set_type" => set_type(ctrl, arg_str(args, "kind").unwrap_or_default()),
        "apply_all" => ctrl.exec(EngineCommand::ApplyLayoutToAllPages),
        "patch" => patch(ctrl, args),
        "template" => select_template(ctrl, arg_str(args, "id").unwrap_or_default()),
        "gallery_effect" => gallery_effect(ctrl, arg_str(args, "key").unwrap_or_default()),
        "frame_color" => frame_color(ctrl, arg_str(args, "key"), args.get("color")),
        "add_frame_color" => add_frame_color(ctrl),
        "remove_frame_color" => remove_frame_color(ctrl),
        "std_frame_preset" => std_frame_preset(ctrl, arg_str(args, "key").unwrap_or_default()),
        "gang_preset" => gang_preset(ctrl, arg_str(args, "key").unwrap_or_default()),
        "gang_size" => gang_size(
            ctrl,
            args.get("width_mm").and_then(Value::as_f64),
            args.get("height_mm").and_then(Value::as_f64),
            args.get("swap").and_then(Value::as_bool).unwrap_or(false),
        ),
        "gang_apply_all" => gang_apply_all(ctrl),
        "pack_all" => ctrl.exec(EngineCommand::AutoDistributePoolImages {
            only_unassigned: false,
        }),
        _ => return None,
    };
    Some(json!({ "ok": ok }))
}

// ------------------------------------------------------------------------------ view model

fn layout_types() -> Value {
    json!([
        {"key": "standard", "label": "Standard",
         "tooltip": tr!("Standard (single image with margins, image size or borderless)")},
        {"key": "template", "label": tr!("Template"),
         "tooltip": tr!("Template / grid (several images per sheet, e.g. a 2×2 contact sheet)")},
        {"key": "gallery", "label": tr!("Gallery"),
         "tooltip": tr!("Gallery wrap (canvas stretcher frame with mirrored/stretched edges)")},
        {"key": "panorama", "label": "Panorama",
         "tooltip": tr!("Panorama (roll paper / free banner length)")},
        {"key": "gang", "label": tr!("Gang"),
         "tooltip": tr!("Gang sheet / auto nesting (pack several images in their own sizes onto one sheet to save space)")},
    ])
}

/// `{"Standard": {…}}` -> `{…}`.
fn inner_spec(tagged: Value) -> Option<Value> {
    match tagged {
        Value::Object(map) => map.into_iter().next().map(|(_, v)| v),
        _ => None,
    }
}

fn hex(c: Rgb8) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

fn fmt1(mm: f64) -> String {
    localize_decimal(format!("{mm:.1}"))
}

/// `"210.0 × 297.0 mm"` / `"8.27 × 11.69 in"` with the locale's decimal separator.
fn format_size_in_unit(w_mm: f64, h_mm: f64, unit: DisplayUnit) -> String {
    let raw = match unit {
        DisplayUnit::Mm => format!("{w_mm:.1} × {h_mm:.1} mm"),
        DisplayUnit::Inch => format!("{:.2} × {:.2} in", unit.from_mm(w_mm), unit.from_mm(h_mm)),
    };
    localize_decimal(raw)
}

/// Photo size presets as combo options (keys are the English labels, groups separated) and the
/// key of the preset matching `size` (empty when none matches).
fn preset_options(size: SizeMm, unit: DisplayUnit) -> (Value, String) {
    let mut options = Vec::new();
    for (gi, group) in photo_size_preset_groups(unit).into_iter().enumerate() {
        if gi > 0 {
            options.push(json!({ "separator": true }));
        }
        for (label, sz) in group {
            options.push(json!({
                "key": label,
                "label": tr_dyn(label),
                "width_mm": sz.width_mm,
                "height_mm": sz.height_mm,
            }));
        }
    }
    let current = match_photo_size_preset_label(size, unit)
        .map(String::from)
        .unwrap_or_default();
    (Value::Array(options), current)
}

fn find_preset(key: &str) -> Option<SizeMm> {
    photo_size_preset_groups(DisplayUnit::Mm)
        .into_iter()
        .flat_map(|g| g.iter())
        .find(|(label, _)| *label == key)
        .map(|(_, sz)| *sz)
}

/// The frame line rows: values, colour combo entries and which of add/remove is offered.
fn frame_line_vm(ctrl: &Controller, fl: &lumaprint_doc::FrameLineSpec) -> Value {
    let custom = &ctrl.session.doc.user_backup.custom_frame_colors;
    let cur = fl.color;
    let mut options = Vec::new();
    let mut current = String::new();
    for (i, (label, rgb)) in FRAME_GRAY_PRESETS.iter().enumerate() {
        let key = format!("gray:{i}");
        if *rgb == cur && current.is_empty() {
            current.clone_from(&key);
        }
        options.push(json!({ "key": key, "label": tr_dyn(label), "color": rgb, "group": "gray" }));
    }
    let mut matched_custom = false;
    for (i, (label, rgb)) in custom.iter().enumerate() {
        let key = format!("custom:{i}");
        if *rgb == cur && current.is_empty() {
            current.clone_from(&key);
            matched_custom = true;
        }
        options.push(json!({ "key": key, "label": label, "color": rgb, "group": "custom" }));
    }
    let matched_gray = current.starts_with("gray:");
    json!({
        "enabled": fl.enabled,
        "thickness_mm": fl.thickness_mm,
        "color": cur,
        "options": options,
        "current": current,
        "custom_label": tr!("Custom ({hex})", hex = hex(cur)),
        "can_remove": matched_custom,
        "can_add": !matched_custom && !matched_gray,
    })
}

fn standard(ctrl: &Controller, spec: &StandardLayoutSpec) -> Value {
    let doc = &ctrl.session.doc;
    let unit = doc.display_unit;
    let ctx = ctrl.std_context();
    let margins = ctrl.std_displayed_margins().unwrap_or(spec.margins_mm);
    let frame_size = SizeMm {
        width_mm: spec.manual_rect_mm.width_mm,
        height_mm: spec.manual_rect_mm.height_mm,
    };
    let (presets, preset_current) = preset_options(frame_size, unit);
    let original_tooltip = ctx.original.map(|(orig, dpi)| {
        tr!(
            "Original size from the image file: {width} × {height} mm at {dpi} dpi",
            width = fmt1(orig.width_mm),
            height = fmt1(orig.height_mm),
            dpi = format!("{dpi:.0}")
        )
    });
    let centering: Vec<Value> = [
        (CenteringMode::Center, "Center"),
        (CenteringMode::Horizontal, "Horizontal"),
        (CenteringMode::Vertical, "Vertical"),
        (CenteringMode::None, "None"),
    ]
    .into_iter()
    .map(|(mode, key)| json!({ "key": key, "tooltip": mode.label() }))
    .collect();
    json!({
        "standard": {
            "margins_mm": {
                "top": margins.top_mm,
                "bottom": margins.bottom_mm,
                "left": margins.left_mm,
                "right": margins.right_mm,
            },
            "centering_options": centering,
            "has_original": ctx.original.is_some(),
            "original_tooltip": original_tooltip.unwrap_or_default(),
            "frame_presets": presets,
            "frame_preset": preset_current,
            "frame_preset_custom_label": format_size_in_unit(frame_size.width_mm, frame_size.height_mm, unit),
            "show_position": spec.centering != CenteringMode::Center,
            "can_x": matches!(spec.centering, CenteringMode::None | CenteringMode::Vertical),
            "can_y": matches!(spec.centering, CenteringMode::None | CenteringMode::Horizontal),
            "show_keep_aspect": spec.criterion != SizingCriterion::Frame,
            "frame_line": frame_line_vm(ctrl, &spec.frame_line),
        }
    })
}

fn all_templates(ctrl: &Controller) -> Vec<lumaprint_doc::LayoutTemplate> {
    ctrl.session
        .doc
        .user_backup
        .custom_templates
        .iter()
        .cloned()
        .chain(builtin_templates())
        .collect()
}

fn template(ctrl: &Controller, spec: &TemplateLayoutSpec) -> Value {
    let templates: Vec<Value> = all_templates(ctrl)
        .iter()
        .map(|tpl| {
            let count = if tpl.fixed_slots_mm.is_empty() {
                tpl.normalized_slots.len()
            } else {
                tpl.fixed_slots_mm.len()
            };
            json!({
                "key": tpl.id,
                "label": tr!("{name} ({count} slots)", name = tpl.name, count = count),
            })
        })
        .collect();
    let captions: Vec<Value> = SlotCaptionMode::ALL
        .into_iter()
        .map(|cm| json!({ "key": cm, "label": cm.label() }))
        .collect();
    json!({
        "template": {
            "templates": templates,
            "captions": captions,
            "frame_line": frame_line_vm(ctrl, &spec.frame_line),
        }
    })
}

fn effect_key(effect: GalleryWrapEffect) -> &'static str {
    match effect {
        GalleryWrapEffect::None => "None",
        GalleryWrapEffect::SolidColor(_) => "SolidColor",
        GalleryWrapEffect::MirrorImage => "MirrorImage",
        GalleryWrapEffect::MirrorShaded { .. } => "MirrorShaded",
        GalleryWrapEffect::WrapImage => "WrapImage",
        GalleryWrapEffect::WrapShaded { .. } => "WrapShaded",
    }
}

/// The effects the combo offers, with the values egui uses for a newly chosen effect.
const GALLERY_EFFECTS: [GalleryWrapEffect; 6] = [
    GalleryWrapEffect::None,
    GalleryWrapEffect::SolidColor(Rgb8::new(30, 30, 30)),
    GalleryWrapEffect::MirrorImage,
    GalleryWrapEffect::MirrorShaded { blur_percent: 40 },
    GalleryWrapEffect::WrapImage,
    GalleryWrapEffect::WrapShaded { blur_percent: 40 },
];

fn gallery(spec: &GalleryWrapSpec, unit: DisplayUnit) -> Value {
    let req = spec.required_paper_size_mm();
    let effects: Vec<Value> = GALLERY_EFFECTS
        .into_iter()
        .map(|e| json!({ "key": effect_key(e), "label": e.label() }))
        .collect();
    json!({
        "gallery": {
            "required_paper": format_size_in_unit(req.width_mm, req.height_mm, unit),
            "effects": effects,
            "effect": effect_key(spec.effect),
        }
    })
}

/// Gang sheet target: the selected frame (when it holds an image), its image and the size the
/// size row edits (the frame's size, else the default size for the next image).
struct GangTarget {
    slot: Option<usize>,
    size: SizeMm,
    aspect: f64,
}

fn gang_target(ctrl: &Controller, comp: &FreeComposerSpec) -> GangTarget {
    let doc = &ctrl.session.doc;
    let active_slot = doc.active_slot_index;
    let slot = ctrl
        .slot_selected
        .then_some(active_slot)
        .filter(|&si| doc.slot_assignments.get(si).copied().flatten().is_some());
    let assigned = slot.and_then(|si| doc.slot_assignments.get(si).copied().flatten());
    let img = assigned
        .and_then(|id| doc.images.iter().find(|i| i.id == id))
        .or_else(|| doc.images.get(doc.active_image_index));
    let size = match (slot, img) {
        (Some(si), Some(img)) => comp.effective_slot_size_mm(si, img),
        _ => comp.default_size_mm,
    };
    let aspect = img
        .map(effective_cropped_aspect)
        .unwrap_or(size.width_mm / size.height_mm.max(1.0))
        .max(0.05);
    GangTarget { slot, size, aspect }
}

fn gang(ctrl: &Controller, comp: &FreeComposerSpec) -> Value {
    let unit = ctrl.session.doc.display_unit;
    let target = gang_target(ctrl, comp);
    let (presets, current) = preset_options(target.size, unit);
    let size_label = match target.slot {
        Some(si) => tr!("Image size (#{slot}):", slot = si + 1),
        None => String::from(tr!("Size (next):")),
    };
    json!({
        "gang": {
            "size_label": size_label,
            "size_mm": { "width": target.size.width_mm, "height": target.size.height_mm },
            "slot": target.slot,
            "presets": presets,
            "preset": current,
            "preset_custom_label": tr!(
                "Custom ({width} × {height} mm)",
                width = format!("{:.0}", target.size.width_mm),
                height = format!("{:.0}", target.size.height_mm)
            ),
            "can_pack": ctrl.session.doc.images.len() > 1,
            "frame_line": frame_line_vm(ctrl, &comp.frame_line),
        }
    })
}

// ------------------------------------------------------------------------------ operations

fn set_type(ctrl: &mut Controller, kind: &str) -> bool {
    if layout_key(&ctrl.session.doc.layout) == kind {
        return true;
    }
    let mode = match kind {
        "standard" => LayoutMode::Standard(StandardLayoutSpec::default()),
        "template" => LayoutMode::Template(TemplateLayoutSpec::default()),
        "gallery" => LayoutMode::GalleryWrap(GalleryWrapSpec::default()),
        "panorama" => LayoutMode::Panorama(PanoramaLayoutSpec::default()),
        "gang" => LayoutMode::FreeComposer(FreeComposerSpec::default()),
        _ => return false,
    };
    ctrl.exec(EngineCommand::SetLayoutMode(mode))
}

/// Recursively merges `patch` into `target` (objects merge, everything else replaces).
fn merge(target: &mut Value, patch: &Value) {
    match (target, patch) {
        (Value::Object(t), Value::Object(p)) => {
            for (k, v) in p {
                match t.get_mut(k) {
                    Some(slot) => merge(slot, v),
                    None => {
                        t.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (t, p) => *t = p.clone(),
    }
}

/// Sends the active sheet's layout (gallery wrap through `SetGalleryWrap`, as egui does).
fn send_layout(ctrl: &mut Controller, layout: LayoutMode) -> bool {
    if layout == ctrl.session.doc.layout {
        return true;
    }
    match layout {
        LayoutMode::GalleryWrap(gw) => ctrl.exec(EngineCommand::SetGalleryWrap(gw)),
        other => ctrl.exec(EngineCommand::SetLayoutMode(other)),
    }
}

/// Merges `args` (a partial spec, e.g. `{"frame_line": {"enabled": true}}`) into the active
/// sheet's layout spec. Unknown fields or wrong types are rejected without a change.
fn patch(ctrl: &mut Controller, args: &Value) -> bool {
    if !args.is_object() {
        return false;
    }
    let Ok(Value::Object(tagged)) = serde_json::to_value(&ctrl.session.doc.layout) else {
        return false;
    };
    let Some((tag, mut inner)) = tagged.into_iter().next() else {
        return false;
    };
    let before = inner.clone();
    merge(&mut inner, args);
    // Reject unknown fields: the merged object must keep exactly the original keys.
    if let (Value::Object(a), Value::Object(b)) = (&before, &inner)
        && a.len() != b.len()
    {
        return false;
    }
    let mut wrapped = Map::new();
    wrapped.insert(tag, inner);
    match serde_json::from_value::<LayoutMode>(Value::Object(wrapped)) {
        Ok(layout) => send_layout(ctrl, layout),
        Err(_) => false,
    }
}

fn select_template(ctrl: &mut Controller, id: &str) -> bool {
    let LayoutMode::Template(mut spec) = ctrl.session.doc.layout.clone() else {
        return false;
    };
    let Some(tpl) = all_templates(ctrl).into_iter().find(|t| t.id == id) else {
        return false;
    };
    spec.template_id = tpl.id;
    spec.cut_marks = tpl.cut_marks;
    spec.caption_mode = tpl.caption_mode;
    send_layout(ctrl, LayoutMode::Template(spec))
}

fn gallery_effect(ctrl: &mut Controller, key: &str) -> bool {
    let LayoutMode::GalleryWrap(mut gw) = ctrl.session.doc.layout.clone() else {
        return false;
    };
    if effect_key(gw.effect) == key {
        return true;
    }
    let Some(effect) = GALLERY_EFFECTS.into_iter().find(|e| effect_key(*e) == key) else {
        return false;
    };
    gw.effect = effect;
    send_layout(ctrl, LayoutMode::GalleryWrap(gw))
}

fn frame_line_mut(layout: &mut LayoutMode) -> Option<&mut lumaprint_doc::FrameLineSpec> {
    match layout {
        LayoutMode::Standard(s) => Some(&mut s.frame_line),
        LayoutMode::Template(t) => Some(&mut t.frame_line),
        LayoutMode::FreeComposer(c) => Some(&mut c.frame_line),
        LayoutMode::GalleryWrap(_) | LayoutMode::Panorama(_) => None,
    }
}

fn current_frame_color(ctrl: &Controller) -> Option<Rgb8> {
    let mut layout = ctrl.session.doc.layout.clone();
    frame_line_mut(&mut layout).map(|fl| fl.color)
}

/// Frame colour from a combo key (`"gray:<i>"`, `"custom:<i>"`) or a picked `color`.
fn frame_color(ctrl: &mut Controller, key: Option<&str>, color: Option<&Value>) -> bool {
    let rgb = if let Some(key) = key {
        let (group, index) = key.split_once(':').unwrap_or_default();
        let Ok(index) = index.parse::<usize>() else {
            return false;
        };
        let found = match group {
            "gray" => FRAME_GRAY_PRESETS.get(index).map(|(_, c)| *c),
            "custom" => ctrl
                .session
                .doc
                .user_backup
                .custom_frame_colors
                .get(index)
                .map(|(_, c)| *c),
            _ => None,
        };
        let Some(found) = found else {
            return false;
        };
        found
    } else if let Some(Ok(c)) = color.map(|c| serde_json::from_value::<Rgb8>(c.clone())) {
        c
    } else {
        return false;
    };
    let mut layout = ctrl.session.doc.layout.clone();
    let Some(fl) = frame_line_mut(&mut layout) else {
        return false;
    };
    fl.color = rgb;
    send_layout(ctrl, layout)
}

fn add_frame_color(ctrl: &mut Controller) -> bool {
    let Some(color) = current_frame_color(ctrl) else {
        return false;
    };
    let name = tr!("Color {hex}", hex = hex(color));
    ctrl.exec(EngineCommand::AddCustomFrameColor { name, color })
}

fn remove_frame_color(ctrl: &mut Controller) -> bool {
    let Some(color) = current_frame_color(ctrl) else {
        return false;
    };
    ctrl.exec(EngineCommand::RemoveCustomFrameColor(color))
}

fn std_frame_preset(ctrl: &mut Controller, key: &str) -> bool {
    let Some(size) = find_preset(key) else {
        return false;
    };
    ctrl.action(ShellAction::StdSetFramePreset {
        width_mm: size.width_mm,
        height_mm: size.height_mm,
    });
    true
}

fn gang_spec(ctrl: &Controller) -> Option<FreeComposerSpec> {
    match &ctrl.session.doc.layout {
        LayoutMode::FreeComposer(c) => Some(c.clone()),
        _ => None,
    }
}

/// New size for the selected frame (one engine command) or the default size of the gang sheet.
fn gang_set(
    ctrl: &mut Controller,
    mut comp: FreeComposerSpec,
    slot: Option<usize>,
    size: SizeMm,
    orient: bool,
) -> bool {
    if let Some(si) = slot {
        let page_index = ctrl.session.doc.active_page_index;
        ctrl.exec(EngineCommand::SetComposerSlotSize {
            page_index,
            slot_index: Some(si),
            size_mm: size,
            orient_to_image: orient,
        })
    } else {
        comp.default_size_mm = size;
        send_layout(ctrl, LayoutMode::FreeComposer(comp))
    }
}

fn gang_preset(ctrl: &mut Controller, key: &str) -> bool {
    let (Some(comp), Some(size)) = (gang_spec(ctrl), find_preset(key)) else {
        return false;
    };
    let target = gang_target(ctrl, &comp);
    gang_set(ctrl, comp, target.slot, size, true)
}

fn gang_size(ctrl: &mut Controller, width: Option<f64>, height: Option<f64>, swap: bool) -> bool {
    let Some(comp) = gang_spec(ctrl) else {
        return false;
    };
    let target = gang_target(ctrl, &comp);
    let mut size = target.size;
    if swap {
        std::mem::swap(&mut size.width_mm, &mut size.height_mm);
    } else if let Some(w) = width {
        size.width_mm = w.clamp(10.0, 800.0);
        if comp.keep_aspect_ratio {
            size.height_mm = (size.width_mm / target.aspect).clamp(10.0, 800.0);
        }
    } else if let Some(h) = height {
        size.height_mm = h.clamp(10.0, 800.0);
        if comp.keep_aspect_ratio {
            size.width_mm = (size.height_mm * target.aspect).clamp(10.0, 800.0);
        }
    } else {
        return false;
    }
    gang_set(ctrl, comp, target.slot, size, false)
}

fn gang_apply_all(ctrl: &mut Controller) -> bool {
    let Some(comp) = gang_spec(ctrl) else {
        return false;
    };
    let size = gang_target(ctrl, &comp).size;
    let page_index = ctrl.session.doc.active_page_index;
    ctrl.exec(EngineCommand::SetComposerSlotSize {
        page_index,
        slot_index: None,
        size_mm: size,
        orient_to_image: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::query;

    fn demo() -> Controller {
        let mut c = Controller::default();
        c.exec(EngineCommand::AddDemoImages);
        c.exec(EngineCommand::PlacePoolImageOnSheet {
            image_id: 2,
            page_index: 0,
            slot_index: Some(0),
        });
        c
    }

    fn q(c: &mut Controller, name: &str, args: Value) -> Value {
        query(c, name, &args)
    }

    #[test]
    fn panel_describes_the_standard_layout() {
        let mut c = demo();
        let p = q(&mut c, "layout_panel", Value::Null);
        assert_eq!(p["kind"], "standard");
        assert_eq!(p["types"].as_array().map(Vec::len), Some(5));
        assert_eq!(p["spec"]["centering"], "Center");
        assert!(p["standard"]["margins_mm"]["top"].as_f64().is_some());
        assert_eq!(p["standard"]["show_position"], false);
        assert_eq!(p["standard"]["frame_line"]["current"], "gray:0");
        assert_eq!(p["standard"]["frame_line"]["can_add"], false);
        assert_eq!(
            p["standard"]["centering_options"].as_array().map(Vec::len),
            Some(4)
        );
    }

    #[test]
    fn set_type_switches_and_rejects_unknown_kinds() {
        let mut c = demo();
        for kind in ["template", "gallery", "panorama", "gang", "standard"] {
            assert_eq!(
                q(&mut c, "layout.set_type", json!({"kind": kind}))["ok"],
                true
            );
            assert_eq!(layout_key(&c.session.doc.layout), kind);
            let p = panel(&c);
            assert_eq!(p["kind"], kind);
        }
        assert_eq!(
            q(&mut c, "layout.set_type", json!({"kind": "x"}))["ok"],
            false
        );
        assert!(q(&mut c, "layout.nope", Value::Null).get("error").is_some());
    }

    #[test]
    fn patch_merges_nested_fields_and_is_undoable() {
        let mut c = demo();
        let ok = q(
            &mut c,
            "layout.patch",
            json!({"frame_line": {"enabled": true, "thickness_mm": 1.5}, "orientation": "Landscape"}),
        );
        assert_eq!(ok["ok"], true);
        let LayoutMode::Standard(s) = &c.session.doc.layout else {
            panic!("standard");
        };
        assert!(s.frame_line.enabled);
        assert!((s.frame_line.thickness_mm - 1.5).abs() < 1e-9);
        assert_eq!(s.orientation, lumaprint_geom::Orientation::Landscape);
        assert!(c.session.can_undo());
        // Unknown fields and wrong types change nothing.
        assert_eq!(q(&mut c, "layout.patch", json!({"bogus": 1}))["ok"], false);
        assert_eq!(
            q(&mut c, "layout.patch", json!({"fit_to_scale": "yes"}))["ok"],
            false
        );
    }

    #[test]
    fn gallery_patch_and_effect() {
        let mut c = demo();
        q(&mut c, "layout.set_type", json!({"kind": "gallery"}));
        q(
            &mut c,
            "layout.patch",
            json!({"canvas_size_mm": {"width_mm": 300.0}}),
        );
        q(&mut c, "layout.gallery_effect", json!({"key": "WrapImage"}));
        let LayoutMode::GalleryWrap(gw) = &c.session.doc.layout else {
            panic!("gallery");
        };
        assert!((gw.canvas_size_mm.width_mm - 300.0).abs() < 1e-9);
        assert_eq!(gw.effect, GalleryWrapEffect::WrapImage);
        let p = panel(&c);
        assert_eq!(p["gallery"]["effect"], "WrapImage");
        assert!(p["gallery"]["required_paper"].as_str().is_some());
    }

    #[test]
    fn template_selection_takes_cut_marks_and_caption() {
        let mut c = demo();
        q(&mut c, "layout.set_type", json!({"kind": "template"}));
        let p = panel(&c);
        let templates = p["template"]["templates"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(templates.len() > 1);
        let id = templates[0]["key"].as_str().unwrap_or_default().to_string();
        assert_eq!(q(&mut c, "layout.template", json!({"id": id}))["ok"], true);
        let LayoutMode::Template(t) = &c.session.doc.layout else {
            panic!("template");
        };
        assert_eq!(t.template_id, id);
        assert_eq!(
            q(&mut c, "layout.template", json!({"id": "missing"}))["ok"],
            false
        );
    }

    #[test]
    fn frame_colors_from_presets_pick_and_custom_list() {
        let mut c = demo();
        assert_eq!(
            q(&mut c, "layout.frame_color", json!({"key": "gray:3"}))["ok"],
            true
        );
        assert_eq!(panel(&c)["standard"]["frame_line"]["current"], "gray:3");
        q(
            &mut c,
            "layout.frame_color",
            json!({"color": {"r": 10, "g": 20, "b": 30}}),
        );
        let fl = panel(&c)["standard"]["frame_line"].clone();
        assert_eq!(fl["current"], "");
        assert_eq!(fl["can_add"], true);
        q(&mut c, "layout.add_frame_color", Value::Null);
        let fl = panel(&c)["standard"]["frame_line"].clone();
        assert_eq!(fl["current"], "custom:0");
        assert_eq!(fl["can_remove"], true);
        q(&mut c, "layout.remove_frame_color", Value::Null);
        assert!(c.session.doc.user_backup.custom_frame_colors.is_empty());
        assert_eq!(
            q(&mut c, "layout.frame_color", json!({"key": "gray:99"}))["ok"],
            false
        );
    }

    #[test]
    fn standard_frame_preset_keeps_frame_orientation() {
        let mut c = demo();
        c.action(ShellAction::StdSetCriterion(SizingCriterion::Frame));
        q(
            &mut c,
            "layout.patch",
            json!({"manual_rect_mm": {"width_mm": 200.0, "height_mm": 100.0}}),
        );
        assert_eq!(
            q(
                &mut c,
                "layout.std_frame_preset",
                json!({"key": "10 × 15 cm (102 × 152 mm)"})
            )["ok"],
            true
        );
        let LayoutMode::Standard(s) = &c.session.doc.layout else {
            panic!("standard");
        };
        assert!((s.manual_rect_mm.width_mm - 152.0).abs() < 1e-9);
        assert_eq!(
            panel(&c)["standard"]["frame_preset"],
            "10 × 15 cm (102 × 152 mm)"
        );
    }

    #[test]
    fn gang_default_size_presets_swap_and_link() {
        let mut c = demo();
        q(&mut c, "layout.set_type", json!({"kind": "gang"}));
        c.slot_selected = false;
        q(
            &mut c,
            "layout.gang_preset",
            json!({"key": "DIN A5 (148 × 210 mm)"}),
        );
        let comp = gang_spec(&c).unwrap_or_default();
        assert!((comp.default_size_mm.width_mm - 148.0).abs() < 1e-9);
        assert_eq!(panel(&c)["gang"]["preset"], "DIN A5 (148 × 210 mm)");
        q(&mut c, "layout.gang_size", json!({"swap": true}));
        let comp = gang_spec(&c).unwrap_or_default();
        assert!((comp.default_size_mm.width_mm - 210.0).abs() < 1e-9);
        q(&mut c, "layout.patch", json!({"keep_aspect_ratio": false}));
        q(&mut c, "layout.gang_size", json!({"width_mm": 120.0}));
        let comp = gang_spec(&c).unwrap_or_default();
        assert!((comp.default_size_mm.width_mm - 120.0).abs() < 1e-9);
        assert!((comp.default_size_mm.height_mm - 148.0).abs() < 1e-9);
        assert_eq!(panel(&c)["gang"]["size_label"], tr!("Size (next):"));
        assert_eq!(q(&mut c, "layout.gang_apply_all", Value::Null)["ok"], true);
        assert_eq!(q(&mut c, "layout.pack_all", Value::Null)["ok"], true);
    }

    #[test]
    fn apply_all_copies_the_layout() {
        let mut c = demo();
        assert_eq!(q(&mut c, "layout.apply_all", Value::Null)["ok"], true);
    }
}
