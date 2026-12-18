//! Movable docks for the image pool and the page list, shared by LumaPrint and LumaZine.
//!
//! [`DockLayout`] holds where the two docks sit and which are collapsed; the app stores it
//! (LumaPrint in its document, LumaZine in its settings) and passes a copy to the drawing
//! functions. The dock contents are drawn by the app through a callback.

use crate::Tokens;
use egui::{
    Color32, Context, CornerRadius, FontId, Pos2, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
pub use lumaprint_doc::{FilmstripPosition, PageListPosition};
use lumaprint_i18n::tr;

/// One of the two movable docks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockPanel {
    Pool,
    PageList,
}

/// Where a dock is drawn: its contents are laid out vertically on the side, horizontally
/// at the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSide {
    Left,
    Bottom,
    Right,
}

impl DockSide {
    pub fn is_vertical(self) -> bool {
        self != Self::Bottom
    }
}

/// Tab of the right dock (settings, plus the image pool when it is docked there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightDockTab {
    Settings,
    Pool,
}

/// Placement and open state of the docks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockLayout {
    pub pool: FilmstripPosition,
    pub page_list: PageListPosition,
    pub left_collapsed: bool,
    pub bottom_collapsed: bool,
    pub right_collapsed: bool,
    /// Selected tab when both docks share the left or the bottom edge.
    pub left_tab: DockPanel,
    pub bottom_tab: DockPanel,
    pub right_tab: RightDockTab,
    /// Where the pool goes when it is shown again after being hidden.
    pub last_visible_pool: FilmstripPosition,
}

impl Default for DockLayout {
    fn default() -> Self {
        Self {
            pool: FilmstripPosition::Left,
            page_list: PageListPosition::BottomInCanvas,
            left_collapsed: false,
            bottom_collapsed: false,
            right_collapsed: false,
            left_tab: DockPanel::Pool,
            bottom_tab: DockPanel::PageList,
            right_tab: RightDockTab::Settings,
            last_visible_pool: FilmstripPosition::Left,
        }
    }
}

/// Counts shown in the tab labels, and whether an image is being dragged (hovering a tab then
/// switches to it, so the image can be dropped on its contents).
#[derive(Debug, Clone, Copy)]
pub struct DockInfo {
    pub pool_count: usize,
    pub page_count: usize,
    pub image_drag_active: bool,
}

/// Result of drawing a dock.
#[derive(Debug, Clone, Copy, Default)]
pub struct DockOutput {
    /// Screen area of the dock when it shows the image pool (drop target for images).
    pub pool_rect: Option<Rect>,
    /// A dock tab is being dragged to move the dock: show the drop zones.
    pub drag: Option<DockPanel>,
}

impl DockOutput {
    fn merge(&mut self, other: Self) {
        self.pool_rect = self.pool_rect.or(other.pool_rect);
        self.drag = self.drag.or(other.drag);
    }
}

/// Target of a dock dropped onto a drop zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockDropTarget {
    Pool(FilmstripPosition),
    PageList(PageListPosition),
}

#[derive(Debug, Clone, Copy)]
pub struct DockDropZone {
    pub target: DockDropTarget,
    /// Where the pointer must be to drop here.
    pub hit_rect: Rect,
    /// Area highlighted while hovering the zone.
    pub preview_rect: Rect,
}

/// Screen areas the drop zones are computed from.
#[derive(Debug, Clone, Copy)]
pub struct DockGeometry {
    pub screen: Rect,
    /// Central canvas of the last frame (`Rect::NOTHING` if unknown).
    pub canvas: Rect,
    /// Pool dock of the last frame (`Rect::NOTHING` if unknown).
    pub pool: Rect,
}

