//! LumaPrint Desktop UI (`L6`, `egui` / `eframe`), modeled after **Epson Print Layout**
//! (`EPL-Handbuch.pdf` p. 15–53) and enhanced with Pro Fine-Art workflows.
#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

pub use lumaprint_ui_kit::theme;

use egui::{
    Color32, ColorImage, Context, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};
use lumaprint_cms::{RenderingIntent, ViewingLight, WorkingColorSpace};
use lumaprint_color::{ABW_WHEEL_RANGE, AbwHighlightShift, AbwMidtone, AbwTonePreset, Rgb8};
use lumaprint_doc::{
    CanvasBackdropTone, CanvasViewMode, CenteringMode, ColorManagementMode, CropSpec,
    DisplayColorSpaceMode, ExportColorSpace, ExportFileFormat, ExportSettings, FilmstripPosition,
    FrameLineSpec, FreeComposerSpec, GalleryWrapEffect, GalleryWrapSpec, LayoutMode,
    LayoutTemplate, MEDIA_TYPES, OutputSharpening, PageListPosition, PaperSource,
    PersistentSettings, PrintJobDocument, PrintQuality, PrintScope, SPOOL_DITHERING_OPTION,
    SizingCriterion, SlotCaptionMode, SourceImageEntry, StandardLayoutSpec, TemplateLayoutSpec,
    find_media_type,
};
use lumaprint_engine::{
    EngineCommand, Session, SettingsLoad, load_settings_file, save_settings_file,
    scan_folder_for_images, settings_file_path,
};
use lumaprint_geom::{
    BorderlessExpandLevel, DisplayUnit, MarginsMm, Orientation, PAPER_SIZES, RectMm, SizeMm,
    frame_pan_after_drag, frame_zoom_after_wheel,
};
use lumaprint_i18n::tr;
use lumaprint_layout::{
    SolvedPageLayout, adjust_margins_for_aspect, builtin_templates, effective_cropped_aspect,
    resolve_paper_and_printable_area,
};
pub use lumaprint_ui_kit::{
    KdeTypography, ThemeKind, Tokens, apply_theme_and_typography, install_kde_system_fonts,
    parse_kde_globals_tokens,
};
use lumaprint_ui_kit::{
    ResizeHandle, add_length_drag, add_length_drag_enabled, build_thumbnail_color_image,
    draw_dashed_rect, draw_frame_guide, draw_resize_handles, draw_selection_frame, fmt_mm,
    format_size_in_unit, locale_drag, locale_slider, menu_checkbox_with_shortcut,
    menu_radio_with_shortcut, sync_wayland_display_space, unit_suffix,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
mod files;
mod screenshot;
use files::*;
mod template_studio;
use template_studio::*;
mod settings_panel;
use settings_panel::*;
#[cfg(target_os = "linux")]
use winit::platform::wayland::{WaylandDetectedGamut, wayland_color_management_status};

/// Embedded 128×128 RGBA application icon (`share/icons/hicolor/128x128/apps/de.colorcube.lumaprint.png`).
pub const APP_ICON_PNG: &[u8] =
    include_bytes!("../../../share/icons/hicolor/128x128/apps/de.colorcube.lumaprint.png");

/// Decode the embedded application icon into [`egui::IconData`] for the window viewport.
#[must_use]
pub fn app_icon_data() -> egui::IconData {
    let decoder = png::Decoder::new(std::io::Cursor::new(APP_ICON_PNG));
    if let Ok(mut reader) = decoder.read_info() {
        let buf_len = reader.output_buffer_size().unwrap_or(128 * 128 * 4);
        let mut buf = vec![0_u8; buf_len];
        if let Ok(info) = reader.next_frame(&mut buf) {
            buf.truncate(info.buffer_size());
            return egui::IconData {
                rgba: buf,
                width: info.width,
                height: info.height,
            };
        }
    }
    egui::IconData::default()
}

/// Movable Dock panels that can be dragged by their header/tab and dropped onto edge zones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockDragItem {
    Pool,
    PageList,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DockDropTarget {
    PoolPos(FilmstripPosition),
    PageListPos(PageListPosition),
}

#[derive(Debug, Clone, Copy)]
struct DockDropZone {
    target: DockDropTarget,
    hit_rect: Rect,
    preview_rect: Rect,
}

/// Drag & Drop payload shared between the Image Pool, Page Slots, Page Navigator, and movable Docks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragPayload {
    /// Dragging an image from the Image Pool by its `image_id`.
    PoolImage(u64),
    /// Dragging an assigned image out of a specific page slot.
    PageSlot {
        page_index: usize,
        slot_index: usize,
        image_id: u64,
    },
    /// Reordering a page in the Page-Thumbnail Navigator.
    ReorderPage(usize),
    /// Dragging a Dock header or tab to a new edge/dock target (KDE / JetBrains IDEA style).
    DockPanel(DockDragItem),
}

#[derive(Debug, Clone)]
enum NativeDialogResult {
    AddPaths(Vec<std::path::PathBuf>),
    ExportPrintFile(std::path::PathBuf),
    SelectIccProfile(std::path::PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeSlotDragKind {
    Move,
    ResizeN,
    ResizeS,
    ResizeW,
    ResizeE,
    ResizeNW,
    ResizeNE,
    ResizeSW,
    ResizeSE,
}

impl From<ResizeHandle> for FreeSlotDragKind {
    fn from(handle: ResizeHandle) -> Self {
        match handle {
            ResizeHandle::Nw => Self::ResizeNW,
            ResizeHandle::Ne => Self::ResizeNE,
            ResizeHandle::Sw => Self::ResizeSW,
            ResizeHandle::Se => Self::ResizeSE,
            ResizeHandle::N => Self::ResizeN,
            ResizeHandle::S => Self::ResizeS,
            ResizeHandle::W => Self::ResizeW,
            ResizeHandle::E => Self::ResizeE,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FreeSlotDragState {
    pub slot_index: usize,
    pub kind: FreeSlotDragKind,
    pub start_pointer_mm: (f64, f64),
    pub initial_rect_mm: RectMm,
}

/// Active tab in the Right Dock when `FilmstripPosition::RightTabbed` is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightDockTab {
    #[default]
    Settings,
    Pool,
}

/// Active tab when `Bilder-Pool` and `Bogenliste` share the same Dock (Left or Bottom).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SharedDockTab {
    #[default]
    Pool,
    PageList,
}

/// Active tab in the sticky bottom panel of the Right Dock (`[ 🖨 Drucken | 💾 Export ]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintFooterTab {
    #[default]
    Print,
    Export,
}

/// Visual feedback state for print and export actions in the sticky bottom footer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PrintJobUiState {
    #[default]
    Idle,
    /// Two-frame progress state so `"⏳ Druckauftrag wird gesendet…"` is rendered on screen before
    /// the synchronous 720 DPI render & CUPS spool executes.
    Sending { frames_shown: u8 },
    /// Green confirmation banner inside the sticky footer.
    Success(String),
    /// Red error banner inside the sticky footer (e.g. unreachable printer, empty sheet, export error).
    Error(String),
}

/// State for interactive `Shift` + handle dragging on the sheet to directly crop or uncrop an image (`TODO #11d`).
#[derive(Debug, Clone, Copy)]
pub struct ShiftCropDragState {
    pub page_index: usize,
    pub slot_index: usize,
    pub image_id: u64,
    pub kind: FreeSlotDragKind,
    pub start_pointer_mm: (f64, f64),
    pub initial_rect_mm: RectMm,
    pub initial_crop: CropSpec,
    pub rotated_90: bool,
}

/// Main LumaPrint GUI Application state.
pub struct LumaPrintApp {
    pub session: Session,
    pub theme_kind: ThemeKind,
    pub tokens: Tokens,
    pub kde_typography: KdeTypography,
    pub ui_scale: f32,
    /// UI language chosen in the settings menu; `None` follows the system locale.
    pub language: Option<lumaprint_i18n::Language>,
    fonts_installed: bool,
    page_texture: Option<TextureHandle>,
    page_thumb_textures: HashMap<usize, TextureHandle>,
    thumbnail_textures: HashMap<u64, TextureHandle>,
    cached_solved: Option<SolvedPageLayout>,
    cached_all_solved: Vec<SolvedPageLayout>,
    dirty_preview: bool,
    pub zoom: f32,
    pub show_crop_modal: bool,
    pub show_template_builder_modal: bool,
    pub show_about_modal: bool,
    pub new_preset_name: String,
    pub new_template_name: String,
    pub new_template_rows: usize,
    pub new_template_cols: usize,
    pub template_studio: TemplateStudioState,
    pub pending_folder_import: Option<Vec<String>>,
    pub export_path_input: String,
    active_drag: Option<DragPayload>,
    active_std_drag: Option<FreeSlotDragState>,
    active_shift_crop_drag: Option<ShiftCropDragState>,
    last_drag_pos: Option<Pos2>,
    last_pool_rect: Rect,
    last_canvas_rect: Rect,
    last_slot_screen_rects: Vec<(usize, usize, Rect)>,
    last_nav_card_rects: Vec<(usize, Rect)>,
    last_nav_add_rect: Option<Rect>,
    pending_os_dropped_paths: Option<(Vec<std::path::PathBuf>, u8)>,
    dialog_rx: Option<std::sync::mpsc::Receiver<NativeDialogResult>>,
    last_rendered_preview_dpi: u32,
    pub slot_selected: bool,
    /// The last click selected an image in the pool (target of the Delete key when no slot is selected).
    pool_selected: bool,
    last_visible_pool_position: FilmstripPosition,
    pub right_dock_tab: RightDockTab,
    pub left_dock_tab: SharedDockTab,
    pub bottom_dock_tab: SharedDockTab,
    pub print_footer_tab: PrintFooterTab,
    pub print_job_ui_state: PrintJobUiState,
    /// Settings file, set by `enable_settings_persistence` (unset in snapshot/test mode).
    settings_path: Option<PathBuf>,
    /// Last state written to (or read from) the settings file.
    saved_settings: Option<PersistentSettings>,
    next_settings_check: f64,
    app_icon_texture: Option<TextureHandle>,
    forced_dock_open: Option<&'static [&'static str]>,
    screenshot_step: Option<u8>,
}

impl Default for LumaPrintApp {
    fn default() -> Self {
        Self::new()
    }
}

impl LumaPrintApp {
    pub fn new() -> Self {
        let session = Session::new();
        let theme_kind = ThemeKind::default();
        Self {
            session,
            theme_kind,
            tokens: Tokens::for_kind(theme_kind),
            kde_typography: KdeTypography::default(),
            ui_scale: 1.0,
            language: None,
            fonts_installed: false,
            page_texture: None,
            page_thumb_textures: HashMap::new(),
            thumbnail_textures: HashMap::new(),
            cached_solved: None,
            cached_all_solved: Vec::new(),
            dirty_preview: true,
            zoom: 1.0,
            show_crop_modal: false,
            show_template_builder_modal: false,
            show_about_modal: false,
            new_preset_name: String::new(),
            new_template_name: String::from(tr!("Contact sheet 2x2")),
            new_template_rows: 2,
            new_template_cols: usize::from(2u8),
            template_studio: TemplateStudioState::default(),
            pending_folder_import: None,
            export_path_input: String::from("/tmp/lumaprint_sheet.tif"),
            active_drag: None,
            active_std_drag: None,
            active_shift_crop_drag: None,
            last_drag_pos: None,
            last_pool_rect: Rect::NOTHING,
            last_canvas_rect: Rect::NOTHING,
            last_slot_screen_rects: Vec::new(),
            last_nav_card_rects: Vec::new(),
            last_nav_add_rect: None,
            pending_os_dropped_paths: None,
            dialog_rx: None,
            last_rendered_preview_dpi: 0,
            slot_selected: false,
            last_visible_pool_position: FilmstripPosition::Left,
            right_dock_tab: RightDockTab::Settings,
            left_dock_tab: SharedDockTab::Pool,
            bottom_dock_tab: SharedDockTab::PageList,
            print_footer_tab: PrintFooterTab::Print,
            print_job_ui_state: PrintJobUiState::Idle,
            settings_path: None,
            saved_settings: None,
            pool_selected: false,
            next_settings_check: 0.0,
            app_icon_texture: None,
            forced_dock_open: None,
            screenshot_step: None,
        }
    }

    /// Creates a `LumaPrintApp` pre-populated with the two synthetic 16-bit test images and
    /// places the landscape image onto `Bogen 1`.
    pub fn new_with_demo() -> Self {
        let mut app = Self::new();
        app.exec(EngineCommand::AddDemoImages);
        app.exec(EngineCommand::PlacePoolImageOnSheet {
            image_id: 2,
            page_index: 0,
            slot_index: Some(0),
        });
        app
    }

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

    fn draw_dock_placement_menu(&mut self, ui: &mut Ui) {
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
    fn draggable_dock_tab(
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

    fn compute_dock_drop_zones(&self, ctx: &Context, item: DockDragItem) -> Vec<DockDropZone> {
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

    fn draw_dock_drop_zones_overlay(&self, ctx: &Context, item: DockDragItem, pos: Pos2) {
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

    /// Restores the settings saved at the last run (`~/.config/lumaprint/settings.json`) and enables
    /// auto-saving of later changes. Not called in snapshot mode, so snapshots stay deterministic.
    pub fn enable_settings_persistence(&mut self) {
        let Some(path) = settings_file_path() else {
            return;
        };
        match load_settings_file(&path) {
            SettingsLoad::Loaded(settings) => {
                self.session.apply_persistent_settings(&settings);
                if let Some(tk) = settings
                    .ui_theme
                    .as_deref()
                    .and_then(ThemeKind::from_settings_key)
                {
                    self.theme_kind = tk;
                    self.tokens = Tokens::for_kind(tk);
                }
                if let Some(scale) = settings.ui_scale {
                    self.ui_scale = scale.clamp(0.5, 3.0);
                }
                self.language = settings
                    .language
                    .as_deref()
                    .and_then(lumaprint_i18n::Language::from_code);
                lumaprint_i18n::set_language(
                    self.language
                        .unwrap_or_else(lumaprint_i18n::Language::from_env),
                );
                self.dirty_preview = true;
            }
            SettingsLoad::Missing => {}
            SettingsLoad::Invalid { backup, reason } => {
                self.session.status_message = match backup {
                    Some(b) => tr!(
                        "Saved settings are unreadable ({reason}); backed up as {backup}. Using defaults.",
                        reason = reason,
                        backup = b.display()
                    ),
                    None => tr!(
                        "Saved settings are unreadable ({reason}). Using defaults.",
                        reason = reason
                    ),
                };
            }
        }
        self.saved_settings = Some(self.current_settings());
        self.settings_path = Some(path);
    }

    fn current_settings(&self) -> PersistentSettings {
        let mut settings = self.session.persistent_settings();
        settings.ui_theme = Some(self.theme_kind.settings_key());
        settings.ui_scale = Some(self.ui_scale);
        settings.language = self.language.map(|l| l.code().to_string());
        settings
    }

    /// Sets the UI language from the saved settings, or from the system locale when none is
    /// saved. Call before the app (and its session) is created, so texts the engine builds at
    /// startup are already in the right language.
    pub fn init_language() {
        let saved = settings_file_path()
            .and_then(|path| match load_settings_file(&path) {
                SettingsLoad::Loaded(settings) => settings.language,
                _ => None,
            })
            .and_then(|code| lumaprint_i18n::Language::from_code(&code));
        lumaprint_i18n::set_language(saved.unwrap_or_else(lumaprint_i18n::Language::from_env));
    }

    /// Switches the UI language (`None` = follow the system locale). Texts the UI builds every
    /// frame switch at once; texts that were created earlier (status line, preset names) keep
    /// their language.
    fn set_ui_language(&mut self, language: Option<lumaprint_i18n::Language>) {
        self.language = language;
        lumaprint_i18n::set_language(language.unwrap_or_else(lumaprint_i18n::Language::from_env));
        // Layout warnings are created by the layout solver; recompute them in the new language.
        self.dirty_preview = true;
    }

    /// Writes the settings file when something changed; checked at most once per second unless `force`.
    fn autosave_settings(&mut self, now: f64, force: bool) {
        let Some(path) = self.settings_path.clone() else {
            return;
        };
        if !force && now < self.next_settings_check {
            return;
        }
        self.next_settings_check = now + 1.0;
        let current = self.current_settings();
        if self.saved_settings.as_ref() == Some(&current) {
            return;
        }
        if let Err(e) = save_settings_file(&path, &current) {
            self.session.status_message = tr!("Could not save settings: {error}", error = e);
        }
        // Also on error, so a failing save is reported once per change instead of every second.
        self.saved_settings = Some(current);
    }

    pub fn apply_fine_art_theme(ctx: &Context) {
        ctx.options_mut(|opt| opt.zoom_with_keyboard = false);
        let kde = install_kde_system_fonts(ctx);
        let _ = apply_theme_and_typography(ctx, ThemeKind::default(), &kde, 1.0);
    }

    fn ensure_theme_and_fonts(&mut self, ctx: &Context) {
        // Prevent egui from scaling the whole GUI when pressing Ctrl++ / Ctrl+- / Ctrl+0
        ctx.options_mut(|opt| opt.zoom_with_keyboard = false);
        if !self.fonts_installed {
            self.kde_typography = install_kde_system_fonts(ctx);
            self.fonts_installed = true;
        }
        self.tokens =
            apply_theme_and_typography(ctx, self.theme_kind, &self.kde_typography, self.ui_scale);
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let mut zoom_delta: f32 = 0.0;
        let mut zoom_reset = false;
        let mut do_undo = false;
        let mut do_redo = false;
        let mut toggle_bottom = false;
        let mut toggle_pool = false;
        let mut toggle_settings = false;
        let mut toggle_slot_guides = false;
        let mut toggle_rulers = false;
        let mut set_view_mode: Option<CanvasViewMode> = None;
        let mut toggle_softproof = false;
        let mut toggle_paper_white = false;
        let mut toggle_gamut_warning = false;
        let mut delete_pressed = false;
        let mut open_help = false;
        let mut pasted_paths: Vec<std::path::PathBuf> = Vec::new();

        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Paste(text) = ev {
                    for line in text.lines() {
                        if let Some(p) = parse_dropped_or_pasted_path(line) {
                            if p.exists() {
                                pasted_paths.push(p);
                            }
                        }
                    }
                }
            }

            // Function-key dock toggles (F1 = User Guide, F8 = Bottom Dock, F9 = Left Dock / Pool, F10 = Right Setup Dock)
            if !i.modifiers.any() {
                if i.key_pressed(egui::Key::F1) {
                    open_help = true;
                }
                if i.key_pressed(egui::Key::Delete) {
                    delete_pressed = true;
                }
                if i.key_pressed(egui::Key::F8) {
                    toggle_bottom = true;
                }
                if i.key_pressed(egui::Key::F9) {
                    toggle_pool = true;
                }
                if i.key_pressed(egui::Key::F10) {
                    toggle_settings = true;
                }
            }

            let cmd = i.modifiers.command || i.modifiers.ctrl;
            if !cmd {
                return;
            }
            if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                zoom_delta += 0.15;
            }
            if i.key_pressed(egui::Key::Minus) {
                zoom_delta -= 0.15;
            }
            if i.key_pressed(egui::Key::Num0) {
                zoom_reset = true;
            }
            for ev in &i.events {
                if let egui::Event::Text(txt) = ev {
                    if txt == "+" || txt == "=" {
                        zoom_delta = 0.15;
                    } else if txt == "-" {
                        zoom_delta = -0.15;
                    }
                }
            }

            // View Mode shortcuts (KDE Gwenview / digiKam / Dolphin convention: Ctrl+1 / Ctrl+2)
            if !i.modifiers.shift && i.key_pressed(egui::Key::Num1) {
                set_view_mode = Some(CanvasViewMode::SinglePage);
            }
            if !i.modifiers.shift && i.key_pressed(egui::Key::Num2) {
                set_view_mode = Some(CanvasViewMode::AllPagesOverview);
            }

            // Guides & Rulers (KDE Krita / Calligra / Inkscape convention: Ctrl+G = Guides, Ctrl+R = Rulers)
            if !i.modifiers.shift && i.key_pressed(egui::Key::G) {
                toggle_slot_guides = true;
            }
            if !i.modifiers.shift && i.key_pressed(egui::Key::R) {
                toggle_rulers = true;
            }

            // Softproof & Gamut Warning (Krita convention: Ctrl+Shift+S / Ctrl+Shift+W / Ctrl+Shift+G)
            if i.modifiers.shift && i.key_pressed(egui::Key::S) {
                toggle_softproof = true;
            }
            if i.modifiers.shift && i.key_pressed(egui::Key::W) {
                toggle_paper_white = true;
            }
            if i.modifiers.shift && i.key_pressed(egui::Key::G) {
                toggle_gamut_warning = true;
            }

            if i.key_pressed(egui::Key::Z) {
                if i.modifiers.shift {
                    do_redo = true;
                } else {
                    do_undo = true;
                }
            }
            if i.key_pressed(egui::Key::Y) {
                do_redo = true;
            }
        });

        if !pasted_paths.is_empty() {
            let pos = ctx
                .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
                .or(self.last_drag_pos);
            self.process_os_dropped_paths(pasted_paths, pos);
        }

        if open_help {
            self.open_user_guide();
        }
        if delete_pressed {
            self.delete_selected_image();
        }
        if let Some(vm) = set_view_mode {
            self.exec(EngineCommand::SetCanvasViewMode(vm));
        }
        if toggle_bottom {
            self.session.doc.bottom_dock_collapsed = !self.session.doc.bottom_dock_collapsed;
        }
        if toggle_pool {
            if self.session.doc.filmstrip_position == FilmstripPosition::Hidden {
                self.session.doc.filmstrip_position = self.last_visible_pool_position;
                self.session.doc.left_dock_collapsed = false;
            } else {
                self.session.doc.left_dock_collapsed = !self.session.doc.left_dock_collapsed;
            }
        }
        if toggle_settings {
            self.session.doc.show_settings_panel = !self.session.doc.show_settings_panel;
            self.session.doc.right_dock_collapsed = !self.session.doc.show_settings_panel;
        }
        if toggle_slot_guides {
            self.session.doc.show_slot_guides = !self.session.doc.show_slot_guides;
        }
        if toggle_rulers {
            self.session.doc.show_rulers = !self.session.doc.show_rulers;
        }
        if toggle_softproof || toggle_paper_white || toggle_gamut_warning {
            let mut sp = self.session.doc.color.softproof;
            if toggle_softproof {
                sp.enabled = !sp.enabled;
            }
            if toggle_paper_white && sp.enabled {
                sp.simulate_paper_white = !sp.simulate_paper_white;
            }
            if toggle_gamut_warning {
                sp.gamut_warning = !sp.gamut_warning;
            }
            self.exec(EngineCommand::SetSoftproof(sp));
        }

        if zoom_reset {
            self.zoom = 1.0;
        } else if zoom_delta.abs() > 0.001 {
            self.zoom = (self.zoom + zoom_delta).clamp(0.4, 2.5);
        }
        if do_undo && self.session.can_undo() {
            self.exec(EngineCommand::Undo);
        } else if do_redo && self.session.can_redo() {
            self.exec(EngineCommand::Redo);
        }
    }

