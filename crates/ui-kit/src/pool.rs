//! Image pool (filmstrip) shared by LumaPrint and LumaZine.
//!
//! The widget only draws the pool and reports what the user did ([`PoolAction`]); each app
//! turns the actions into its own commands.

use crate::Tokens;
use egui::{
    Color32, CornerRadius, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui,
    Vec2,
};
use lumaprint_i18n::tr;

/// Border of a thumbnail whose image is placed at least once.
pub const PLACED_GREEN: Color32 = Color32::from_rgb(70, 190, 120);
/// Highlight of the pool while a placed image is dragged back onto it.
const DROP_BACK_ORANGE: Color32 = Color32::from_rgb(255, 165, 60);

/// One image in the pool.
#[derive(Debug, Clone)]
pub struct PoolEntry {
    pub id: u64,
    pub name: String,
    /// Second line under the name, e.g. `"6000×4000 · 16-bit"`.
    pub detail: String,
    /// Pixel size of the image, for the thumbnail's aspect ratio.
    pub pixel_size: (u32, u32),
    pub texture: Option<egui::TextureId>,
    /// How often the image is placed, and where (e.g. `"1, 3"`).
    pub usage_count: usize,
    pub usage_pages: String,
    pub selected: bool,
}

/// App-specific texts and options of the pool. Texts are already translated.
#[derive(Debug, Clone)]
pub struct PoolConfig {
    /// Filmstrip along the bottom (`true`) or list in a side dock.
    pub horizontal: bool,
    pub add_hover: String,
    pub distribute_hover: String,
    /// Tooltip of an image.
    pub item_hover: String,
    /// Context menu entry that puts the image into the active slot.
    pub put_on_active: String,
    /// Context menu entry that puts the image on a new page (`None`: not offered).
    pub put_on_new_page: Option<String>,
    /// Offer "Crop image…" in the context menu.
    pub crop: bool,
    /// A placed image is being dragged over the pool: highlight it as a drop target.
    pub drop_back_highlight: bool,
}

/// What the user did in the pool this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolAction {
    Add,
    AutoDistribute,
    Select(u64),
    /// Double click: place the image on the active page.
    Place(u64),
    /// The image is being dragged (reported every frame of the drag).
    Dragging(u64),
    PutOnActiveSlot(u64),
    PutOnNewPage(u64),
    Crop(u64),
    /// Rotate by quarter turns clockwise (1 = 90° right, 3 = 90° left).
    Rotate(u64, u8),
    FlipHorizontal(u64),
    FlipVertical(u64),
    Remove(u64),
}

/// Result of [`image_pool`].
#[derive(Debug, Clone)]
pub struct PoolOutput {
    pub actions: Vec<PoolAction>,
    /// On-screen area of the image list (drop target for images dragged back to the pool).
    pub list_rect: Rect,
}