impl DockLayout {
    pub fn set_pool_position(&mut self, pos: FilmstripPosition) {
        if pos != FilmstripPosition::Hidden {
            self.last_visible_pool = pos;
        }
        self.pool = pos;
        match pos {
            FilmstripPosition::Left => {
                self.left_collapsed = false;
                self.left_tab = DockPanel::Pool;
            }
            FilmstripPosition::RightTabbed => {
                self.right_collapsed = false;
                self.right_tab = RightDockTab::Pool;
            }
            FilmstripPosition::Bottom => {
                self.bottom_collapsed = false;
                self.bottom_tab = DockPanel::Pool;
                if self.page_list == PageListPosition::BottomFullWidth {
                    self.page_list = PageListPosition::BottomInCanvas;
                }
            }
            FilmstripPosition::BottomFullWidth => {
                self.bottom_collapsed = false;
                self.bottom_tab = DockPanel::Pool;
                if self.page_list == PageListPosition::BottomInCanvas {
                    self.page_list = PageListPosition::BottomFullWidth;
                }
            }
            FilmstripPosition::Hidden => {}
        }
    }

    pub fn set_page_list_position(&mut self, pos: PageListPosition) {
        self.page_list = pos;
        match pos {
            PageListPosition::Left => {
                self.left_collapsed = false;
                self.left_tab = DockPanel::PageList;
            }
            PageListPosition::BottomInCanvas => {
                self.bottom_collapsed = false;
                self.bottom_tab = DockPanel::PageList;
                if self.pool == FilmstripPosition::BottomFullWidth {
                    self.pool = FilmstripPosition::Bottom;
                }
            }
            PageListPosition::BottomFullWidth => {
                self.bottom_collapsed = false;
                self.bottom_tab = DockPanel::PageList;
                if self.pool == FilmstripPosition::Bottom {
                    self.pool = FilmstripPosition::BottomFullWidth;
                }
            }
        }
    }

    /// F9: show/collapse the left dock (and bring back a hidden pool).
    pub fn toggle_left(&mut self) {
        if self.pool == FilmstripPosition::Hidden {
            self.pool = self.last_visible_pool;
            self.left_collapsed = false;
        } else {
            self.left_collapsed = !self.left_collapsed;
        }
    }

    /// F8: show/collapse the bottom dock.
    pub fn toggle_bottom(&mut self) {
        self.bottom_collapsed = !self.bottom_collapsed;
    }

    /// F10: show/collapse the right dock.
    pub fn toggle_right(&mut self) {
        self.right_collapsed = !self.right_collapsed;
    }

    /// `(pool, page list)` docked at the left edge.
    pub fn left_docks(&self) -> (bool, bool) {
        (
            self.pool == FilmstripPosition::Left,
            self.page_list == PageListPosition::Left,
        )
    }

    /// `(page list, pool)` in the full-width bottom dock.
    pub fn full_bottom_docks(&self) -> (bool, bool) {
        let pages = self.page_list == PageListPosition::BottomFullWidth;
        let pool = self.pool == FilmstripPosition::BottomFullWidth
            || (self.pool == FilmstripPosition::Bottom && pages);
        (pages, pool)
    }

    /// `(page list, pool)` in the bottom dock inside the canvas area.
    pub fn in_canvas_docks(&self) -> (bool, bool) {
        let pages = self.page_list == PageListPosition::BottomInCanvas;
        let pool = self.pool == FilmstripPosition::Bottom
            && self.page_list != PageListPosition::BottomFullWidth;
        (pages, pool)
    }

    /// The pool is a tab of the right dock.
    pub fn right_pool(&self) -> bool {
        self.pool == FilmstripPosition::RightTabbed
    }

    /// The right dock currently shows the pool instead of the settings.
    pub fn right_shows_pool(&self) -> bool {
        self.right_pool() && self.right_tab == RightDockTab::Pool
    }

    /// Radio entries to place the pool and the page list (context menu of the dock tabs and
    /// *View → Arrange docks*).
    pub fn placement_menu(&mut self, ui: &mut Ui) {
        crate::menu_heading(ui, tr!("Image pool position"));
        for pos in [
            FilmstripPosition::Left,
            FilmstripPosition::RightTabbed,
            FilmstripPosition::Bottom,
            FilmstripPosition::BottomFullWidth,
        ] {
            if crate::menu_radio(ui, self.pool == pos, pos.label(), "") {
                self.set_pool_position(pos);
                ui.close_menu();
            }
        }
        ui.separator();
        crate::menu_heading(ui, tr!("Sheet list position"));
        for pos in PageListPosition::ALL {
            if crate::menu_radio(ui, self.page_list == pos, pos.label(), "") {
                self.set_page_list_position(pos);
                ui.close_menu();
            }
        }
    }