    /// Delete key: removes the image from the selected slot (it stays in the pool), or, if the
    /// last click selected a pool image, removes that image from the pool. Both can be undone.
    fn delete_selected_image(&mut self) {
        let doc = &self.session.doc;
        let slot = doc.active_slot_index;
        if self.slot_selected && doc.slot_assignments.get(slot).copied().flatten().is_some() {
            let page_index = doc.active_page_index;
            self.exec(EngineCommand::AssignImageToPageSlot {
                page_index,
                slot_index: slot,
                image_id: None,
            });
        } else if self.pool_selected
            && let Some(image_id) = doc.images.get(doc.active_image_index).map(|i| i.id)
        {
            self.exec(EngineCommand::RemoveImage { image_id });
            self.pool_selected = false;
        }
    }

    fn exec(&mut self, cmd: EngineCommand) {
        match &cmd {
            EngineCommand::AssignImageToSlot {
                image_id: Some(_), ..
            }
            | EngineCommand::AssignImageToPageSlot {
                image_id: Some(_), ..
            }
            | EngineCommand::PlacePoolImageOnSheet { .. }
            | EngineCommand::ImportAndPlaceOnSheet { .. }
            | EngineCommand::AutoDistributePoolImages { .. }
            | EngineCommand::SelectSlot { .. } => {
                self.slot_selected = true;
            }
            EngineCommand::AssignImageToSlot { image_id: None, .. }
            | EngineCommand::AssignImageToPageSlot { image_id: None, .. }
            | EngineCommand::ClearPageSlots { .. } => {
                self.slot_selected = false;
            }
            _ => {}
        }
        if let Err(e) = self.session.execute(cmd) {
            self.session.status_message = tr!("Note: {error}", error = e);
        }
        self.dirty_preview = true;
    }

    fn ensure_thumbnails(&mut self, ctx: &Context) {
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

    fn sync_wayland_color_management(&mut self) {
        let requested = match self.session.doc.color.display_color_space {
            DisplayColorSpaceMode::AutoWayland => None,
            DisplayColorSpaceMode::Srgb => Some(WorkingColorSpace::Srgb),
            DisplayColorSpaceMode::DisplayP3 => Some(WorkingColorSpace::DisplayP3),
            DisplayColorSpaceMode::AdobeRgb1998 => Some(WorkingColorSpace::AdobeRgb1998),
        };
        let resolved = sync_wayland_display_space(requested);
        if self.session.doc.color.resolved_display_space != resolved {
            self.session.doc.color.resolved_display_space = resolved;
            self.dirty_preview = true;
            // Image thumbnails are converted to the display space when they are built.
            self.thumbnail_textures.clear();
        }
    }

    fn refresh_preview_if_needed(&mut self, ctx: &Context) {
        let solved_geom = self.session.solve_layout();
        let long_mm = solved_geom
            .paper_size_mm
            .width_mm
            .max(solved_geom.paper_size_mm.height_mm)
            .max(25.4);
        let max_tex_side =
            (ctx.input(|i| i.max_texture_side).saturating_sub(32)).clamp(1024, 4096) as f64;
        let target_long_px = (1800.0 * f64::from(self.zoom.max(1.0)))
            .clamp(1600.0, 2800.0)
            .min(max_tex_side);
        let preview_dpi = ((target_long_px * 25.4 / long_mm).floor() as u32).clamp(72, 600);

        let zoom_needs_higher_dpi = self.page_texture.is_some()
            && preview_dpi > self.last_rendered_preview_dpi.saturating_add(16);

        if !self.dirty_preview && self.page_texture.is_some() && !zoom_needs_higher_dpi {
            return;
        }

        // Render active page at high screen resolution (~1800..2500 px long edge) with live Softproof / ABW / ICC
        if let Ok((buf16, solved)) = self.session.render_page(preview_dpi, true) {
            let rgb8 = buf16.to_rgb8_dithered_vec();
            let img = ColorImage::from_rgb([buf16.width as usize, buf16.height as usize], &rgb8);
            self.page_texture = Some(ctx.load_texture("page_preview", img, TextureOptions::LINEAR));
            self.cached_solved = Some(solved);
            self.last_rendered_preview_dpi = preview_dpi;
        }

        if self.dirty_preview {
            // Render thumbnails & solved layouts for all sheets (for Page Navigator & Overview)
            self.page_thumb_textures.clear();
            self.cached_all_solved.clear();
            let thumb_target_px = match self.session.doc.canvas_view_mode {
                CanvasViewMode::AllPagesOverview => 720.0,
                CanvasViewMode::SinglePage => 360.0,
            };
            let thumb_dpi = ((thumb_target_px * 25.4 / long_mm).round() as u32).clamp(48, 300);
            let total_pages = self.session.doc.page_count();
            for pi in 0..total_pages {
                if let Ok((buf16, solved)) = self.session.render_page_at(pi, thumb_dpi, true) {
                    let rgb8 = buf16.to_rgb8_dithered_vec();
                    let img =
                        ColorImage::from_rgb([buf16.width as usize, buf16.height as usize], &rgb8);
                    let tex =
                        ctx.load_texture(format!("page_thumb_{pi}"), img, TextureOptions::LINEAR);
                    self.page_thumb_textures.insert(pi, tex);
                    self.cached_all_solved.push(solved);
                }
            }
            self.dirty_preview = false;
        }
    }

    fn rotate_image_by(&mut self, image_id: u64, delta_deg: i32) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.rotation_deg = (i32::from(crop.rotation_deg) + delta_deg).rem_euclid(360) as u16;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    fn toggle_flip_horizontal(&mut self, image_id: u64) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.flip_horizontal = !crop.flip_horizontal;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    fn toggle_flip_vertical(&mut self, image_id: u64) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.flip_vertical = !crop.flip_vertical;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    fn set_image_fit_mode(&mut self, image_id: u64, fill_slot: bool) {
        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == image_id) {
            let mut crop = img.crop;
            crop.fill_slot = fill_slot;
            crop.slot_zoom = 1.0;
            crop.pan_x = 0.0;
            crop.pan_y = 0.0;
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    /// Renders the complete UI into `ctx` (callable both from `eframe::App` and offscreen tests).
    pub fn render_ui(&mut self, ctx: &Context) {
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
        {
            self.last_drag_pos = Some(pos);
        }
        self.ensure_theme_and_fonts(ctx);
        self.handle_keyboard_shortcuts(ctx);
        self.poll_native_dialog(ctx);
        self.process_pending_print_job(ctx);
        self.handle_os_dropped_files(ctx);
        self.sync_wayland_color_management();
        self.ensure_thumbnails(ctx);
        self.refresh_preview_if_needed(ctx);

        self.last_slot_screen_rects.clear();
        self.last_nav_card_rects.clear();
        self.last_nav_add_rect = None;
        self.last_pool_rect = Rect::NOTHING;

        self.draw_top_menu_and_toolbar(ctx);

        let pool_pos = self.session.doc.filmstrip_position;
        let page_pos = self.session.doc.page_list_position;

        // 1. Full-width Bottom Dock (when Bogenliste or Bilder-Pool is set to BottomFullWidth)
        let full_bottom_pages = page_pos == PageListPosition::BottomFullWidth;
        let full_bottom_pool = pool_pos == FilmstripPosition::BottomFullWidth
            || (pool_pos == FilmstripPosition::Bottom && full_bottom_pages);
        if full_bottom_pages || full_bottom_pool {
            self.draw_bottom_dock_panel(ctx, None, full_bottom_pages, full_bottom_pool);
        }

        // 2. Right Dock (Druck-Einstellungen + optional Bilder-Pool Tab, or slim expand strip when collapsed)
        self.draw_right_settings_panel(ctx);

        // 3. Left Dock (Bilder-Pool and/or Bogenliste, or slim expand strip when collapsed)
        let has_left_pool = pool_pos == FilmstripPosition::Left;
        let has_left_pages = page_pos == PageListPosition::Left;
        if has_left_pool || has_left_pages {
            self.draw_left_dock(ctx, has_left_pool, has_left_pages);
        }

        // 4. Central Bogen Workspace (+ In-Canvas Bottom Dock when Bogenliste is BottomInCanvas or Pool is Bottom while Bogenliste is Left)
        self.draw_central_canvas(ctx);
        self.finish_active_drag_if_released(ctx);
        self.draw_drag_tooltip(ctx);
        self.draw_modals(ctx);
    }

    fn finish_active_drag_if_released(&mut self, ctx: &Context) {
        let Some(payload) = self
            .active_drag
            .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ctx).map(|p| *p))
        else {
            return;
        };
        let released = ctx.input(|i| i.pointer.any_released() || !i.pointer.any_down());
        if !released {
            return;
        }
        self.active_drag = None;
        let _ = egui::DragAndDrop::take_payload::<DragPayload>(ctx);

        let Some(drop_pos) = ctx
            .input(|i| i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()))
            .or(self.last_drag_pos)
        else {
            return;
        };

        // 0. Check if a Dock header/tab was dragged onto a Dock Drop Zone (KDE / IDEA style)
        if let DragPayload::DockPanel(item) = payload {
            let zones = self.compute_dock_drop_zones(ctx, item);
            if let Some(z) = zones.iter().find(|z| z.hit_rect.contains(drop_pos)) {
                match z.target {
                    DockDropTarget::PoolPos(pos) => self.set_pool_position(pos),
                    DockDropTarget::PageListPos(pos) => self.set_page_list_position(pos),
                }
            }
            return;
        }

        // 1. Check if dropped directly onto a specific sheet slot
        if let Some(&(pi, si, _)) = self
            .last_slot_screen_rects
            .iter()
            .find(|(_, _, r)| r.contains(drop_pos))
        {
            match payload {
                DragPayload::PoolImage(img_id) => {
                    let is_sammel = matches!(
                        self.session.doc.page_layout(pi),
                        LayoutMode::FreeComposer(_)
                    );
                    let alt_held = ctx.input(|i| i.modifiers.alt);
                    if is_sammel && !alt_held {
                        self.exec(EngineCommand::PlacePoolImageOnSheet {
                            image_id: img_id,
                            page_index: pi,
                            slot_index: None,
                        });
                    } else {
                        self.exec(EngineCommand::AssignImageToPageSlot {
                            page_index: pi,
                            slot_index: si,
                            image_id: Some(img_id),
                        });
                    }
                    return;
                }
                DragPayload::PageSlot {
                    page_index: src_p,
                    slot_index: src_s,
                    ..
                } if (src_p, src_s) != (pi, si) => {
                    self.exec(EngineCommand::SwapPageSlots {
                        page_a: src_p,
                        slot_a: src_s,
                        page_b: pi,
                        slot_b: si,
                    });
                    return;
                }
                _ => {}
            }
        }

        // 2. Check if dropped onto the "+ Neuer Bogen" card in the Page Navigator
        if self.last_nav_add_rect.is_some_and(|r| r.contains(drop_pos)) {
            if let DragPayload::PoolImage(img_id) = payload {
                self.exec(EngineCommand::AddPage {
                    initial_image_id: Some(img_id),
                });
                return;
            }
        }

        // 3. Check if dropped onto a Page Navigator card
        if let Some(&(pi, _)) = self
            .last_nav_card_rects
            .iter()
            .find(|(_, r)| r.contains(drop_pos))
        {
            match payload {
                DragPayload::PoolImage(img_id) => {
                    self.exec(EngineCommand::PlacePoolImageOnSheet {
                        image_id: img_id,
                        page_index: pi,
                        slot_index: None,
                    });
                    return;
                }
                DragPayload::ReorderPage(from_idx) if from_idx != pi => {
                    self.exec(EngineCommand::MovePage {
                        from_index: from_idx,
                        to_index: pi,
                    });
                    return;
                }
                _ => {}
            }
        }

        // 4. Check if a placed slot image was dragged back into the Pool to unassign it
        if self.last_pool_rect.contains(drop_pos) {
            if let DragPayload::PageSlot {
                page_index,
                slot_index,
                ..
            } = payload
            {
                self.exec(EngineCommand::AssignImageToPageSlot {
                    page_index,
                    slot_index,
                    image_id: None,
                });
                return;
            }
        }

