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
use lumaprint_cms::{RenderingIntent, WorkingColorSpace};
use lumaprint_color::{ABW_WHEEL_RANGE, AbwHighlightShift, AbwMidtone, AbwTonePreset, Rgb8};
use lumaprint_doc::{
    CanvasBackdropTone, CanvasViewMode, CenteringMode, ColorManagementMode, CropSpec,
    DisplayColorSpaceMode, ExportColorSpace, ExportFileFormat, ExportSettings, FilmstripPosition,
    FrameLineSpec, FreeComposerSpec, GalleryWrapEffect, GalleryWrapSpec, LayoutMode,
    OutputSharpening, PageListPosition, PersistentSettings, PrintJobDocument, PrintScope,
    SPOOL_DITHERING_OPTION, SizingCriterion, SlotCaptionMode, SourceImageEntry, StandardLayoutSpec,
    TemplateLayoutSpec,
};
use lumaprint_engine::{
    EngineCommand, ImportPlacement, Session, SettingsLoad, load_settings_file, save_settings_file,
    scan_folder_for_images, settings_file_path,
};
use lumaprint_geom::{
    AxisAlign, BorderlessExpandLevel, DisplayUnit, FrameAlign, MarginsMm, Orientation, RectMm,
    SizeMm, frame_pan_after_drag, frame_zoom_after_wheel,
};
use lumaprint_i18n::tr;
use lumaprint_layout::{
    SolvedPageLayout, adjust_margins_for_aspect, builtin_templates, effective_cropped_aspect,
};
use lumaprint_ui_kit::{
    CanvasView, DockGeometry, DockInfo, DockLayout, DockOutput, DockPanel, DockSide,
    IMAGE_ACTION_STRIP_HEIGHT, ImageAction, ImageActionState, ImageSection, MenuItem,
    PAGE_CARD_SPACING, PageCard, PoolAction, PoolConfig, PoolEntry, ResizeHandle, RightDockTab,
    ScreenScale, add_length_drag, add_length_drag_enabled, bottom_dock,
    build_thumbnail_color_image, card_frame, dock_section, draw_dashed_rect, draw_frame_guide,
    draw_resize_handles, draw_selection_frame, draw_sheet_rulers, fmt_mm, format_size_in_unit,
    frame_align_controls, frame_align_menu, image_action_strip, image_action_strip_frame,
    image_pool, image_section_controls, left_dock, locale_drag, locale_slider, measure_tab_width,
    menu_check, menu_entry, menu_heading, menu_note, menu_radio, menu_style, menu_sub,
    page_card_size, paint_add_card, paint_page_card, right_dock_header, rulers_toggle,
    screen_calibration_window, slot_guides_toggle, softproof_menu_entries, softproof_toolbar,
    sync_wayland_display_space, truncate_label, undo_redo_button, unit_suffix, zoom_combo,
    zoom_menu_entries,
};
pub use lumaprint_ui_kit::{
    KdeTypography, ThemeKind, Tokens, apply_theme_and_typography, install_kde_system_fonts,
    parse_kde_globals_tokens,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

// UI parts. Each module adds methods to `LumaPrintApp` (`impl LumaPrintApp`) and sees the
// crate root through `use crate::*`; free helpers shared across modules are glob-imported here.
mod canvas; // central canvas, rulers; canvas/slots.rs: slot interaction on the sheet
mod docks; // pool/filmstrip, page navigator, dock placement
mod files; // file dialogs, import, desktop drag & drop
mod input; // keyboard shortcuts, image actions, finishing drags
mod menu; // menu bar, toolbar, modal dialogs, user guide
mod screenshot; // `--generate-screenshots` scenes
mod settings_panel; // right panel: printer, layout, color, print/export
mod template_studio; // template studio wizard and free editor
use canvas::*;
use files::*;
use settings_panel::*;
use template_studio::*;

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
    DockPanel(DockPanel),
}

#[derive(Debug, Clone)]
enum NativeDialogResult {
    AddPaths(Vec<std::path::PathBuf>),
    ExportPrintFile(std::path::PathBuf),
    SelectIccProfile(std::path::PathBuf),
}

pub use lumaprint_shell::drag::{FreeSlotDragKind, FreeSlotDragState};
pub use lumaprint_shell::jobs::{JobHost, JobKind, JobStatus, Jobs};

