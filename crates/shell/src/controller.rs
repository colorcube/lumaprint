//! Interactive controller of a native GUI shell: owns the engine [`Session`] plus the UI state
//! the engine does not know (selection, running drags), and turns pointer input in sheet
//! millimetres into engine commands. The KDE shell drives it through `lumaprint-ffi`; every
//! document change still goes through [`Session::execute`].

use crate::drag::{
    FreeSlotDragKind, FreeSlotDragState, compute_shift_crop_drag, compute_std_free_drag_rect,
    hit_test_handles_mm,
};
use crate::studio::TemplateStudioState;
use lumaprint_doc::{
    CanvasViewMode, CenteringMode, CropSpec, LayoutMode, PersistentSettings, SizingCriterion,
    SourceImageEntry,
};
use lumaprint_engine::{
    EngineCommand, EngineNotice, Session, SettingsLoad, load_settings_file, save_settings_file,
    settings_file_path,
};
use lumaprint_geom::{FrameAlign, RectMm, SizeMm, frame_pan_after_drag, frame_zoom_after_wheel};
use lumaprint_i18n::tr;
use lumaprint_layout::{SolvedImageSlot, SolvedPageLayout, effective_cropped_aspect};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Handle catch radius and edge band in screen pixels (same as the egui shell).
pub const HANDLE_HIT_RADIUS_PX: f64 = 14.0;
pub const EDGE_HIT_BAND_PX: f64 = 7.0;

/// Keyboard modifiers of a pointer event.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modifiers {
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub ctrl: bool,
}

/// A message for the notification area of the shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub error: bool,
    pub text: String,
}

/// What is dragged between the views of the shell (pool, canvas, sheet list).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DragPayload {
    PoolImage(u64),
    PageSlot {
        page_index: usize,
        slot_index: usize,
        image_id: u64,
    },
    ReorderPage(usize),
}

/// Where a [`DragPayload`] is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum DropTarget {
    /// On a sheet in the canvas at a point in sheet millimetres.
    Canvas {
        page_index: usize,
        x_mm: f64,
        y_mm: f64,
    },
    /// On a card of the sheet list.
    PageCard(usize),
    /// On the "new sheet" card of the sheet list.
    NewPageCard,
    /// On the image pool.
    Pool,
}

/// The drag the canvas runs between `drag_start` and `drag_end`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CanvasDrag {
    /// Moving or resizing a frame (standard layout or gang sheet).
    Frame {
        page_index: usize,
        state: FreeSlotDragState,
        rotated_90: bool,
    },
    /// Shift + handle: cropping or uncropping the image.
    ShiftCrop {
        page_index: usize,
        slot_index: usize,
        image_id: u64,
        state: FreeSlotDragState,
        initial_crop: CropSpec,
        rotated_90: bool,
    },
    /// Shift + drag inside a frame: panning an image that overflows its frame.
    Pan {
        image_id: u64,
        last_mm: (f64, f64),
        frame_mm: (f64, f64),
        overflows: (bool, bool),
    },
}

/// The answer to `drag_start`: what the shell must do with the drag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DragStart {
    /// Nothing under the pointer.
    None,
    /// The controller handles the drag (`drag_move`/`drag_end`); show `cursor`.
    Internal { cursor: String },
    /// The shell starts a drag and drop operation with this payload.
    DragAndDrop(DragPayload),
}

/// Information for the context menu of a frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotContext {
    pub page_index: usize,
    pub slot_index: usize,
    pub image_id: Option<u64>,
    /// `"standard"`, `"gang"`, `"template"`, `"gallery"`, `"panorama"`.
    pub layout: String,
    pub size_mm: SizeMm,
    /// The standard sheet has a fixed frame (`SizingCriterion::Frame`): `size_mm` is the frame,
    /// not the image inside it, and it has no aspect lock.
    pub frame: bool,
    pub keep_aspect: bool,
    pub image_aspect: f64,
    pub original: Option<(SizeMm, f64)>,
    pub fill: bool,
    pub align: FrameAlign,
    /// Name of the active pool image that an empty slot offers to place.
    pub pool_image_name: Option<String>,
    pub pool_image_id: Option<u64>,
}

/// UI operations that are not a single engine command: the shell sends them as JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ShellAction {
    RotateImage {
        image_id: u64,
        delta_deg: i32,
    },
    FlipImage {
        image_id: u64,
        horizontal: bool,
    },
    SetImageAlign {
        image_id: u64,
        align: FrameAlign,
    },
    SetImageFit {
        image_id: u64,
        fill: bool,
    },
    /// Delete key: empties the selected slot, else removes the selected pool image.
    DeleteSelection,
    /// Selects a pool image (click in the pool).
    SelectPoolImage {
        image_id: u64,
    },
    /// Selects a frame on the active or another sheet.
    SelectSlot {
        page_index: usize,
        slot_index: usize,
        has_image: bool,
    },
    ClearSelection,
    Drop {
        payload: DragPayload,
        target: DropTarget,
        alt: bool,
    },
    /// Standard layout: centering mode, keeping the image where it is.
    StdSetCentering(CenteringMode),
    /// Standard layout: size criterion, converted without a jump.
    StdSetCriterion(SizingCriterion),
    /// Standard layout: one margin (`0 top, 1 bottom, 2 left, 3 right`), coupled to the image
    /// aspect when proportions are locked.
    StdSetMargin {
        edge: u8,
        value_mm: f64,
    },
    /// Standard layout: image or frame width/height (linked when locked in image-size mode).
    StdSetSize {
        width_mm: Option<f64>,
        height_mm: Option<f64>,
    },
    /// Standard layout: frame format preset, turned to the frame's orientation.
    StdSetFramePreset {
        width_mm: f64,
        height_mm: f64,
    },
    /// Standard layout: original size from the image file.
    StdOriginalSize,
    /// Size of a frame in the context menu (gang sheet and standard layout).
    SetSlotSize {
        page_index: usize,
        slot_index: Option<usize>,
        width_mm: f64,
        height_mm: f64,
        orient_to_image: bool,
    },
    /// Width or height from the frame size dialog, linked to the image aspect when locked.
    SetSlotSizeLinked {
        page_index: usize,
        slot_index: usize,
        width_mm: Option<f64>,
        height_mm: Option<f64>,
    },
    SetKeepAspect {
        page_index: usize,
        keep: bool,
    },
    /// Edits a field of the document that is pure view state (no undo step), as egui does.
    SetViewState(ViewState),
    /// Groups the following commands into one undo step until `EndGesture`.
    BeginGesture,
    EndGesture,
    /// Template studio operations.
    Studio(StudioOp),
}

/// Operations of the template studio dialog. Positions are sheet millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StudioOp {
    /// "Template studio (new…)" for the active template sheet.
    OpenNew,
    /// "Edit current…": the active template in the free slot editor.
    OpenCurrent,
    /// Replaces the whole studio state (form fields of the dialog).
    SetState(Box<TemplateStudioState>),
    Press {
        x_mm: f64,
        y_mm: f64,
        shift: bool,
        mm_per_px: f64,
    },
    DragTo {
        x_mm: f64,
        y_mm: f64,
    },
    Click {
        x_mm: f64,
        y_mm: f64,
        shift: bool,
        mm_per_px: f64,
    },
    Release,
    Merge,
    Unmerge,
    ToggleDisabled,
    EnterFreeMode,
    AddStamp {
        width_mm: f64,
        height_mm: f64,
    },
    DuplicateSelected,
    DeleteSelected,
    SetOrientation(lumaprint_geom::Orientation),
    QuickTemplate(u8),
    /// Saves the template and applies the studio's orientation.
    Save,
}

/// View settings the egui shell writes into the document directly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ViewState {
    ShowRulers(bool),
    ShowSlotGuides(bool),
    DisplayUnit(lumaprint_geom::DisplayUnit),
    CanvasBackdrop(lumaprint_doc::CanvasBackdropTone),
    PoolFilterUnassignedOnly(bool),
    ResolvedDisplaySpace(lumaprint_cms::WorkingColorSpace),
}