        // 5. Check if a Pool image was dropped anywhere in the central Bogen / Canvas area
        if self.last_canvas_rect.contains(drop_pos) {
            if let DragPayload::PoolImage(img_id) = payload {
                let active_page = self.session.doc.active_page_index;
                self.exec(EngineCommand::PlacePoolImageOnSheet {
                    image_id: img_id,
                    page_index: active_page,
                    slot_index: None,
                });
            }
        }
    }

    fn draw_drag_tooltip(&self, ctx: &Context) {
        let os_hovered_count = ctx.input(|i| {
            i.raw
                .hovered_files
                .iter()
                .filter(|hf| hf.path.as_deref().is_some_and(is_supported_drop_path))
                .count()
        });
        if os_hovered_count > 0 {
            egui::Area::new(egui::Id::new("lumaprint_os_dnd_banner"))
                .order(egui::Order::Tooltip)
                .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 56.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(self.tokens.chrome)
                        .stroke(Stroke::new(2.0_f32, self.tokens.accent))
                        .inner_margin(egui::Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(tr!(
                                    "📥 Drop {count} file(s): on the image pool at the left, or directly onto the sheet to place them",
                                    count = os_hovered_count
                                ))
                                .strong()
                                .color(self.tokens.text),
                            );
                        });
                });
        }

        let Some(payload) = self
            .active_drag
            .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ctx).map(|p| *p))
        else {
            return;
        };
        let Some(pos) = ctx
            .input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
            .or(self.last_drag_pos)
        else {
            return;
        };
        if let DragPayload::DockPanel(item) = payload {
            self.draw_dock_drop_zones_overlay(ctx, item, pos);
            return;
        }
        let label = match payload {
            DragPayload::PoolImage(id) => {
                let name = self
                    .session
                    .doc
                    .images
                    .iter()
                    .find(|i| i.id == id)
                    .map(|i| i.display_name.as_str())
                    .unwrap_or(tr!("Image"));
                tr!("🖼 {name} → drag onto the sheet or a slot", name = name)
            }
            DragPayload::PageSlot {
                page_index,
                slot_index,
                ..
            } => tr!(
                "🔄 Sheet {page} · slot {slot} (drag onto another slot or back into the pool)",
                page = page_index + 1,
                slot = slot_index + 1
            ),
            DragPayload::ReorderPage(pi) => tr!("📄 Move sheet {page}", page = pi + 1),
            DragPayload::DockPanel(_) => String::new(),
        };
        egui::Area::new(egui::Id::new("lumaprint_dnd_floating_badge"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos + Vec2::new(14.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(self.tokens.chrome)
                    .stroke(Stroke::new(1.5_f32, self.tokens.accent))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(RichText::new(label).strong().color(self.tokens.text));
                    });
            });
    }

    fn draw_top_menu_and_toolbar(&mut self, ctx: &Context) {
        let t = self.tokens;
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(t.chrome)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .stroke(Stroke::new(1.0_f32, t.separator)),
            )
            .show(ctx, |ui| {
                // A: Main Menu Bar: Datei | Ansicht | Bearbeiten | Einstellungen | Hilfe
                egui::menu::bar(ui, |ui| {
                    ui.menu_button(tr!("File"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        if ui.button(tr!("➕ Add images / folders…")).clicked() {
                            self.open_native_add_picker();
                            ui.close_menu();
                        }
                        if ui.button(tr!("💾 Export 16-bit sheet…")).clicked() {
                            self.open_native_export_picker();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr!("🪄 Distribute pool onto sheets")).clicked() {
                            self.exec(EngineCommand::AutoDistributePoolImages {
                                only_unassigned: true,
                            });
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr!("Reset all settings")).clicked() {
                            self.exec(EngineCommand::ResetToDefaults);
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr!("View"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        let view_mode = self.session.doc.canvas_view_mode;
                        let page_cnt = self.session.doc.page_count();
                        if menu_radio_with_shortcut(
                            ui,
                            view_mode == CanvasViewMode::SinglePage,
                            tr!("▢ Single sheet"),
                            "Ctrl+1",
                        )
                        .clicked()
                        {
                            self.exec(EngineCommand::SetCanvasViewMode(CanvasViewMode::SinglePage));
                            ui.close_menu();
                        }
                        if menu_radio_with_shortcut(
                            ui,
                            view_mode == CanvasViewMode::AllPagesOverview,
                            tr!("⊞ All sheets ({count})", count = page_cnt),
                            "Ctrl+2",
                        )
                        .clicked()
                        {
                            self.exec(EngineCommand::SetCanvasViewMode(
                                CanvasViewMode::AllPagesOverview,
                            ));
                            ui.close_menu();
                        }

                        ui.separator();
                        if self.session.doc.filmstrip_position != FilmstripPosition::Hidden {
                            self.last_visible_pool_position = self.session.doc.filmstrip_position;
                        }
                        let mut show_left = !self.session.doc.left_dock_collapsed
                            && self.session.doc.filmstrip_position != FilmstripPosition::Hidden;
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut show_left,
                            tr!("Image pool"),
                            "F9",
                        )
                        .changed()
                        {
                            if show_left {
                                if self.session.doc.filmstrip_position == FilmstripPosition::Hidden
                                {
                                    self.session.doc.filmstrip_position =
                                        self.last_visible_pool_position;
                                }
                                self.session.doc.left_dock_collapsed = false;
                            } else {
                                self.session.doc.left_dock_collapsed = true;
                            }
                        }
                        let mut show_right = self.session.doc.show_settings_panel
                            && !self.session.doc.right_dock_collapsed;
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut show_right,
                            tr!("Print settings"),
                            "F10",
                        )
                        .changed()
                        {
                            self.session.doc.show_settings_panel = show_right;
                            self.session.doc.right_dock_collapsed = !show_right;
                        }
                        let mut show_bottom = !self.session.doc.bottom_dock_collapsed;
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut show_bottom,
                            tr!("Sheet list"),
                            "F8",
                        )
                        .changed()
                        {
                            self.session.doc.bottom_dock_collapsed = !show_bottom;
                        }

                        ui.menu_button(tr!("◫ Arrange docks"), |ui| {
                            self.draw_dock_placement_menu(ui);
                        });

                        ui.separator();
                        let _ = menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut self.session.doc.show_slot_guides,
                            tr!("Slot frames"),
                            "Ctrl+G",
                        );
                        let _ = menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut self.session.doc.show_rulers,
                            tr!("Rulers"),
                            "Ctrl+R",
                        );

                        ui.separator();
                        let mut sp = self.session.doc.color.softproof;
                        let mut sp_changed = false;
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut sp.enabled,
                            tr!("👁 Soft proof"),
                            "Ctrl+Shift+S",
                        )
                        .changed()
                        {
                            sp_changed = true;
                        }
                        if menu_checkbox_with_shortcut(
                            ui,
                            sp.enabled,
                            &mut sp.simulate_paper_white,
                            tr!("Simulate paper white"),
                            "Ctrl+Shift+W",
                        )
                        .changed()
                        {
                            sp_changed = true;
                        }
                        if menu_checkbox_with_shortcut(
                            ui,
                            true,
                            &mut sp.gamut_warning,
                            tr!("⚠ Gamut warning"),
                            "Ctrl+Shift+G",
                        )
                        .changed()
                        {
                            sp_changed = true;
                        }
                        if sp_changed {
                            self.exec(EngineCommand::SetSoftproof(sp));
                        }

                        ui.separator();
                        if ui
                            .add(egui::Button::new(tr!("🔍+ Zoom in")).shortcut_text("Ctrl++"))
                            .clicked()
                        {
                            self.zoom = (self.zoom + 0.15).min(2.5);
                            ui.close_menu();
                        }
                        if ui
                            .add(egui::Button::new(tr!("🔍− Zoom out")).shortcut_text("Ctrl+-"))
                            .clicked()
                        {
                            self.zoom = (self.zoom - 0.15).max(0.4);
                            ui.close_menu();
                        }
                        if ui
                            .add(egui::Button::new(tr!("🔍 Reset zoom")).shortcut_text("Ctrl+0"))
                            .clicked()
                        {
                            self.zoom = 1.0;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr!("Edit"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        if ui
                            .add_enabled(
                                self.session.can_undo(),
                                egui::Button::new(tr!("Undo")).shortcut_text("Ctrl+Z"),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::Undo);
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                self.session.can_redo(),
                                egui::Button::new(tr!("Redo")).shortcut_text("Ctrl+Y"),
                            )
                            .clicked()
                        {
                            self.exec(EngineCommand::Redo);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr!("New sheet")).clicked() {
                            self.exec(EngineCommand::AddPage {
                                initial_image_id: None,
                            });
                            ui.close_menu();
                        }
                        if ui.button(tr!("Duplicate sheet")).clicked() {
                            let pi = self.session.doc.active_page_index;
                            self.exec(EngineCommand::DuplicatePage { page_index: pi });
                            ui.close_menu();
                        }
                        if ui.button(tr!("Clear sheet")).clicked() {
                            let pi = self.session.doc.active_page_index;
                            self.exec(EngineCommand::ClearPageSlots { page_index: pi });
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr!("Settings"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                        ui.menu_button(tr!("Appearance"), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                            ui.label(RichText::new(tr!("UI theme")).strong());
                            for tk in ThemeKind::ALL {
                                if ui.radio(self.theme_kind == tk, tk.label()).clicked() {
                                    self.theme_kind = tk;
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            ui.label(
                                RichText::new(tr!(
                                    "Font & scaling (KDE: {font} {size} pt)",
                                    font = self.kde_typography.family_name,
                                    size = format!("{:.0}", self.kde_typography.point_size)
                                ))
                                .strong(),
                            );
                            for (scale, lbl) in [
                                (0.90_f32, tr!("90 % (compact)")),
                                (1.00_f32, tr!("100 % (KDE default)")),
                                (1.10_f32, tr!("110 % (larger)")),
                                (1.25_f32, tr!("125 % (large)")),
                            ] {
                                if ui
                                    .radio((self.ui_scale - scale).abs() < 0.02, lbl)
                                    .clicked()
                                {
                                    self.ui_scale = scale;
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.menu_button(tr!("Language"), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                            let current = lumaprint_i18n::language();
                            if ui
                                .radio(self.language.is_none(), tr!("System default"))
                                .clicked()
                            {
                                self.set_ui_language(None);
                                ui.close_menu();
                            }
                            for lang in lumaprint_i18n::Language::ALL {
                                if ui
                                    .radio(self.language.is_some() && current == lang, lang.label())
                                    .clicked()
                                {
                                    self.set_ui_language(Some(lang));
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        ui.menu_button(tr!("Arrange docks"), |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 5.0);
                            self.draw_dock_placement_menu(ui);
                        });
                        ui.separator();
                        ui.label(RichText::new(tr!("Unit of measurement")).strong());
                        for unit in [DisplayUnit::Mm, DisplayUnit::Inch] {
                            if ui
                                .radio(
                                    self.session.doc.display_unit == unit,
                                    match unit {
                                        DisplayUnit::Mm => tr!("Millimeters (mm)"),
                                        DisplayUnit::Inch => tr!("Inches (inch)"),
                                    },
                                )
                                .clicked()
                            {
                                self.session.doc.display_unit = unit;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label(RichText::new(tr!("Workspace background")).strong());
                        for tone in CanvasBackdropTone::ALL {
                            let lbl = match tone {
                                CanvasBackdropTone::DarkGray => tr!("Dark gray (default)"),
                                CanvasBackdropTone::MediumGray => tr!("Medium gray"),
                                CanvasBackdropTone::LightGray => tr!("Light gray"),
                                CanvasBackdropTone::White => tr!("White"),
                            };
                            if ui
                                .radio(self.session.doc.canvas_backdrop == tone, lbl)
                                .clicked()
                            {
                                self.session.doc.canvas_backdrop = tone;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        ui.label(
                            RichText::new(tr!("Monitor color management (Wayland / KWin)"))
                                .strong(),
                        );
                        let cur_disp = self.session.doc.color.display_color_space;
                        for dm in DisplayColorSpaceMode::ALL {
                            if ui.radio(cur_disp == dm, dm.label()).clicked() {
                                self.exec(EngineCommand::SetDisplayColorSpace(dm));
                                self.sync_wayland_color_management();
                                ui.close_menu();
                            }
                        }
                        #[cfg(target_os = "linux")]
                        {
                            let wl_status = wayland_color_management_status();
                            let (badge_text, badge_col) = if wl_status.protocol_supported {
                                let mon_str = match wl_status.monitor_detected_gamut {
                                    WaylandDetectedGamut::AdobeRgb => {
                                        tr!("Adobe RGB monitor detected")
                                    }
                                    WaylandDetectedGamut::DisplayP3 => {
                                        tr!("Wide gamut (Display P3) detected")
                                    }
                                    WaylandDetectedGamut::Srgb => tr!("Standard sRGB detected"),
                                    WaylandDetectedGamut::Unknown => {
                                        tr!("wp_color_manager_v1 active")
                                    }
                                };
                                let icc_str = if wl_status.monitor_has_icc_profile {
                                    " + ICC"
                                } else {
                                    ""
                                };
                                let active_str =
                                    self.session.doc.color.resolved_display_space.name();
                                (format!("✓ {mon_str}{icc_str} → {active_str}"), t.success)
                            } else {
                                (String::from(tr!("sRGB (standard surface)")), t.text_dim)
                            };
                            ui.label(RichText::new(badge_text).small().color(badge_col));
                        }
                    });

                    ui.menu_button(tr!("Help"), |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        if ui
                            .add(egui::Button::new(tr!("📖 User guide")).shortcut_text("F1"))
                            .clicked()
                        {
                            self.open_user_guide();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr!("ℹ About LumaPrint…")).clicked() {
                            self.show_about_modal = true;
                            ui.close_menu();
                        }
                    });
                });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                // B: Strictly Global Toolbar (Undo/Redo with vector icons, View Mode, Slot Frame Icon, Global Softproof/Gamut)
                ui.horizontal_wrapped(|ui| {
                    if draw_undo_redo_button(ui, &t, true, self.session.can_undo())
                        .on_hover_text(tr!("Undo (Ctrl+Z)"))
                        .clicked()
                    {
                        self.exec(EngineCommand::Undo);
                    }
                    if draw_undo_redo_button(ui, &t, false, self.session.can_redo())
                        .on_hover_text(tr!("Redo (Ctrl+Y)"))
                        .clicked()
                    {
                        self.exec(EngineCommand::Redo);
                    }

                    ui.separator();

                    // Canvas View Mode Switcher: Single Sheet vs. All Sheets Overview
                    let view_mode = self.session.doc.canvas_view_mode;
                    let page_cnt = self.session.doc.page_count();
                    if ui
                        .selectable_label(
                            view_mode == CanvasViewMode::SinglePage,
                            tr!("▢ Single sheet"),
                        )
                        .on_hover_text(tr!("Detail view of the active sheet (Ctrl+1)"))
                        .clicked()
                    {
                        self.exec(EngineCommand::SetCanvasViewMode(CanvasViewMode::SinglePage));
                    }
                    if ui
                        .selectable_label(
                            view_mode == CanvasViewMode::AllPagesOverview,
                            tr!("⊞ All sheets ({count})", count = page_cnt),
                        )
                        .on_hover_text(tr!(
                            "Light-table overview of all sheets side by side (Ctrl+2)"
                        ))
                        .clicked()
                    {
                        self.exec(EngineCommand::SetCanvasViewMode(
                            CanvasViewMode::AllPagesOverview,
                        ));
                    }

                    if draw_slot_guides_toolbar_button(ui, &t, self.session.doc.show_slot_guides)
                        .on_hover_text(tr!("Show slot frames (dashed line) (Ctrl+G)"))
                        .clicked()
                    {
                        self.session.doc.show_slot_guides = !self.session.doc.show_slot_guides;
                    }
                    if draw_rulers_toolbar_button(ui, &t, self.session.doc.show_rulers)
                        .on_hover_text(tr!("Show rulers (Ctrl+R)"))
                        .clicked()
                    {
                        self.session.doc.show_rulers = !self.session.doc.show_rulers;
                    }

                    ui.separator();

                    // Global Softproof & Gamut Warning
                    let mut sp = self.session.doc.color.softproof;
                    let mut sp_changed = false;
                    if ui
                        .selectable_label(sp.enabled, tr!("👁 Soft proof"))
                        .on_hover_text(tr!(
                            "Simulates the selected paper ICC profile on screen (Ctrl+Shift+S)"
                        ))
                        .clicked()
                    {
                        sp.enabled = !sp.enabled;
                        sp_changed = true;
                    }
                    if sp.enabled {
                        if ui
                            .checkbox(&mut sp.simulate_paper_white, tr!("Paper white"))
                            .on_hover_text(tr!("Simulate paper white (Ctrl+Shift+W)"))
                            .changed()
                        {
                            sp_changed = true;
                        }
                        egui::ComboBox::from_id_salt("viewing_light_combo")
                            .selected_text(sp.viewing_light.label())
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for vl in ViewingLight::ALL {
                                    if ui
                                        .selectable_value(&mut sp.viewing_light, vl, vl.label())
                                        .changed()
                                    {
                                        sp_changed = true;
                                    }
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
                        sp_changed = true;
                    }
                    if sp_changed {
                        self.exec(EngineCommand::SetSoftproof(sp));
                    }
                });
            });
    }

    fn draw_left_dock(&mut self, ctx: &Context, has_left_pool: bool, has_left_pages: bool) {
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

    fn draw_bottom_dock_panel(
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

    fn draw_bottom_dock_contents(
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

    fn draw_filmstrip_contents(&mut self, ui: &mut Ui, is_horizontal: bool) {
        let panel_w = ui.available_width();
        ui.set_max_width(panel_w);

        if is_horizontal {
            ui.horizontal(|ui| {
                if ui
                    .small_button(tr!("➕ Add"))
                    .on_hover_text(
                        tr!("Choose images or folders to add to the image pool (or drag and drop them here)"),
                    )
                    .clicked()
                {
                    self.open_native_add_picker();
                }
                if ui
                    .small_button(tr!("🪄 Distribute onto sheets"))
                    .on_hover_text(
                        tr!("Automatically distributes pool images onto free slots and adds new sheets when needed"),
                    )
                    .clicked()
                {
                    self.exec(EngineCommand::AutoDistributePoolImages {
                        only_unassigned: true,
                    });
                }
                ui.checkbox(
                    &mut self.session.doc.pool_filter_unassigned_only,
                    tr!("Show unplaced only"),
                );
            });
            ui.add_space(2.0);
        } else {
            // Single "Hinzufügen" button (images and folders allowed) + "Auf Bögen verteilen"
            ui.horizontal(|ui| {
                if ui
                    .button(tr!("➕ Add"))
                    .on_hover_text(
                        tr!("Choose images or folders to add to the image pool (or drag and drop them here)"),
                    )
                    .clicked()
                {
                    self.open_native_add_picker();
                }

                if ui
                    .button(tr!("🪄 Distribute onto sheets"))
                    .on_hover_text(
                        tr!("Automatically distributes pool images onto free slots and adds new sheets when needed"),
                    )
                    .clicked()
                {
                    self.exec(EngineCommand::AutoDistributePoolImages {
                        only_unassigned: true,
                    });
                }
            });

            ui.add_space(2.0);
            ui.checkbox(
                &mut self.session.doc.pool_filter_unassigned_only,
                tr!("Show unplaced only"),
            );

            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
        }

        let images = self.session.doc.images.clone();
        let active_idx = self.session.doc.active_image_index;
        let filter_unassigned = self.session.doc.pool_filter_unassigned_only;
        let mut clicked_idx: Option<usize> = None;
        let mut pending_cmd: Option<EngineCommand> = None;
        let mut open_crop_for_idx: Option<usize> = None;

        let scroll_rect = if is_horizontal {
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

                        for (idx, img) in images.iter().enumerate() {
                            let (usage_count, usage_pages) =
                                self.session.doc.image_usage_summary(img.id);
                            if filter_unassigned && usage_count > 0 {
                                continue;
                            }
                            let is_sel = idx == active_idx;
                            let (full_row_rect, row_resp) = ui.allocate_exact_size(
                                Vec2::new(card_w, card_h),
                                Sense::click_and_drag(),
                            );
                            self.paint_and_interact_pool_item(
                                ui,
                                idx,
                                img,
                                is_sel,
                                usage_count,
                                &usage_pages,
                                full_row_rect,
                                Vec2::new(thumb_w, thumb_h),
                                row_resp,
                                &mut clicked_idx,
                                &mut pending_cmd,
                                &mut open_crop_for_idx,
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

                    for (idx, img) in images.iter().enumerate() {
                        let (usage_count, usage_pages) =
                            self.session.doc.image_usage_summary(img.id);
                        if filter_unassigned && usage_count > 0 {
                            continue;
                        }
                        let is_sel = idx == active_idx;
                        let (full_row_rect, row_resp) = ui
                            .allocate_exact_size(Vec2::new(row_w, row_h), Sense::click_and_drag());
                        self.paint_and_interact_pool_item(
                            ui,
                            idx,
                            img,
                            is_sel,
                            usage_count,
                            &usage_pages,
                            full_row_rect,
                            Vec2::new(thumb_w, thumb_h),
                            row_resp,
                            &mut clicked_idx,
                            &mut pending_cmd,
                            &mut open_crop_for_idx,
                        );

                        if idx + 1 < images.len() {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(4.0);
                        }
                    }
                })
                .inner_rect
        };

        // Visual highlight when dragging a placed slot image back over the Pool
        if let Some(DragPayload::PageSlot { .. }) = self
            .active_drag
            .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p))
        {
            let pointer_in_pool = ui.ctx().input(|i| {
                i.pointer
                    .hover_pos()
                    .or(self.last_drag_pos)
                    .is_some_and(|p| self.last_pool_rect.contains(p))
            });
            if pointer_in_pool {
                ui.painter().rect_stroke(
                    scroll_rect.shrink(2.0),
                    CornerRadius::same(4),
                    Stroke::new(2.0_f32, Color32::from_rgb(255, 165, 60)),
                    StrokeKind::Middle,
                );
            }
        }

        if let Some(idx) = clicked_idx {
            self.exec(EngineCommand::SelectActiveImage { index: idx });
            self.pool_selected = true;
            self.slot_selected = false;
        }
        if let Some(idx) = open_crop_for_idx {
            self.exec(EngineCommand::SelectActiveImage { index: idx });
            self.show_crop_modal = true;
        }
        if let Some(cmd) = pending_cmd {
            self.exec(cmd);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_and_interact_pool_item(
        &mut self,
        ui: &mut Ui,
        idx: usize,
        img: &lumaprint_doc::SourceImageEntry,
        is_sel: bool,
        usage_count: usize,
        usage_pages: &str,
        full_row_rect: Rect,
        thumb_size: Vec2,
        row_resp: egui::Response,
        clicked_idx: &mut Option<usize>,
        pending_cmd: &mut Option<EngineCommand>,
        open_crop_for_idx: &mut Option<usize>,
    ) {
        let t = self.tokens;
        let row_resp = row_resp
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text(tr!(
                "Drag onto the sheet or a slot (double-click to place, right-click for actions)"
            ));

        let bg_fill = if is_sel {
            t.accent.gamma_multiply(0.20)
        } else if row_resp.hovered() {
            t.hover.gamma_multiply(0.65)
        } else {
            Color32::TRANSPARENT
        };

        let painter = ui.painter();
        if bg_fill != Color32::TRANSPARENT {
            painter.rect_filled(full_row_rect, CornerRadius::same(4), bg_fill);
        }

        let thumb_rect = Rect::from_min_size(
            Pos2::new(full_row_rect.min.x + 3.0, full_row_rect.min.y + 3.0),
            thumb_size,
        );
        painter.rect_filled(thumb_rect, CornerRadius::same(2), t.canvas);

        if let Some(tex) = self.thumbnail_textures.get(&img.id) {
            let inner = thumb_rect.shrink(2.0);
            let iw = (img.meta.width.max(1)) as f32;
            let ih = (img.meta.height.max(1)) as f32;
            let scale = (inner.width() / iw).min(inner.height() / ih);
            let draw_size = Vec2::new(iw * scale, ih * scale);
            let draw_rect = Rect::from_center_size(inner.center(), draw_size);
            painter.image(
                tex.id(),
                draw_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        let border_stroke = if is_sel {
            Stroke::new(1.5_f32, t.accent)
        } else if usage_count > 0 {
            Stroke::new(1.2_f32, Color32::from_rgb(70, 190, 120))
        } else {
            Stroke::new(1.0_f32, t.field_border)
        };
        painter.rect_stroke(
            thumb_rect,
            CornerRadius::same(2),
            border_stroke,
            StrokeKind::Middle,
        );

        let text_x = thumb_rect.max.x + 8.0;
        let text_top = thumb_rect.min.y + 2.0;
        let short_name = truncate_combo_label(&img.display_name, 18);
        painter.text(
            Pos2::new(text_x, text_top),
            egui::Align2::LEFT_TOP,
            short_name,
            FontId::proportional(12.0),
            if is_sel { t.accent } else { t.text },
        );
        painter.text(
            Pos2::new(text_x, text_top + 16.0),
            egui::Align2::LEFT_TOP,
            tr!(
                "{width}×{height} · {bits}-bit",
                width = img.meta.width,
                height = img.meta.height,
                bits = img.meta.bit_depth_per_channel
            ),
            FontId::proportional(10.5),
            t.text_dim,
        );

        let (badge_txt, badge_col) = if usage_count == 0 {
            (String::from(tr!("○ Not placed")), t.text_faint)
        } else if usage_count == 1 {
            (
                tr!("● Placed ({pages})", pages = usage_pages),
                Color32::from_rgb(80, 210, 130),
            )
        } else {
            (
                format!("● {usage_count}× ({usage_pages})"),
                Color32::from_rgb(90, 195, 255),
            )
        };
        painter.text(
            Pos2::new(text_x, text_top + 31.0),
            egui::Align2::LEFT_TOP,
            badge_txt,
            FontId::proportional(10.5),
            badge_col,
        );

        if row_resp.clicked() {
            *clicked_idx = Some(idx);
        }
        if row_resp.double_clicked() {
            let active_page = self.session.doc.active_page_index;
            *pending_cmd = Some(EngineCommand::PlacePoolImageOnSheet {
                image_id: img.id,
                page_index: active_page,
                slot_index: None,
            });
        }
        if row_resp.drag_started() || row_resp.dragged() {
            let payload = DragPayload::PoolImage(img.id);
            self.active_drag = Some(payload);
            egui::DragAndDrop::set_payload(ui.ctx(), payload);
        }

        row_resp.context_menu(|ui| {
            let active_page = self.session.doc.active_page_index;
            let active_slot = self.session.doc.active_slot_index;
            if ui
                .button(tr!(
                    "📥 Put on sheet {page} · slot {slot}",
                    page = active_page + 1,
                    slot = active_slot + 1
                ))
                .clicked()
            {
                *pending_cmd = Some(EngineCommand::AssignImageToPageSlot {
                    page_index: active_page,
                    slot_index: active_slot,
                    image_id: Some(img.id),
                });
                ui.close_menu();
            }
            if ui.button(tr!("📄 Put on a new sheet")).clicked() {
                *pending_cmd = Some(EngineCommand::AddPage {
                    initial_image_id: Some(img.id),
                });
                ui.close_menu();
            }
            ui.separator();
            if ui.button(tr!("✂ Crop image…")).clicked() {
                *open_crop_for_idx = Some(idx);
                ui.close_menu();
            }
            if ui.button(tr!("↻ Rotate 90° right")).clicked() {
                self.rotate_image_by(img.id, 90);
                ui.close_menu();
            }
            if ui.button(tr!("↔ Flip horizontally")).clicked() {
                self.toggle_flip_horizontal(img.id);
                ui.close_menu();
            }
            if ui.button(tr!("↕ Flip vertically")).clicked() {
                self.toggle_flip_vertical(img.id);
                ui.close_menu();
            }
            ui.separator();
            if ui.button(tr!("🗑 Remove from image pool")).clicked() {
                *pending_cmd = Some(EngineCommand::RemoveImage { image_id: img.id });
                ui.close_menu();
            }
        });
    }

    fn draw_central_canvas(&mut self, ctx: &Context) {
        let backdrop_rgb = self.session.doc.canvas_backdrop.rgb8();
        let panel_frame = egui::Frame::new()
            .fill(Color32::from_rgb(
                backdrop_rgb.r,
                backdrop_rgb.g,
                backdrop_rgb.b,
            ))
            .inner_margin(egui::Margin::ZERO)
            .stroke(Stroke::NONE);

        let page_pos = self.session.doc.page_list_position;
        let pool_pos = self.session.doc.filmstrip_position;
        let in_canvas_pages = page_pos == PageListPosition::BottomInCanvas;
        let in_canvas_pool =
            pool_pos == FilmstripPosition::Bottom && page_pos != PageListPosition::BottomFullWidth;

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                // 1. Optional Bottom Dock inside the Bogen Workspace (separated from the Bogen above by a 1px line, without box)
                if in_canvas_pages || in_canvas_pool {
                    self.draw_bottom_dock_panel(ctx, Some(ui), in_canvas_pages, in_canvas_pool);
                }

                // 2. Top Icon Action Strip above the Sheet (only icons without text, larger, no button frames)
                egui::TopBottomPanel::top("canvas_top_icon_action_strip")
                    .resizable(false)
                    .exact_height(42.0)
                    .show_separator_line(false)
                    .frame(
                        egui::Frame::new()
                            .fill(Color32::from_black_alpha(55))
                            .inner_margin(egui::Margin::symmetric(16, 5))
                            .stroke(Stroke::NONE),
                    )
                    .show_inside(ui, |ui| {
                        self.draw_canvas_top_icon_strip(ui);
                    });

                // 3. Main Canvas Area (Single-Page Detail or All-Pages Light-Table Overview)
                let canvas_resp = egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show_inside(ui, |ui| match self.session.doc.canvas_view_mode {
                        CanvasViewMode::SinglePage => self.draw_single_page_canvas(ui),
                        CanvasViewMode::AllPagesOverview => self.draw_all_pages_overview_canvas(ui),
                    });
                self.last_canvas_rect = canvas_resp.response.rect;

                // Handle Ctrl + Mouse Wheel over the Bogen / Canvas to zoom the sheet
                let pointer_in_canvas = ctx.input(|i| {
                    i.pointer
                        .hover_pos()
                        .or(self.last_drag_pos)
                        .is_some_and(|p| self.last_canvas_rect.contains(p))
                });
                if pointer_in_canvas {
                    ctx.input(|i| {
                        let z_delta = i.zoom_delta();
                        if (z_delta - 1.0).abs() > 0.001 {
                            self.zoom = (self.zoom * z_delta).clamp(0.4, 2.5);
                        } else if (i.modifiers.ctrl || i.modifiers.command) && !i.modifiers.shift {
                            let sy = if i.raw_scroll_delta.y.abs() > 0.01 {
                                i.raw_scroll_delta.y
                            } else {
                                i.smooth_scroll_delta.y
                            };
                            if sy.abs() > 0.01 {
                                let factor = if sy > 0.0 { 1.12 } else { 1.0 / 1.12 };
                                self.zoom = (self.zoom * factor).clamp(0.4, 2.5);
                            }
                        }
                    });
                }
            });
    }

    fn draw_canvas_top_icon_strip(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let active_page = self.session.doc.active_page_index;
        let active_slot = self.session.doc.active_slot_index;

        // Target the image in the active slot only when a slot is currently selected
        let target_slot_and_img: Option<(usize, u64)> = if self.slot_selected {
            self.session
                .doc
                .slot_assignments
                .get(active_slot)
                .copied()
                .flatten()
                .map(|id| (active_slot, id))
        } else {
            None
        };

        let active_crop = target_slot_and_img
            .and_then(|(_, id)| self.session.doc.images.iter().find(|i| i.id == id))
            .map(|i| i.crop);
        let enabled = target_slot_and_img.is_some();

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;

            let is_fit =
                active_crop.is_some_and(|c| !c.fill_slot && (c.slot_zoom - 1.0).abs() < 0.01);
            let is_fill = active_crop.is_some_and(|c| c.fill_slot);
            let is_flip_h = active_crop.is_some_and(|c| c.flip_horizontal);
            let is_flip_v = active_crop.is_some_and(|c| c.flip_vertical);

            if draw_frameless_canvas_icon(ui, &t, CanvasActionIcon::FitSlot, enabled, is_fit)
                .on_hover_text(tr!("Fit image (entire image visible in the slot, default)"))
                .clicked()
            {
                if let Some((_, img_id)) = target_slot_and_img {
                    self.set_image_fit_mode(img_id, false);
                }
            }

            if draw_frameless_canvas_icon(ui, &t, CanvasActionIcon::FillSlot, enabled, is_fill)
                .on_hover_text(tr!("Fill area (fill the slot completely)"))
                .clicked()
            {
                if let Some((_, img_id)) = target_slot_and_img {
                    self.set_image_fit_mode(img_id, true);
                }
            }

            ui.separator();

            if draw_frameless_canvas_icon(ui, &t, CanvasActionIcon::Crop, enabled, false)
                .on_hover_text(tr!("Crop image…"))
                .clicked()
            {
                if let Some((_, img_id)) = target_slot_and_img {
                    if let Some(idx) = self.session.doc.images.iter().position(|i| i.id == img_id) {
                        self.exec(EngineCommand::SelectActiveImage { index: idx });
                    }
                    self.show_crop_modal = true;
                }
            }

            if draw_frameless_canvas_icon(ui, &t, CanvasActionIcon::RotateLeft, enabled, false)
                .on_hover_text(tr!("Rotate 90° left (-90°)"))
                .clicked()
            {
                if let Some((_, img_id)) = target_slot_and_img {
                    self.rotate_image_by(img_id, -90);
                }
            }

            if draw_frameless_canvas_icon(ui, &t, CanvasActionIcon::RotateRight, enabled, false)
                .on_hover_text(tr!("Rotate 90° right (+90°)"))
                .clicked()
            {
                if let Some((_, img_id)) = target_slot_and_img {
                    self.rotate_image_by(img_id, 90);
                }
            }

            if draw_frameless_canvas_icon(
                ui,
                &t,
                CanvasActionIcon::FlipHorizontal,
                enabled,
                is_flip_h,
            )
            .on_hover_text(tr!("Flip horizontally"))
            .clicked()
            {
                if let Some((_, img_id)) = target_slot_and_img {
                    self.toggle_flip_horizontal(img_id);
                }
            }

            if draw_frameless_canvas_icon(
                ui,
                &t,
                CanvasActionIcon::FlipVertical,
                enabled,
                is_flip_v,
            )
            .on_hover_text(tr!("Flip vertically"))
            .clicked()
            {
                if let Some((_, img_id)) = target_slot_and_img {
                    self.toggle_flip_vertical(img_id);
                }
            }

            ui.separator();

            if draw_frameless_canvas_icon(ui, &t, CanvasActionIcon::RemoveFromSlot, enabled, false)
                .on_hover_text(tr!("Remove image from this slot (stays in the pool)"))
                .clicked()
            {
                if let Some((slot_idx, _)) = target_slot_and_img {
                    self.exec(EngineCommand::AssignImageToPageSlot {
                        page_index: active_page,
                        slot_index: slot_idx,
                        image_id: None,
                    });
                }
            }

            // Right side: display any active layout warning (e.g. low PPI) subtly without needing a footer
            if let Some((first_warn, is_error)) = self.cached_solved.as_ref().and_then(|s| {
                // The only blocking layout error: a gallery wrap that does not fit the paper
                // (checked on the state, not on the warning text).
                let is_error = match &self.session.doc.layout {
                    LayoutMode::GalleryWrap(gw) => {
                        let req = gw.required_paper_size_mm();
                        s.paper_size_mm.width_mm + 0.1 < req.width_mm
                            || s.paper_size_mm.height_mm + 0.1 < req.height_mm
                    }
                    _ => false,
                };
                s.warnings.first().cloned().map(|w| (w, is_error))
            }) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let col = if is_error {
                        Color32::from_rgb(255, 95, 95)
                    } else {
                        Color32::from_rgb(255, 200, 80)
                    };
                    ui.label(RichText::new(format!("⚠ {first_warn}")).small().color(col));
                });
            }
        });
    }

    fn draw_single_page_canvas(&mut self, ui: &mut Ui) {
        let active_page = self.session.doc.active_page_index;

        let avail = ui.available_rect_before_wrap();
        let Some(solved) = self.cached_solved.clone() else {
            return;
        };
        let pw_mm = solved.paper_size_mm.width_mm.max(10.0) as f32;
        let ph_mm = solved.paper_size_mm.height_mm.max(10.0) as f32;

        let margin_px = 34.0;
        let max_w = (avail.width() - margin_px * 2.0).max(80.0);
        let max_h = (avail.height() - margin_px * 2.0).max(80.0);
        let base_scale = (max_w / pw_mm).min(max_h / ph_mm);
        let scale = base_scale * self.zoom;

        let sheet_w = pw_mm * scale;
        let sheet_h = ph_mm * scale;
        let sheet_rect = Rect::from_center_size(avail.center(), Vec2::new(sheet_w, sheet_h));

        // Background click on the Bogen / Canvas (outside any occupied image) deselects the current image
        let bg_resp = ui.interact(
            avail,
            egui::Id::new("single_page_canvas_bg_click"),
            Sense::click(),
        );

        {
            let painter = ui.painter();
            let shadow_rect = sheet_rect.translate(Vec2::new(5.0, 6.0));
            painter.rect_filled(
                shadow_rect,
                CornerRadius::ZERO,
                Color32::from_black_alpha(110),
            );

            if let Some(tex) = &self.page_texture {
                painter.image(
                    tex.id(),
                    sheet_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.rect_filled(sheet_rect, CornerRadius::ZERO, Color32::WHITE);
            }

            self.draw_sheet_rulers(painter, sheet_rect, pw_mm, ph_mm, scale);

            if let Some(gw) = &solved.gallery_wrap {
                let front_r = mm_rect_to_screen(gw.front_canvas_rect_mm, sheet_rect.min, scale);
                let side_r = mm_rect_to_screen(gw.side_fold_rect_mm, sheet_rect.min, scale);
                painter.rect_stroke(
                    front_r,
                    CornerRadius::ZERO,
                    Stroke::new(1.5_f32, Color32::from_rgb(0, 165, 255)),
                    StrokeKind::Middle,
                );
                painter.rect_stroke(
                    side_r,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, Color32::from_rgb(255, 160, 0)),
                    StrokeKind::Middle,
                );
            }
        }

        // Draw & interact with all page slots (empty drop zones + occupied image slots)
        self.draw_interactive_sheet_slots(ui, active_page, &solved, sheet_rect, scale);

        if bg_resp.clicked() {
            let click_pos = bg_resp.interact_pointer_pos().or(self.last_drag_pos);
            let hit_occupied = click_pos.is_some_and(|p| {
                solved.slots.iter().any(|slot| {
                    slot.assigned_image_id.is_some()
                        && mm_rect_to_screen(slot.image_draw_rect_mm, sheet_rect.min, scale)
                            .expand(14.0)
                            .contains(p)
                })
            });
            if !hit_occupied {
                self.slot_selected = false;
            }
        }

        // Draw Test-Strip overlay rectangle if enabled
        if self.session.doc.test_strip.enabled {
            let [nx, ny, nw, nh] = self.session.doc.test_strip.norm_rect;
            let ts_rect = Rect::from_min_size(
                Pos2::new(
                    sheet_rect.min.x + (nx as f32) * sheet_rect.width(),
                    sheet_rect.min.y + (ny as f32) * sheet_rect.height(),
                ),
                Vec2::new(
                    (nw as f32) * sheet_rect.width(),
                    (nh as f32) * sheet_rect.height(),
                ),
            );
            let painter = ui.painter();
            painter.rect_stroke(
                ts_rect,
                CornerRadius::ZERO,
                Stroke::new(2.0_f32, Color32::from_rgb(50, 230, 110)),
                StrokeKind::Middle,
            );
            painter.text(
                ts_rect.left_top() + Vec2::new(4.0, 2.0),
                egui::Align2::LEFT_TOP,
                tr!("1:1 TEST STRIP"),
                FontId::proportional(11.0),
                Color32::from_rgb(50, 230, 110),
            );
        }
    }

    fn draw_all_pages_overview_canvas(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let total_pages = self.session.doc.page_count();
        let active_page = self.session.doc.active_page_index;

        egui::ScrollArea::vertical()
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(12.0);
                let avail_w = (ui.available_width() - 24.0).max(260.0);
                let target_col_w = (320.0 * self.zoom).clamp(180.0, 680.0);
                let cols = ((avail_w / target_col_w).floor() as usize).clamp(1, 5);
                let card_w = ((avail_w - ((cols.saturating_sub(1)) as f32) * 18.0) / (cols as f32))
                    .clamp(160.0, 720.0);
                let card_h = (card_w * 0.82).round();

                let mut page_idx = 0;
                while page_idx <= total_pages {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.spacing_mut().item_spacing.x = 18.0;
                        for _col in 0..cols {
                            if page_idx > total_pages {
                                break;
                            }
                            if page_idx == total_pages {
                                // "+ Neuer Bogen" card at the end of the grid
                                let (card_rect, card_resp) = ui
                                    .allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                self.last_nav_add_rect = Some(card_rect);
                                let p = ui.painter();
                                p.rect_filled(
                                    card_rect,
                                    CornerRadius::same(6),
                                    t.dock.gamma_multiply(0.55),
                                );
                                draw_dashed_rect(
                                    p,
                                    card_rect.shrink(6.0),
                                    Stroke::new(1.5_f32, t.field_border),
                                    8.0,
                                    5.0,
                                );
                                p.text(
                                    card_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    tr!("+ New sheet\n(click or drag an image here)"),
                                    FontId::proportional(13.0),
                                    t.text_dim,
                                );
                                if card_resp.clicked() {
                                    self.exec(EngineCommand::AddPage {
                                        initial_image_id: None,
                                    });
                                }
                            } else {
                                let pi = page_idx;
                                let is_active_page = pi == active_page;
                                let (card_rect, card_resp) = ui
                                    .allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                                {
                                    let p = ui.painter();
                                    p.rect_filled(
                                        card_rect,
                                        CornerRadius::same(6),
                                        t.dock.gamma_multiply(0.82),
                                    );
                                    let stroke = if is_active_page {
                                        Stroke::new(2.0_f32, t.accent)
                                    } else {
                                        Stroke::new(1.0_f32, t.separator)
                                    };
                                    p.rect_stroke(
                                        card_rect,
                                        CornerRadius::same(6),
                                        stroke,
                                        StrokeKind::Middle,
                                    );

                                    // Header label inside overview card
                                    let layout_lbl = self.session.doc.page_layout(pi).kind_label();
                                    p.text(
                                        card_rect.left_top() + Vec2::new(10.0, 6.0),
                                        egui::Align2::LEFT_TOP,
                                        tr!(
                                            "Sheet {page} · {layout}",
                                            page = pi + 1,
                                            layout = layout_lbl
                                        ),
                                        FontId::proportional(12.5),
                                        if is_active_page { t.accent } else { t.text },
                                    );
                                }

                                if let Some(solved) = self.cached_all_solved.get(pi).cloned() {
                                    let inner_area = Rect::from_min_max(
                                        Pos2::new(card_rect.min.x + 12.0, card_rect.min.y + 28.0),
                                        Pos2::new(card_rect.max.x - 12.0, card_rect.max.y - 10.0),
                                    );
                                    let pw_mm = solved.paper_size_mm.width_mm.max(10.0) as f32;
                                    let ph_mm = solved.paper_size_mm.height_mm.max(10.0) as f32;
                                    let scale = (inner_area.width() / pw_mm)
                                        .min(inner_area.height() / ph_mm);
                                    let sheet_rect = Rect::from_center_size(
                                        inner_area.center(),
                                        Vec2::new(pw_mm * scale, ph_mm * scale),
                                    );
                                    if let Some(tex) = self.page_thumb_textures.get(&pi) {
                                        ui.painter().image(
                                            tex.id(),
                                            sheet_rect,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    } else {
                                        ui.painter().rect_filled(
                                            sheet_rect,
                                            CornerRadius::ZERO,
                                            Color32::WHITE,
                                        );
                                    }
                                    self.draw_interactive_sheet_slots(
                                        ui, pi, &solved, sheet_rect, scale,
                                    );
                                }

                                if card_resp.clicked() {
                                    self.exec(EngineCommand::SelectPage { page_index: pi });
                                    self.slot_selected = false;
                                }
                                if card_resp.double_clicked() {
                                    self.exec(EngineCommand::SelectPage { page_index: pi });
                                    self.exec(EngineCommand::SetCanvasViewMode(
                                        CanvasViewMode::SinglePage,
                                    ));
                                }
                                self.attach_page_context_menu(&card_resp, pi, total_pages);
                            }
                            page_idx += 1;
                        }
                    });
                    ui.add_space(16.0);
                }
            });
    }

    fn draw_interactive_sheet_slots(
        &mut self,
        ui: &mut Ui,
        page_index: usize,
        solved: &SolvedPageLayout,
        sheet_rect: Rect,
        scale: f32,
    ) {
        let is_active_page = page_index == self.session.doc.active_page_index;
        let active_slot = self.session.doc.active_slot_index;
        let show_guides = self.session.doc.show_slot_guides;
        let mut pending_cmd: Option<EngineCommand> = None;
        let mut open_crop_for_id: Option<u64> = None;

        for slot in &solved.slots {
            let slot_r = mm_rect_to_screen(slot.slot_rect_mm, sheet_rect.min, scale);
            let img_r = mm_rect_to_screen(slot.image_draw_rect_mm, sheet_rect.min, scale);
            let is_active_slot = is_active_page && slot.slot_index == active_slot;
            self.last_slot_screen_rects
                .push((page_index, slot.slot_index, slot_r));

            // Draw dashed light-gray slot boundary lines on the paper when show_slot_guides is active
            if show_guides {
                let guide_col =
                    if is_active_slot && self.slot_selected && slot.assigned_image_id.is_none() {
                        Color32::from_rgb(0, 130, 230)
                    } else {
                        Color32::from_rgb(180, 185, 192)
                    };
                // The guide lies under the photo: edges covered by the image are left out.
                draw_frame_guide(
                    ui.painter(),
                    slot_r.shrink(1.0),
                    slot.assigned_image_id.map(|_| img_r),
                    Stroke::new(1.1_f32, guide_col),
                    6.0,
                    4.0,
                );
            }

            // Draw crisp corner cut marks around the slot / image rectangle when enabled
            if slot.cut_marks {
                let mark_r = if slot.assigned_image_id.is_some() {
                    img_r
                } else {
                    slot_r
                };
                draw_screen_cut_marks(
                    ui.painter(),
                    mark_r,
                    scale,
                    Stroke::new(1.1_f32, Color32::from_rgb(55, 60, 68)),
                );
            }

            // Draw slot caption text beneath the image rectangle when enabled
            if let Some(caption) = &slot.caption_text {
                let cap_y = (img_r.max.y + 1.5 * scale).min(slot_r.max.y - 4.0);
                let font_px = (2.5 * scale).clamp(8.5, 13.0);
                ui.painter().text(
                    Pos2::new(slot_r.center().x, cap_y),
                    egui::Align2::CENTER_TOP,
                    caption,
                    FontId::proportional(font_px),
                    Color32::from_rgb(50, 54, 62),
                );
            }

            if let Some(img_id) = slot.assigned_image_id {
                // Resize handles are active in Standard layout (all CenteringModes) and on the active slot in Sammel (FreeComposer) layout
                let (std_can_resize, std_can_move) = match self.session.doc.page_layout(page_index)
                {
                    LayoutMode::Standard(std_spec) => {
                        let can_resize = !(self.session.doc.printer.borderless
                            && std_spec.fit_to_scale)
                            && self.session.doc.canvas_view_mode == CanvasViewMode::SinglePage;
                        let can_move = can_resize && std_spec.centering != CenteringMode::Center;
                        (can_resize, can_move)
                    }
                    LayoutMode::FreeComposer(_) => {
                        let can_resize = self.session.doc.canvas_view_mode
                            == CanvasViewMode::SinglePage
                            && is_active_slot
                            && self.slot_selected;
                        (can_resize, false)
                    }
                    _ => (false, false),
                };

                let can_shift_crop = self.session.doc.canvas_view_mode
                    == CanvasViewMode::SinglePage
                    && matches!(
                        self.session.doc.page_layout(page_index),
                        LayoutMode::Standard(_)
                            | LayoutMode::Template(_)
                            | LayoutMode::FreeComposer(_)
                    );
                let shift_held = ui.ctx().input(|i| i.modifiers.shift);
                let shift_crop_active_here = self
                    .active_shift_crop_drag
                    .is_some_and(|d| d.page_index == page_index && d.slot_index == slot.slot_index);

                let interact_r = if std_can_resize || can_shift_crop {
                    img_r.expand(14.0)
                } else {
                    img_r
                };
                let resp = ui.interact(
                    interact_r,
                    egui::Id::new(("sheet_slot_interact", page_index, slot.slot_index)),
                    Sense::click_and_drag(),
                );
                if resp.clicked() {
                    if !is_active_page {
                        pending_cmd = Some(EngineCommand::SelectPage { page_index });
                    }
                    self.session.doc.active_slot_index = slot.slot_index;
                    self.slot_selected = true;
                }
                if resp.double_clicked() {
                    self.slot_selected = true;
                    open_crop_for_id = Some(img_id);
                }

                // Draw selection frame (+ 8 resize/crop handles in Standard, Sammel, or when holding Shift for crop)
                let show_handles =
                    std_can_resize || (shift_held && can_shift_crop) || shift_crop_active_here;
                if is_active_slot && self.slot_selected {
                    draw_selection_frame(ui.painter(), img_r);
                    if show_handles {
                        let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());
                        draw_resize_handles(ui.painter(), img_r, hover_pos);
                    }
                }

                // Shift + Mouse Wheel over occupied slot -> zoom image inside slot (`slot_zoom`)
                let pointer_over_slot = ui.ctx().input(|i| {
                    i.pointer
                        .hover_pos()
                        .or(self.last_drag_pos)
                        .is_some_and(|p| slot_r.contains(p))
                });
                if pointer_over_slot {
                    let shift_scroll = ui.ctx().input(|i| {
                        if i.modifiers.shift && !i.modifiers.ctrl && !i.modifiers.command {
                            if i.raw_scroll_delta.y.abs() > 0.01 {
                                i.raw_scroll_delta.y
                            } else if i.smooth_scroll_delta.y.abs() > 0.01 {
                                i.smooth_scroll_delta.y
                            } else {
                                i.raw_scroll_delta.x
                            }
                        } else {
                            0.0
                        }
                    });
                    if shift_scroll.abs() > 0.01 {
                        if let Some(img) = self.session.doc.images.iter().find(|i| i.id == img_id) {
                            let mut crop = img.crop;
                            let (zoom, (pan_x, pan_y)) = frame_zoom_after_wheel(
                                crop.slot_zoom,
                                (crop.pan_x, crop.pan_y),
                                crop.fill_slot,
                                f64::from(shift_scroll),
                            );
                            crop.slot_zoom = zoom;
                            crop.pan_x = pan_x;
                            crop.pan_y = pan_y;
                            self.slot_selected = true;
                            pending_cmd = Some(EngineCommand::SetImageCrop {
                                image_id: img_id,
                                crop,
                            });
                        }
                    }
                }

                // Hover cursor for resize handles (normal or Shift-crop) and Move
                if (std_can_resize && !shift_held)
                    || (shift_held && can_shift_crop)
                    || shift_crop_active_here
                {
                    let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());
                    let active_or_hover_kind = if let Some(drag) = self.active_shift_crop_drag
                        && drag.page_index == page_index
                        && drag.slot_index == slot.slot_index
                    {
                        Some(drag.kind)
                    } else if let Some(drag) = self.active_std_drag {
                        (drag.slot_index == slot.slot_index).then_some(drag.kind)
                    } else if let Some(hpos) = hover_pos
                        && interact_r.contains(hpos)
                    {
                        hit_test_resize_handles(img_r, hpos).or_else(|| {
                            if !shift_held && std_can_move && img_r.contains(hpos) {
                                Some(FreeSlotDragKind::Move)
                            } else {
                                None
                            }
                        })
                    } else {
                        None
                    };
                    if let Some(kind) = active_or_hover_kind {
                        let icon = match kind {
                            FreeSlotDragKind::Move => {
                                if self.active_std_drag.is_some() {
                                    egui::CursorIcon::Grabbing
                                } else {
                                    egui::CursorIcon::Grab
                                }
                            }
                            FreeSlotDragKind::ResizeN | FreeSlotDragKind::ResizeS => {
                                egui::CursorIcon::ResizeVertical
                            }
                            FreeSlotDragKind::ResizeE | FreeSlotDragKind::ResizeW => {
                                egui::CursorIcon::ResizeHorizontal
                            }
                            FreeSlotDragKind::ResizeNW | FreeSlotDragKind::ResizeSE => {
                                egui::CursorIcon::ResizeNwSe
                            }
                            FreeSlotDragKind::ResizeNE | FreeSlotDragKind::ResizeSW => {
                                egui::CursorIcon::ResizeNeSw
                            }
                        };
                        ui.ctx().set_cursor_icon(icon);
                    }
                }

                if resp.drag_started() || resp.dragged() {
                    self.session.doc.active_slot_index = slot.slot_index;
                    self.slot_selected = true;

                    // Start Shift-crop drag when grabbing one of the 8 resize handles while holding Shift
                    if resp.drag_started()
                        && shift_held
                        && can_shift_crop
                        && scale > 0.01
                        && self.active_shift_crop_drag.is_none()
                    {
                        let origin = ui
                            .ctx()
                            .input(|i| i.pointer.press_origin())
                            .or_else(|| resp.interact_pointer_pos());
                        if let Some(orig) = origin
                            && let Some(kind) = hit_test_resize_handles(img_r, orig)
                            && let Some(img) =
                                self.session.doc.images.iter().find(|i| i.id == img_id)
                        {
                            let start_mm = (
                                f64::from((orig.x - sheet_rect.min.x) / scale),
                                f64::from((orig.y - sheet_rect.min.y) / scale),
                            );
                            self.active_shift_crop_drag = Some(ShiftCropDragState {
                                page_index,
                                slot_index: slot.slot_index,
                                image_id: img_id,
                                kind,
                                start_pointer_mm: start_mm,
                                initial_rect_mm: slot.image_draw_rect_mm,
                                initial_crop: img.crop,
                                rotated_90: slot.rotated_90,
                            });
                        }
                    }

                    if let Some(drag) = self.active_shift_crop_drag
                        && drag.page_index == page_index
                        && drag.slot_index == slot.slot_index
                    {
                        if resp.dragged()
                            && scale > 0.01
                            && let Some(cur_pos) = resp.interact_pointer_pos()
                        {
                            let cur_x_mm = f64::from((cur_pos.x - sheet_rect.min.x) / scale);
                            let cur_y_mm = f64::from((cur_pos.y - sheet_rect.min.y) / scale);
                            let dx = cur_x_mm - drag.start_pointer_mm.0;
                            let dy = cur_y_mm - drag.start_pointer_mm.1;
                            let pw = solved.paper_size_mm.width_mm;
                            let ph = solved.paper_size_mm.height_mm;

                            let (next_crop, next_rect) = compute_shift_crop_drag(
                                drag.initial_rect_mm,
                                drag.initial_crop,
                                drag.rotated_90,
                                drag.kind,
                                dx,
                                dy,
                                pw,
                                ph,
                            );

                            if !is_active_page {
                                self.exec(EngineCommand::SelectPage { page_index });
                            }
                            self.exec(EngineCommand::SetImageCrop {
                                image_id: drag.image_id,
                                crop: next_crop,
                            });

                            match self.session.doc.page_layout(page_index).clone() {
                                LayoutMode::Standard(mut std_spec) => {
                                    std_spec.manual_rect_mm = next_rect;
                                    std_spec.margins_mm.left_mm = next_rect.x_mm;
                                    std_spec.margins_mm.top_mm = next_rect.y_mm;
                                    std_spec.margins_mm.right_mm =
                                        (pw - next_rect.right_mm()).max(0.0);
                                    std_spec.margins_mm.bottom_mm =
                                        (ph - next_rect.bottom_mm()).max(0.0);
                                    pending_cmd = Some(EngineCommand::SetLayoutMode(
                                        LayoutMode::Standard(std_spec),
                                    ));
                                }
                                LayoutMode::FreeComposer(_) => {
                                    let new_size = if drag.rotated_90 {
                                        SizeMm {
                                            width_mm: next_rect.height_mm,
                                            height_mm: next_rect.width_mm,
                                        }
                                    } else {
                                        SizeMm {
                                            width_mm: next_rect.width_mm,
                                            height_mm: next_rect.height_mm,
                                        }
                                    };
                                    pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                        page_index,
                                        slot_index: Some(slot.slot_index),
                                        size_mm: new_size,
                                        orient_to_image: false,
                                    });
                                }
                                _ => {}
                            }
                        }
                    } else if shift_held {
                        let delta = resp.drag_delta();
                        let overflows = (
                            slot.uv_rect[2] < 0.999 && img_r.width() > 4.0,
                            slot.uv_rect[3] < 0.999 && img_r.height() > 4.0,
                        );
                        if delta.length_sq() > 0.01 && (overflows.0 || overflows.1) {
                            if let Some(img) =
                                self.session.doc.images.iter().find(|i| i.id == img_id)
                            {
                                let mut crop = img.crop;
                                let (pan_x, pan_y) = frame_pan_after_drag(
                                    (crop.pan_x, crop.pan_y),
                                    (
                                        f64::from(delta.x / img_r.width().max(4.0)),
                                        f64::from(delta.y / img_r.height().max(4.0)),
                                    ),
                                    crop.slot_zoom,
                                    overflows,
                                );
                                crop.pan_x = pan_x;
                                crop.pan_y = pan_y;
                                pending_cmd = Some(EngineCommand::SetImageCrop {
                                    image_id: img_id,
                                    crop,
                                });
                            }
                        }
                    } else if std_can_resize && scale > 0.01 {
                        if resp.drag_started() || self.active_std_drag.is_none() {
                            let origin = ui
                                .ctx()
                                .input(|i| i.pointer.press_origin())
                                .or_else(|| resp.interact_pointer_pos());
                            if let Some(orig) = origin {
                                let maybe_kind = hit_test_resize_handles(img_r, orig)
                                    .or(std_can_move.then_some(FreeSlotDragKind::Move));
                                if let Some(kind) = maybe_kind {
                                    let start_mm = (
                                        f64::from((orig.x - sheet_rect.min.x) / scale),
                                        f64::from((orig.y - sheet_rect.min.y) / scale),
                                    );
                                    self.active_std_drag = Some(FreeSlotDragState {
                                        slot_index: slot.slot_index,
                                        kind,
                                        start_pointer_mm: start_mm,
                                        initial_rect_mm: slot.image_draw_rect_mm,
                                    });
                                }
                            }
                        }

                        if let Some(drag) = self.active_std_drag
                            && drag.slot_index == slot.slot_index
                        {
                            if resp.dragged()
                                && let Some(cur_pos) = resp.interact_pointer_pos()
                            {
                                let cur_x_mm = f64::from((cur_pos.x - sheet_rect.min.x) / scale);
                                let cur_y_mm = f64::from((cur_pos.y - sheet_rect.min.y) / scale);
                                let dx = cur_x_mm - drag.start_pointer_mm.0;
                                let dy = cur_y_mm - drag.start_pointer_mm.1;
                                let pw = solved.paper_size_mm.width_mm;
                                let ph = solved.paper_size_mm.height_mm;

                                match self.session.doc.page_layout(page_index).clone() {
                                    LayoutMode::Standard(mut std_spec) => {
                                        let next = compute_std_free_drag_rect(
                                            drag.initial_rect_mm,
                                            drag.kind,
                                            dx,
                                            dy,
                                            pw,
                                            ph,
                                            std_spec.keep_aspect_ratio
                                                && std_spec.criterion != SizingCriterion::Frame,
                                            std_spec.centering,
                                        );

                                        std_spec.manual_rect_mm = next;
                                        std_spec.margins_mm.left_mm = next.x_mm;
                                        std_spec.margins_mm.top_mm = next.y_mm;
                                        std_spec.margins_mm.right_mm =
                                            (pw - next.right_mm()).max(0.0);
                                        std_spec.margins_mm.bottom_mm =
                                            (ph - next.bottom_mm()).max(0.0);

                                        if !is_active_page {
                                            self.exec(EngineCommand::SelectPage { page_index });
                                        }
                                        pending_cmd = Some(EngineCommand::SetLayoutMode(
                                            LayoutMode::Standard(std_spec),
                                        ));
                                    }
                                    LayoutMode::FreeComposer(comp) => {
                                        let next = compute_std_free_drag_rect(
                                            drag.initial_rect_mm,
                                            drag.kind,
                                            dx,
                                            dy,
                                            pw,
                                            ph,
                                            comp.keep_aspect_ratio,
                                            CenteringMode::None,
                                        );
                                        let new_size = if slot.rotated_90 {
                                            SizeMm {
                                                width_mm: next.height_mm,
                                                height_mm: next.width_mm,
                                            }
                                        } else {
                                            SizeMm {
                                                width_mm: next.width_mm,
                                                height_mm: next.height_mm,
                                            }
                                        };
                                        if !is_active_page {
                                            self.exec(EngineCommand::SelectPage { page_index });
                                        }
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: new_size,
                                            orient_to_image: false,
                                        });
                                    }
                                    _ => {}
                                }
                            }
                        } else {
                            // Interior drag in Sammel mode -> allow slot swapping or dragging back to pool
                            let payload = DragPayload::PageSlot {
                                page_index,
                                slot_index: slot.slot_index,
                                image_id: img_id,
                            };
                            self.active_drag = Some(payload);
                            egui::DragAndDrop::set_payload(ui.ctx(), payload);
                        }
                    } else {
                        let payload = DragPayload::PageSlot {
                            page_index,
                            slot_index: slot.slot_index,
                            image_id: img_id,
                        };
                        self.active_drag = Some(payload);
                        egui::DragAndDrop::set_payload(ui.ctx(), payload);
                    }
                }
                if resp.drag_stopped() {
                    self.active_std_drag = None;
                    self.active_shift_crop_drag = None;
                }

                resp.context_menu(|ui| {
                    self.session.doc.active_slot_index = slot.slot_index;
                    self.slot_selected = true;

                    let page_layout_clone = self.session.doc.page_layout(page_index).clone();
                    let is_sammel = matches!(page_layout_clone, LayoutMode::FreeComposer(_));
                    let is_std = matches!(page_layout_clone, LayoutMode::Standard(_));

                    if is_sammel || is_std {
                        let img_entry_opt = self
                            .session
                            .doc
                            .images
                            .iter()
                            .find(|i| i.id == img_id)
                            .cloned();
                        let mut cur_size = match &page_layout_clone {
                            LayoutMode::FreeComposer(comp) => img_entry_opt
                                .as_ref()
                                .map(|img| comp.effective_slot_size_mm(slot.slot_index, img))
                                .unwrap_or(SizeMm {
                                    width_mm: slot.slot_rect_mm.width_mm,
                                    height_mm: slot.slot_rect_mm.height_mm,
                                }),
                            _ => SizeMm {
                                width_mm: slot.image_draw_rect_mm.width_mm,
                                height_mm: slot.image_draw_rect_mm.height_mm,
                            },
                        };
                        let img_aspect = img_entry_opt
                            .as_ref()
                            .map(effective_cropped_aspect)
                            .unwrap_or(1.5)
                            .max(0.05);
                        let keep_aspect = match &page_layout_clone {
                            LayoutMode::FreeComposer(comp) => comp.keep_aspect_ratio,
                            LayoutMode::Standard(s) => s.keep_aspect_ratio,
                            _ => true,
                        };

                        ui.menu_button(
                            tr!(
                                "📏 Image size ({width} × {height} mm)…",
                                width = format!("{:.0}", cur_size.width_mm),
                                height = format!("{:.0}", cur_size.height_mm)
                            ),
                            |ui| {
                                ui.set_min_width(230.0);
                                ui.label(
                                    RichText::new(tr!("Custom size (width × height):"))
                                        .small()
                                        .color(self.tokens.text_dim),
                                );
                                ui.horizontal(|ui| {
                                    let unit = self.session.doc.display_unit;
                                    let w_changed = add_length_drag(
                                        ui,
                                        &mut cur_size.width_mm,
                                        10.0..=800.0,
                                        0.5,
                                        "",
                                        unit,
                                    )
                                    .changed();
                                    ui.label("×");
                                    let h_changed = add_length_drag(
                                        ui,
                                        &mut cur_size.height_mm,
                                        10.0..=800.0,
                                        0.5,
                                        "",
                                        unit,
                                    )
                                    .changed();
                                    if ui
                                        .button("⇄")
                                        .on_hover_text(tr!(
                                            "Swap width and height (portrait/landscape)"
                                        ))
                                        .clicked()
                                    {
                                        std::mem::swap(
                                            &mut cur_size.width_mm,
                                            &mut cur_size.height_mm,
                                        );
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: cur_size,
                                            orient_to_image: false,
                                        });
                                    } else if w_changed {
                                        if keep_aspect {
                                            cur_size.height_mm =
                                                (cur_size.width_mm / img_aspect).clamp(10.0, 800.0);
                                        }
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: cur_size,
                                            orient_to_image: false,
                                        });
                                    } else if h_changed {
                                        if keep_aspect {
                                            cur_size.width_mm = (cur_size.height_mm * img_aspect)
                                                .clamp(10.0, 800.0);
                                        }
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: cur_size,
                                            orient_to_image: false,
                                        });
                                    }
                                });

                                let mut lock_aspect = keep_aspect;
                                if ui
                                    .checkbox(&mut lock_aspect, tr!("🔒 Lock aspect ratio"))
                                    .changed()
                                {
                                    match page_layout_clone.clone() {
                                        LayoutMode::FreeComposer(mut comp) => {
                                            comp.keep_aspect_ratio = lock_aspect;
                                            pending_cmd = Some(EngineCommand::SetLayoutMode(
                                                LayoutMode::FreeComposer(comp),
                                            ));
                                        }
                                        LayoutMode::Standard(mut s) => {
                                            s.keep_aspect_ratio = lock_aspect;
                                            pending_cmd = Some(EngineCommand::SetLayoutMode(
                                                LayoutMode::Standard(s),
                                            ));
                                        }
                                        _ => {}
                                    }
                                }

                                if let Some((orig, dpi)) = img_entry_opt
                                    .as_ref()
                                    .and_then(SourceImageEntry::original_size_mm)
                                {
                                    ui.separator();
                                    let label = tr!(
                                        "Original size ({width} × {height} mm, {dpi} dpi)",
                                        width = fmt_mm(orig.width_mm),
                                        height = fmt_mm(orig.height_mm),
                                        dpi = format!("{dpi:.0}")
                                    );
                                    if ui
                                        .selectable_label(
                                            matches_photo_size_preset(cur_size, orig),
                                            label,
                                        )
                                        .clicked()
                                    {
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: Some(slot.slot_index),
                                            size_mm: orig,
                                            orient_to_image: false,
                                        });
                                        ui.close_menu();
                                    }
                                }

                                ui.separator();
                                ui.label(
                                    RichText::new(tr!(
                                        "Standard photo sizes (auto portrait/landscape):"
                                    ))
                                    .small()
                                    .color(self.tokens.text_dim),
                                );
                                let unit = self.session.doc.display_unit;
                                let matched_lbl = match_photo_size_preset_label(cur_size, unit);
                                for (group_idx, group) in
                                    photo_size_preset_groups(unit).into_iter().enumerate()
                                {
                                    if group_idx > 0 {
                                        ui.separator();
                                    }
                                    for &(lbl, preset_sz) in group {
                                        let is_match = matched_lbl == Some(lbl);
                                        if ui.selectable_label(is_match, tr(lbl)).clicked() {
                                            pending_cmd =
                                                Some(EngineCommand::SetComposerSlotSize {
                                                    page_index,
                                                    slot_index: Some(slot.slot_index),
                                                    size_mm: preset_sz,
                                                    orient_to_image: true,
                                                });
                                            ui.close_menu();
                                        }
                                    }
                                }

                                if is_sammel {
                                    ui.separator();
                                    if ui
                                        .button(tr!("📦 Apply size to all images on the sheet"))
                                        .clicked()
                                    {
                                        pending_cmd = Some(EngineCommand::SetComposerSlotSize {
                                            page_index,
                                            slot_index: None,
                                            size_mm: cur_size,
                                            orient_to_image: true,
                                        });
                                        ui.close_menu();
                                    }
                                }
                            },
                        );

                        if is_sammel
                            && ui
                                .button(tr!("➕ Add image to the gang sheet again"))
                                .clicked()
                        {
                            pending_cmd = Some(EngineCommand::PlacePoolImageOnSheet {
                                image_id: img_id,
                                page_index,
                                slot_index: None,
                            });
                            ui.close_menu();
                        }
                        ui.separator();
                    }

                    if ui.button(tr!("📐 Fit image (default)")).clicked() {
                        self.set_image_fit_mode(img_id, false);
                        ui.close_menu();
                    }
                    if ui.button(tr!("⬛ Fill area")).clicked() {
                        self.set_image_fit_mode(img_id, true);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(tr!("✂ Crop image…")).clicked() {
                        open_crop_for_id = Some(img_id);
                        ui.close_menu();
                    }
                    if ui.button(tr!("↺ Rotate 90° left")).clicked() {
                        self.rotate_image_by(img_id, -90);
                        ui.close_menu();
                    }
                    if ui.button(tr!("↻ Rotate 90° right")).clicked() {
                        self.rotate_image_by(img_id, 90);
                        ui.close_menu();
                    }
                    if ui.button(tr!("↔ Flip horizontally")).clicked() {
                        self.toggle_flip_horizontal(img_id);
                        ui.close_menu();
                    }
                    if ui.button(tr!("↕ Flip vertically")).clicked() {
                        self.toggle_flip_vertical(img_id);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(tr!("🗑 Remove image from this slot")).clicked() {
                        pending_cmd = Some(EngineCommand::AssignImageToPageSlot {
                            page_index,
                            slot_index: slot.slot_index,
                            image_id: None,
                        });
                        ui.close_menu();
                    }
                });
            } else {
                // Empty Slot Drop Zone placeholder hint
                if show_guides && slot_r.width() > 54.0 && slot_r.height() > 28.0 {
                    let hint = if slot_r.width() > 110.0 {
                        tr!(
                            "+ Drag an image here\n({width} × {height} mm)",
                            width = format!("{:.0}", slot.slot_rect_mm.width_mm),
                            height = format!("{:.0}", slot.slot_rect_mm.height_mm)
                        )
                    } else {
                        format!("Slot {}", slot.slot_index + 1)
                    };
                    ui.painter().text(
                        slot_r.center(),
                        egui::Align2::CENTER_CENTER,
                        hint,
                        FontId::proportional(11.0),
                        Color32::from_rgb(135, 142, 152),
                    );
                }

                let resp = ui.interact(
                    slot_r,
                    egui::Id::new(("sheet_empty_slot", page_index, slot.slot_index)),
                    Sense::click(),
                );
                if resp.clicked() {
                    if !is_active_page {
                        pending_cmd = Some(EngineCommand::SelectPage { page_index });
                    }
                    self.session.doc.active_slot_index = slot.slot_index;
                    self.slot_selected = false;
                }
                resp.context_menu(|ui| {
                    if let Some(pool_img) = self
                        .session
                        .doc
                        .images
                        .get(self.session.doc.active_image_index)
                    {
                        if ui
                            .button(tr!("📥 Place '{name}' here", name = pool_img.display_name))
                            .clicked()
                        {
                            pending_cmd = Some(EngineCommand::AssignImageToPageSlot {
                                page_index,
                                slot_index: slot.slot_index,
                                image_id: Some(pool_img.id),
                            });
                            ui.close_menu();
                        }
                    } else {
                        ui.label(tr!("The image pool is empty."));
                    }
                });
            }

            // Visual drop highlight when a PoolImage or PageSlot is being dragged over this slot
            if let Some(payload) = self
                .active_drag
                .or_else(|| egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p))
            {
                let hovered = ui.ctx().input(|i| {
                    i.pointer
                        .hover_pos()
                        .or(self.last_drag_pos)
                        .is_some_and(|p| slot_r.contains(p))
                });
                if hovered {
                    match payload {
                        DragPayload::PoolImage(_) => {
                            ui.painter().rect_filled(
                                slot_r,
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(0, 145, 255, 45),
                            );
                            ui.painter().rect_stroke(
                                slot_r,
                                CornerRadius::ZERO,
                                Stroke::new(2.5_f32, Color32::from_rgb(0, 145, 255)),
                                StrokeKind::Middle,
                            );
                        }
                        DragPayload::PageSlot {
                            page_index: src_page,
                            slot_index: src_slot,
                            ..
                        } if (src_page, src_slot) != (page_index, slot.slot_index) => {
                            ui.painter().rect_filled(
                                slot_r,
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(60, 200, 120, 45),
                            );
                            ui.painter().rect_stroke(
                                slot_r,
                                CornerRadius::ZERO,
                                Stroke::new(2.5_f32, Color32::from_rgb(60, 200, 120)),
                                StrokeKind::Middle,
                            );
                        }
                        _ => {}
                    }
                }
            }
        }

        if let Some(img_id) = open_crop_for_id {
            if let Some(idx) = self.session.doc.images.iter().position(|i| i.id == img_id) {
                self.exec(EngineCommand::SelectActiveImage { index: idx });
                self.show_crop_modal = true;
            }
        }
        if let Some(cmd) = pending_cmd {
            self.exec(cmd);
        }
    }

    fn draw_page_navigator_strip(&mut self, ui: &mut Ui, vertical: bool) {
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

    fn paint_and_interact_page_cards(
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

    fn attach_page_context_menu(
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

    fn draw_sheet_rulers(
        &self,
        painter: &egui::Painter,
        sheet_rect: Rect,
        pw_mm: f32,
        ph_mm: f32,
        scale: f32,
    ) {
        if !self.session.doc.show_rulers {
            return;
        }
        let unit = self.session.doc.display_unit;
        let (step_mm, unit_lbl): (f32, &str) = match unit {
            DisplayUnit::Mm => (20.0, "mm"),
            DisplayUnit::Inch => (25.4, "in"),
        };
        let col = Color32::from_rgb(155, 160, 170);

        painter.text(
            Pos2::new(sheet_rect.min.x - 4.0, sheet_rect.min.y - 16.0),
            egui::Align2::RIGHT_TOP,
            unit_lbl,
            FontId::proportional(9.0),
            col,
        );

        let mut x_mm = 0.0f32;
        while x_mm <= pw_mm + 0.01 {
            let x = sheet_rect.min.x + x_mm * scale;
            painter.line_segment(
                [
                    Pos2::new(x, sheet_rect.min.y - 14.0),
                    Pos2::new(x, sheet_rect.min.y - 3.0),
                ],
                Stroke::new(1.0_f32, col),
            );
            let val = unit.from_mm(f64::from(x_mm));
            painter.text(
                Pos2::new(x + 2.0, sheet_rect.min.y - 16.0),
                egui::Align2::LEFT_TOP,
                format!("{val:.0}"),
                FontId::proportional(9.5),
                col,
            );
            x_mm += step_mm;
        }

        let mut y_mm = 0.0f32;
        while y_mm <= ph_mm + 0.01 {
            let y = sheet_rect.min.y + y_mm * scale;
            painter.line_segment(
                [
                    Pos2::new(sheet_rect.min.x - 14.0, y),
                    Pos2::new(sheet_rect.min.x - 3.0, y),
                ],
                Stroke::new(1.0_f32, col),
            );
            let val = unit.from_mm(f64::from(y_mm));
            painter.text(
                Pos2::new(sheet_rect.min.x - 16.0, y),
                egui::Align2::RIGHT_CENTER,
                format!("{val:.0}"),
                FontId::proportional(9.5),
                col,
            );
            y_mm += step_mm;
        }
    }

    fn draw_modals(&mut self, ctx: &Context) {
        // 1. Bildbeschnitt (Crop) Modal (EPL manual p. 15, 43)
        if self.show_crop_modal {
            let mut open = self.show_crop_modal;
            egui::Window::new(tr!("✂ Crop image (EPL crop view)"))
                .id(egui::Id::new("crop_modal"))
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    if let Some(img) = self
                        .session
                        .doc
                        .images
                        .get(self.session.doc.active_image_index)
                        .cloned()
                    {
                        let mut crop = img.crop;
                        let mut changed = false;
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut crop.norm_x, 0.0..=0.8)
                                    .text(tr!("Left (X)")),
                            )
                            .changed();
                        changed |= ui
                            .add(
                                egui::Slider::new(&mut crop.norm_y, 0.0..=0.8).text(tr!("Top (Y)")),
                            )
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut crop.norm_w, 0.1..=1.0).text(tr!("Width")))
                            .changed();
                        changed |= ui
                            .add(egui::Slider::new(&mut crop.norm_h, 0.1..=1.0).text(tr!("Height")))
                            .changed();
                        if changed {
                            self.exec(EngineCommand::SetImageCrop {
                                image_id: img.id,
                                crop,
                            });
                        }
                    }
                });
            self.show_crop_modal = open;
        }

        // 2. 2-Stufiges Vorlagen-Studio (Stufe 1: Raster & Bento-Wizard -> Stufe 2: Freier Slot-Editor)
        if self.show_template_builder_modal {
            self.draw_template_studio_modal(ctx);
        }

        // 3. Ordner-Import Sicherheitsabfrage (> 50 Bilder)
        if let Some(paths) = self.pending_folder_import.clone() {
            let mut close_modal = false;
            let mut confirm_import = false;
            egui::Window::new(tr!("📁 Import a large folder into the image pool?"))
                .id(egui::Id::new("folder_import_modal"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(tr!(
                            "The selected folder contains {count} images.\nDo you really want to load all {count} images into the image pool?",
                            count = paths.len()
                        ))
                        .strong(),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button(
                                RichText::new(tr!("✓ Yes, import {count} images", count = paths.len()))
                                    .strong(),
                            )
                            .clicked()
                        {
                            confirm_import = true;
                            close_modal = true;
                        }
                        if ui.button(tr!("Cancel")).clicked() {
                            close_modal = true;
                        }
                    });
                });
            if confirm_import {
                self.exec(EngineCommand::ImportImageFiles { paths });
            }
            if close_modal {
                self.pending_folder_import = None;
            }
        }

        // 4. "Über LumaPrint" Info-Dialog (Hilfe -> Über LumaPrint…)
        if self.show_about_modal {
            let icon_tex = self
                .app_icon_texture
                .get_or_insert_with(|| {
                    let icon = app_icon_data();
                    let w = usize::try_from(icon.width).unwrap_or(128);
                    let h = usize::try_from(icon.height).unwrap_or(128);
                    let img = if icon.rgba.len() == w.saturating_mul(h).saturating_mul(4) && w > 0 {
                        ColorImage::from_rgba_unmultiplied([w, h], &icon.rgba)
                    } else {
                        ColorImage::new([1, 1], Color32::TRANSPARENT)
                    };
                    ctx.load_texture("lumaprint_app_icon", img, TextureOptions::LINEAR)
                })
                .clone();
            let mut open = self.show_about_modal;
            egui::Window::new(tr!("ℹ About LumaPrint"))
                .id(egui::Id::new("about_modal"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(420.0)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.image((icon_tex.id(), Vec2::splat(48.0)));
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("LumaPrint – Fine-Art Print & Layout Studio")
                                    .size(16.0)
                                    .strong()
                                    .color(self.tokens.accent),
                            );
                            ui.label(
                                RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                                    .small()
                                    .color(self.tokens.text_dim),
                            );
                        });
                    });
                    ui.add_space(8.0);
                    ui.label(tr!(
                        "LumaPrint is a vendor-independent 16-bit fine-art layout, soft proof \
                         and printing tool for Linux/CUPS (inspired by Epson Print Layout)."
                    ));
                    ui.add_space(6.0);
                    ui.label(tr!("Key features:"));
                    ui.label(tr!("• 16-bit color pipeline with ICC soft proof, paper white simulation & gamut warning"));
                    ui.label(tr!("• Advanced black & white (ABW) with 2D color wheel and tone curves"));
                    ui.label(tr!("• Multi-sheet layout (standard, templates, gallery wrap, free composer)"));
                    ui.label(tr!("• Automatic CUPS PPD detection & custom media support (.emx)"));
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("📖 Documentation:")).strong());
                        if ui.button(tr!("📖 Open user guide  (F1)")).clicked() {
                            self.open_user_guide();
                        }
                    });
                });
            self.show_about_modal = open;
        }
    }

    fn open_user_guide(&mut self) {
        let target = resolve_user_guide_target(lumaprint_i18n::language());
        match std::process::Command::new("xdg-open").arg(&target).spawn() {
            Ok(_) => {
                self.session.status_message = tr!("Opened user guide: {target}", target = target);
            }
            Err(_) => {
                self.session.status_message = tr!(
                    "Could not open browser (xdg-open): {target}",
                    target = target
                );
            }
        }
    }
}