/// The drag kind of a frame handle from the kit's hit test.
pub(crate) fn drag_kind_of_handle(handle: ResizeHandle) -> FreeSlotDragKind {
    match handle {
        ResizeHandle::Nw => FreeSlotDragKind::ResizeNW,
        ResizeHandle::Ne => FreeSlotDragKind::ResizeNE,
        ResizeHandle::Sw => FreeSlotDragKind::ResizeSW,
        ResizeHandle::Se => FreeSlotDragKind::ResizeSE,
        ResizeHandle::N => FreeSlotDragKind::ResizeN,
        ResizeHandle::S => FreeSlotDragKind::ResizeS,
        ResizeHandle::W => FreeSlotDragKind::ResizeW,
        ResizeHandle::E => FreeSlotDragKind::ResizeE,
    }
}

/// Active tab in the sticky bottom panel of the Right Dock (`[ 🖨 Drucken | 💾 Export ]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintFooterTab {
    #[default]
    Print,
    Export,
}

/// Visual feedback state for print and export actions in the sticky bottom footer.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PrintJobUiState {
    #[default]
    Idle,
    /// A print or export job runs on its own thread (progress bar with Cancel).
    Running(JobStatus),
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
    /// Zoom of the all-sheets overview (card size, relative).
    pub overview_zoom: f32,
    /// Zoom and pan of the single-sheet canvas (Fit or real size).
    pub view: CanvasView,
    /// Screen scale for the real-size zoom (monitor size from EDID, manual calibration).
    screen: ScreenScale,
    show_screen_calibration: bool,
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
    /// Pool area of the previous frame (`last_pool_rect` is rebuilt while drawing).
    prev_pool_rect: Rect,
    last_canvas_rect: Rect,
    /// Messages shown over the bottom centre of the canvas.
    notices: lumaprint_ui_kit::Notices,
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
    pub left_dock_tab: DockPanel,
    pub bottom_dock_tab: DockPanel,
    pub print_footer_tab: PrintFooterTab,
    pub print_job_ui_state: PrintJobUiState,
    /// Print, export and import jobs on their own threads (shared with the KDE shell).
    pub jobs: Jobs,
    /// Progress of the running import (shown over the canvas).
    pub import_status: Option<JobStatus>,
    /// The window was asked to close while jobs ran: the confirmation is open.
    pub confirm_quit: bool,
    /// Quitting with running jobs was confirmed.
    confirm_quit_accepted: bool,
    /// Settings file, set by `enable_settings_persistence` (unset in snapshot/test mode).
    settings_path: Option<PathBuf>,
    /// Last state written to (or read from) the settings file.
    saved_settings: Option<PersistentSettings>,
    next_settings_check: f64,
    app_icon_texture: Option<TextureHandle>,
    forced_dock_open: Option<&'static [&'static str]>,
    screenshot_step: Option<u8>,
    /// When the current screenshot scene was set up (`ctx` time), see `SCREENSHOT_SETTLE_S`.
    screenshot_settle_from: f64,
    /// Screenshot scene: open the crop popup in the next frame.
    screenshot_open_crop_popup: bool,
    /// Screenshot scene: open the align popup in the next frame.
    screenshot_open_align_popup: bool,
    /// Screen area of the image action strip and its open popup (screenshot crop).
    strip_popup_area: Option<Rect>,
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
            overview_zoom: 1.0,
            view: CanvasView::default(),
            screen: ScreenScale::default(),
            show_screen_calibration: false,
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
            prev_pool_rect: Rect::NOTHING,
            last_canvas_rect: Rect::NOTHING,
            notices: lumaprint_ui_kit::Notices::default(),
            last_slot_screen_rects: Vec::new(),
            last_nav_card_rects: Vec::new(),
            last_nav_add_rect: None,
            pending_os_dropped_paths: None,
            dialog_rx: None,
            last_rendered_preview_dpi: 0,
            slot_selected: false,
            last_visible_pool_position: FilmstripPosition::Left,
            right_dock_tab: RightDockTab::Settings,
            left_dock_tab: DockPanel::Pool,
            bottom_dock_tab: DockPanel::PageList,
            print_footer_tab: PrintFooterTab::Print,
            print_job_ui_state: PrintJobUiState::Idle,
            jobs: Jobs::default(),
            import_status: None,
            confirm_quit: false,
            confirm_quit_accepted: false,
            settings_path: None,
            saved_settings: None,
            pool_selected: false,
            next_settings_check: 0.0,
            app_icon_texture: None,
            forced_dock_open: None,
            screenshot_step: None,
            screenshot_settle_from: 0.0,
            screenshot_open_crop_popup: false,
            screenshot_open_align_popup: false,
            strip_popup_area: None,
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
                self.screen.calibration = settings.screen_pixels_per_mm;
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
                let message = match backup {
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
                self.notices.error(message);
            }
        }
        self.saved_settings = Some(self.current_settings());
        self.settings_path = Some(path);
    }

    fn current_settings(&self) -> PersistentSettings {
        let mut settings = self.session.persistent_settings();
        settings.ui_theme = Some(self.theme_kind.settings_key());
        settings.ui_scale = Some(self.ui_scale);
        settings.screen_pixels_per_mm = self.screen.calibration;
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
            self.notices
                .error(tr!("Could not save settings: {error}", error = e));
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

    fn exec(&mut self, cmd: EngineCommand) {
        let _ = self.exec_ok(cmd);
    }

    /// Like `exec`, and tells whether the command succeeded.
    fn exec_ok(&mut self, cmd: EngineCommand) -> bool {
        match &cmd {
            EngineCommand::AssignImageToSlot {
                image_id: Some(_), ..
            }
            | EngineCommand::AssignImageToPageSlot {
                image_id: Some(_), ..
            }
            | EngineCommand::PlacePoolImageOnSheet { .. }
            | EngineCommand::ImportAndPlaceOnSheet { .. }
            | EngineCommand::AddDecodedImage { place: Some(_), .. }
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
        let result = self.session.execute(cmd);
        self.dirty_preview = true;
        match result {
            Ok(()) => true,
            Err(e) => {
                self.notices.error(e.to_string());
                false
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

    /// Renders the complete UI into `ctx` (callable both from `eframe::App` and offscreen tests).
    pub fn render_ui(&mut self, ctx: &Context) {
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()))
        {
            self.last_drag_pos = Some(pos);
        }
        self.ensure_theme_and_fonts(ctx);
        self.handle_keyboard_shortcuts(ctx);
        self.poll_native_dialog(ctx);
        self.poll_jobs(ctx);
        self.handle_os_dropped_files(ctx);
        self.sync_wayland_color_management();
        self.ensure_thumbnails(ctx);
        self.refresh_preview_if_needed(ctx);

        self.last_slot_screen_rects.clear();
        self.last_nav_card_rects.clear();
        self.last_nav_add_rect = None;
        self.prev_pool_rect = std::mem::replace(&mut self.last_pool_rect, Rect::NOTHING);

        self.draw_top_menu_and_toolbar(ctx);

        // 1. Full-width bottom dock (sheet list and/or pool set to full width)
        self.draw_bottom_dock_panel(ctx, None);

        // 2. Right dock (print settings + optional image pool tab, or slim strip when collapsed)
        self.draw_right_settings_panel(ctx);

        // 3. Left dock (image pool and/or sheet list, or slim strip when collapsed)
        self.draw_left_dock(ctx);

        // 4. Central Bogen Workspace (+ In-Canvas Bottom Dock when Bogenliste is BottomInCanvas or Pool is Bottom while Bogenliste is Left)
        self.draw_central_canvas(ctx);
        self.finish_active_drag_if_released(ctx);
        self.draw_drag_tooltip(ctx);
        self.draw_modals(ctx);
        self.draw_notices(ctx);
        self.draw_import_progress(ctx);
        self.handle_close_while_jobs_run(ctx);
    }

    /// Notices from the engine and the UI over the bottom centre of the canvas (not in the
    /// documentation screenshots).
    fn draw_notices(&mut self, ctx: &Context) {
        for notice in self.session.take_notices() {
            match notice {
                lumaprint_engine::EngineNotice::Info(text) => self.notices.info(text),
                lumaprint_engine::EngineNotice::Error(text) => self.notices.error(text),
            }
        }
        if self.screenshot_step.is_some() {
            self.notices.clear();
            return;
        }
        let area = if self.last_canvas_rect.is_positive() {
            self.last_canvas_rect
        } else {
            ctx.screen_rect()
        };
        let t = self.tokens;
        lumaprint_ui_kit::notices_overlay(ctx, &t, area, &mut self.notices);
    }
}

/// Jobs add their images through the app's command path; failures become notices.
impl JobHost for LumaPrintApp {
    fn exec_job_command(&mut self, cmd: EngineCommand) -> bool {
        self.exec_ok(cmd)
    }
    fn job_error(&mut self, message: String) {
        self.notices.error(message);
    }
}

impl eframe::App for LumaPrintApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // One undo step per gesture (slider drag, frame drag, run of wheel steps).
        self.session
            .set_undo_gesture(lumaprint_ui_kit::edit_gesture(ctx));
        self.screen.refresh(ctx);
        self.view.points_per_mm = self.screen.points_per_mm(ctx.pixels_per_point());
        self.render_ui(ctx);
        let now = ctx.input(|i| i.time);
        self.autosave_settings(now, false);
        self.handle_screenshot_step(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Quit was confirmed: stop the jobs (a sheet already given to CUPS stays queued).
        self.jobs
            .cancel_all_and_wait(std::time::Duration::from_secs(10));
        self.autosave_settings(f64::MAX, true);
    }
}

#[cfg(test)]
mod tests;