/// The controller of a native GUI shell.
pub struct Controller {
    pub session: Session,
    /// A frame on the active sheet is selected (it shows its outline and handles).
    pub slot_selected: bool,
    /// The last click selected a pool image (Delete removes it).
    pub pool_selected: bool,
    pub studio: TemplateStudioState,
    drag: Option<CanvasDrag>,
    notices: Vec<Notice>,
    next_gesture: u64,
    /// Increases with every change, so the shell knows when to refresh its views.
    generation: u64,
    settings_path: Option<PathBuf>,
    saved_settings: Option<PersistentSettings>,
    /// Shell settings of the egui shell in the shared settings file, written back unchanged.
    foreign_settings: Option<PersistentSettings>,
}

impl Default for Controller {
    fn default() -> Self {
        Self::new(Session::new())
    }
}

impl Controller {
    #[must_use]
    pub fn new(session: Session) -> Self {
        Self {
            session,
            slot_selected: false,
            pool_selected: false,
            studio: TemplateStudioState::default(),
            drag: None,
            notices: Vec::new(),
            next_gesture: 1,
            generation: 1,
            settings_path: None,
            saved_settings: None,
            foreign_settings: None,
        }
    }

    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Marks the views as outdated.
    pub fn touch(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.notices.push(Notice {
            error: false,
            text: text.into(),
        });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.notices.push(Notice {
            error: true,
            text: text.into(),
        });
    }

