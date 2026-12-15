//! Docks: pool/filmstrip, page navigator, dock placement and drag & drop of dock tabs.

use crate::*;

impl LumaPrintApp {
    pub fn set_pool_position(&mut self, pos: FilmstripPosition) {
        if pos != FilmstripPosition::Hidden {
            self.last_visible_pool_position = pos;
        }
        self.session.doc.filmstrip_position = pos;
        match pos {
            FilmstripPosition::Left => {
                self.session.doc.left_dock_collapsed = false;
                self.left_dock_tab = SharedDockTab::Pool;
            }
            FilmstripPosition::RightTabbed => {
                self.session.doc.right_dock_collapsed = false;
                self.session.doc.show_settings_panel = true;
                self.right_dock_tab = RightDockTab::Pool;
            }
            FilmstripPosition::Bottom => {
                self.session.doc.bottom_dock_collapsed = false;
                self.bottom_dock_tab = SharedDockTab::Pool;
                if self.session.doc.page_list_position == PageListPosition::BottomFullWidth {
                    self.session.doc.page_list_position = PageListPosition::BottomInCanvas;
                }
            }
            FilmstripPosition::BottomFullWidth => {
                self.session.doc.bottom_dock_collapsed = false;
                self.bottom_dock_tab = SharedDockTab::Pool;
                if self.session.doc.page_list_position == PageListPosition::BottomInCanvas {
                    self.session.doc.page_list_position = PageListPosition::BottomFullWidth;
                }
            }
            FilmstripPosition::Hidden => {}
        }
    }

    pub fn set_page_list_position(&mut self, pos: PageListPosition) {
        self.session.doc.page_list_position = pos;
        match pos {
            PageListPosition::Left => {
                self.session.doc.left_dock_collapsed = false;
                self.left_dock_tab = SharedDockTab::PageList;
            }
            PageListPosition::BottomInCanvas => {
                self.session.doc.bottom_dock_collapsed = false;
                self.bottom_dock_tab = SharedDockTab::PageList;
                if self.session.doc.filmstrip_position == FilmstripPosition::BottomFullWidth {
                    self.session.doc.filmstrip_position = FilmstripPosition::Bottom;
                }
            }
            PageListPosition::BottomFullWidth => {
                self.session.doc.bottom_dock_collapsed = false;
                self.bottom_dock_tab = SharedDockTab::PageList;
                if self.session.doc.filmstrip_position == FilmstripPosition::Bottom {
                    self.session.doc.filmstrip_position = FilmstripPosition::BottomFullWidth;
                }
            }
        }
    }