const ONLINE_MANUAL_URL_EN: &str = "https://colorcube.github.io/lumaprint/manual/";
const ONLINE_MANUAL_URL_DE: &str = "https://colorcube.github.io/lumaprint/handbuch/";

/// Resolves the local offline HTML user guide (`index.html`) matching `lang` if found under `roots`,
/// otherwise falls back to the online manual URL (`https://colorcube.github.io/lumaprint/manual/` or `/handbuch/`).
fn resolve_user_guide_target_in_roots(
    lang: lumaprint_i18n::Language,
    roots: &[std::path::PathBuf],
) -> String {
    let subdirs: &[&str] = match lang {
        lumaprint_i18n::Language::German => &["handbuch", "manual"],
        lumaprint_i18n::Language::English => &["manual"],
    };
    for sub in subdirs {
        let rel_site = format!("site/{sub}/index.html");
        let rel_direct = format!("{sub}/index.html");
        for root in roots {
            for rel in [&rel_site, &rel_direct] {
                let candidate = root.join(rel);
                if candidate.is_file() {
                    let abs = std::fs::canonicalize(&candidate).unwrap_or(candidate);
                    return format!("file://{}", abs.display());
                }
            }
        }
    }
    match lang {
        lumaprint_i18n::Language::German => String::from(ONLINE_MANUAL_URL_DE),
        lumaprint_i18n::Language::English => String::from(ONLINE_MANUAL_URL_EN),
    }
}