/// `input` shortened to `max_chars` characters with a trailing `…`.
pub fn truncate_label(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        let mut s: String = input.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

/// Draws the image pool: buttons, the "unplaced only" filter and the image list.
pub fn image_pool(
    ui: &mut Ui,
    t: &Tokens,
    entries: &[PoolEntry],
    unplaced_only: &mut bool,
    cfg: &PoolConfig,
) -> PoolOutput {
    let mut actions = Vec::new();
    let panel_w = ui.available_width();
    ui.set_max_width(panel_w);

    let buttons = |ui: &mut Ui, actions: &mut Vec<PoolAction>, small: bool| {
        let button = |ui: &mut Ui, text: &str| {
            if small {
                ui.small_button(text)
            } else {
                ui.button(text)
            }
        };
        if button(ui, tr!("➕ Add"))
            .on_hover_text(&cfg.add_hover)
            .clicked()
        {
            actions.push(PoolAction::Add);
        }
        if button(ui, tr!("🪄 Distribute onto sheets"))
            .on_hover_text(&cfg.distribute_hover)
            .clicked()
        {
            actions.push(PoolAction::AutoDistribute);
        }
    };
    if cfg.horizontal {
        ui.horizontal(|ui| {
            buttons(ui, &mut actions, true);
            ui.checkbox(unplaced_only, tr!("Show unplaced only"));
        });
        ui.add_space(2.0);
    } else {
        ui.horizontal(|ui| buttons(ui, &mut actions, false));
        ui.add_space(2.0);
        ui.checkbox(unplaced_only, tr!("Show unplaced only"));
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
    }

    if entries.is_empty() {
        ui.label(
            RichText::new(tr!("Drag images here or click '➕ Add'."))
                .small()
                .color(t.text_dim),
        );
        return PoolOutput {
            actions,
            list_rect: ui.max_rect(),
        };
    }

    let visible: Vec<&PoolEntry> = entries
        .iter()
        .filter(|e| !*unplaced_only || e.usage_count == 0)
        .collect();

    let list_rect = if cfg.horizontal {
        egui::ScrollArea::horizontal()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let card_w = 185.0_f32;
                    let card_h = (ui.available_height() - 6.0).clamp(64.0, 125.0);
                    let thumb_w = ((card_h - 8.0) * 1.15).clamp(56.0, 88.0);
                    let thumb_h = (card_h - 8.0).max(46.0);
                    for entry in &visible {
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(card_w, card_h),
                            Sense::click_and_drag(),
                        );
                        pool_item(
                            ui,
                            t,
                            entry,
                            cfg,
                            rect,
                            Vec2::new(thumb_w, thumb_h),
                            resp,
                            &mut actions,
                        );
                    }
                });
            })
            .inner_rect
    } else {
        egui::ScrollArea::vertical()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let row_w = (ui.available_width() - 4.0).max(150.0);
                let thumb_w = (row_w - 165.0).clamp(64.0, 240.0);
                let thumb_h = (thumb_w * 0.72).round();
                let row_h = (thumb_h + 6.0).max(52.0);
                for (i, entry) in visible.iter().enumerate() {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click_and_drag());
                    pool_item(
                        ui,
                        t,
                        entry,
                        cfg,
                        rect,
                        Vec2::new(thumb_w, thumb_h),
                        resp,
                        &mut actions,
                    );
                    if i + 1 < visible.len() {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                    }
                }
            })
            .inner_rect
    };

    if cfg.drop_back_highlight {
        ui.painter().rect_stroke(
            list_rect.shrink(2.0),
            CornerRadius::same(4),
            Stroke::new(2.0_f32, DROP_BACK_ORANGE),
            StrokeKind::Middle,
        );
    }

    PoolOutput { actions, list_rect }
}