    /// Dock entries of the *View* menu: show pool (F9), settings (F10), page list (F8) and
    /// *Arrange docks*. `settings_label` names the right dock.
    pub fn view_menu_entries(&mut self, ui: &mut Ui, settings_label: &str) {
        let mut show_left = !self.left_collapsed && self.pool != FilmstripPosition::Hidden;
        if crate::menu_checkbox_with_shortcut(ui, true, &mut show_left, tr!("Image pool"), "F9")
            .changed()
        {
            if show_left {
                if self.pool == FilmstripPosition::Hidden {
                    self.pool = self.last_visible_pool;
                }
                self.left_collapsed = false;
            } else {
                self.left_collapsed = true;
            }
        }
        let mut show_right = !self.right_collapsed;
        if crate::menu_checkbox_with_shortcut(ui, true, &mut show_right, settings_label, "F10")
            .changed()
        {
            self.right_collapsed = !show_right;
        }
        let mut show_bottom = !self.bottom_collapsed;
        if crate::menu_checkbox_with_shortcut(ui, true, &mut show_bottom, tr!("Sheet list"), "F8")
            .changed()
        {
            self.bottom_collapsed = !show_bottom;
        }
        crate::menu_sub(ui, "◫", tr!("Arrange docks"), |ui| {
            self.placement_menu(ui)
        });
    }

    /// Drop zones for moving `item` (a dragged dock tab).
    pub fn drop_zones(&self, g: &DockGeometry, item: DockPanel) -> Vec<DockDropZone> {
        let screen = g.screen;
        let top_y = if g.canvas.height() > 50.0 {
            g.canvas.min.y
        } else {
            (screen.min.y + 76.0).min(screen.max.y)
        };
        let left_w = 295.0_f32.min(screen.width() * 0.28).max(160.0);
        let right_w = 430.0_f32.min(screen.width() * 0.36).max(200.0);
        let (cx_min, cx_max) = if g.canvas.width() > 80.0 {
            (g.canvas.min.x, g.canvas.max.x)
        } else {
            (
                (screen.min.x + left_w).min(screen.center().x),
                (screen.max.x - right_w).max(screen.center().x),
            )
        };
        let split_y = (screen.max.y - 72.0).max(top_y + 40.0);
        let inner_top_y = (screen.max.y - 150.0).max(top_y);

        let left_preview = if self.pool == FilmstripPosition::Left && g.pool.width() > 50.0 {
            g.pool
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
        let bottom_h = match item {
            DockPanel::Pool => 165.0,
            DockPanel::PageList => 114.0,
        };
        let in_canvas_preview = Rect::from_min_max(
            Pos2::new(cx_min, (screen.max.y - bottom_h).max(top_y)),
            Pos2::new(cx_max, screen.max.y),
        );
        let in_canvas_hit =
            Rect::from_min_max(Pos2::new(cx_min, inner_top_y), Pos2::new(cx_max, split_y));
        let full_bottom_preview = Rect::from_min_max(
            Pos2::new(screen.min.x, (screen.max.y - bottom_h).max(top_y)),
            screen.max,
        );
        let full_bottom_hit = Rect::from_min_max(Pos2::new(screen.min.x, split_y), screen.max);
        let zone = |target, hit_rect, preview_rect| DockDropZone {
            target,
            hit_rect,
            preview_rect,
        };

        match item {
            DockPanel::Pool => {
                let right_preview =
                    Rect::from_min_max(Pos2::new(screen.max.x - right_w, top_y), screen.max);
                let right_hit = Rect::from_min_max(
                    Pos2::new(screen.max.x - right_w, top_y),
                    Pos2::new(screen.max.x, inner_top_y.max(top_y + 60.0)),
                );
                vec![
                    zone(
                        DockDropTarget::Pool(FilmstripPosition::Left),
                        left_hit,
                        left_preview,
                    ),
                    zone(
                        DockDropTarget::Pool(FilmstripPosition::RightTabbed),
                        right_hit,
                        right_preview,
                    ),
                    zone(
                        DockDropTarget::Pool(FilmstripPosition::Bottom),
                        in_canvas_hit,
                        in_canvas_preview,
                    ),
                    zone(
                        DockDropTarget::Pool(FilmstripPosition::BottomFullWidth),
                        full_bottom_hit,
                        full_bottom_preview,
                    ),
                ]
            }
            DockPanel::PageList => vec![
                zone(
                    DockDropTarget::PageList(PageListPosition::Left),
                    left_hit,
                    left_preview,
                ),
                zone(
                    DockDropTarget::PageList(PageListPosition::BottomInCanvas),
                    in_canvas_hit,
                    in_canvas_preview,
                ),
                zone(
                    DockDropTarget::PageList(PageListPosition::BottomFullWidth),
                    full_bottom_hit,
                    full_bottom_preview,
                ),
            ],
        }
    }

    /// Moves `item` to the drop zone under `pos` (if any). Returns whether it moved.
    pub fn drop_at(&mut self, g: &DockGeometry, item: DockPanel, pos: Pos2) -> bool {
        let zones = self.drop_zones(g, item);
        let Some(zone) = zones.iter().find(|z| z.hit_rect.contains(pos)) else {
            return false;
        };
        match zone.target {
            DockDropTarget::Pool(p) => self.set_pool_position(p),
            DockDropTarget::PageList(p) => self.set_page_list_position(p),
        }
        true
    }

    /// Highlights the drop zone under `pos` while a dock tab is dragged.
    pub fn draw_drop_zones(
        &self,
        ctx: &Context,
        t: &Tokens,
        g: &DockGeometry,
        item: DockPanel,
        pos: Pos2,
    ) {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("dock_drop_zones_layer"),
        ));
        for z in self.drop_zones(g, item) {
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
}

const TAB_HEIGHT: f32 = 28.0;
const COLLAPSE_BUTTON_W: f32 = 22.0;
const TAB_FONT: f32 = 12.5;

/// Width of a tab showing `label`.
pub fn measure_tab_width(ui: &Ui, label: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(TAB_FONT),
        Color32::WHITE,
    );
    (galley.size().x + 28.0).ceil().max(64.0)
}