    /// Notices of the shell and the engine since the last call.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        let mut out = std::mem::take(&mut self.notices);
        out.extend(self.session.take_notices().into_iter().map(|n| match n {
            EngineNotice::Info(text) => Notice { error: false, text },
            EngineNotice::Error(text) => Notice { error: true, text },
        }));
        out
    }

    /// Runs an engine command, updates the selection like the egui shell, and reports errors.
    pub fn exec(&mut self, cmd: EngineCommand) -> bool {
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
            | EngineCommand::SelectSlot { .. } => self.slot_selected = true,
            EngineCommand::AssignImageToSlot { image_id: None, .. }
            | EngineCommand::AssignImageToPageSlot { image_id: None, .. }
            | EngineCommand::ClearPageSlots { .. } => self.slot_selected = false,
            _ => {}
        }
        self.touch();
        match self.session.execute(cmd) {
            Ok(()) => true,
            Err(e) => {
                self.error(e.to_string());
                false
            }
        }
    }

    // ---------------------------------------------------------------- settings

    /// Restores the settings of the last run from the settings file shared with the egui
    /// shell and enables saving.
    pub fn enable_settings_persistence(&mut self) {
        let Some(path) = settings_file_path() else {
            return;
        };
        self.enable_settings_persistence_at(path);
    }

    /// [`Self::enable_settings_persistence`] with an explicit file (tests).
    pub fn enable_settings_persistence_at(&mut self, path: PathBuf) {
        match load_settings_file(&path) {
            SettingsLoad::Loaded(settings) => {
                self.session.apply_persistent_settings(&settings);
                self.foreign_settings = Some(*settings);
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
                self.error(message);
            }
        }
        self.saved_settings = Some(self.current_settings());
        self.settings_path = Some(path);
        self.touch();
    }

    fn current_settings(&self) -> PersistentSettings {
        let mut settings = self.session.persistent_settings();
        if let Some(foreign) = &self.foreign_settings {
            settings.ui_theme.clone_from(&foreign.ui_theme);
            settings.ui_scale = foreign.ui_scale;
            settings.language.clone_from(&foreign.language);
            settings.screen_pixels_per_mm = foreign.screen_pixels_per_mm;
        }
        settings
    }

    /// Writes the settings file if something changed since the last save.
    pub fn save_settings_if_changed(&mut self) {
        let Some(path) = self.settings_path.clone() else {
            return;
        };
        let current = self.current_settings();
        if self.saved_settings.as_ref() == Some(&current) {
            return;
        }
        if let Err(e) = save_settings_file(&path, &current) {
            self.error(tr!("Could not save settings: {error}", error = e));
        }
        self.saved_settings = Some(current);
    }

    /// Screen calibration (pixels per millimetre) shared with the egui shell.
    #[must_use]
    pub fn screen_pixels_per_mm(&self) -> Option<f32> {
        self.foreign_settings
            .as_ref()
            .and_then(|s| s.screen_pixels_per_mm)
    }

    pub fn set_screen_pixels_per_mm(&mut self, value: Option<f32>) {
        let foreign = self.foreign_settings.get_or_insert_with(|| {
            let mut s = self.session.persistent_settings();
            s.ui_theme = None;
            s.ui_scale = None;
            s.language = None;
            s.screen_pixels_per_mm = None;
            s
        });
        foreign.screen_pixels_per_mm = value.filter(|v| v.is_finite() && *v > 0.5);
    }

    // ---------------------------------------------------------------- helpers

    fn image(&self, image_id: u64) -> Option<&SourceImageEntry> {
        self.session.doc.images.iter().find(|i| i.id == image_id)
    }

    fn edit_crop(&mut self, image_id: u64, edit: impl FnOnce(&mut CropSpec)) {
        if let Some(img) = self.image(image_id) {
            let mut crop = img.crop;
            edit(&mut crop);
            self.exec(EngineCommand::SetImageCrop { image_id, crop });
        }
    }

    /// The solved layout of `page_index`.
    #[must_use]
    pub fn solved(&self, page_index: usize) -> SolvedPageLayout {
        if page_index == self.session.doc.active_page_index {
            self.session.solve_layout()
        } else {
            self.session.solve_layout_at(page_index)
        }
    }

    fn select_page_if_needed(&mut self, page_index: usize) {
        if page_index != self.session.doc.active_page_index {
            self.exec(EngineCommand::SelectPage { page_index });
        }
    }

    fn single_page(&self) -> bool {
        self.session.doc.canvas_view_mode == CanvasViewMode::SinglePage
    }

    /// Whether a frame with an image can be resized / moved by dragging (egui rules).
    fn frame_edit_rights(&self, page_index: usize, slot_index: usize) -> (bool, bool) {
        let is_active_slot = page_index == self.session.doc.active_page_index
            && slot_index == self.session.doc.active_slot_index;
        match self.session.doc.page_layout(page_index) {
            LayoutMode::Standard(spec) => {
                let can_resize = !(self.session.doc.printer.borderless && spec.fit_to_scale)
                    && self.single_page();
                (
                    can_resize,
                    can_resize && spec.centering != CenteringMode::Center,
                )
            }
            LayoutMode::FreeComposer(_) => (
                self.single_page() && is_active_slot && self.slot_selected,
                false,
            ),
            _ => (false, false),
        }
    }

    fn can_shift_crop(&self, page_index: usize) -> bool {
        self.single_page()
            && matches!(
                self.session.doc.page_layout(page_index),
                LayoutMode::Standard(_) | LayoutMode::Template(_) | LayoutMode::FreeComposer(_)
            )
    }

    /// The frame under `pos` (topmost first): image frames catch handles `handle_mm` around
    /// their image, empty frames their slot rectangle.
    fn slot_at(
        &self,
        solved: &SolvedPageLayout,
        page_index: usize,
        pos: (f64, f64),
        handle_mm: f64,
    ) -> Option<SolvedImageSlot> {
        solved
            .slots
            .iter()
            .rev()
            .find(|slot| {
                let r = if slot.assigned_image_id.is_some() {
                    let (can_resize, _) = self.frame_edit_rights(page_index, slot.slot_index);
                    let grow = if can_resize || self.can_shift_crop(page_index) {
                        handle_mm
                    } else {
                        0.0
                    };
                    expand(slot.image_draw_rect_mm, grow)
                } else {
                    slot.slot_rect_mm
                };
                contains(r, pos)
            })
            .cloned()
    }

    // ---------------------------------------------------------------- canvas pointer

    /// Cursor for the pointer at `pos` on `page_index` (`mm_per_px` converts the catch radii).
    #[must_use]
    pub fn hover_cursor(
        &self,
        page_index: usize,
        pos: (f64, f64),
        mods: Modifiers,
        mm_per_px: f64,
    ) -> String {
        if let Some(drag) = self.drag {
            return match drag {
                CanvasDrag::Frame { state, .. } | CanvasDrag::ShiftCrop { state, .. } => {
                    if state.kind == FreeSlotDragKind::Move {
                        "grabbing".into()
                    } else {
                        state.kind.cursor().into()
                    }
                }
                CanvasDrag::Pan { .. } => "grabbing".into(),
            };
        }
        let solved = self.solved(page_index);
        let handle = HANDLE_HIT_RADIUS_PX * mm_per_px;
        let band = EDGE_HIT_BAND_PX * mm_per_px;
        let Some(slot) = self.slot_at(&solved, page_index, pos, handle) else {
            return "default".into();
        };
        if slot.assigned_image_id.is_none() {
            return "default".into();
        }
        let (can_resize, can_move) = self.frame_edit_rights(page_index, slot.slot_index);
        let shift_crop = mods.shift && self.can_shift_crop(page_index);
        if (can_resize && !mods.shift) || shift_crop {
            if let Some(kind) = hit_test_handles_mm(slot.image_draw_rect_mm, pos, handle, band) {
                return kind.cursor().into();
            }
            if !mods.shift && can_move && contains(slot.image_draw_rect_mm, pos) {
                return "grab".into();
            }
        }
        "default".into()
    }

    /// Whether the selected frame shows its 8 handles (and which frame that is).
    #[must_use]
    pub fn handles_visible(&self, page_index: usize, slot_index: usize, shift: bool) -> bool {
        let (can_resize, _) = self.frame_edit_rights(page_index, slot_index);
        let crop_here = matches!(self.drag, Some(CanvasDrag::ShiftCrop { page_index: p, slot_index: s, .. }) if p == page_index && s == slot_index);
        can_resize || (shift && self.can_shift_crop(page_index)) || crop_here
    }

    /// A click (press and release without drag) at `pos`: selects the frame under it.
    pub fn click(&mut self, page_index: usize, pos: (f64, f64), mm_per_px: f64) {
        let solved = self.solved(page_index);
        let handle = HANDLE_HIT_RADIUS_PX * mm_per_px;
        match self.slot_at(&solved, page_index, pos, handle) {
            Some(slot) => {
                self.select_page_if_needed(page_index);
                self.session.doc.active_slot_index = slot.slot_index;
                self.slot_selected = slot.assigned_image_id.is_some();
            }
            None => {
                self.select_page_if_needed(page_index);
                self.slot_selected = false;
            }
        }
        self.pool_selected = false;
        self.touch();
    }

    /// A double click at `pos`: returns the image to open in the crop dialog.
    pub fn double_click(
        &mut self,
        page_index: usize,
        pos: (f64, f64),
        mm_per_px: f64,
    ) -> Option<u64> {
        let solved = self.solved(page_index);
        let slot = self.slot_at(&solved, page_index, pos, HANDLE_HIT_RADIUS_PX * mm_per_px)?;
        let image_id = slot.assigned_image_id?;
        self.select_page_if_needed(page_index);
        self.session.doc.active_slot_index = slot.slot_index;
        self.slot_selected = true;
        if let Some(index) = self
            .session
            .doc
            .images
            .iter()
            .position(|i| i.id == image_id)
        {
            self.exec(EngineCommand::SelectActiveImage { index });
        }
        Some(image_id)
    }

    /// The pointer moved by more than the drag distance after a press at `pos`.
    pub fn drag_start(
        &mut self,
        page_index: usize,
        pos: (f64, f64),
        mods: Modifiers,
        mm_per_px: f64,
    ) -> DragStart {
        self.drag = None;
        let solved = self.solved(page_index);
        let handle = HANDLE_HIT_RADIUS_PX * mm_per_px;
        let band = EDGE_HIT_BAND_PX * mm_per_px;
        let Some(slot) = self.slot_at(&solved, page_index, pos, handle) else {
            return DragStart::None;
        };
        let Some(image_id) = slot.assigned_image_id else {
            return DragStart::None;
        };
        self.select_page_if_needed(page_index);
        self.session.doc.active_slot_index = slot.slot_index;
        self.slot_selected = true;
        self.pool_selected = false;
        self.touch();
        let img_r = slot.image_draw_rect_mm;
        let (can_resize, can_move) = self.frame_edit_rights(page_index, slot.slot_index);
        let slot_payload = DragStart::DragAndDrop(DragPayload::PageSlot {
            page_index,
            slot_index: slot.slot_index,
            image_id,
        });

        if mods.shift && self.can_shift_crop(page_index) {
            if let Some(kind) = hit_test_handles_mm(img_r, pos, handle, band)
                && let Some(img) = self.image(image_id)
            {
                let initial_crop = img.crop;
                self.begin_gesture();
                self.drag = Some(CanvasDrag::ShiftCrop {
                    page_index,
                    slot_index: slot.slot_index,
                    image_id,
                    state: FreeSlotDragState {
                        slot_index: slot.slot_index,
                        kind,
                        start_pointer_mm: pos,
                        initial_rect_mm: img_r,
                    },
                    initial_crop,
                    rotated_90: slot.rotated_90,
                });
                return DragStart::Internal {
                    cursor: kind.cursor().into(),
                };
            }
            let min_mm = 4.0 * mm_per_px;
            let overflows = (
                slot.uv_rect[2] < 0.999 && img_r.width_mm > min_mm,
                slot.uv_rect[3] < 0.999 && img_r.height_mm > min_mm,
            );
            if overflows.0 || overflows.1 {
                self.begin_gesture();
                self.drag = Some(CanvasDrag::Pan {
                    image_id,
                    last_mm: pos,
                    frame_mm: (img_r.width_mm.max(min_mm), img_r.height_mm.max(min_mm)),
                    overflows,
                });
                return DragStart::Internal {
                    cursor: "grabbing".into(),
                };
            }
            return DragStart::None;
        }
        if can_resize {
            let kind = hit_test_handles_mm(img_r, pos, handle, band)
                .or(can_move.then_some(FreeSlotDragKind::Move));
            if let Some(kind) = kind {
                self.begin_gesture();
                self.drag = Some(CanvasDrag::Frame {
                    page_index,
                    state: FreeSlotDragState {
                        slot_index: slot.slot_index,
                        kind,
                        start_pointer_mm: pos,
                        initial_rect_mm: img_r,
                    },
                    rotated_90: slot.rotated_90,
                });
                let cursor = if kind == FreeSlotDragKind::Move {
                    "grabbing"
                } else {
                    kind.cursor()
                };
                return DragStart::Internal {
                    cursor: cursor.into(),
                };
            }
        }
        slot_payload
    }

    /// The pointer of a running internal drag moved to `pos`.
    pub fn drag_move(&mut self, pos: (f64, f64)) {
        let Some(drag) = self.drag else {
            return;
        };
        match drag {
            CanvasDrag::Frame {
                page_index,
                state,
                rotated_90,
            } => self.frame_drag_to(page_index, state, rotated_90, pos),
            CanvasDrag::ShiftCrop {
                page_index,
                slot_index,
                image_id,
                state,
                initial_crop,
                rotated_90,
            } => {
                let paper = self.solved(page_index).paper_size_mm;
                let (crop, rect) = compute_shift_crop_drag(
                    state.initial_rect_mm,
                    initial_crop,
                    rotated_90,
                    state.kind,
                    pos.0 - state.start_pointer_mm.0,
                    pos.1 - state.start_pointer_mm.1,
                    paper.width_mm,
                    paper.height_mm,
                );
                self.select_page_if_needed(page_index);
                self.exec(EngineCommand::SetImageCrop { image_id, crop });
                self.apply_frame_rect(page_index, slot_index, rect, rotated_90, paper);
            }
            CanvasDrag::Pan {
                image_id,
                last_mm,
                frame_mm,
                overflows,
            } => {
                let fraction = (
                    (pos.0 - last_mm.0) / frame_mm.0,
                    (pos.1 - last_mm.1) / frame_mm.1,
                );
                if fraction.0.abs() + fraction.1.abs() > 1e-6 {
                    self.edit_crop(image_id, |crop| {
                        let (x, y) = frame_pan_after_drag(
                            (crop.pan_x, crop.pan_y),
                            fraction,
                            crop.slot_zoom,
                            overflows,
                        );
                        crop.pan_x = x;
                        crop.pan_y = y;
                    });
                }
                self.drag = Some(CanvasDrag::Pan {
                    image_id,
                    last_mm: pos,
                    frame_mm,
                    overflows,
                });
            }
        }
    }

    fn frame_drag_to(
        &mut self,
        page_index: usize,
        state: FreeSlotDragState,
        rotated_90: bool,
        pos: (f64, f64),
    ) {
        let paper = self.solved(page_index).paper_size_mm;
        let dx = pos.0 - state.start_pointer_mm.0;
        let dy = pos.1 - state.start_pointer_mm.1;
        match self.session.doc.page_layout(page_index).clone() {
            LayoutMode::Standard(spec) => {
                let next = compute_std_free_drag_rect(
                    state.initial_rect_mm,
                    state.kind,
                    dx,
                    dy,
                    paper.width_mm,
                    paper.height_mm,
                    spec.keep_aspect_ratio && spec.criterion != SizingCriterion::Frame,
                    spec.centering,
                );
                self.select_page_if_needed(page_index);
                self.apply_frame_rect(page_index, state.slot_index, next, rotated_90, paper);
            }
            LayoutMode::FreeComposer(comp) => {
                let next = compute_std_free_drag_rect(
                    state.initial_rect_mm,
                    state.kind,
                    dx,
                    dy,
                    paper.width_mm,
                    paper.height_mm,
                    comp.keep_aspect_ratio,
                    CenteringMode::None,
                );
                self.select_page_if_needed(page_index);
                self.apply_frame_rect(page_index, state.slot_index, next, rotated_90, paper);
            }
            _ => {}
        }
    }

    /// Writes a dragged frame rectangle into the layout (standard: manual rect and margins;
    /// gang sheet: the slot size).
    fn apply_frame_rect(
        &mut self,
        page_index: usize,
        slot_index: usize,
        rect: RectMm,
        rotated_90: bool,
        paper: SizeMm,
    ) {
        match self.session.doc.page_layout(page_index).clone() {
            LayoutMode::Standard(mut spec) => {
                spec.manual_rect_mm = rect;
                spec.margins_mm.left_mm = rect.x_mm;
                spec.margins_mm.top_mm = rect.y_mm;
                spec.margins_mm.right_mm = (paper.width_mm - rect.right_mm()).max(0.0);
                spec.margins_mm.bottom_mm = (paper.height_mm - rect.bottom_mm()).max(0.0);
                self.exec(EngineCommand::SetLayoutMode(LayoutMode::Standard(spec)));
            }
            LayoutMode::FreeComposer(_) => {
                let size_mm = if rotated_90 {
                    SizeMm {
                        width_mm: rect.height_mm,
                        height_mm: rect.width_mm,
                    }
                } else {
                    SizeMm {
                        width_mm: rect.width_mm,
                        height_mm: rect.height_mm,
                    }
                };
                self.exec(EngineCommand::SetComposerSlotSize {
                    page_index,
                    slot_index: Some(slot_index),
                    size_mm,
                    orient_to_image: false,
                });
            }
            _ => {}
        }
    }

    /// Ends a running internal drag.
    pub fn drag_end(&mut self) {
        if self.drag.take().is_some() {
            self.end_gesture();
            self.touch();
        }
    }

    /// Whether an internal drag runs.
    #[must_use]
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Shift + wheel over a frame with an image zooms the image inside the frame. Returns
    /// `true` when the wheel step was used.
    pub fn wheel(
        &mut self,
        page_index: usize,
        pos: (f64, f64),
        delta: f64,
        mods: Modifiers,
    ) -> bool {
        if !mods.shift || mods.ctrl || delta.abs() < 0.01 {
            return false;
        }
        let solved = self.solved(page_index);
        let Some(slot) = solved
            .slots
            .iter()
            .rev()
            .find(|s| contains(s.slot_rect_mm, pos) && s.assigned_image_id.is_some())
        else {
            return false;
        };
        let Some(image_id) = slot.assigned_image_id else {
            return false;
        };
        self.slot_selected = true;
        self.edit_crop(image_id, |crop| {
            let (zoom, (x, y)) = frame_zoom_after_wheel(
                crop.slot_zoom,
                (crop.pan_x, crop.pan_y),
                crop.fill_slot,
                delta,
            );
            crop.slot_zoom = zoom;
            crop.pan_x = x;
            crop.pan_y = y;
        });
        true
    }

    /// The slot index under `pos` for drops (slot rectangles, topmost first).
    #[must_use]
    pub fn drop_slot_at(&self, page_index: usize, pos: (f64, f64)) -> Option<usize> {
        self.solved(page_index)
            .slots
            .iter()
            .rev()
            .find(|s| contains(s.slot_rect_mm, pos))
            .map(|s| s.slot_index)
    }

    /// Context menu information for the frame under `pos`.
    #[must_use]
    pub fn slot_context(
        &mut self,
        page_index: usize,
        pos: (f64, f64),
        mm_per_px: f64,
    ) -> Option<SlotContext> {
        let solved = self.solved(page_index);
        let slot = self.slot_at(&solved, page_index, pos, HANDLE_HIT_RADIUS_PX * mm_per_px)?;
        if slot.assigned_image_id.is_some() {
            self.select_page_if_needed(page_index);
            self.session.doc.active_slot_index = slot.slot_index;
            self.slot_selected = true;
            self.touch();
        }
        let layout = self.session.doc.page_layout(page_index).clone();
        let img = slot
            .assigned_image_id
            .and_then(|id| self.image(id))
            .cloned();
        let size_mm = match (&layout, &img) {
            (LayoutMode::FreeComposer(comp), Some(img)) => {
                comp.effective_slot_size_mm(slot.slot_index, img)
            }
            (LayoutMode::FreeComposer(_), None) => SizeMm {
                width_mm: slot.slot_rect_mm.width_mm,
                height_mm: slot.slot_rect_mm.height_mm,
            },
            (LayoutMode::Standard(s), _) if s.criterion == SizingCriterion::Frame => SizeMm {
                width_mm: slot.slot_rect_mm.width_mm,
                height_mm: slot.slot_rect_mm.height_mm,
            },
            _ => SizeMm {
                width_mm: slot.image_draw_rect_mm.width_mm,
                height_mm: slot.image_draw_rect_mm.height_mm,
            },
        };
        let frame =
            matches!(&layout, LayoutMode::Standard(s) if s.criterion == SizingCriterion::Frame);
        let keep_aspect = match &layout {
            LayoutMode::FreeComposer(c) => c.keep_aspect_ratio,
            LayoutMode::Standard(s) => s.keep_aspect_ratio && !frame,
            _ => true,
        };
        let pool = self
            .session
            .doc
            .images
            .get(self.session.doc.active_image_index);
        Some(SlotContext {
            page_index,
            slot_index: slot.slot_index,
            image_id: slot.assigned_image_id,
            layout: layout_key(&layout).into(),
            size_mm,
            frame,
            keep_aspect,
            image_aspect: img
                .as_ref()
                .map(effective_cropped_aspect)
                .unwrap_or(1.5)
                .max(0.05),
            original: img.as_ref().and_then(SourceImageEntry::original_size_mm),
            fill: img.as_ref().is_some_and(|i| i.crop.fill_slot),
            align: img.as_ref().map(|i| i.crop.align).unwrap_or_default(),
            pool_image_name: pool.map(|p| p.display_name.clone()),
            pool_image_id: pool.map(|p| p.id),
        })
    }

    // ---------------------------------------------------------------- gestures

    pub fn begin_gesture(&mut self) {
        let id = self.next_gesture;
        self.next_gesture = self.next_gesture.wrapping_add(1);
        self.session.set_undo_gesture(Some(id));
    }

    pub fn end_gesture(&mut self) {
        self.session.set_undo_gesture(None);
    }

    // ---------------------------------------------------------------- actions

    /// Runs a [`ShellAction`].
    pub fn action(&mut self, action: ShellAction) {
        match action {
            ShellAction::RotateImage {
                image_id,
                delta_deg,
            } => self.edit_crop(image_id, |crop| {
                crop.rotation_deg =
                    (i32::from(crop.rotation_deg) + delta_deg).rem_euclid(360) as u16;
            }),
            ShellAction::FlipImage {
                image_id,
                horizontal,
            } => self.edit_crop(image_id, |crop| {
                if horizontal {
                    crop.flip_horizontal = !crop.flip_horizontal;
                } else {
                    crop.flip_vertical = !crop.flip_vertical;
                }
            }),
            ShellAction::SetImageAlign { image_id, align } => {
                self.edit_crop(image_id, |crop| crop.align = align);
            }
            ShellAction::SetImageFit { image_id, fill } => self.edit_crop(image_id, |crop| {
                crop.fill_slot = fill;
                crop.slot_zoom = 1.0;
                crop.pan_x = 0.0;
                crop.pan_y = 0.0;
            }),
            ShellAction::DeleteSelection => self.delete_selection(),
            ShellAction::SelectPoolImage { image_id } => {
                if let Some(index) = self
                    .session
                    .doc
                    .images
                    .iter()
                    .position(|i| i.id == image_id)
                {
                    self.exec(EngineCommand::SelectActiveImage { index });
                    self.pool_selected = true;
                    self.slot_selected = false;
                }
            }
            ShellAction::SelectSlot {
                page_index,
                slot_index,
                has_image,
            } => {
                self.select_page_if_needed(page_index);
                self.session.doc.active_slot_index = slot_index;
                self.slot_selected = has_image;
                self.pool_selected = false;
                self.touch();
            }
            ShellAction::ClearSelection => {
                self.slot_selected = false;
                self.pool_selected = false;
                self.touch();
            }
            ShellAction::Drop {
                payload,
                target,
                alt,
            } => self.drop(payload, target, alt),
            ShellAction::StdSetCentering(mode) => self.std_set_centering(mode),
            ShellAction::StdSetCriterion(criterion) => self.std_set_criterion(criterion),
            ShellAction::StdSetMargin { edge, value_mm } => self.std_set_margin(edge, value_mm),
            ShellAction::StdSetSize {
                width_mm,
                height_mm,
            } => self.std_set_size(width_mm, height_mm),
            ShellAction::StdSetFramePreset {
                width_mm,
                height_mm,
            } => self.std_set_frame_preset(width_mm, height_mm),
            ShellAction::StdOriginalSize => self.std_original_size(),
            ShellAction::SetSlotSize {
                page_index,
                slot_index,
                width_mm,
                height_mm,
                orient_to_image,
            } => {
                self.exec(EngineCommand::SetComposerSlotSize {
                    page_index,
                    slot_index,
                    size_mm: SizeMm {
                        width_mm: width_mm.clamp(10.0, 800.0),
                        height_mm: height_mm.clamp(10.0, 800.0),
                    },
                    orient_to_image,
                });
            }
            ShellAction::SetSlotSizeLinked {
                page_index,
                slot_index,
                width_mm,
                height_mm,
            } => self.set_slot_size_linked(page_index, slot_index, width_mm, height_mm),
            ShellAction::SetKeepAspect { page_index, keep } => {
                match self.session.doc.page_layout(page_index).clone() {
                    LayoutMode::FreeComposer(mut comp) => {
                        comp.keep_aspect_ratio = keep;
                        self.select_page_if_needed(page_index);
                        self.exec(EngineCommand::SetLayoutMode(LayoutMode::FreeComposer(comp)));
                    }
                    LayoutMode::Standard(mut s) => {
                        s.keep_aspect_ratio = keep;
                        self.select_page_if_needed(page_index);
                        self.exec(EngineCommand::SetLayoutMode(LayoutMode::Standard(s)));
                    }
                    _ => {}
                }
            }
            ShellAction::SetViewState(state) => {
                let doc = &mut self.session.doc;
                match state {
                    ViewState::ShowRulers(v) => doc.show_rulers = v,
                    ViewState::ShowSlotGuides(v) => doc.show_slot_guides = v,
                    ViewState::DisplayUnit(v) => doc.display_unit = v,
                    ViewState::CanvasBackdrop(v) => doc.canvas_backdrop = v,
                    ViewState::PoolFilterUnassignedOnly(v) => doc.pool_filter_unassigned_only = v,
                    ViewState::ResolvedDisplaySpace(v) => doc.color.resolved_display_space = v,
                }
                self.touch();
            }
            ShellAction::BeginGesture => self.begin_gesture(),
            ShellAction::EndGesture => self.end_gesture(),
            ShellAction::Studio(op) => self.studio_op(op),
        }
    }

    /// Paper size and printable area of the template studio.
    #[must_use]
    pub fn studio_paper(&self) -> (SizeMm, RectMm) {
        crate::studio::studio_paper_and_printable_mm(&self.session.doc, self.studio.orientation)
    }

    fn studio_op(&mut self, op: StudioOp) {
        let (paper, printable) = self.studio_paper();
        let st = &mut self.studio;
        match op {
            StudioOp::OpenNew | StudioOp::OpenCurrent => {
                let spec = match &self.session.doc.layout {
                    LayoutMode::Template(spec) => spec.clone(),
                    _ => lumaprint_doc::TemplateLayoutSpec::default(),
                };
                self.studio = if op == StudioOp::OpenNew {
                    crate::studio::studio_for_new_template(&self.session.doc, &spec)
                } else {
                    crate::studio::studio_for_current_template(&self.session.doc, &spec)
                };
            }
            StudioOp::SetState(state) => {
                *st = *state;
                st.rows = st.rows.clamp(1, 10);
                st.cols = st.cols.clamp(1, 10);
                st.sanitize_grid_bounds();
            }
            StudioOp::Press {
                x_mm,
                y_mm,
                shift: _,
                mm_per_px,
            } => {
                if st.is_free_mode {
                    st.press_free(
                        (x_mm, y_mm),
                        HANDLE_HIT_RADIUS_PX * mm_per_px,
                        EDGE_HIT_BAND_PX * mm_per_px,
                    );
                } else if let Some(cell) = st.cell_at(paper, (x_mm, y_mm)) {
                    st.start_cell_drag(cell);
                }
            }
            StudioOp::DragTo { x_mm, y_mm } => {
                if st.is_free_mode {
                    st.drag_free_slot_to((x_mm, y_mm), paper, printable);
                } else if let Some(cell) = st.cell_at(paper, (x_mm, y_mm)) {
                    st.drag_cells_to(cell);
                }
            }
            StudioOp::Click {
                x_mm,
                y_mm,
                shift,
                mm_per_px,
            } => {
                if st.is_free_mode {
                    st.selected_free_slot = st
                        .free_slot_hit(
                            (x_mm, y_mm),
                            HANDLE_HIT_RADIUS_PX * mm_per_px,
                            EDGE_HIT_BAND_PX * mm_per_px,
                        )
                        .map(|(i, _, _)| i);
                    st.release();
                } else if let Some(cell) = st.cell_at(paper, (x_mm, y_mm)) {
                    st.drag_start_cell = None;
                    st.click_cell(cell, shift);
                }
            }
            StudioOp::Release => st.release(),
            StudioOp::Merge => st.merge_selected_cells(),
            StudioOp::Unmerge => st.unmerge_selected_cells(),
            StudioOp::ToggleDisabled => st.toggle_selected_cells_disabled(),
            StudioOp::EnterFreeMode => st.enter_free_mode(paper),
            StudioOp::AddStamp {
                width_mm,
                height_mm,
            } => st.add_free_stamp(width_mm, height_mm, paper),
            StudioOp::DuplicateSelected => st.duplicate_selected(paper),
            StudioOp::DeleteSelected => st.delete_selected(),
            StudioOp::SetOrientation(o) => st.set_orientation(o),
            StudioOp::QuickTemplate(which) => st.apply_quick_template(which),
            StudioOp::Save => {
                let orientation = st.orientation;
                let tpl = st.build_layout_template(paper, printable);
                self.exec(EngineCommand::SaveCustomTemplate(tpl));
                self.exec(EngineCommand::SetOrientation(orientation));
            }
        }
        self.touch();
    }

    fn delete_selection(&mut self) {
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

    /// Drag and drop between pool, canvas and sheet list (same rules as the egui shell).
    pub fn drop(&mut self, payload: DragPayload, target: DropTarget, alt: bool) {
        match target {
            DropTarget::Canvas {
                page_index,
                x_mm,
                y_mm,
            } => {
                if let Some(slot_index) = self.drop_slot_at(page_index, (x_mm, y_mm)) {
                    match payload {
                        DragPayload::PoolImage(image_id) => {
                            let gang = matches!(
                                self.session.doc.page_layout(page_index),
                                LayoutMode::FreeComposer(_)
                            );
                            if gang && !alt {
                                self.exec(EngineCommand::PlacePoolImageOnSheet {
                                    image_id,
                                    page_index,
                                    slot_index: None,
                                });
                            } else {
                                self.exec(EngineCommand::AssignImageToPageSlot {
                                    page_index,
                                    slot_index,
                                    image_id: Some(image_id),
                                });
                            }
                            return;
                        }
                        DragPayload::PageSlot {
                            page_index: src_page,
                            slot_index: src_slot,
                            ..
                        } if (src_page, src_slot) != (page_index, slot_index) => {
                            self.exec(EngineCommand::SwapPageSlots {
                                page_a: src_page,
                                slot_a: src_slot,
                                page_b: page_index,
                                slot_b: slot_index,
                            });
                            return;
                        }
                        _ => {}
                    }
                }
                if let DragPayload::PoolImage(image_id) = payload {
                    self.exec(EngineCommand::PlacePoolImageOnSheet {
                        image_id,
                        page_index,
                        slot_index: None,
                    });
                }
            }
            DropTarget::NewPageCard => {
                if let DragPayload::PoolImage(image_id) = payload {
                    self.exec(EngineCommand::AddPage {
                        initial_image_id: Some(image_id),
                    });
                }
            }
            DropTarget::PageCard(page_index) => match payload {
                DragPayload::PoolImage(image_id) => {
                    self.exec(EngineCommand::PlacePoolImageOnSheet {
                        image_id,
                        page_index,
                        slot_index: None,
                    });
                }
                DragPayload::ReorderPage(from_index) if from_index != page_index => {
                    self.exec(EngineCommand::MovePage {
                        from_index,
                        to_index: page_index,
                    });
                }
                _ => {}
            },
            DropTarget::Pool => {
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
                }
            }
        }
    }

    // ---------------------------------------------------------------- standard layout

    /// Facts about the image on the active standard sheet that the layout panel needs.
    #[must_use]
    pub fn std_context(&self) -> StdContext {
        let doc = &self.session.doc;
        let active_img = doc
            .slot_assignments
            .first()
            .copied()
            .flatten()
            .and_then(|id| self.image(id));
        let solved = self.session.solve_layout();
        let (keep, fit_to_scale) = match &doc.layout {
            LayoutMode::Standard(s) => (s.keep_aspect_ratio, s.fit_to_scale),
            _ => (false, false),
        };
        let aspect = active_img.map(effective_cropped_aspect);
        let fill = active_img.is_some_and(|i| i.crop.fill_slot)
            || (doc.printer.borderless && fit_to_scale);
        StdContext {
            aspect,
            original: active_img.and_then(SourceImageEntry::original_size_mm),
            proportional_margins: !fill && keep && aspect.is_some(),
            paper_size_mm: solved.paper_size_mm,
            draw_rect_mm: solved.slots.first().map(|s| s.image_draw_rect_mm),
        }
    }

    fn std_spec(&self) -> Option<lumaprint_doc::StandardLayoutSpec> {
        match &self.session.doc.layout {
            LayoutMode::Standard(s) => Some(s.clone()),
            _ => None,
        }
    }

    fn set_std(&mut self, spec: lumaprint_doc::StandardLayoutSpec) {
        self.exec(EngineCommand::SetLayoutMode(LayoutMode::Standard(spec)));
    }

    /// The margins the panel shows: in proportional margin mode the real image margins.
    #[must_use]
    pub fn std_displayed_margins(&self) -> Option<lumaprint_geom::MarginsMm> {
        let spec = self.std_spec()?;
        let ctx = self.std_context();
        let mut m = spec.margins_mm;
        if spec.criterion == SizingCriterion::Margin
            && ctx.proportional_margins
            && let Some(r) = ctx.draw_rect_mm
        {
            let p = ctx.paper_size_mm;
            m.left_mm = round1(r.x_mm);
            m.top_mm = round1(r.y_mm);
            m.right_mm = round1((p.width_mm - r.right_mm()).max(0.0));
            m.bottom_mm = round1((p.height_mm - r.bottom_mm()).max(0.0));
        }
        Some(m)
    }

    fn std_set_centering(&mut self, mode: CenteringMode) {
        let Some(mut spec) = self.std_spec() else {
            return;
        };
        if spec.centering == mode {
            return;
        }
        let ctx = self.std_context();
        spec.centering = mode;
        if let Some(r) = ctx.draw_rect_mm {
            let pw = ctx.paper_size_mm.width_mm;
            let ph = ctx.paper_size_mm.height_mm;
            spec.manual_rect_mm = r;
            if matches!(mode, CenteringMode::Center | CenteringMode::Horizontal) {
                let mx = (pw - r.width_mm).max(0.0) * 0.5;
                spec.margins_mm.left_mm = mx;
                spec.margins_mm.right_mm = mx;
            } else {
                spec.margins_mm.left_mm = r.x_mm;
                spec.margins_mm.right_mm = (pw - r.right_mm()).max(0.0);
            }
            if matches!(mode, CenteringMode::Center | CenteringMode::Vertical) {
                let my = (ph - r.height_mm).max(0.0) * 0.5;
                spec.margins_mm.top_mm = my;
                spec.margins_mm.bottom_mm = my;
            } else {
                spec.margins_mm.top_mm = r.y_mm;
                spec.margins_mm.bottom_mm = (ph - r.bottom_mm()).max(0.0);
            }
        }
        self.set_std(spec);
    }

    fn std_set_criterion(&mut self, criterion: SizingCriterion) {
        let Some(mut spec) = self.std_spec() else {
            return;
        };
        let prev = spec.criterion;
        if prev == criterion {
            return;
        }
        let ctx = self.std_context();
        spec.criterion = criterion;
        if let Some(r) = ctx.draw_rect_mm {
            let pw = ctx.paper_size_mm.width_mm;
            let ph = ctx.paper_size_mm.height_mm;
            let sized = |c| matches!(c, SizingCriterion::ImageSize | SizingCriterion::Frame);
            if prev == SizingCriterion::Margin && sized(criterion) {
                spec.manual_rect_mm = RectMm::new(
                    round1(r.x_mm),
                    round1(r.y_mm),
                    round1(r.width_mm),
                    round1(r.height_mm),
                );
            } else if sized(prev) && criterion == SizingCriterion::Margin {
                spec.margins_mm.left_mm = round1(r.x_mm);
                spec.margins_mm.top_mm = round1(r.y_mm);
                spec.margins_mm.right_mm = round1((pw - r.right_mm()).max(0.0));
                spec.margins_mm.bottom_mm = round1((ph - r.bottom_mm()).max(0.0));
            }
        }
        self.set_std(spec);
    }

    fn std_set_margin(&mut self, edge: u8, value_mm: f64) {
        let Some(mut spec) = self.std_spec() else {
            return;
        };
        let Some(mut margins) = self.std_displayed_margins() else {
            return;
        };
        let value = value_mm.clamp(0.0, 800.0);
        match edge {
            0 => margins.top_mm = value,
            1 => margins.bottom_mm = value,
            2 => margins.left_mm = value,
            3 => margins.right_mm = value,
            _ => return,
        }
        let ctx = self.std_context();
        if ctx.proportional_margins
            && let Some(aspect) = ctx.aspect
        {
            margins = lumaprint_layout::adjust_margins_for_aspect(
                margins,
                ctx.paper_size_mm,
                aspect,
                edge,
            );
        }
        spec.margins_mm = margins;
        self.set_std(spec);
    }

    fn std_set_size(&mut self, width_mm: Option<f64>, height_mm: Option<f64>) {
        let Some(mut spec) = self.std_spec() else {
            return;
        };
        let ctx = self.std_context();
        let link = spec.criterion == SizingCriterion::ImageSize && spec.keep_aspect_ratio;
        if let Some(w) = width_mm {
            spec.manual_rect_mm.width_mm = w.clamp(10.0, 600.0);
            if link && let Some(aspect) = ctx.aspect {
                spec.manual_rect_mm.height_mm = round1(spec.manual_rect_mm.width_mm / aspect);
            }
        } else if let Some(h) = height_mm {
            spec.manual_rect_mm.height_mm = h.clamp(10.0, 800.0);
            if link && let Some(aspect) = ctx.aspect {
                spec.manual_rect_mm.width_mm = round1(spec.manual_rect_mm.height_mm * aspect);
            }
        } else {
            return;
        }
        self.set_std(spec);
    }

    fn std_set_frame_preset(&mut self, width_mm: f64, height_mm: f64) {
        let Some(mut spec) = self.std_spec() else {
            return;
        };
        let landscape_frame = spec.manual_rect_mm.width_mm > spec.manual_rect_mm.height_mm;
        let (w, h) = if landscape_frame && height_mm > width_mm {
            (height_mm, width_mm)
        } else {
            (width_mm, height_mm)
        };
        spec.manual_rect_mm.width_mm = w;
        spec.manual_rect_mm.height_mm = h;
        self.set_std(spec);
    }

    fn std_original_size(&mut self) {
        let Some(mut spec) = self.std_spec() else {
            return;
        };
        let Some((orig, _)) = self.std_context().original else {
            return;
        };
        spec.criterion = SizingCriterion::ImageSize;
        spec.manual_rect_mm.width_mm = orig.width_mm;
        spec.manual_rect_mm.height_mm = orig.height_mm;
        self.set_std(spec);
    }

    fn set_slot_size_linked(
        &mut self,
        page_index: usize,
        slot_index: usize,
        width_mm: Option<f64>,
        height_mm: Option<f64>,
    ) {
        let solved = self.solved(page_index);
        let Some(slot) = solved.slots.iter().find(|s| s.slot_index == slot_index) else {
            return;
        };
        let layout = self.session.doc.page_layout(page_index).clone();
        let img = slot
            .assigned_image_id
            .and_then(|id| self.image(id))
            .cloned();
        let mut size = match (&layout, &img) {
            (LayoutMode::FreeComposer(comp), Some(img)) => {
                comp.effective_slot_size_mm(slot_index, img)
            }
            _ => SizeMm {
                width_mm: slot.image_draw_rect_mm.width_mm,
                height_mm: slot.image_draw_rect_mm.height_mm,
            },
        };
        let keep = match &layout {
            LayoutMode::FreeComposer(c) => c.keep_aspect_ratio,
            LayoutMode::Standard(s) => s.keep_aspect_ratio,
            _ => true,
        };
        let aspect = img
            .as_ref()
            .map(effective_cropped_aspect)
            .unwrap_or(1.5)
            .max(0.05);
        if let Some(w) = width_mm {
            size.width_mm = w.clamp(10.0, 800.0);
            if keep {
                size.height_mm = (size.width_mm / aspect).clamp(10.0, 800.0);
            }
        } else if let Some(h) = height_mm {
            size.height_mm = h.clamp(10.0, 800.0);
            if keep {
                size.width_mm = (size.height_mm * aspect).clamp(10.0, 800.0);
            }
        } else {
            return;
        }
        self.exec(EngineCommand::SetComposerSlotSize {
            page_index,
            slot_index: Some(slot_index),
            size_mm: size,
            orient_to_image: false,
        });
    }
}