fn resolve_user_guide_target(lang: lumaprint_i18n::Language) -> String {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        roots.push(exe_dir.join("../.."));
        roots.push(exe_dir.join("../share/doc/lumaprint"));
    }
    roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME")
        && !xdg_data.is_empty()
    {
        roots.push(std::path::PathBuf::from(xdg_data).join("doc/lumaprint"));
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.is_empty()
    {
        roots.push(std::path::PathBuf::from(home).join(".local/share/doc/lumaprint"));
    }
    roots.push(std::path::PathBuf::from("/usr/local/share/doc/lumaprint"));
    roots.push(std::path::PathBuf::from("/usr/share/doc/lumaprint"));
    resolve_user_guide_target_in_roots(lang, &roots)
}

impl eframe::App for LumaPrintApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.render_ui(ctx);
        let now = ctx.input(|i| i.time);
        self.autosave_settings(now, false);
        self.handle_screenshot_step(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.autosave_settings(f64::MAX, true);
    }
}

/// Icon variants for the frameless top canvas action strip above the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CanvasActionIcon {
    FitSlot,
    FillSlot,
    Crop,
    RotateLeft,
    RotateRight,
    FlipHorizontal,
    FlipVertical,
    RemoveFromSlot,
}

/// Paints a larger frameless/buttonless vector action icon (`nur Icons ohne Text, etwas größer, keine Buttons`)
/// for the top canvas action strip.
fn draw_frameless_canvas_icon(
    ui: &mut Ui,
    tokens: &Tokens,
    icon: CanvasActionIcon,
    enabled: bool,
    active: bool,
) -> egui::Response {
    let size = Vec2::new(32.0, 32.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };

    let fg = if !enabled {
        tokens.text_faint.gamma_multiply(0.55)
    } else if icon == CanvasActionIcon::RemoveFromSlot && resp.hovered() {
        Color32::from_rgb(255, 95, 95)
    } else if resp.is_pointer_button_down_on() {
        Color32::WHITE
    } else if resp.hovered() {
        Color32::from_rgb(110, 205, 255)
    } else if active {
        tokens.accent
    } else {
        Color32::from_rgb(220, 226, 235)
    };

    let p = ui.painter();
    let c = rect.center();
    let stroke = Stroke::new(1.85_f32, fg);

    if active && enabled {
        p.line_segment(
            [
                Pos2::new(rect.min.x + 6.0, rect.max.y - 2.0),
                Pos2::new(rect.max.x - 6.0, rect.max.y - 2.0),
            ],
            Stroke::new(2.0_f32, tokens.accent),
        );
    }

    match icon {
        CanvasActionIcon::FitSlot => {
            let outer = Rect::from_center_size(c, Vec2::new(20.0, 15.0));
            let inner = Rect::from_center_size(c, Vec2::new(11.0, 11.0));
            p.rect_stroke(outer, CornerRadius::same(2), stroke, StrokeKind::Middle);
            p.rect_filled(inner, CornerRadius::same(1), fg.gamma_multiply(0.28));
            p.rect_stroke(inner, CornerRadius::same(1), stroke, StrokeKind::Middle);
        }
        CanvasActionIcon::FillSlot => {
            let outer = Rect::from_center_size(c, Vec2::new(20.0, 15.0));
            p.rect_filled(outer, CornerRadius::same(2), fg.gamma_multiply(0.28));
            p.rect_stroke(outer, CornerRadius::same(2), stroke, StrokeKind::Middle);
            for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let tip = Pos2::new(c.x + sx * 6.8, c.y + sy * 4.6);
                p.line_segment([Pos2::new(c.x + sx * 2.2, c.y + sy * 1.4), tip], stroke);
                p.line_segment([tip, Pos2::new(tip.x - sx * 3.0, tip.y)], stroke);
                p.line_segment([tip, Pos2::new(tip.x, tip.y - sy * 3.0)], stroke);
            }
        }
        CanvasActionIcon::Crop => {
            // Two intersecting L-brackets forming the classic crop mark icon
            p.line_segment(
                [
                    Pos2::new(c.x - 5.5, c.y + 8.5),
                    Pos2::new(c.x - 5.5, c.y - 5.5),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x - 5.5, c.y - 5.5),
                    Pos2::new(c.x + 8.5, c.y - 5.5),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x - 8.5, c.y + 5.5),
                    Pos2::new(c.x + 5.5, c.y + 5.5),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x + 5.5, c.y + 5.5),
                    Pos2::new(c.x + 5.5, c.y - 8.5),
                ],
                stroke,
            );
        }
        CanvasActionIcon::RotateLeft => {
            let r = 7.8_f32;
            let pts = [
                Pos2::new(c.x + r * 0.86, c.y - r * 0.50),
                Pos2::new(c.x + r * 1.00, c.y),
                Pos2::new(c.x + r * 0.71, c.y + r * 0.71),
                Pos2::new(c.x, c.y + r * 1.00),
                Pos2::new(c.x - r * 0.71, c.y + r * 0.71),
                Pos2::new(c.x - r * 1.00, c.y),
                Pos2::new(c.x - r * 0.65, c.y - r * 0.75),
                Pos2::new(c.x, c.y - r * 0.95),
            ];
            for seg in pts.windows(2) {
                p.line_segment([seg[0], seg[1]], stroke);
            }
            let tip = Pos2::new(c.x - r * 0.65, c.y - r * 0.75);
            p.line_segment([tip, Pos2::new(tip.x + 4.5, tip.y - 1.2)], stroke);
            p.line_segment([tip, Pos2::new(tip.x + 0.8, tip.y + 4.5)], stroke);
        }
        CanvasActionIcon::RotateRight => {
            let r = 7.8_f32;
            let pts = [
                Pos2::new(c.x - r * 0.86, c.y - r * 0.50),
                Pos2::new(c.x - r * 1.00, c.y),
                Pos2::new(c.x - r * 0.71, c.y + r * 0.71),
                Pos2::new(c.x, c.y + r * 1.00),
                Pos2::new(c.x + r * 0.71, c.y + r * 0.71),
                Pos2::new(c.x + r * 1.00, c.y),
                Pos2::new(c.x + r * 0.65, c.y - r * 0.75),
                Pos2::new(c.x, c.y - r * 0.95),
            ];
            for seg in pts.windows(2) {
                p.line_segment([seg[0], seg[1]], stroke);
            }
            let tip = Pos2::new(c.x + r * 0.65, c.y - r * 0.75);
            p.line_segment([tip, Pos2::new(tip.x - 4.5, tip.y - 1.2)], stroke);
            p.line_segment([tip, Pos2::new(tip.x - 0.8, tip.y + 4.5)], stroke);
        }
        CanvasActionIcon::FlipHorizontal => {
            // Vertical mirror axis + left/right triangles
            p.line_segment(
                [Pos2::new(c.x, c.y - 8.5), Pos2::new(c.x, c.y + 8.5)],
                Stroke::new(1.3_f32, fg.gamma_multiply(0.75)),
            );
            let l_a = Pos2::new(c.x - 2.5, c.y - 6.0);
            let l_b = Pos2::new(c.x - 9.0, c.y);
            let l_c = Pos2::new(c.x - 2.5, c.y + 6.0);
            p.line_segment([l_a, l_b], stroke);
            p.line_segment([l_b, l_c], stroke);
            p.line_segment([l_c, l_a], stroke);

            let r_a = Pos2::new(c.x + 2.5, c.y - 6.0);
            let r_b = Pos2::new(c.x + 9.0, c.y);
            let r_c = Pos2::new(c.x + 2.5, c.y + 6.0);
            p.add(egui::Shape::convex_polygon(
                vec![r_a, r_b, r_c],
                fg.gamma_multiply(0.35),
                stroke,
            ));
        }
        CanvasActionIcon::FlipVertical => {
            // Horizontal mirror axis + top/bottom triangles
            p.line_segment(
                [Pos2::new(c.x - 8.5, c.y), Pos2::new(c.x + 8.5, c.y)],
                Stroke::new(1.3_f32, fg.gamma_multiply(0.75)),
            );
            let t_a = Pos2::new(c.x - 6.0, c.y - 2.5);
            let t_b = Pos2::new(c.x, c.y - 9.0);
            let t_c = Pos2::new(c.x + 6.0, c.y - 2.5);
            p.line_segment([t_a, t_b], stroke);
            p.line_segment([t_b, t_c], stroke);
            p.line_segment([t_c, t_a], stroke);

            let b_a = Pos2::new(c.x - 6.0, c.y + 2.5);
            let b_b = Pos2::new(c.x, c.y + 9.0);
            let b_c = Pos2::new(c.x + 6.0, c.y + 2.5);
            p.add(egui::Shape::convex_polygon(
                vec![b_a, b_b, b_c],
                fg.gamma_multiply(0.35),
                stroke,
            ));
        }
        CanvasActionIcon::RemoveFromSlot => {
            let box_r = Rect::from_center_size(c, Vec2::new(16.0, 16.0));
            p.rect_stroke(box_r, CornerRadius::same(2), stroke, StrokeKind::Middle);
            p.line_segment(
                [
                    Pos2::new(c.x - 4.2, c.y - 4.2),
                    Pos2::new(c.x + 4.2, c.y + 4.2),
                ],
                stroke,
            );
            p.line_segment(
                [
                    Pos2::new(c.x + 4.2, c.y - 4.2),
                    Pos2::new(c.x - 4.2, c.y + 4.2),
                ],
                stroke,
            );
        }
    }

    resp
}