/// Paints a dock tab. Draggable tabs move their dock; the others only switch tabs.
fn paint_tab(
    ui: &mut Ui,
    t: &Tokens,
    label: &str,
    selected: bool,
    width: f32,
    draggable: bool,
) -> Response {
    let size = Vec2::new(width.max(50.0), TAB_HEIGHT);
    let sense = if draggable {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = if draggable {
        resp.on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text(tr!(
                "Drag to move the dock to another position (right-click for menu)"
            ))
    } else {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    };
    let fill = if selected {
        t.tab_active_fill()
    } else if resp.hovered() {
        t.tab_hover_fill()
    } else {
        t.tab_inactive_fill()
    };
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, fill);
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(TAB_FONT),
        if selected { t.text } else { t.text_dim },
    );
    resp
}

/// A draggable tab of `panel`. Returns whether it was clicked (or hovered while an image is
/// dragged).
#[allow(clippy::too_many_arguments)]
fn dock_tab(
    ui: &mut Ui,
    t: &Tokens,
    layout: &mut DockLayout,
    info: &DockInfo,
    out: &mut DockOutput,
    panel: DockPanel,
    label: &str,
    selected: bool,
    width: f32,
) -> bool {
    let resp = paint_tab(ui, t, label, selected, width, true);
    if resp.drag_started() || resp.dragged() {
        out.drag = Some(panel);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    resp.context_menu(|ui| layout.placement_menu(ui));
    resp.clicked() || (info.image_drag_active && resp.hovered())
}

fn pool_label(info: &DockInfo) -> String {
    tr!("🖼 Image pool ({count})", count = info.pool_count)
}

fn page_list_label(info: &DockInfo) -> String {
    tr!("📄 Sheet list ({count})", count = info.page_count)
}

/// Tab row of the left or bottom dock: one tab per dock it holds, plus a collapse button.
/// Returns the panel to show.
#[allow(clippy::too_many_arguments)]
fn tab_row(
    ui: &mut Ui,
    t: &Tokens,
    layout: &mut DockLayout,
    info: &DockInfo,
    out: &mut DockOutput,
    side: DockSide,
    has_pool: bool,
    has_pages: bool,
    outer_rect: Rect,
) -> DockPanel {
    let avail_w = ui.available_width();
    let tabs_max_w = (avail_w - COLLAPSE_BUTTON_W - 8.0).max(60.0);
    let mut selected = if has_pool && has_pages {
        match side {
            DockSide::Bottom => layout.bottom_tab,
            _ => layout.left_tab,
        }
    } else if has_pool {
        DockPanel::Pool
    } else {
        DockPanel::PageList
    };

    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if has_pool && has_pages {
            // Left: short labels, pool first; bottom: page list first.
            let (pool_lbl, pages_lbl) = if side == DockSide::Bottom {
                (pool_label(info), page_list_label(info))
            } else {
                (
                    format!("🖼 Pool ({})", info.pool_count),
                    tr!("📄 Sheets ({count})", count = info.page_count),
                )
            };
            let tab_w = measure_tab_width(ui, &pool_lbl)
                .max(measure_tab_width(ui, &pages_lbl))
                .min((tabs_max_w * 0.5).floor());
            let order = if side == DockSide::Bottom {
                [
                    (DockPanel::PageList, pages_lbl),
                    (DockPanel::Pool, pool_lbl),
                ]
            } else {
                [
                    (DockPanel::Pool, pool_lbl),
                    (DockPanel::PageList, pages_lbl),
                ]
            };
            for (panel, lbl) in order {
                let is_sel = selected == panel;
                if dock_tab(ui, t, layout, info, out, panel, &lbl, is_sel, tab_w) {
                    selected = panel;
                }
            }
        } else {
            let lbl = if has_pool {
                pool_label(info)
            } else {
                page_list_label(info)
            };
            let tab_w = measure_tab_width(ui, &lbl).min(tabs_max_w);
            let _ = dock_tab(ui, t, layout, info, out, selected, &lbl, true, tab_w);
        }

        let (arrow, tip) = match side {
            DockSide::Bottom => ("▼", tr!("Collapse bottom dock (F8)")),
            _ => ("◀", tr!("Collapse left dock (F9)")),
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_sized(
                    [COLLAPSE_BUTTON_W, TAB_HEIGHT],
                    egui::Button::new(RichText::new(arrow).color(t.text_dim)).frame(false),
                )
                .on_hover_text(tip)
                .clicked()
            {
                match side {
                    DockSide::Bottom => layout.bottom_collapsed = true,
                    _ => layout.left_collapsed = true,
                }
            }
        });
    });
    ui.painter().hline(
        outer_rect.x_range(),
        row.response.rect.max.y,
        Stroke::new(1.0_f32, t.separator),
    );
    if has_pool && has_pages {
        match side {
            DockSide::Bottom => layout.bottom_tab = selected,
            _ => layout.left_tab = selected,
        }
    }
    selected
}