/// Facts about the image on the active standard sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StdContext {
    pub aspect: Option<f64>,
    pub original: Option<(SizeMm, f64)>,
    pub proportional_margins: bool,
    pub paper_size_mm: SizeMm,
    pub draw_rect_mm: Option<RectMm>,
}

/// Short key of a layout kind for the shells.
#[must_use]
pub fn layout_key(layout: &LayoutMode) -> &'static str {
    match layout {
        LayoutMode::Standard(_) => "standard",
        LayoutMode::Template(_) => "template",
        LayoutMode::GalleryWrap(_) => "gallery",
        LayoutMode::Panorama(_) => "panorama",
        LayoutMode::FreeComposer(_) => "gang",
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn contains(r: RectMm, p: (f64, f64)) -> bool {
    p.0 >= r.x_mm && p.0 <= r.right_mm() && p.1 >= r.y_mm && p.1 <= r.bottom_mm()
}

fn expand(r: RectMm, by: f64) -> RectMm {
    RectMm::new(
        r.x_mm - by,
        r.y_mm - by,
        r.width_mm + 2.0 * by,
        r.height_mm + 2.0 * by,
    )
}

/// Result of a print or export run for the feedback banner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobFeedback {
    pub ok: bool,
    pub message: String,
}

impl Controller {
    /// Sends the print job to the printer at 720 dpi (synchronous, like the egui shell).
    pub fn print(&mut self) -> JobFeedback {
        let result = self.session.send_print_job_to_printer(720);
        self.touch();
        match result {
            Ok(message) => JobFeedback { ok: true, message },
            Err(e) => JobFeedback {
                ok: false,
                message: match e {
                    lumaprint_engine::EngineError::Cups(ce) => ce.to_string(),
                    lumaprint_engine::EngineError::InvalidParam(msg) => msg,
                    other => tr!("Print error: {error}", error = other),
                },
            },
        }
    }