    pub(crate) fn draw_dock_placement_menu(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(tr!("Image pool position")).strong());
        for pos in [
            FilmstripPosition::Left,
            FilmstripPosition::RightTabbed,
            FilmstripPosition::Bottom,
            FilmstripPosition::BottomFullWidth,
        ] {
            let is_sel = self.session.doc.filmstrip_position == pos;
            if ui.radio(is_sel, pos.label()).clicked() {
                self.set_pool_position(pos);
                ui.close_menu();
            }
        }
        ui.separator();
        ui.label(RichText::new(tr!("Sheet list position")).strong());
        for pos in PageListPosition::ALL {
            let is_sel = self.session.doc.page_list_position == pos;
            if ui.radio(is_sel, pos.label()).clicked() {
                self.set_page_list_position(pos);
                ui.close_menu();
            }
        }
    }

    /// Renders a draggable Dock title or genuine underline tab (`as_tab == true`).
    /// Returns `true` if clicked (or hovered while dragging an image to switch tabs).
    pub(crate) fn draggable_dock_tab(
        &mut self,
        ui: &mut Ui,
        item: DockDragItem,
        label: impl Into<String>,
        is_selected: bool,
        width: f32,
    ) -> bool {
        let t = self.tokens;
        let text = label.into();
        let size = Vec2::new(width.max(50.0), 28.0);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let resp = resp
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text(tr!(
                "Drag to move the dock to another position (right-click for menu)"
            ));

        let p = ui.painter();
        let fill = if is_selected {
            t.tab_active_fill()
        } else if resp.hovered() {
            t.tab_hover_fill()
        } else {
            t.tab_inactive_fill()
        };
        p.rect_filled(rect, CornerRadius::ZERO, fill);

        let fg = if is_selected { t.text } else { t.text_dim };

        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            text,
            FontId::proportional(12.5),
            fg,
        );

        if resp.drag_started() || resp.dragged() {
            let payload = DragPayload::DockPanel(item);
            self.active_drag = Some(payload);
            egui::DragAndDrop::set_payload(ui.ctx(), payload);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }

        resp.context_menu(|ui| {
            self.draw_dock_placement_menu(ui);
        });

        let image_drag_hovered = matches!(
            self.active_drag,
            Some(DragPayload::PoolImage(_) | DragPayload::PageSlot { .. })
        ) && resp.hovered();

        resp.clicked() || image_drag_hovered
    }

    pub(crate) fn compute_dock_drop_zones(
        &self,
        ctx: &Context,
        item: DockDragItem,
    ) -> Vec<DockDropZone> {
        let screen = ctx.screen_rect();
        let top_y = if self.last_canvas_rect.height() > 50.0 {
            self.last_canvas_rect.min.y
        } else {
            (screen.min.y + 76.0).min(screen.max.y)
        };
        let left_w = 295.0_f32.min(screen.width() * 0.28).max(160.0);
        let right_w = 430.0_f32.min(screen.width() * 0.36).max(200.0);
        let cx_min = if self.last_canvas_rect.width() > 80.0 {
            self.last_canvas_rect.min.x
        } else {
            (screen.min.x + left_w).min(screen.center().x)
        };
        let cx_max = if self.last_canvas_rect.width() > 80.0 {
            self.last_canvas_rect.max.x
        } else {
            (screen.max.x - right_w).max(screen.center().x)
        };

        let split_y = (screen.max.y - 72.0).max(top_y + 40.0);
        let inner_top_y = (screen.max.y - 150.0).max(top_y);

        let left_preview = if self.session.doc.filmstrip_position == FilmstripPosition::Left
            && self.last_pool_rect.width() > 50.0
        {
            self.last_pool_rect
        } else {
            Rect::from_min_max(
                Pos2::new(screen.min.x, top_y),
                Pos2::new(screen.min.x + left_w, screen.max.y),
            )
        };
        let left_hit = Rect::from_min_max(
            left_preview.min,
            Pos2::new(left_preview.max.x, inner_top_y.max(top_y + 60.0)),
        );

        match item {
            DockDragItem::Pool => {
                let right_preview =
                    Rect::from_min_max(Pos2::new(screen.max.x - right_w, top_y), screen.max);
                let right_hit = Rect::from_min_max(
                    Pos2::new(screen.max.x - right_w, top_y),
                    Pos2::new(screen.max.x, inner_top_y.max(top_y + 60.0)),
                );
                let in_canvas_preview = Rect::from_min_max(
                    Pos2::new(cx_min, (screen.max.y - 165.0).max(top_y)),
                    Pos2::new(cx_max, screen.max.y),
                );
                let in_canvas_hit =
                    Rect::from_min_max(Pos2::new(cx_min, inner_top_y), Pos2::new(cx_max, split_y));
                let full_bottom_preview = Rect::from_min_max(
                    Pos2::new(screen.min.x, (screen.max.y - 165.0).max(top_y)),
                    screen.max,
                );
                let full_bottom_hit =
                    Rect::from_min_max(Pos2::new(screen.min.x, split_y), screen.max);
                vec![
                    DockDropZone {
                        target: DockDropTarget::PoolPos(FilmstripPosition::Left),
                        hit_rect: left_hit,
                        preview_rect: left_preview,
                    },
                    DockDropZone {
                        target: DockDropTarget::PoolPos(FilmstripPosition::RightTabbed),
                        hit_rect: right_hit,
                        preview_rect: right_preview,
                    },
                    DockDropZone {
                        target: DockDropTarget::PoolPos(FilmstripPosition::Bottom),
                        hit_rect: in_canvas_hit,
                        preview_rect: in_canvas_preview,
                    },
                    DockDropZone {
                        target: DockDropTarget::PoolPos(FilmstripPosition::BottomFullWidth),
                        hit_rect: full_bottom_hit,
                        preview_rect: full_bottom_preview,
                    },
                ]
            }
            DockDragItem::PageList => {
                let in_canvas_preview = Rect::from_min_max(
                    Pos2::new(cx_min, (screen.max.y - 114.0).max(top_y)),
                    Pos2::new(cx_max, screen.max.y),
                );
                let in_canvas_hit =
                    Rect::from_min_max(Pos2::new(cx_min, inner_top_y), Pos2::new(cx_max, split_y));
                let full_bottom_preview = Rect::from_min_max(
                    Pos2::new(screen.min.x, (screen.max.y - 114.0).max(top_y)),
                    screen.max,
                );
                let full_bottom_hit =
                    Rect::from_min_max(Pos2::new(screen.min.x, split_y), screen.max);
                vec![
                    DockDropZone {
                        target: DockDropTarget::PageListPos(PageListPosition::Left),
                        hit_rect: left_hit,
                        preview_rect: left_preview,
                    },
                    DockDropZone {
                        target: DockDropTarget::PageListPos(PageListPosition::BottomInCanvas),
                        hit_rect: in_canvas_hit,
                        preview_rect: in_canvas_preview,
                    },
                    DockDropZone {
                        target: DockDropTarget::PageListPos(PageListPosition::BottomFullWidth),
                        hit_rect: full_bottom_hit,
                        preview_rect: full_bottom_preview,
                    },
                ]
            }
        }
    }

    pub(crate) fn draw_dock_drop_zones_overlay(
        &self,
        ctx: &Context,
        item: DockDragItem,
        pos: Pos2,
    ) {
        let t = self.tokens;
        let zones = self.compute_dock_drop_zones(ctx, item);
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("lumaprint_dock_drop_zones_layer"),
        ));

        for z in &zones {
            if z.hit_rect.contains(pos) {
                painter.rect_filled(
                    z.preview_rect,
                    CornerRadius::same(4),
                    t.accent.gamma_multiply(0.18),
                );
                painter.rect_stroke(
                    z.preview_rect.shrink(1.5),
                    CornerRadius::same(4),
                    Stroke::new(2.5_f32, t.accent),
                    StrokeKind::Middle,
                );
            }
        }
    }

    pub(crate) fn ensure_thumbnails(&mut self, ctx: &Context) {
        let valid_ids: Vec<u64> = self.session.doc.images.iter().map(|i| i.id).collect();
        self.thumbnail_textures
            .retain(|id, _| valid_ids.contains(id));

        for img_entry in &self.session.doc.images {
            if self.thumbnail_textures.contains_key(&img_entry.id) {
                continue;
            }
            if let Some((buf16, cs)) = self.session.image_buffers.get(&img_entry.id) {
                let thumb_img = build_thumbnail_color_image(
                    buf16,
                    *cs,
                    self.session.doc.color.resolved_display_space,
                    360,
                    270,
                );
                let tex = ctx.load_texture(
                    format!("thumb_{}", img_entry.id),
                    thumb_img,
                    TextureOptions::LINEAR,
                );
                self.thumbnail_textures.insert(img_entry.id, tex);
            }
        }
    }

    pub(crate) fn draw_left_dock(
        &mut self,
        ctx: &Context,
        has_left_pool: bool,
        has_left_pages: bool,
    ) {
        let t = self.tokens;
        if self.session.doc.left_dock_collapsed {
            let tip = match (has_left_pool, has_left_pages) {
                (true, true) => tr!("Expand left dock: image pool & sheet list (F9)"),
                (true, false) => tr!("Expand image pool at the left (F9)"),
                (false, true) => tr!("Expand sheet list at the left (F9)"),
                (false, false) => tr!("Expand left dock (F9)"),
            };
            let badge = match (has_left_pool, has_left_pages) {
                (true, true) => "▶\n\n🖼\n\n📄",
                (true, false) => "▶\n\n🖼",
                (false, true) => "▶\n\n📄",
                (false, false) => "▶",
            };
            egui::SidePanel::left("left_dock_collapsed_strip")
                .exact_width(24.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(t.dock)
                        .inner_margin(egui::Margin::ZERO)
                        .stroke(Stroke::NONE),
                )
                .show(ctx, |ui| {
                    let full_r = ui.max_rect();
                    let resp = ui
                        .interact(
                            full_r,
                            egui::Id::new("left_dock_expand_btn"),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(tip);
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(full_r, CornerRadius::ZERO, t.hover);
                    }
                    ui.painter().vline(
                        full_r.max.x,
                        full_r.y_range(),
                        Stroke::new(1.0_f32, t.separator),
                    );
                    ui.painter().text(
                        Pos2::new(full_r.center().x, full_r.min.y + 18.0),
                        egui::Align2::CENTER_TOP,
                        badge,
                        FontId::proportional(12.0),
                        if resp.hovered() { t.accent } else { t.text_dim },
                    );
                    if resp.clicked() {
                        self.session.doc.left_dock_collapsed = false;
                    }
                });
            return;
        }

        let show_pool = if has_left_pool && has_left_pages {
            self.left_dock_tab == SharedDockTab::Pool
        } else {
            has_left_pool
        };

        let resp = egui::SidePanel::left("left_filmstrip_panel")
            .default_width(295.0)
            .min_width(235.0)
            .max_width(580.0)
            .resizable(true)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(t.dock)
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .stroke(Stroke::NONE),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect().expand2(Vec2::new(12.0, 10.0));
                ui.painter().vline(
                    panel_rect.max.x,
                    panel_rect.y_range(),
                    Stroke::new(1.0_f32, t.separator),
                );

                let avail_w = ui.available_width();
                let collapse_w = 22.0;
                let tabs_max_w = (avail_w - collapse_w - 8.0).max(60.0);

                let tab_row_resp = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if has_left_pool && has_left_pages {
                        let pool_lbl = format!("🖼 Pool ({})", self.session.doc.images.len());
                        let pages_lbl =
                            tr!("📄 Sheets ({count})", count = self.session.doc.page_count());
                        let tab_w = measure_tab_width(ui, &pool_lbl)
                            .max(measure_tab_width(ui, &pages_lbl))
                            .min((tabs_max_w * 0.5).floor());
                        if self.draggable_dock_tab(
                            ui,
                            DockDragItem::Pool,
                            pool_lbl,
                            self.left_dock_tab == SharedDockTab::Pool,
                            tab_w,
                        ) {
                            self.left_dock_tab = SharedDockTab::Pool;
                        }
                        if self.draggable_dock_tab(
                            ui,
                            DockDragItem::PageList,
                            pages_lbl,
                            self.left_dock_tab == SharedDockTab::PageList,
                            tab_w,
                        ) {
                            self.left_dock_tab = SharedDockTab::PageList;
                        }
                    } else if has_left_pool {
                        let lbl = tr!(
                            "🖼 Image pool ({count})",
                            count = self.session.doc.images.len()
                        );
                        let tab_w = measure_tab_width(ui, &lbl).min(tabs_max_w);
                        let _ = self.draggable_dock_tab(ui, DockDragItem::Pool, lbl, true, tab_w);
                    } else {
                        let lbl = tr!(
                            "📄 Sheet list ({count})",
                            count = self.session.doc.page_count()
                        );
                        let tab_w = measure_tab_width(ui, &lbl).min(tabs_max_w);
                        let _ =
                            self.draggable_dock_tab(ui, DockDragItem::PageList, lbl, true, tab_w);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_sized(
                                [collapse_w, 28.0],
                                egui::Button::new(RichText::new("◀").color(t.text_dim))
                                    .frame(false),
                            )
                            .on_hover_text(tr!("Collapse left dock (F9)"))
                            .clicked()
                        {
                            self.session.doc.left_dock_collapsed = true;
                        }
                    });
                });

                ui.painter().hline(
                    panel_rect.x_range(),
                    tab_row_resp.response.rect.max.y,
                    Stroke::new(1.0_f32, t.separator),
                );

                ui.add_space(6.0);

                if show_pool {
                    self.draw_filmstrip_contents(ui, false);
                } else {
                    self.draw_page_navigator_strip(ui, true);
                }
            });

        if show_pool {
            self.last_pool_rect = resp.response.rect;
        }
    }

    pub(crate) fn draw_bottom_dock_panel(
        &mut self,
        ctx: &Context,
        in_canvas_ui: Option<&mut Ui>,
        has_pages: bool,
        has_pool: bool,
    ) {
        if !has_pages && !has_pool {
            return;
        }
        let t = self.tokens;
        let is_in_canvas = in_canvas_ui.is_some();
        let panel_id = if is_in_canvas {
            "central_page_navigator_strip"
        } else {
            "full_bottom_dock_panel"
        };

        if self.session.doc.bottom_dock_collapsed {
            let label = match (has_pages, has_pool) {
                (true, true) => tr!("▲  Expand sheet list & image pool (F8)"),
                (true, false) => tr!("▲  Expand sheet list (F8)"),
                (false, true) => tr!("▲  Expand image pool (F8)"),
                (false, false) => tr!("▲  Expand (F8)"),
            };
            let fill_col = t.dock;
            let collapsed_id = if is_in_canvas {
                "central_bottom_dock_collapsed_strip"
            } else {
                "bottom_dock_collapsed_strip"
            };
            let panel = egui::TopBottomPanel::bottom(collapsed_id)
                .exact_height(24.0)
                .resizable(false)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(fill_col)
                        .inner_margin(egui::Margin::ZERO)
                        .stroke(Stroke::NONE),
                );
            let render_bar = |app: &mut Self, ui: &mut Ui| {
                let full_r = ui.max_rect();
                let resp = ui
                    .interact(
                        full_r,
                        egui::Id::new((collapsed_id, "expand_btn")),
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(label);
                if resp.hovered() {
                    ui.painter()
                        .rect_filled(full_r, CornerRadius::ZERO, t.hover);
                }
                ui.painter().hline(
                    full_r.x_range(),
                    full_r.min.y,
                    Stroke::new(1.0_f32, t.separator),
                );
                ui.painter().text(
                    full_r.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(11.5),
                    if resp.hovered() { t.accent } else { t.text_dim },
                );
                if resp.clicked() {
                    app.session.doc.bottom_dock_collapsed = false;
                }
            };
            if let Some(parent_ui) = in_canvas_ui {
                panel.show_inside(parent_ui, |ui| render_bar(self, ui));
            } else {
                panel.show(ctx, |ui| render_bar(self, ui));
            }
            return;
        }

        let show_pool = if has_pages && has_pool {
            self.bottom_dock_tab == SharedDockTab::Pool
        } else {
            has_pool
        };

        let fill_col = t.dock;

        let mut panel = egui::TopBottomPanel::bottom(panel_id)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(fill_col)
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .stroke(Stroke::NONE),
            );
        panel = if show_pool {
            panel
                .default_height(165.0)
                .min_height(135.0)
                .max_height(300.0)
                .resizable(true)
        } else {
            panel.exact_height(130.0).resizable(false)
        };

        let resp = if let Some(parent_ui) = in_canvas_ui {
            panel.show_inside(parent_ui, |ui| {
                self.draw_bottom_dock_contents(ui, has_pages, has_pool, show_pool);
            })
        } else {
            panel.show(ctx, |ui| {
                self.draw_bottom_dock_contents(ui, has_pages, has_pool, show_pool);
            })
        };

        if show_pool {
            self.last_pool_rect = resp.response.rect;
        }
    }

    pub(crate) fn draw_bottom_dock_contents(
        &mut self,
        ui: &mut Ui,
        has_pages: bool,
        has_pool: bool,
        show_pool: bool,
    ) {
        let t = self.tokens;
        let outer_rect = ui.max_rect().expand2(Vec2::new(12.0, 6.0));
        let avail_w = ui.available_width();
        let collapse_w = 22.0;
        let tabs_max_w = (avail_w - collapse_w - 8.0).max(60.0);

        let tab_row_resp = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if has_pages && has_pool {
                let pages_lbl = tr!(
                    "📄 Sheet list ({count})",
                    count = self.session.doc.page_count()
                );
                let pool_lbl = tr!(
                    "🖼 Image pool ({count})",
                    count = self.session.doc.images.len()
                );
                let tab_w = measure_tab_width(ui, &pages_lbl)
                    .max(measure_tab_width(ui, &pool_lbl))
                    .min((tabs_max_w * 0.5).floor());
                if self.draggable_dock_tab(
                    ui,
                    DockDragItem::PageList,
                    pages_lbl,
                    self.bottom_dock_tab == SharedDockTab::PageList,
                    tab_w,
                ) {
                    self.bottom_dock_tab = SharedDockTab::PageList;
                }
                if self.draggable_dock_tab(
                    ui,
                    DockDragItem::Pool,
                    pool_lbl,
                    self.bottom_dock_tab == SharedDockTab::Pool,
                    tab_w,
                ) {
                    self.bottom_dock_tab = SharedDockTab::Pool;
                }
            } else if has_pages {
                let lbl = tr!(
                    "📄 Sheet list ({count})",
                    count = self.session.doc.page_count()
                );
                let tab_w = measure_tab_width(ui, &lbl).min(tabs_max_w);
                let _ = self.draggable_dock_tab(ui, DockDragItem::PageList, lbl, true, tab_w);
            } else {
                let lbl = tr!(
                    "🖼 Image pool ({count})",
                    count = self.session.doc.images.len()
                );
                let tab_w = measure_tab_width(ui, &lbl).min(tabs_max_w);
                let _ = self.draggable_dock_tab(ui, DockDragItem::Pool, lbl, true, tab_w);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_sized(
                        [collapse_w, 28.0],
                        egui::Button::new(RichText::new("▼").color(t.text_dim)).frame(false),
                    )
                    .on_hover_text(tr!("Collapse bottom dock (F8)"))
                    .clicked()
                {
                    self.session.doc.bottom_dock_collapsed = true;
                }
            });
        });

        ui.painter().hline(
            outer_rect.x_range(),
            tab_row_resp.response.rect.max.y,
            Stroke::new(1.0_f32, t.separator),
        );

        ui.add_space(4.0);
        if show_pool {
            self.draw_filmstrip_contents(ui, true);
        } else {
            self.draw_page_navigator_strip(ui, false);
        }
    }

    pub(crate) fn draw_filmstrip_contents(&mut self, ui: &mut Ui, is_horizontal: bool) {
        let doc = &self.session.doc;
        let entries: Vec<PoolEntry> = doc
            .images
            .iter()
            .enumerate()
            .map(|(idx, img)| {
                let (usage_count, usage_pages) = doc.image_usage_summary(img.id);
                PoolEntry {
                    id: img.id,
                    name: img.display_name.clone(),
                    detail: tr!(
                        "{width}×{height} · {bits}-bit",
                        width = img.meta.width,
                        height = img.meta.height,
                        bits = img.meta.bit_depth_per_channel
                    ),
                    pixel_size: (img.meta.width, img.meta.height),
                    texture: self.thumbnail_textures.get(&img.id).map(|t| t.id()),
                    usage_count,
                    usage_pages,
                    selected: idx == doc.active_image_index,
                }
            })
            .collect();
        let dragging_slot_image = matches!(
            self.active_drag
                .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p)),
            Some(DragPayload::PageSlot { .. })
        );
        let pointer_in_pool = ui.ctx().input(|i| {
            i.pointer
                .hover_pos()
                .or(self.last_drag_pos)
                .is_some_and(|p| self.last_pool_rect.contains(p))
        });
        let cfg = PoolConfig {
            horizontal: is_horizontal,
            add_hover: tr!(
                "Choose images or folders to add to the image pool (or drag and drop them here)"
            )
            .to_owned(),
            distribute_hover: tr!(
                "Automatically distributes pool images onto free slots and adds new sheets when needed"
            )
            .to_owned(),
            item_hover: tr!(
                "Drag onto the sheet or a slot (double-click to place, right-click for actions)"
            )
            .to_owned(),
            put_on_active: tr!(
                "📥 Put on sheet {page} · slot {slot}",
                page = doc.active_page_index + 1,
                slot = doc.active_slot_index + 1
            ),
            put_on_new_page: Some(tr!("📄 Put on a new sheet").to_owned()),
            crop: true,
            drop_back_highlight: dragging_slot_image && pointer_in_pool,
        };
        let t = self.tokens;
        let mut unplaced_only = self.session.doc.pool_filter_unassigned_only;
        let out = image_pool(ui, &t, &entries, &mut unplaced_only, &cfg);
        self.session.doc.pool_filter_unassigned_only = unplaced_only;

        let index_of = |doc: &PrintJobDocument, id: u64| doc.images.iter().position(|i| i.id == id);
        let active_page = self.session.doc.active_page_index;
        let active_slot = self.session.doc.active_slot_index;
        for action in out.actions {
            match action {
                PoolAction::Add => self.open_native_add_picker(),
                PoolAction::AutoDistribute => self.exec(EngineCommand::AutoDistributePoolImages {
                    only_unassigned: true,
                }),
                PoolAction::Select(id) => {
                    if let Some(index) = index_of(&self.session.doc, id) {
                        self.exec(EngineCommand::SelectActiveImage { index });
                        self.pool_selected = true;
                        self.slot_selected = false;
                    }
                }
                PoolAction::Place(image_id) => self.exec(EngineCommand::PlacePoolImageOnSheet {
                    image_id,
                    page_index: active_page,
                    slot_index: None,
                }),
                PoolAction::Dragging(id) => {
                    let payload = DragPayload::PoolImage(id);
                    self.active_drag = Some(payload);
                    egui::DragAndDrop::set_payload(ui.ctx(), payload);
                }
                PoolAction::PutOnActiveSlot(image_id) => {
                    self.exec(EngineCommand::AssignImageToPageSlot {
                        page_index: active_page,
                        slot_index: active_slot,
                        image_id: Some(image_id),
                    });
                }
                PoolAction::PutOnNewPage(image_id) => self.exec(EngineCommand::AddPage {
                    initial_image_id: Some(image_id),
                }),
                PoolAction::Crop(id) => {
                    if let Some(index) = index_of(&self.session.doc, id) {
                        self.exec(EngineCommand::SelectActiveImage { index });
                        self.show_crop_modal = true;
                    }
                }
                PoolAction::Rotate(id, quarter_turns) => {
                    self.rotate_image_by(id, i32::from(quarter_turns) * 90);
                }
                PoolAction::FlipHorizontal(id) => self.toggle_flip_horizontal(id),
                PoolAction::FlipVertical(id) => self.toggle_flip_vertical(id),
                PoolAction::Remove(image_id) => {
                    self.exec(EngineCommand::RemoveImage { image_id });
                }
            }
        }
    }

    pub(crate) fn draw_page_navigator_strip(&mut self, ui: &mut Ui, vertical: bool) {
        let mut pending_cmd: Option<EngineCommand> = None;

        if vertical {
            let card_w = (ui.available_width() - 10.0).clamp(110.0, 210.0);
            let card_size = Vec2::new(card_w, 96.0);
            egui::ScrollArea::vertical()
                .drag_to_scroll(false)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        self.paint_and_interact_page_cards(ui, card_size, &mut pending_cmd);
                    });
                });
        } else {
            let card_size = Vec2::new(98.0, 76.0);
            egui::ScrollArea::horizontal()
                .drag_to_scroll(false)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        self.paint_and_interact_page_cards(ui, card_size, &mut pending_cmd);
                    });
                });
        }

        if let Some(cmd) = pending_cmd {
            self.exec(cmd);
        }
    }

    pub(crate) fn paint_and_interact_page_cards(
        &mut self,
        ui: &mut Ui,
        card_size: Vec2,
        pending_cmd: &mut Option<EngineCommand>,
    ) {
        let t = self.tokens;
        let total_pages = self.session.doc.page_count();
        let active_page = self.session.doc.active_page_index;

        for pi in 0..total_pages {
            let is_active = pi == active_page;
            let (card_rect, card_resp) = ui.allocate_exact_size(card_size, Sense::click_and_drag());
            self.last_nav_card_rects.push((pi, card_rect));

            let p = ui.painter();
            let bg = if is_active {
                t.accent.gamma_multiply(0.22)
            } else if card_resp.hovered() {
                t.hover
            } else {
                t.field
            };
            p.rect_filled(card_rect, CornerRadius::same(4), bg);
            let border = if is_active {
                Stroke::new(2.0_f32, t.accent)
            } else {
                Stroke::new(1.0_f32, t.field_border)
            };
            p.rect_stroke(card_rect, CornerRadius::same(4), border, StrokeKind::Middle);

            // Miniature rendered page thumbnail inside navigator card
            let thumb_box = Rect::from_min_max(
                Pos2::new(card_rect.min.x + 8.0, card_rect.min.y + 5.0),
                Pos2::new(card_rect.max.x - 8.0, card_rect.max.y - 20.0),
            );
            if let Some(tex) = self.page_thumb_textures.get(&pi) {
                let sz = tex.size_vec2().max(Vec2::splat(1.0));
                let sc = (thumb_box.width() / sz.x).min(thumb_box.height() / sz.y);
                let r = Rect::from_center_size(thumb_box.center(), sz * sc);
                p.image(
                    tex.id(),
                    r,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                p.rect_stroke(
                    r,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, t.field_border),
                    StrokeKind::Middle,
                );
            } else {
                p.rect_filled(thumb_box, CornerRadius::ZERO, Color32::WHITE);
            }

            let assigned_cnt = self
                .session
                .doc
                .page_slots(pi)
                .iter()
                .filter(|s| s.is_some())
                .count();
            let total_slots = self.session.doc.page_slots(pi).len().max(1);
            p.text(
                Pos2::new(card_rect.center().x, card_rect.max.y - 9.0),
                egui::Align2::CENTER_CENTER,
                tr!(
                    "Sheet {page} ({assigned}/{total})",
                    page = pi + 1,
                    assigned = assigned_cnt,
                    total = total_slots
                ),
                FontId::proportional(10.5),
                if is_active { t.accent } else { t.text },
            );

            if card_resp.clicked() {
                *pending_cmd = Some(EngineCommand::SelectPage { page_index: pi });
            }
            if card_resp.drag_started() || card_resp.dragged() {
                let payload = DragPayload::ReorderPage(pi);
                self.active_drag = Some(payload);
                egui::DragAndDrop::set_payload(ui.ctx(), payload);
            }

            // Highlight on hover during drag
            if let Some(payload) = self
                .active_drag
                .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p))
            {
                let hovered = ui.ctx().input(|i| {
                    i.pointer
                        .hover_pos()
                        .or(self.last_drag_pos)
                        .is_some_and(|pos| card_rect.contains(pos))
                });
                if hovered {
                    match payload {
                        DragPayload::PoolImage(_) => {
                            ui.painter().rect_stroke(
                                card_rect,
                                CornerRadius::same(4),
                                Stroke::new(2.0_f32, t.accent),
                                StrokeKind::Middle,
                            );
                        }
                        DragPayload::ReorderPage(from_idx) if from_idx != pi => {
                            ui.painter().rect_stroke(
                                card_rect,
                                CornerRadius::same(4),
                                Stroke::new(2.0_f32, Color32::from_rgb(80, 210, 130)),
                                StrokeKind::Middle,
                            );
                        }
                        _ => {}
                    }
                }
            }

            self.attach_page_context_menu(&card_resp, pi, total_pages);
        }

        // "+ Neuer Bogen" tile at the end of the strip
        let (add_rect, add_resp) = ui.allocate_exact_size(card_size, Sense::click());
        self.last_nav_add_rect = Some(add_rect);
        let p = ui.painter();
        p.rect_filled(add_rect, CornerRadius::same(4), t.field.gamma_multiply(0.6));
        draw_dashed_rect(
            p,
            add_rect.shrink(3.0),
            Stroke::new(1.2_f32, t.field_border),
            6.0,
            4.0,
        );
        p.text(
            add_rect.center(),
            egui::Align2::CENTER_CENTER,
            tr!("+ New\nsheet"),
            FontId::proportional(11.5),
            t.text_dim,
        );
        if add_resp
            .on_hover_text(tr!(
                "Add an empty sheet (or drag an image from the pool here)"
            ))
            .clicked()
        {
            *pending_cmd = Some(EngineCommand::AddPage {
                initial_image_id: None,
            });
        }
        if let Some(DragPayload::PoolImage(_)) = self
            .active_drag
            .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p))
        {
            let hovered = ui.ctx().input(|i| {
                i.pointer
                    .hover_pos()
                    .or(self.last_drag_pos)
                    .is_some_and(|pos| add_rect.contains(pos))
            });
            if hovered {
                ui.painter().rect_stroke(
                    add_rect,
                    CornerRadius::same(4),
                    Stroke::new(2.0_f32, t.accent),
                    StrokeKind::Middle,
                );
            }
        }
    }

    pub(crate) fn attach_page_context_menu(
        &mut self,
        resp: &egui::Response,
        page_index: usize,
        total_pages: usize,
    ) {
        resp.context_menu(|ui| {
            ui.label(RichText::new(tr!("Sheet {page}", page = page_index + 1)).strong());
            ui.separator();
            if ui
                .add_enabled(page_index > 0, egui::Button::new(tr!("◀ Move left")))
                .clicked()
            {
                self.exec(EngineCommand::MovePage {
                    from_index: page_index,
                    to_index: page_index - 1,
                });
                ui.close_menu();
            }
            if ui
                .add_enabled(
                    page_index + 1 < total_pages,
                    egui::Button::new(tr!("▶ Move right")),
                )
                .clicked()
            {
                self.exec(EngineCommand::MovePage {
                    from_index: page_index,
                    to_index: page_index + 1,
                });
                ui.close_menu();
            }
            ui.separator();
            if ui.button(tr!("⧉ Duplicate sheet")).clicked() {
                self.exec(EngineCommand::DuplicatePage { page_index });
                ui.close_menu();
            }
            if ui.button(tr!("🧹 Clear all slots")).clicked() {
                self.exec(EngineCommand::ClearPageSlots { page_index });
                ui.close_menu();
            }
            if ui
                .button(tr!("🗑 Remove sheet (images stay in the pool)"))
                .clicked()
            {
                self.exec(EngineCommand::RemovePage { page_index });
                ui.close_menu();
            }
        });
    }
}