/// Left dock with the pool and/or the page list, or a slim strip when collapsed.
/// `content` draws the selected dock's contents.
pub fn left_dock(
    ctx: &Context,
    t: &Tokens,
    layout: &mut DockLayout,
    info: &DockInfo,
    mut content: impl FnMut(&mut Ui, DockPanel, DockSide),
) -> DockOutput {
    let mut out = DockOutput::default();
    let (has_pool, has_pages) = layout.left_docks();
    if !has_pool && !has_pages {
        return out;
    }
    if layout.left_collapsed {
        let tip = match (has_pool, has_pages) {
            (true, true) => tr!("Expand left dock: image pool & sheet list (F9)"),
            (true, false) => tr!("Expand image pool at the left (F9)"),
            (false, _) => tr!("Expand sheet list at the left (F9)"),
        };
        let badge = match (has_pool, has_pages) {
            (true, true) => "▶\n\n🖼\n\n📄",
            (true, false) => "▶\n\n🖼",
            (false, _) => "▶\n\n📄",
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
                    layout.left_collapsed = false;
                }
            });
        return out;
    }

    let mut shown = DockPanel::Pool;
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
            shown = tab_row(
                ui,
                t,
                layout,
                info,
                &mut out,
                DockSide::Left,
                has_pool,
                has_pages,
                panel_rect,
            );
            ui.add_space(6.0);
            content(ui, shown, DockSide::Left);
        });
    if shown == DockPanel::Pool {
        out.pool_rect = Some(resp.response.rect);
    }
    out
}