/// Paints a toolbar Undo (`is_undo = true`) or Redo (`is_undo = false`) button using crisp vector
/// geometry so the icon never depends on missing system font glyphs.
fn draw_undo_redo_button(
    ui: &mut Ui,
    tokens: &Tokens,
    is_undo: bool,
    enabled: bool,
) -> egui::Response {
    let size = Vec2::new(28.0, 24.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);

    let bg = if !enabled {
        tokens.field.gamma_multiply(0.45)
    } else if resp.is_pointer_button_down_on() {
        tokens.accent.gamma_multiply(0.35)
    } else if resp.hovered() {
        tokens.hover
    } else {
        tokens.field
    };
    let border_col = if enabled && resp.hovered() {
        tokens.accent
    } else {
        tokens.field_border
    };
    let fg = if enabled {
        tokens.text
    } else {
        tokens.text_faint
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Middle,
    );

    let c = rect.center();
    let stroke = Stroke::new(1.7_f32, fg);
    let dir: f32 = if is_undo { -1.0 } else { 1.0 };

    // Curved U-turn shaft: bottom -> side -> top -> arrowhead tip
    let p_bottom = Pos2::new(c.x - dir * 1.0, c.y + 4.5);
    let p_side_bot = Pos2::new(c.x - dir * 5.5, c.y + 4.5);
    let p_side_top = Pos2::new(c.x - dir * 5.5, c.y - 2.0);
    let p_tip = Pos2::new(c.x + dir * 5.0, c.y - 2.0);

    // For undo, the arrow points left (`dir = -1.0` -> tip at left `c.x - 5.0`, curve on right `c.x + 5.5`)
    let shaft_pts = if is_undo {
        [
            Pos2::new(c.x - 2.0, c.y + 4.5),
            Pos2::new(c.x + 4.5, c.y + 4.5),
            Pos2::new(c.x + 6.0, c.y + 3.0),
            Pos2::new(c.x + 6.0, c.y - 0.5),
            Pos2::new(c.x + 4.5, c.y - 2.0),
            Pos2::new(c.x - 5.0, c.y - 2.0),
        ]
    } else {
        [
            Pos2::new(c.x + 2.0, c.y + 4.5),
            Pos2::new(c.x - 4.5, c.y + 4.5),
            Pos2::new(c.x - 6.0, c.y + 3.0),
            Pos2::new(c.x - 6.0, c.y - 0.5),
            Pos2::new(c.x - 4.5, c.y - 2.0),
            Pos2::new(c.x + 5.0, c.y - 2.0),
        ]
    };
    let _ = (p_bottom, p_side_bot, p_side_top);
    for seg in shaft_pts.windows(2) {
        p.line_segment([seg[0], seg[1]], stroke);
    }

    // Arrowhead at `p_tip`
    p.line_segment(
        [p_tip, Pos2::new(p_tip.x - dir * 3.6, p_tip.y - 3.2)],
        stroke,
    );
    p.line_segment(
        [p_tip, Pos2::new(p_tip.x - dir * 3.6, p_tip.y + 3.2)],
        stroke,
    );

    resp
}