#[allow(clippy::too_many_arguments)]
fn pool_item(
    ui: &Ui,
    t: &Tokens,
    entry: &PoolEntry,
    cfg: &PoolConfig,
    row_rect: Rect,
    thumb_size: Vec2,
    resp: Response,
    actions: &mut Vec<PoolAction>,
) {
    let id = entry.id;
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text(&cfg.item_hover);

    let painter = ui.painter();
    if entry.selected {
        painter.rect_filled(
            row_rect,
            CornerRadius::same(4),
            t.accent.gamma_multiply(0.20),
        );
    } else if resp.hovered() {
        painter.rect_filled(
            row_rect,
            CornerRadius::same(4),
            t.hover.gamma_multiply(0.65),
        );
    }

    let thumb_rect = Rect::from_min_size(row_rect.min + Vec2::new(3.0, 3.0), thumb_size);
    painter.rect_filled(thumb_rect, CornerRadius::same(2), t.canvas);
    if let Some(tex) = entry.texture {
        let inner = thumb_rect.shrink(2.0);
        let iw = entry.pixel_size.0.max(1) as f32;
        let ih = entry.pixel_size.1.max(1) as f32;
        let scale = (inner.width() / iw).min(inner.height() / ih);
        let draw_rect = Rect::from_center_size(inner.center(), Vec2::new(iw * scale, ih * scale));
        painter.image(
            tex,
            draw_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    let border = if entry.selected {
        Stroke::new(1.5_f32, t.accent)
    } else if entry.usage_count > 0 {
        Stroke::new(1.2_f32, PLACED_GREEN)
    } else {
        Stroke::new(1.0_f32, t.field_border)
    };
    painter.rect_stroke(
        thumb_rect,
        CornerRadius::same(2),
        border,
        StrokeKind::Middle,
    );

    let text_x = thumb_rect.max.x + 8.0;
    let text_top = thumb_rect.min.y + 2.0;
    painter.text(
        Pos2::new(text_x, text_top),
        egui::Align2::LEFT_TOP,
        truncate_label(&entry.name, 18),
        FontId::proportional(12.0),
        if entry.selected { t.accent } else { t.text },
    );
    painter.text(
        Pos2::new(text_x, text_top + 16.0),
        egui::Align2::LEFT_TOP,
        &entry.detail,
        FontId::proportional(10.5),
        t.text_dim,
    );
    let (badge, badge_col) = match entry.usage_count {
        0 => (String::from(tr!("○ Not placed")), t.text_faint),
        1 => (
            tr!("● Placed ({pages})", pages = entry.usage_pages),
            Color32::from_rgb(80, 210, 130),
        ),
        n => (
            format!("● {n}× ({})", entry.usage_pages),
            Color32::from_rgb(90, 195, 255),
        ),
    };
    painter.text(
        Pos2::new(text_x, text_top + 31.0),
        egui::Align2::LEFT_TOP,
        badge,
        FontId::proportional(10.5),
        badge_col,
    );

    if resp.clicked() {
        actions.push(PoolAction::Select(id));
    }
    if resp.double_clicked() {
        actions.push(PoolAction::Place(id));
    }
    if resp.drag_started() || resp.dragged() {
        actions.push(PoolAction::Dragging(id));
    }

    resp.context_menu(|ui| {
        let mut item = |ui: &mut Ui, text: &str, action: PoolAction| {
            if ui.add(crate::MenuItem::new(text)).clicked() {
                actions.push(action);
                ui.close_menu();
            }
        };
        item(ui, &cfg.put_on_active, PoolAction::PutOnActiveSlot(id));
        if let Some(text) = &cfg.put_on_new_page {
            item(ui, text, PoolAction::PutOnNewPage(id));
        }
        ui.separator();
        if cfg.crop {
            item(ui, tr!("✂ Crop image…"), PoolAction::Crop(id));
        }
        item(ui, tr!("↻ Rotate 90° right"), PoolAction::Rotate(id, 1));
        item(ui, tr!("↺ Rotate 90° left"), PoolAction::Rotate(id, 3));
        item(
            ui,
            tr!("↔ Flip horizontally"),
            PoolAction::FlipHorizontal(id),
        );
        item(ui, tr!("↕ Flip vertically"), PoolAction::FlipVertical(id));
        ui.separator();
        item(ui, tr!("🗑 Remove from image pool"), PoolAction::Remove(id));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_truncated_with_an_ellipsis() {
        assert_eq!(truncate_label("short", 18), "short");
        assert_eq!(truncate_label("abcdefghij", 5), "abcd…");
    }

    #[test]
    fn filter_hides_placed_images_and_empty_pool_shows_hint() {
        lumaprint_i18n::set_language(lumaprint_i18n::Language::English);
        let ctx = egui::Context::default();
        let t = Tokens::for_kind(crate::ThemeKind::default());
        let entry = |id, usage_count| PoolEntry {
            id,
            name: format!("img{id}"),
            detail: String::new(),
            pixel_size: (300, 200),
            texture: None,
            usage_count,
            usage_pages: String::from("1"),
            selected: false,
        };
        let cfg = PoolConfig {
            horizontal: false,
            add_hover: String::new(),
            distribute_hover: String::new(),
            item_hover: String::new(),
            put_on_active: String::new(),
            put_on_new_page: None,
            crop: false,
            drop_back_highlight: false,
        };
        let texts = |entries: &[PoolEntry], unplaced_only: bool| {
            let mut texts = Vec::new();
            let out = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut flag = unplaced_only;
                    image_pool(ui, &t, entries, &mut flag, &cfg);
                });
            });
            for clipped in out.shapes {
                if let egui::Shape::Text(text) = clipped.shape {
                    texts.push(text.galley.text().to_string());
                }
            }
            texts
        };
        let entries = [entry(1, 0), entry(2, 1)];
        let all = texts(&entries, false);
        assert!(all.iter().any(|s| s == "img1") && all.iter().any(|s| s == "img2"));
        let unplaced = texts(&entries, true);
        assert!(unplaced.iter().any(|s| s == "img1"));
        assert!(!unplaced.iter().any(|s| s == "img2"));
        let empty = texts(&[], false);
        assert!(empty.iter().any(|s| s.starts_with("Drag images here")));
    }
}