/// Bottom dock with the page list and/or the pool: across the full window width
/// (`in_canvas: None`) or inside the canvas area. Draws a slim strip when collapsed.
pub fn bottom_dock(
    ctx: &Context,
    in_canvas: Option<&mut Ui>,
    t: &Tokens,
    layout: &mut DockLayout,
    info: &DockInfo,
    mut content: impl FnMut(&mut Ui, DockPanel, DockSide),
) -> DockOutput {
    let mut out = DockOutput::default();
    let is_in_canvas = in_canvas.is_some();
    let (has_pages, has_pool) = if is_in_canvas {
        layout.in_canvas_docks()
    } else {
        layout.full_bottom_docks()
    };
    if !has_pages && !has_pool {
        return out;
    }

    if layout.bottom_collapsed {
        let label = match (has_pages, has_pool) {
            (true, true) => tr!("▲  Expand sheet list & image pool (F8)"),
            (true, false) => tr!("▲  Expand sheet list (F8)"),
            (false, _) => tr!("▲  Expand image pool (F8)"),
        };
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
                    .fill(t.dock)
                    .inner_margin(egui::Margin::ZERO)
                    .stroke(Stroke::NONE),
            );
        let mut expand = false;
        let mut bar = |ui: &mut Ui| {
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
            expand |= resp.clicked();
        };
        if let Some(parent) = in_canvas {
            panel.show_inside(parent, |ui| bar(ui));
        } else {
            panel.show(ctx, |ui| bar(ui));
        }
        if expand {
            layout.bottom_collapsed = false;
        }
        return out;
    }

    let shows_pool = if has_pages && has_pool {
        layout.bottom_tab == DockPanel::Pool
    } else {
        has_pool
    };
    let panel_id = if is_in_canvas {
        "central_page_navigator_strip"
    } else {
        "full_bottom_dock_panel"
    };
    let mut panel = egui::TopBottomPanel::bottom(panel_id)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(t.dock)
                .inner_margin(egui::Margin::symmetric(12, 6))
                .stroke(Stroke::NONE),
        );
    panel = if shows_pool {
        panel
            .default_height(165.0)
            .min_height(135.0)
            .max_height(300.0)
            .resizable(true)
    } else {
        // The sheet cards grow and shrink with the dock height.
        panel
            .default_height(130.0)
            .min_height(120.0)
            .max_height(320.0)
            .resizable(true)
    };

    let mut shown = DockPanel::PageList;
    let mut body = |ui: &mut Ui| {
        let outer_rect = ui.max_rect().expand2(Vec2::new(12.0, 6.0));
        let mut tab_out = DockOutput::default();
        shown = tab_row(
            ui,
            t,
            layout,
            info,
            &mut tab_out,
            DockSide::Bottom,
            has_pool,
            has_pages,
            outer_rect,
        );
        out.merge(tab_out);
        ui.add_space(4.0);
        content(ui, shown, DockSide::Bottom);
    };
    let resp = if let Some(parent) = in_canvas {
        panel.show_inside(parent, |ui| body(ui))
    } else {
        panel.show(ctx, |ui| body(ui))
    };
    if shown == DockPanel::Pool {
        out.pool_rect = Some(resp.response.rect);
    }
    out
}

