//! JSON view models for a native GUI shell. Texts are already translated and numbers already
//! computed, so the shell only builds widgets from them. Panels with many options (printer,
//! layout, color, output) have their own submodules.

use crate::controller::{Controller, layout_key};
use lumaprint_doc::{CanvasViewMode, LayoutMode};
use lumaprint_i18n::tr;
use serde_json::{Value, json};

pub mod color;
pub mod layout;
pub mod output;
pub mod printer;

/// Answers a named query of the shell (`args` is JSON, `null` when unused).
pub fn query(ctrl: &mut Controller, name: &str, args: &Value) -> Value {
    // Panel-specific queries and operations: "printer.*", "layout.*", "color.*", "output.*".
    if let Some((prefix, rest)) = name.split_once('.') {
        let answer = match prefix {
            "printer" => printer::handle(ctrl, rest, args),
            "layout" => layout::handle(ctrl, rest, args),
            "color" => color::handle(ctrl, rest, args),
            "output" => output::handle(ctrl, rest, args),
            _ => None,
        };
        return answer.unwrap_or_else(|| json!({ "error": format!("unknown query {name}") }));
    }
    match name {
        "state" => state(ctrl),
        "doc" => serde_json::to_value(&ctrl.session.doc).unwrap_or(Value::Null),
        "pages" => pages(ctrl),
        "pool" => pool(ctrl),
        "solved" => {
            let page = arg_usize(args, "page").unwrap_or(ctrl.session.doc.active_page_index);
            serde_json::to_value(ctrl.solved(page)).unwrap_or(Value::Null)
        }
        "std_context" => serde_json::to_value(ctrl.std_context()).unwrap_or(Value::Null),
        "std_margins" => serde_json::to_value(ctrl.std_displayed_margins()).unwrap_or(Value::Null),
        "studio" => serde_json::to_value(&ctrl.studio).unwrap_or(Value::Null),
        "printer_panel" => printer::panel(ctrl),
        "layout_panel" => layout::panel(ctrl),
        "color_panel" => color::panel(ctrl),
        "output_panel" => output::panel(ctrl),
        "photo_presets" => photo_presets(ctrl),
        "render_key" => Value::from(render_key(ctrl).to_string()),
        _ => json!({ "error": format!("unknown query {name}") }),
    }
}

pub(crate) fn arg_usize(args: &Value, key: &str) -> Option<usize> {
    args.get(key)
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
}

pub(crate) fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

/// Light global state: everything the main window, toolbar and canvas need on each change.
#[must_use]
pub fn state(ctrl: &Controller) -> Value {
    let doc = &ctrl.session.doc;
    let active_image_id = doc
        .slot_assignments
        .get(doc.active_slot_index)
        .copied()
        .flatten();
    json!({
        "generation": ctrl.generation(),
        "can_undo": ctrl.session.can_undo(),
        "can_redo": ctrl.session.can_redo(),
        "slot_selected": ctrl.slot_selected,
        "pool_selected": ctrl.pool_selected,
        "overview": doc.canvas_view_mode == CanvasViewMode::AllPagesOverview,
        "show_rulers": doc.show_rulers,
        "show_slot_guides": doc.show_slot_guides,
        "display_unit": doc.display_unit,
        "canvas_backdrop": doc.canvas_backdrop,
        "pool_filter_unassigned_only": doc.pool_filter_unassigned_only,
        "active_page": doc.active_page_index,
        "page_count": doc.page_count(),
        "active_slot": doc.active_slot_index,
        "active_slot_image": active_image_id,
        "active_image_index": doc.active_image_index,
        "image_count": doc.images.len(),
        "layout": layout_key(&doc.layout),
        "softproof": doc.color.softproof,
        "display_color_space": doc.color.display_color_space,
        "resolved_display_space": doc.color.resolved_display_space,
        "test_strip": doc.test_strip,
        "printer_queue": doc.printer.printer_queue,
        "borderless": doc.printer.borderless,
        "screen_pixels_per_mm": ctrl.screen_pixels_per_mm(),
    })
}

/// The sheets for the sheet list and the overview.
#[must_use]
pub fn pages(ctrl: &Controller) -> Value {
    let doc = &ctrl.session.doc;
    let list: Vec<Value> = (0..doc.page_count())
        .map(|pi| {
            let slots = doc.page_slots(pi);
            let assigned = slots.iter().filter(|s| s.is_some()).count();
            let total = slots.len().max(1);
            let layout = doc.page_layout(pi);
            json!({
                "index": pi,
                "active": pi == doc.active_page_index,
                "caption": tr!(
                    "Sheet {page} ({assigned}/{total})",
                    page = pi + 1,
                    assigned = assigned,
                    total = total
                ),
                "overview_caption": tr!(
                    "Sheet {page} · {layout}",
                    page = pi + 1,
                    layout = layout.kind_label()
                ),
                "layout": layout_key(layout),
                "assigned": assigned,
                "total": total,
            })
        })
        .collect();
    Value::Array(list)
}