    /// Exports the sheet(s) as a 16-bit file; adds the format's extension when `path` has none.
    pub fn export(&mut self, path: &str) -> JobFeedback {
        let mut path = PathBuf::from(path);
        if path.extension().is_none() {
            path.set_extension(self.session.doc.export.format.extension());
        }
        let shown = path.to_string_lossy().into_owned();
        let dpi = self.session.doc.export.dpi.max(72);
        match self.session.export_print_file(&path, dpi) {
            Ok(()) => JobFeedback {
                ok: true,
                message: tr!(
                    "Sheet ({dpi} dpi) exported to '{path}'.",
                    dpi = dpi,
                    path = shown
                ),
            },
            Err(e) => JobFeedback {
                ok: false,
                message: tr!("Export error: {error}", error = e),
            },
        }
    }

    /// Queries ink levels and printer state over IPP.
    pub fn refresh_printer_status(&mut self) {
        self.session.refresh_printer_status(800);
        self.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumaprint_doc::StandardLayoutSpec;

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

    fn first_slot(c: &Controller) -> SolvedImageSlot {
        c.session
            .solve_layout()
            .slots
            .first()
            .cloned()
            .expect("slot")
    }

    #[test]
    fn slot_context_reports_a_fixed_frame_as_frame_size() {
        let mut c = demo();
        let mut spec = StandardLayoutSpec {
            criterion: SizingCriterion::Frame,
            ..StandardLayoutSpec::default()
        };
        spec.manual_rect_mm.width_mm = 150.0;
        spec.manual_rect_mm.height_mm = 150.0;
        c.exec(EngineCommand::SetLayoutMode(LayoutMode::Standard(spec)));
        let r = first_slot(&c).slot_rect_mm;
        let ctx = c
            .slot_context(
                0,
                (r.x_mm + r.width_mm / 2.0, r.y_mm + r.height_mm / 2.0),
                0.3,
            )
            .expect("frame under the pointer");
        assert!(ctx.frame);
        assert!(!ctx.keep_aspect);
        assert!(
            (ctx.size_mm.width_mm - 150.0).abs() < 0.01,
            "{:?}",
            ctx.size_mm
        );
        assert!(
            (ctx.size_mm.height_mm - 150.0).abs() < 0.01,
            "{:?}",
            ctx.size_mm
        );
    }

    #[test]
    fn click_selects_and_empty_paper_deselects() {
        let mut c = demo();
        let r = first_slot(&c).image_draw_rect_mm;
        c.click(
            0,
            (r.x_mm + r.width_mm / 2.0, r.y_mm + r.height_mm / 2.0),
            0.3,
        );
        assert!(c.slot_selected);
        c.click(0, (-50.0, -50.0), 0.3);
        assert!(!c.slot_selected);
    }

    #[test]
    fn dragging_a_corner_resizes_in_one_undo_step() {
        let mut c = demo();
        let mut spec = StandardLayoutSpec {
            centering: CenteringMode::None,
            criterion: SizingCriterion::ImageSize,
            keep_aspect_ratio: false,
            ..StandardLayoutSpec::default()
        };
        spec.manual_rect_mm = RectMm::new(30.0, 30.0, 100.0, 80.0);
        c.exec(EngineCommand::SetLayoutMode(LayoutMode::Standard(spec)));
        let undo_before = c.session.can_undo();
        let r = first_slot(&c).image_draw_rect_mm;
        let corner = (r.right_mm(), r.bottom_mm());
        let start = c.drag_start(0, corner, Modifiers::default(), 0.3);
        assert!(matches!(start, DragStart::Internal { .. }), "{start:?}");
        c.drag_move((corner.0 + 10.0, corner.1 + 5.0));
        c.drag_move((corner.0 + 20.0, corner.1 + 10.0));
        c.drag_end();
        let after = first_slot(&c).image_draw_rect_mm;
        assert!(after.height_mm > r.height_mm + 5.0, "{after:?} {r:?}");
        assert!(undo_before);
        c.exec(EngineCommand::Undo);
        let undone = first_slot(&c).image_draw_rect_mm;
        assert!(
            (undone.width_mm - r.width_mm).abs() < 0.6,
            "one undo step restores"
        );
    }

    #[test]
    fn interior_drag_in_centered_layout_starts_drag_and_drop() {
        let mut c = demo();
        let r = first_slot(&c).image_draw_rect_mm;
        let start = c.drag_start(
            0,
            (r.x_mm + r.width_mm / 2.0, r.y_mm + r.height_mm / 2.0),
            Modifiers::default(),
            0.3,
        );
        assert!(matches!(
            start,
            DragStart::DragAndDrop(DragPayload::PageSlot { slot_index: 0, .. })
        ));
    }

    #[test]
    fn dropping_a_slot_on_the_pool_unassigns_it() {
        let mut c = demo();
        c.drop(
            DragPayload::PageSlot {
                page_index: 0,
                slot_index: 0,
                image_id: 2,
            },
            DropTarget::Pool,
            false,
        );
        assert_eq!(
            c.session.doc.slot_assignments.first().copied().flatten(),
            None
        );
        c.drop(
            DragPayload::PoolImage(1),
            DropTarget::Canvas {
                page_index: 0,
                x_mm: 100.0,
                y_mm: 140.0,
            },
            false,
        );
        assert_eq!(
            c.session.doc.slot_assignments.first().copied().flatten(),
            Some(1)
        );
    }

    #[test]
    fn rotate_and_delete_selection() {
        let mut c = demo();
        let before = c.image(2).map(|i| i.crop.rotation_deg).unwrap_or_default();
        c.action(ShellAction::RotateImage {
            image_id: 2,
            delta_deg: -90,
        });
        let rot = c.image(2).map(|i| i.crop.rotation_deg);
        assert_eq!(rot, Some((before + 270) % 360));
        c.action(ShellAction::SelectSlot {
            page_index: 0,
            slot_index: 0,
            has_image: true,
        });
        c.action(ShellAction::DeleteSelection);
        assert_eq!(
            c.session.doc.slot_assignments.first().copied().flatten(),
            None
        );
    }

    #[test]
    fn centering_change_keeps_the_image_in_place() {
        let mut c = demo();
        let before = first_slot(&c).image_draw_rect_mm;
        c.action(ShellAction::StdSetCriterion(SizingCriterion::ImageSize));
        c.action(ShellAction::StdSetCentering(CenteringMode::None));
        let after = first_slot(&c).image_draw_rect_mm;
        assert!(
            (before.x_mm - after.x_mm).abs() < 0.2,
            "{before:?} {after:?}"
        );
        assert!((before.width_mm - after.width_mm).abs() < 0.2);
    }

    #[test]
    fn studio_save_adds_a_custom_template() {
        let mut c = demo();
        c.exec(EngineCommand::SetLayoutMode(LayoutMode::Template(
            lumaprint_doc::TemplateLayoutSpec::default(),
        )));
        c.action(ShellAction::Studio(StudioOp::OpenNew));
        c.action(ShellAction::Studio(StudioOp::EnterFreeMode));
        assert!(c.studio.is_free_mode);
        let n = c.studio.free_slots_mm.len();
        c.action(ShellAction::Studio(StudioOp::AddStamp {
            width_mm: 100.0,
            height_mm: 150.0,
        }));
        assert_eq!(c.studio.free_slots_mm.len(), n + 1);
        let before = c.session.doc.user_backup.custom_templates.len();
        c.action(ShellAction::Studio(StudioOp::Save));
        assert_eq!(c.session.doc.user_backup.custom_templates.len(), before + 1);
    }

    #[test]
    fn shell_actions_round_trip_as_json() {
        let a = ShellAction::Drop {
            payload: DragPayload::PoolImage(3),
            target: DropTarget::PageCard(1),
            alt: false,
        };
        let text = serde_json::to_string(&a).expect("json");
        let back: ShellAction = serde_json::from_str(&text).expect("parse");
        assert_eq!(a, back);
    }

    #[test]
    fn import_confirmations_are_not_shown_but_failures_are() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("a.png");
        lumaprint_codecs::save_png8_with_dpi(8, 8, &[100u8; 8 * 8 * 3], 300, &path).expect("png");
        let mut c = Controller::default();
        c.exec(EngineCommand::ImportImageFiles {
            paths: vec![path.display().to_string()],
        });
        assert_eq!(c.session.doc.images.len(), 1);
        assert!(c.take_notices().is_empty());
        c.exec(EngineCommand::ImportImageFiles {
            paths: vec![dir.path().join("missing.png").display().to_string()],
        });
        assert!(c.take_notices().iter().any(|n| n.error));
    }

    #[test]
    fn settings_keep_the_egui_shell_fields() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("settings.json");
        let mut s = Session::new().persistent_settings();
        s.ui_theme = Some("pro-dark".into());
        s.language = Some("de".into());
        save_settings_file(&path, &s).expect("save");
        let mut c = Controller::default();
        c.enable_settings_persistence_at(path.clone());
        c.action(ShellAction::SetViewState(ViewState::ShowRulers(
            !c.session.doc.show_rulers,
        )));
        c.save_settings_if_changed();
        match load_settings_file(&path) {
            SettingsLoad::Loaded(back) => {
                assert_eq!(back.ui_theme.as_deref(), Some("pro-dark"));
                assert_eq!(back.language.as_deref(), Some("de"));
            }
            _ => panic!("settings not saved"),
        }
    }
}