/// Header of the right dock: tabs *Settings | Image pool* when the pool is docked right,
/// otherwise `settings_title`; plus the collapse button. `panel_rect` is the dock's outer
/// rect (for the separator line). Draw the pool instead of the settings when
/// [`DockLayout::right_shows_pool`].
pub fn right_dock_header(
    ui: &mut Ui,
    t: &Tokens,
    layout: &mut DockLayout,
    info: &DockInfo,
    settings_title: &str,
    panel_rect: Rect,
) -> DockOutput {
    let mut out = DockOutput::default();
    let collapse_button = |ui: &mut Ui, layout: &mut DockLayout, sized: bool| {
        let button = egui::Button::new(RichText::new("▶").color(t.text_dim)).frame(false);
        let resp = if sized {
            ui.add_sized([COLLAPSE_BUTTON_W, TAB_HEIGHT], button)
        } else {
            ui.add(button)
        };
        if resp
            .on_hover_text(tr!("Collapse right dock to the edge (F10)"))
            .clicked()
        {
            layout.right_collapsed = true;
        }
    };

    if !layout.right_pool() {
        layout.right_tab = RightDockTab::Settings;
        ui.horizontal(|ui| {
            let title = ui.add(
                egui::Label::new(RichText::new(settings_title).strong().color(t.text))
                    .sense(Sense::click()),
            );
            title.context_menu(|ui| layout.placement_menu(ui));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                collapse_button(ui, layout, false);
            });
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        return out;
    }

    let tabs_max_w = (ui.available_width() - COLLAPSE_BUTTON_W - 8.0).max(60.0);
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let settings_lbl = tr!("⚙ Settings");
        let pool_lbl = pool_label(info);
        let tab_w = measure_tab_width(ui, settings_lbl)
            .max(measure_tab_width(ui, &pool_lbl))
            .min((tabs_max_w * 0.5).floor());
        let is_settings = layout.right_tab == RightDockTab::Settings;
        let settings = paint_tab(ui, t, settings_lbl, is_settings, tab_w, false);
        if settings.clicked() {
            layout.right_tab = RightDockTab::Settings;
        }
        settings.context_menu(|ui| layout.placement_menu(ui));
        let is_pool = layout.right_tab == RightDockTab::Pool;
        if dock_tab(
            ui,
            t,
            layout,
            info,
            &mut out,
            DockPanel::Pool,
            &pool_lbl,
            is_pool,
            tab_w,
        ) {
            layout.right_tab = RightDockTab::Pool;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            collapse_button(ui, layout, true);
        });
    });
    ui.painter().hline(
        panel_rect.x_range(),
        row.response.rect.max.y,
        Stroke::new(1.0_f32, t.separator),
    );
    ui.add_space(6.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_and_page_list_share_the_bottom_edge_consistently() {
        let mut d = DockLayout::default();
        d.set_page_list_position(PageListPosition::BottomFullWidth);
        d.set_pool_position(FilmstripPosition::Bottom);
        // The pool joins the page list in the in-canvas dock.
        assert_eq!(d.page_list, PageListPosition::BottomInCanvas);
        assert_eq!(d.in_canvas_docks(), (true, true));
        assert_eq!(d.bottom_tab, DockPanel::Pool);

        d.set_page_list_position(PageListPosition::BottomFullWidth);
        assert_eq!(d.pool, FilmstripPosition::BottomFullWidth);
        assert_eq!(d.full_bottom_docks(), (true, true));
        assert_eq!(d.in_canvas_docks(), (false, false));
    }

    #[test]
    fn hidden_pool_comes_back_where_it_was() {
        let mut d = DockLayout::default();
        d.set_pool_position(FilmstripPosition::RightTabbed);
        assert!(d.right_shows_pool());
        d.set_pool_position(FilmstripPosition::Hidden);
        d.left_collapsed = true;
        d.toggle_left();
        assert_eq!(d.pool, FilmstripPosition::RightTabbed);
        assert!(!d.left_collapsed);
    }

    #[test]
    fn dropping_a_tab_moves_the_dock() {
        let mut d = DockLayout::default();
        let g = DockGeometry {
            screen: Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 1000.0)),
            canvas: Rect::from_min_max(Pos2::new(300.0, 80.0), Pos2::new(1170.0, 1000.0)),
            pool: Rect::NOTHING,
        };
        // Right edge, upper part: the right dock.
        assert!(d.drop_at(&g, DockPanel::Pool, Pos2::new(1500.0, 300.0)));
        assert_eq!(d.pool, FilmstripPosition::RightTabbed);
        // Very bottom: full width.
        assert!(d.drop_at(&g, DockPanel::PageList, Pos2::new(800.0, 990.0)));
        assert_eq!(d.page_list, PageListPosition::BottomFullWidth);
        // Middle of the canvas: no zone.
        assert!(!d.drop_at(&g, DockPanel::Pool, Pos2::new(700.0, 400.0)));
    }
}