/// The images of the pool.
#[must_use]
pub fn pool(ctrl: &Controller) -> Value {
    let doc = &ctrl.session.doc;
    let list: Vec<Value> = doc
        .images
        .iter()
        .enumerate()
        .map(|(idx, img)| {
            let (count, pages) = doc.image_usage_summary(img.id);
            json!({
                "id": img.id,
                "index": idx,
                "name": img.display_name,
                "path": img.path,
                "detail": tr!(
                    "{width}×{height} · {bits}-bit",
                    width = img.meta.width,
                    height = img.meta.height,
                    bits = img.meta.bit_depth_per_channel
                ),
                "placed": count > 0,
                "usage": if count == 0 {
                    String::from(tr!("Not placed"))
                } else {
                    tr!("Placed ({pages})", pages = pages)
                },
                "selected": idx == doc.active_image_index,
                "crop": img.crop,
                "width": img.meta.width,
                "height": img.meta.height,
            })
        })
        .collect();
    Value::Array(list)
}

/// Standard photo sizes in the order for the current unit: `[[label, w, h], …]` per group.
#[must_use]
pub fn photo_presets(ctrl: &Controller) -> Value {
    let unit = ctrl.session.doc.display_unit;
    let groups: Vec<Value> = crate::presets::photo_size_preset_groups(unit)
        .into_iter()
        .map(|group| {
            Value::Array(
                group
                    .iter()
                    .map(|(label, size)| {
                        json!({
                            "label": lumaprint_i18n::tr_dyn(label),
                            "width_mm": size.width_mm,
                            "height_mm": size.height_mm,
                        })
                    })
                    .collect(),
            )
        })
        .collect();
    Value::Array(groups)
}

/// `true` when the layout of the active sheet is a gang sheet.
#[must_use]
pub fn is_gang(ctrl: &Controller) -> bool {
    matches!(ctrl.session.doc.layout, LayoutMode::FreeComposer(_))
}

/// A key that changes whenever the rendered sheets may look different (document content,
/// colour settings, loaded images), but not on pure selection or view changes. The shell
/// re-renders its previews only when it changes.
#[must_use]
pub fn render_key(ctrl: &Controller) -> u64 {
    use std::hash::{Hash, Hasher};
    // One copy: the active sheet lives in `doc.layout`/`doc.slot_assignments`, so it is first
    // written into the page list, then the selection and view fields are neutralised.
    let mut doc = ctrl.session.doc.clone();
    doc.sync_active_page_to_list();
    doc.active_slot_index = 0;
    doc.active_image_index = 0;
    doc.active_page_index = 0;
    doc.slot_assignments.clear();
    doc.layout = LayoutMode::default();
    doc.show_slot_guides = false;
    doc.show_rulers = false;
    doc.pool_filter_unassigned_only = false;
    doc.canvas_view_mode = CanvasViewMode::SinglePage;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(&doc)
        .unwrap_or_default()
        .hash(&mut hasher);
    let mut ids: Vec<u64> = ctrl.session.image_buffers.keys().copied().collect();
    ids.sort_unstable();
    ids.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::ShellAction;
    use lumaprint_engine::EngineCommand;

    #[test]
    fn render_key_ignores_selection_but_not_content() {
        let mut c = Controller::default();
        c.exec(EngineCommand::AddDemoImages);
        let k0 = render_key(&c);
        c.action(ShellAction::ClearSelection);
        c.session.doc.active_slot_index = 0;
        assert_eq!(render_key(&c), k0);
        c.exec(EngineCommand::PlacePoolImageOnSheet {
            image_id: 1,
            page_index: 0,
            slot_index: Some(0),
        });
        assert_ne!(render_key(&c), k0);
    }

    #[test]
    fn queries_answer_json() {
        let mut c = Controller::default();
        c.exec(EngineCommand::AddDemoImages);
        assert!(
            query(&mut c, "state", &Value::Null)["can_undo"]
                .as_bool()
                .unwrap_or(false)
        );
        assert_eq!(
            query(&mut c, "pool", &Value::Null).as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(
            query(&mut c, "pages", &Value::Null)
                .as_array()
                .map(Vec::len),
            Some(1)
        );
        assert!(query(&mut c, "nope", &Value::Null).get("error").is_some());
        assert!(
            query(&mut c, "photo_presets", &Value::Null)
                .as_array()
                .is_some_and(|g| !g.is_empty())
        );
    }
}