/// Paints a toolbar toggle icon button for dashed slot frames (`Zeige Rahmen um Slots (gestrichelte Linie)`).
fn draw_slot_guides_toolbar_button(ui: &mut Ui, tokens: &Tokens, active: bool) -> egui::Response {
    let size = Vec2::new(28.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if resp.is_pointer_button_down_on() {
        tokens.accent.gamma_multiply(0.38)
    } else if active {
        tokens.accent.gamma_multiply(0.24)
    } else if resp.hovered() {
        tokens.hover
    } else {
        tokens.field
    };
    let border_col = if active || resp.hovered() {
        tokens.accent
    } else {
        tokens.field_border
    };
    let fg = if active {
        tokens.accent
    } else if resp.hovered() {
        tokens.text
    } else {
        tokens.text_dim
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Middle,
    );

    let inner = Rect::from_center_size(rect.center(), Vec2::new(16.0, 12.0));
    draw_dashed_rect(p, inner, Stroke::new(1.5_f32, fg), 3.0, 2.0);

    resp
}

/// Paints a toolbar toggle icon button for sheet rulers (`Zeige Lineal`).
fn draw_rulers_toolbar_button(ui: &mut Ui, tokens: &Tokens, active: bool) -> egui::Response {
    let size = Vec2::new(28.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if resp.is_pointer_button_down_on() {
        tokens.accent.gamma_multiply(0.38)
    } else if active {
        tokens.accent.gamma_multiply(0.24)
    } else if resp.hovered() {
        tokens.hover
    } else {
        tokens.field
    };
    let border_col = if active || resp.hovered() {
        tokens.accent
    } else {
        tokens.field_border
    };
    let fg = if active {
        tokens.accent
    } else if resp.hovered() {
        tokens.text
    } else {
        tokens.text_dim
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Middle,
    );

    // Crisp horizontal ruler bar with graduation tick marks
    let r_bar = Rect::from_center_size(rect.center(), Vec2::new(18.0, 9.0));
    let stroke = Stroke::new(1.4_f32, fg);
    p.rect_stroke(r_bar, CornerRadius::same(1), stroke, StrokeKind::Middle);
    for (dx, tick_h) in [
        (-6.0_f32, 4.5_f32),
        (-3.0, 2.8),
        (0.0, 4.5),
        (3.0, 2.8),
        (6.0, 4.5),
    ] {
        let x = r_bar.center().x + dx;
        p.line_segment(
            [
                Pos2::new(x, r_bar.min.y),
                Pos2::new(x, r_bar.min.y + tick_h),
            ],
            Stroke::new(1.2_f32, fg),
        );
    }

    resp
}

/// Hit-tests the 8 resize handles (`14.0 px` catch radius) and 4 border edges (`±7.0 px` band)
/// of `r_scr`, returning the matching `FreeSlotDragKind`.
/// Frame handle under `pos` as a drag kind (shared hit-test from `lumaprint-ui-kit`).
fn hit_test_resize_handles(r_scr: Rect, pos: Pos2) -> Option<FreeSlotDragKind> {
    lumaprint_ui_kit::hit_test_resize_handles(r_scr, pos).map(FreeSlotDragKind::from)
}

/// Computes the updated image `RectMm` in `LayoutMode::Standard` during a Move or Resize handle drag.
#[allow(clippy::too_many_arguments)]
fn compute_std_free_drag_rect(
    init: RectMm,
    kind: FreeSlotDragKind,
    dx: f64,
    dy: f64,
    pw: f64,
    ph: f64,
    keep_aspect: bool,
    centering: CenteringMode,
) -> RectMm {
    let mut next = init;
    let x_centered = matches!(centering, CenteringMode::Center | CenteringMode::Horizontal);
    let y_centered = matches!(centering, CenteringMode::Center | CenteringMode::Vertical);
    let sx = if x_centered { 2.0 } else { 1.0 };
    let sy = if y_centered { 2.0 } else { 1.0 };

    match kind {
        FreeSlotDragKind::Move => {
            let max_x = (pw - init.width_mm).max(0.0);
            let max_y = (ph - init.height_mm).max(0.0);
            next.x_mm = if x_centered {
                (pw - init.width_mm) * 0.5
            } else {
                (init.x_mm + dx).clamp(0.0, max_x)
            };
            next.y_mm = if y_centered {
                (ph - init.height_mm) * 0.5
            } else {
                (init.y_mm + dy).clamp(0.0, max_y)
            };
            return next;
        }
        _ if !keep_aspect => match kind {
            FreeSlotDragKind::ResizeE => {
                let lim_w = if x_centered { pw } else { pw - init.x_mm }.max(12.0);
                next.width_mm = (init.width_mm + dx * sx).clamp(12.0, lim_w);
            }
            FreeSlotDragKind::ResizeS => {
                let lim_h = if y_centered { ph } else { ph - init.y_mm }.max(12.0);
                next.height_mm = (init.height_mm + dy * sy).clamp(12.0, lim_h);
            }
            FreeSlotDragKind::ResizeW => {
                if x_centered {
                    next.width_mm = (init.width_mm - dx * sx).clamp(12.0, pw.max(12.0));
                } else {
                    let new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                    next.width_mm = init.right_mm() - new_x;
                    next.x_mm = new_x;
                }
            }
            FreeSlotDragKind::ResizeN => {
                if y_centered {
                    next.height_mm = (init.height_mm - dy * sy).clamp(12.0, ph.max(12.0));
                } else {
                    let new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                    next.height_mm = init.bottom_mm() - new_y;
                    next.y_mm = new_y;
                }
            }
            FreeSlotDragKind::ResizeSE => {
                let lim_w = if x_centered { pw } else { pw - init.x_mm }.max(12.0);
                let lim_h = if y_centered { ph } else { ph - init.y_mm }.max(12.0);
                next.width_mm = (init.width_mm + dx * sx).clamp(12.0, lim_w);
                next.height_mm = (init.height_mm + dy * sy).clamp(12.0, lim_h);
            }
            FreeSlotDragKind::ResizeNW => {
                if x_centered {
                    next.width_mm = (init.width_mm - dx * sx).clamp(12.0, pw.max(12.0));
                } else {
                    let new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                    next.width_mm = init.right_mm() - new_x;
                    next.x_mm = new_x;
                }
                if y_centered {
                    next.height_mm = (init.height_mm - dy * sy).clamp(12.0, ph.max(12.0));
                } else {
                    let new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                    next.height_mm = init.bottom_mm() - new_y;
                    next.y_mm = new_y;
                }
            }
            FreeSlotDragKind::ResizeNE => {
                let lim_w = if x_centered { pw } else { pw - init.x_mm }.max(12.0);
                next.width_mm = (init.width_mm + dx * sx).clamp(12.0, lim_w);
                if y_centered {
                    next.height_mm = (init.height_mm - dy * sy).clamp(12.0, ph.max(12.0));
                } else {
                    let new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                    next.height_mm = init.bottom_mm() - new_y;
                    next.y_mm = new_y;
                }
            }
            FreeSlotDragKind::ResizeSW => {
                if x_centered {
                    next.width_mm = (init.width_mm - dx * sx).clamp(12.0, pw.max(12.0));
                } else {
                    let new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                    next.width_mm = init.right_mm() - new_x;
                    next.x_mm = new_x;
                }
                let lim_h = if y_centered { ph } else { ph - init.y_mm }.max(12.0);
                next.height_mm = (init.height_mm + dy * sy).clamp(12.0, lim_h);
            }
            FreeSlotDragKind::Move => {}
        },
        _ => {
            let aspect = (init.width_mm / init.height_mm.max(1.0)).max(0.05);
            let lim_x_right = if x_centered { pw } else { pw - init.x_mm };
            let lim_x_left = if x_centered { pw } else { init.right_mm() };
            let lim_y_bot = if y_centered { ph } else { ph - init.y_mm };
            let lim_y_top = if y_centered { ph } else { init.bottom_mm() };

            match kind {
                FreeSlotDragKind::ResizeSE => {
                    let max_w = lim_x_right.min(lim_y_bot * aspect).max(12.0);
                    let raw_w = if (dx * sx).abs() >= (dy * sy * aspect).abs() {
                        init.width_mm + dx * sx
                    } else {
                        (init.height_mm + dy * sy) * aspect
                    };
                    let w = raw_w.clamp(12.0, max_w);
                    let h = w / aspect;
                    next = RectMm::new(init.x_mm, init.y_mm, w, h);
                }
                FreeSlotDragKind::ResizeNW => {
                    let x1 = init.right_mm();
                    let y1 = init.bottom_mm();
                    let max_w = lim_x_left.min(lim_y_top * aspect).max(12.0);
                    let raw_w = if (dx * sx).abs() >= (dy * sy * aspect).abs() {
                        init.width_mm - dx * sx
                    } else {
                        (init.height_mm - dy * sy) * aspect
                    };
                    let w = raw_w.clamp(12.0, max_w);
                    let h = w / aspect;
                    next = RectMm::new(x1 - w, y1 - h, w, h);
                }
                FreeSlotDragKind::ResizeNE => {
                    let x0 = init.x_mm;
                    let y1 = init.bottom_mm();
                    let max_w = lim_x_right.min(lim_y_top * aspect).max(12.0);
                    let raw_w = if (dx * sx).abs() >= (dy * sy * aspect).abs() {
                        init.width_mm + dx * sx
                    } else {
                        (init.height_mm - dy * sy) * aspect
                    };
                    let w = raw_w.clamp(12.0, max_w);
                    let h = w / aspect;
                    next = RectMm::new(x0, y1 - h, w, h);
                }
                FreeSlotDragKind::ResizeSW => {
                    let x1 = init.right_mm();
                    let y0 = init.y_mm;
                    let max_w = lim_x_left.min(lim_y_bot * aspect).max(12.0);
                    let raw_w = if (dx * sx).abs() >= (dy * sy * aspect).abs() {
                        init.width_mm - dx * sx
                    } else {
                        (init.height_mm + dy * sy) * aspect
                    };
                    let w = raw_w.clamp(12.0, max_w);
                    let h = w / aspect;
                    next = RectMm::new(x1 - w, y0, w, h);
                }
                FreeSlotDragKind::ResizeE => {
                    let x0 = init.x_mm;
                    let cy = init.y_mm + init.height_mm * 0.5;
                    let max_w = lim_x_right.min(ph * aspect).max(12.0);
                    let w = (init.width_mm + dx * sx).clamp(12.0, max_w);
                    let h = w / aspect;
                    let y = (cy - h * 0.5).clamp(0.0, (ph - h).max(0.0));
                    next = RectMm::new(x0, y, w, h);
                }
                FreeSlotDragKind::ResizeW => {
                    let x1 = init.right_mm();
                    let cy = init.y_mm + init.height_mm * 0.5;
                    let max_w = lim_x_left.min(ph * aspect).max(12.0);
                    let w = (init.width_mm - dx * sx).clamp(12.0, max_w);
                    let h = w / aspect;
                    let y = (cy - h * 0.5).clamp(0.0, (ph - h).max(0.0));
                    next = RectMm::new(x1 - w, y, w, h);
                }
                FreeSlotDragKind::ResizeS => {
                    let cx = init.x_mm + init.width_mm * 0.5;
                    let y0 = init.y_mm;
                    let max_h = lim_y_bot.min(pw / aspect).max(12.0);
                    let h = (init.height_mm + dy * sy).clamp(12.0, max_h);
                    let w = h * aspect;
                    let x = (cx - w * 0.5).clamp(0.0, (pw - w).max(0.0));
                    next = RectMm::new(x, y0, w, h);
                }
                FreeSlotDragKind::ResizeN => {
                    let cx = init.x_mm + init.width_mm * 0.5;
                    let y1 = init.bottom_mm();
                    let max_h = lim_y_top.min(pw / aspect).max(12.0);
                    let h = (init.height_mm - dy * sy).clamp(12.0, max_h);
                    let w = h * aspect;
                    let x = (cx - w * 0.5).clamp(0.0, (pw - w).max(0.0));
                    next = RectMm::new(x, y1 - h, w, h);
                }
                FreeSlotDragKind::Move => {}
            }
        }
    }

    if x_centered {
        next.x_mm = ((pw - next.width_mm) * 0.5).max(0.0);
    }
    if y_centered {
        next.y_mm = ((ph - next.height_mm) * 0.5).max(0.0);
    }
    next
}

/// Computes the updated `(CropSpec, RectMm)` when dragging one of the 8 resize handles while holding `Shift`.
///
/// - Dragging an edge/corner handle **inward** trims (`crops`) that edge in screen space.
/// - Dragging an edge/corner handle **outward** restores (`uncrops`) previously cropped image content up to the
///   original `[0.0..1.0]` source image boundaries and sheet bounds (`paper_w × paper_h`).
/// - Respects any active 90°/180°/270° rotation and horizontal/vertical flip on the image or slot.
#[allow(clippy::too_many_arguments)]
fn compute_shift_crop_drag(
    init_rect: RectMm,
    init_crop: CropSpec,
    rotated_90: bool,
    kind: FreeSlotDragKind,
    dx_mm: f64,
    dy_mm: f64,
    paper_w: f64,
    paper_h: f64,
) -> (CropSpec, RectMm) {
    let w0 = init_rect.width_mm.max(1.0);
    let h0 = init_rect.height_mm.max(1.0);
    let nw0 = init_crop.norm_w.clamp(0.05, 1.0);
    let nh0 = init_crop.norm_h.clamp(0.05, 1.0);
    let nx0 = init_crop.norm_x.clamp(0.0, 1.0 - nw0);
    let ny0 = init_crop.norm_y.clamp(0.0, 1.0 - nh0);

    // Allowed range in unrotated initial-crop-relative coordinates `uc, vc` so `nx, ny` stay in `[0.0, 1.0]`
    let uc_min = -nx0 / nw0;
    let uc_max = (1.0 - nx0) / nw0;
    let vc_min = -ny0 / nh0;
    let vc_max = (1.0 - ny0) / nh0;

    let total_rot = (init_crop.rotation_deg + if rotated_90 { 90 } else { 0 }) % 360;
    // Map `uc, vc` bounds back to post-rotation `u_rf, v_rf` bounds
    let (urf_min, urf_max, vrf_min, vrf_max) = match total_rot {
        90 => (1.0 - vc_max, 1.0 - vc_min, uc_min, uc_max),
        180 => (1.0 - uc_max, 1.0 - uc_min, 1.0 - vc_max, 1.0 - vc_min),
        270 => (vc_min, vc_max, 1.0 - uc_max, 1.0 - uc_min),
        _ => (uc_min, uc_max, vc_min, vc_max),
    };
    // Map `u_rf, v_rf` bounds back to screen-space normalized `su, sv` bounds
    let (img_su_min, img_su_max) = if init_crop.flip_horizontal {
        (1.0 - urf_max, 1.0 - urf_min)
    } else {
        (urf_min, urf_max)
    };
    let (img_sv_min, img_sv_max) = if init_crop.flip_vertical {
        (1.0 - vrf_max, 1.0 - vrf_min)
    } else {
        (vrf_min, vrf_max)
    };

    // Also clamp to physical sheet boundaries `[0..paper_w, 0..paper_h]`
    let sheet_su_min = (-init_rect.x_mm / w0).max(img_su_min);
    let sheet_su_max = ((paper_w - init_rect.x_mm) / w0).min(img_su_max);
    let sheet_sv_min = (-init_rect.y_mm / h0).max(img_sv_min);
    let sheet_sv_max = ((paper_h - init_rect.y_mm) / h0).min(img_sv_max);

    let min_su_span = (8.0 / w0).max(0.05 / nw0).min(0.95);
    let min_sv_span = (8.0 / h0).max(0.05 / nh0).min(0.95);

    let mut su0 = 0.0_f64;
    let mut su1 = 1.0_f64;
    let mut sv0 = 0.0_f64;
    let mut sv1 = 1.0_f64;

    if matches!(
        kind,
        FreeSlotDragKind::ResizeW | FreeSlotDragKind::ResizeNW | FreeSlotDragKind::ResizeSW
    ) {
        su0 = (dx_mm / w0).clamp(sheet_su_min, (su1 - min_su_span).max(sheet_su_min));
    }
    if matches!(
        kind,
        FreeSlotDragKind::ResizeE | FreeSlotDragKind::ResizeNE | FreeSlotDragKind::ResizeSE
    ) {
        su1 = (1.0 + dx_mm / w0).clamp((su0 + min_su_span).min(sheet_su_max), sheet_su_max);
    }
    if matches!(
        kind,
        FreeSlotDragKind::ResizeN | FreeSlotDragKind::ResizeNW | FreeSlotDragKind::ResizeNE
    ) {
        sv0 = (dy_mm / h0).clamp(sheet_sv_min, (sv1 - min_sv_span).max(sheet_sv_min));
    }
    if matches!(
        kind,
        FreeSlotDragKind::ResizeS | FreeSlotDragKind::ResizeSW | FreeSlotDragKind::ResizeSE
    ) {
        sv1 = (1.0 + dy_mm / h0).clamp((sv0 + min_sv_span).min(sheet_sv_max), sheet_sv_max);
    }

    // Transform screen `[su0, su1] × [sv0, sv1]` into unrotated source `[nx0..nx1] × [ny0..ny1]`
    let (urf0, urf1) = if init_crop.flip_horizontal {
        (1.0 - su1, 1.0 - su0)
    } else {
        (su0, su1)
    };
    let (vrf0, vrf1) = if init_crop.flip_vertical {
        (1.0 - sv1, 1.0 - sv0)
    } else {
        (sv0, sv1)
    };
    let (uc0, uc1, vc0, vc1) = match total_rot {
        90 => (vrf0, vrf1, 1.0 - urf1, 1.0 - urf0),
        180 => (1.0 - urf1, 1.0 - urf0, 1.0 - vrf1, 1.0 - vrf0),
        270 => (1.0 - vrf1, 1.0 - vrf0, urf0, urf1),
        _ => (urf0, urf1, vrf0, vrf1),
    };

    let new_nx0 = (nx0 + uc0 * nw0).clamp(0.0, 0.95);
    let new_nx1 = (nx0 + uc1 * nw0).clamp(new_nx0 + 0.05, 1.0);
    let new_ny0 = (ny0 + vc0 * nh0).clamp(0.0, 0.95);
    let new_ny1 = (ny0 + vc1 * nh0).clamp(new_ny0 + 0.05, 1.0);

    let mut next_crop = init_crop;
    next_crop.norm_x = new_nx0;
    next_crop.norm_y = new_ny0;
    next_crop.norm_w = (new_nx1 - new_nx0).clamp(0.05, 1.0 - new_nx0);
    next_crop.norm_h = (new_ny1 - new_ny0).clamp(0.05, 1.0 - new_ny0);

    let next_rect = RectMm::new(
        (init_rect.x_mm + su0 * w0).max(0.0),
        (init_rect.y_mm + sv0 * h0).max(0.0),
        ((su1 - su0) * w0).max(8.0),
        ((sv1 - sv0) * h0).max(8.0),
    );

    (next_crop, next_rect)
}

fn mm_rect_to_screen(r: lumaprint_geom::RectMm, sheet_origin: Pos2, scale: f32) -> Rect {
    Rect::from_min_size(
        Pos2::new(
            sheet_origin.x + (r.x_mm as f32) * scale,
            sheet_origin.y + (r.y_mm as f32) * scale,
        ),
        Vec2::new((r.width_mm as f32) * scale, (r.height_mm as f32) * scale),
    )
}

/// Draws fine L-shaped corner cut marks outside the 4 corners of `rect` on screen.
fn draw_screen_cut_marks(painter: &egui::Painter, rect: Rect, scale: f32, stroke: Stroke) {
    let gap = (0.8 * scale).clamp(2.0, 6.0);
    let len = (3.0 * scale).clamp(5.0, 14.0);
    let x0 = rect.min.x;
    let y0 = rect.min.y;
    let x1 = rect.max.x;
    let y1 = rect.max.y;

    let segments = [
        // Top-left
        (Pos2::new(x0 - gap - len, y0), Pos2::new(x0 - gap, y0)),
        (Pos2::new(x0, y0 - gap - len), Pos2::new(x0, y0 - gap)),
        // Top-right
        (Pos2::new(x1 + gap, y0), Pos2::new(x1 + gap + len, y0)),
        (Pos2::new(x1, y0 - gap - len), Pos2::new(x1, y0 - gap)),
        // Bottom-left
        (Pos2::new(x0 - gap - len, y1), Pos2::new(x0 - gap, y1)),
        (Pos2::new(x0, y1 + gap), Pos2::new(x0, y1 + gap + len)),
        // Bottom-right
        (Pos2::new(x1 + gap, y1), Pos2::new(x1 + gap + len, y1)),
        (Pos2::new(x1, y1 + gap), Pos2::new(x1, y1 + gap + len)),
    ];
    for (a, b) in segments {
        painter.line_segment([a, b], stroke);
    }
}

#[cfg(test)]
mod tests;
