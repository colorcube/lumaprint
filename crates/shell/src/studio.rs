//! Template studio model: the grid & bento wizard (stage 1) and the free slot editor
//! (stage 2), independent of the GUI toolkit.

use crate::drag::{FreeSlotDragKind, FreeSlotDragState};
use lumaprint_doc::{LayoutTemplate, PrintJobDocument, SlotCaptionMode, TemplateLayoutSpec};
use lumaprint_geom::{BorderlessExpandLevel, MarginsMm, Orientation, RectMm, SizeMm};
use lumaprint_i18n::tr;
use lumaprint_layout::{builtin_templates, resolve_paper_and_printable_area};
use serde::{Deserialize, Serialize};

/// Interactive 2-stage **Vorlagen-Studio** state:
/// - **Stage 1 (`is_free_mode == false`):** Parametric Grid & Bento Wizard (`1..=10 × 1..=10`, margins, gaps, interactive cell merge/unmerge, empty cells, presets).
/// - **Stage 2 (`is_free_mode == true`):** One-way transition to Free Slot Editor (mouse move/resize with magnet snapping, manual `mm` inspector, standard photo size stamps).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateStudioState {
    pub editing_id: Option<String>,
    pub name: String,
    pub orientation: Orientation,
    pub is_free_mode: bool,
    // Stage 1: Grid & Bento Wizard
    pub rows: usize,
    pub cols: usize,
    pub uniform_margins: bool,
    pub margins_mm: MarginsMm,
    pub gap_h_mm: f64,
    pub gap_v_mm: f64,
    /// Inclusive merged cell spans `[r0, c0, r1, c1]`.
    pub merged_regions: Vec<[usize; 4]>,
    /// Disabled (whitespace) cells `(r, c)`.
    pub disabled_cells: Vec<(usize, usize)>,
    /// Currently selected cell range `[r0, c0, r1, c1]` in Stage 1.
    pub selected_cells: Option<[usize; 4]>,
    pub drag_start_cell: Option<(usize, usize)>,
    // Stage 2: Free Slot Editor
    pub free_slots_mm: Vec<RectMm>,
    pub selected_free_slot: Option<usize>,
    pub snap_enabled: bool,
    pub active_free_drag: Option<FreeSlotDragState>,
    pub snap_guide_x_mm: Option<f64>,
    pub snap_guide_y_mm: Option<f64>,
    // Global Template Options
    pub cut_marks: bool,
    pub caption_mode: SlotCaptionMode,
}

impl Default for TemplateStudioState {
    fn default() -> Self {
        Self {
            editing_id: None,
            name: String::from(tr!("Bento template 2×2")),
            orientation: Orientation::Portrait,
            is_free_mode: false,
            rows: 2,
            cols: 2,
            uniform_margins: true,
            margins_mm: MarginsMm::uniform(10.0),
            gap_h_mm: 5.0,
            gap_v_mm: 5.0,
            merged_regions: Vec::new(),
            disabled_cells: Vec::new(),
            selected_cells: Some([0, 0, 0, 0]),
            drag_start_cell: None,
            free_slots_mm: Vec::new(),
            selected_free_slot: None,
            snap_enabled: true,
            active_free_drag: None,
            snap_guide_x_mm: None,
            snap_guide_y_mm: None,
            cut_marks: false,
            caption_mode: SlotCaptionMode::None,
        }
    }
}

impl TemplateStudioState {
    /// Clamps merged regions and disabled cells when `rows` or `cols` decreases.
    pub fn sanitize_grid_bounds(&mut self) {
        let max_r = self.rows.saturating_sub(1);
        let max_c = self.cols.saturating_sub(1);
        self.merged_regions.retain_mut(|[r0, c0, r1, c1]| {
            if *r0 > max_r || *c0 > max_c {
                return false;
            }
            *r1 = (*r1).min(max_r);
            *c1 = (*c1).min(max_c);
            *r1 > *r0 || *c1 > *c0
        });
        self.disabled_cells
            .retain(|&(r, c)| r <= max_r && c <= max_c);
        if let Some([r0, c0, r1, c1]) = &mut self.selected_cells {
            *r0 = (*r0).min(max_r);
            *c0 = (*c0).min(max_c);
            *r1 = (*r1).min(max_r).max(*r0);
            *c1 = (*c1).min(max_c).max(*c0);
        }
    }

    /// Computes the individual cell rectangle `(row, col)` in `mm` on `paper_size_mm`.
    pub fn grid_cell_rect_mm(&self, paper_size_mm: SizeMm, row: usize, col: usize) -> RectMm {
        let rows = self.rows.clamp(1, 10);
        let cols = self.cols.clamp(1, 10);
        let x0 = self.margins_mm.left_mm;
        let y0 = self.margins_mm.top_mm;
        let avail_w =
            (paper_size_mm.width_mm - self.margins_mm.left_mm - self.margins_mm.right_mm).max(20.0);
        let avail_h =
            (paper_size_mm.height_mm - self.margins_mm.top_mm - self.margins_mm.bottom_mm)
                .max(20.0);
        let total_gap_w = self.gap_h_mm * ((cols.saturating_sub(1)) as f64);
        let total_gap_h = self.gap_v_mm * ((rows.saturating_sub(1)) as f64);
        let cell_w = ((avail_w - total_gap_w) / (cols as f64)).max(4.0);
        let cell_h = ((avail_h - total_gap_h) / (rows as f64)).max(4.0);
        RectMm::new(
            x0 + (col as f64) * (cell_w + self.gap_h_mm),
            y0 + (row as f64) * (cell_h + self.gap_v_mm),
            cell_w,
            cell_h,
        )
    }

    /// Computes the spanned rectangle `[r0, c0, r1, c1]` in `mm` on `paper_size_mm`.
    pub fn grid_span_rect_mm(&self, paper_size_mm: SizeMm, [r0, c0, r1, c1]: [usize; 4]) -> RectMm {
        let tl = self.grid_cell_rect_mm(paper_size_mm, r0, c0);
        let br = self.grid_cell_rect_mm(paper_size_mm, r1, c1);
        RectMm::new(
            tl.x_mm,
            tl.y_mm,
            (br.right_mm() - tl.x_mm).max(4.0),
            (br.bottom_mm() - tl.y_mm).max(4.0),
        )
    }

    /// Computes all active Stage 1 Bento slots in reading order (`top-to-bottom, left-to-right`) as `(span, RectMm)`.
    pub fn compute_bento_slots_mm(&self, paper_size_mm: SizeMm) -> Vec<([usize; 4], RectMm)> {
        let rows = self.rows.clamp(1, 10);
        let cols = self.cols.clamp(1, 10);
        let mut visited = vec![vec![false; cols]; rows];
        let mut out = Vec::new();

        for r in 0..rows {
            for c in 0..cols {
                if visited[r][c] {
                    continue;
                }
                if let Some(&[r0, c0, r1, c1]) = self
                    .merged_regions
                    .iter()
                    .find(|&&[r0, c0, r1, c1]| r >= r0 && r <= r1 && c >= c0 && c <= c1)
                {
                    for row_vis in &mut visited[r0..=r1.min(rows - 1)] {
                        for cell_vis in &mut row_vis[c0..=c1.min(cols - 1)] {
                            *cell_vis = true;
                        }
                    }
                    let is_disabled = self.disabled_cells.contains(&(r0, c0));
                    if !is_disabled {
                        let span = [r0, c0, r1.min(rows - 1), c1.min(cols - 1)];
                        out.push((span, self.grid_span_rect_mm(paper_size_mm, span)));
                    }
                } else {
                    visited[r][c] = true;
                    if !self.disabled_cells.contains(&(r, c)) {
                        let span = [r, c, r, c];
                        out.push((span, self.grid_cell_rect_mm(paper_size_mm, r, c)));
                    }
                }
            }
        }
        out
    }

    /// Merges the currently selected cell range `[r0, c0, r1, c1]` into a single Bento slot.
    pub fn merge_selected_cells(&mut self) {
        let Some([r0, c0, r1, c1]) = self.selected_cells else {
            return;
        };
        if r0 == r1 && c0 == c1 {
            return;
        }
        // Remove any existing merged region that overlaps `[r0, c0, r1, c1]`
        self.merged_regions
            .retain(|&[mr0, mc0, mr1, mc1]| mr1 < r0 || mr0 > r1 || mc1 < c0 || mc0 > c1);
        // Clear disabled flags inside the merged span
        self.disabled_cells
            .retain(|&(dr, dc)| dr < r0 || dr > r1 || dc < c0 || dc > c1);
        self.merged_regions.push([r0, c0, r1, c1]);
    }

    /// Splits any merged region overlapping `selected_cells` back into individual grid cells.
    pub fn unmerge_selected_cells(&mut self) {
        let Some([r0, c0, r1, c1]) = self.selected_cells else {
            return;
        };
        self.merged_regions
            .retain(|&[mr0, mc0, mr1, mc1]| mr1 < r0 || mr0 > r1 || mc1 < c0 || mc0 > c1);
    }

    /// Toggles whether the selected cell(s) are empty whitespace or active image slots.
    pub fn toggle_selected_cells_disabled(&mut self) {
        let Some([r0, c0, r1, c1]) = self.selected_cells else {
            return;
        };
        let mut any_disabled = false;
        for r in r0..=r1 {
            for c in c0..=c1 {
                if self.disabled_cells.contains(&(r, c)) {
                    any_disabled = true;
                }
            }
        }
        if any_disabled {
            self.disabled_cells
                .retain(|&(dr, dc)| dr < r0 || dr > r1 || dc < c0 || dc > c1);
        } else {
            for r in r0..=r1 {
                for c in c0..=c1 {
                    if !self.disabled_cells.contains(&(r, c)) {
                        self.disabled_cells.push((r, c));
                    }
                }
            }
        }
    }

    /// Converts Stage 1 Bento slots into Stage 2 Free Millimeter Slots (one-way switch!).
    pub fn enter_free_mode(&mut self, paper_size_mm: SizeMm) {
        if self.is_free_mode {
            return;
        }
        let bento_slots: Vec<RectMm> = self
            .compute_bento_slots_mm(paper_size_mm)
            .into_iter()
            .map(|(_, rect)| rect)
            .collect();
        self.free_slots_mm = if bento_slots.is_empty() {
            vec![RectMm::new(20.0, 20.0, 100.0, 150.0)]
        } else {
            bento_slots
        };
        self.selected_free_slot = Some(0);
        self.is_free_mode = true;
    }

    /// Builds the `LayoutTemplate` to save into the session.
    pub fn build_layout_template(
        &self,
        paper_size_mm: SizeMm,
        printable_rect_mm: RectMm,
    ) -> LayoutTemplate {
        let rects_mm: Vec<RectMm> = if self.is_free_mode {
            self.free_slots_mm.clone()
        } else {
            self.compute_bento_slots_mm(paper_size_mm)
                .into_iter()
                .map(|(_, r)| r)
                .collect()
        };

        let pw = printable_rect_mm.width_mm.max(1.0);
        let ph = printable_rect_mm.height_mm.max(1.0);
        let normalized_slots: Vec<[f64; 4]> = rects_mm
            .iter()
            .map(|r| {
                let nx = ((r.x_mm - printable_rect_mm.x_mm) / pw).clamp(0.0, 0.98);
                let ny = ((r.y_mm - printable_rect_mm.y_mm) / ph).clamp(0.0, 0.98);
                let nw = (r.width_mm / pw).clamp(0.02, 1.0 - nx);
                let nh = (r.height_mm / ph).clamp(0.02, 1.0 - ny);
                [nx, ny, nw, nh]
            })
            .collect();

        LayoutTemplate {
            id: self.editing_id.clone().unwrap_or_default(),
            name: self.name.trim().to_string(),
            normalized_slots,
            fixed_slots_mm: rects_mm,
            cut_marks: self.cut_marks,
            caption_mode: self.caption_mode,
        }
    }
}

/// Pointer handling of the studio preview, in millimetres on the sheet.
impl TemplateStudioState {
    /// The grid cell `(row, col)` under `pos_mm` (stage 1).
    #[must_use]
    pub fn cell_at(&self, paper_size_mm: SizeMm, pos_mm: (f64, f64)) -> Option<(usize, usize)> {
        let rows = self.rows.clamp(1, 10);
        let cols = self.cols.clamp(1, 10);
        for r in 0..rows {
            for c in 0..cols {
                let cell = self.grid_cell_rect_mm(paper_size_mm, r, c);
                if pos_mm.0 >= cell.x_mm
                    && pos_mm.0 <= cell.right_mm()
                    && pos_mm.1 >= cell.y_mm
                    && pos_mm.1 <= cell.bottom_mm()
                {
                    return Some((r, c));
                }
            }
        }
        None
    }

    /// Stage 1: a click on `cell` selects it (or the merged region it belongs to); with
    /// `extend` (Shift) the selection grows to a rectangle from its first corner.
    pub fn click_cell(&mut self, cell: (usize, usize), extend: bool) {
        if extend && let Some([sr0, sc0, _, _]) = self.selected_cells {
            self.selected_cells = Some([
                sr0.min(cell.0),
                sc0.min(cell.1),
                sr0.max(cell.0),
                sc0.max(cell.1),
            ]);
            return;
        }
        let merged = self
            .merged_regions
            .iter()
            .find(|&&[r0, c0, r1, c1]| cell.0 >= r0 && cell.0 <= r1 && cell.1 >= c0 && cell.1 <= c1)
            .copied();
        self.selected_cells = Some(merged.unwrap_or([cell.0, cell.1, cell.0, cell.1]));
    }

    /// Stage 1: a drag selection starts at `cell`.
    pub fn start_cell_drag(&mut self, cell: (usize, usize)) {
        self.drag_start_cell = Some(cell);
        self.selected_cells = Some([cell.0, cell.1, cell.0, cell.1]);
    }

    /// Stage 1: the drag selection reaches `cell`.
    pub fn drag_cells_to(&mut self, cell: (usize, usize)) {
        if let Some(start) = self.drag_start_cell {
            self.selected_cells = Some([
                start.0.min(cell.0),
                start.1.min(cell.1),
                start.0.max(cell.0),
                start.1.max(cell.1),
            ]);
        }
    }

    /// Stage 2: the slot and drag kind under `pos_mm`: handles of the selected slot first, then
    /// handles of any slot (topmost first), then a slot's interior (move).
    #[must_use]
    pub fn free_slot_hit(
        &self,
        pos_mm: (f64, f64),
        handle_radius_mm: f64,
        edge_band_mm: f64,
    ) -> Option<(usize, FreeSlotDragKind, RectMm)> {
        use crate::drag::hit_test_handles_mm;
        if let Some(sel) = self.selected_free_slot
            && let Some(&r) = self.free_slots_mm.get(sel)
            && let Some(kind) = hit_test_handles_mm(r, pos_mm, handle_radius_mm, edge_band_mm)
        {
            return Some((sel, kind, r));
        }
        for (idx, &r) in self.free_slots_mm.iter().enumerate().rev() {
            if let Some(kind) = hit_test_handles_mm(r, pos_mm, handle_radius_mm, edge_band_mm) {
                return Some((idx, kind, r));
            }
        }
        for (idx, &r) in self.free_slots_mm.iter().enumerate().rev() {
            if pos_mm.0 >= r.x_mm
                && pos_mm.0 <= r.right_mm()
                && pos_mm.1 >= r.y_mm
                && pos_mm.1 <= r.bottom_mm()
            {
                return Some((idx, FreeSlotDragKind::Move, r));
            }
        }
        None
    }

    /// Stage 2: moves or resizes the dragged slot to the pointer at `pos_mm`, rounding to whole
    /// millimetres and snapping to the printable area, the sheet center and other slots when
    /// snapping is on. Sets the snap guides that apply.
    pub fn drag_free_slot_to(
        &mut self,
        pos_mm: (f64, f64),
        paper_size_mm: SizeMm,
        printable_rect_mm: RectMm,
    ) {
        self.snap_guide_x_mm = None;
        self.snap_guide_y_mm = None;
        let Some(drag) = self.active_free_drag else {
            return;
        };
        if drag.slot_index >= self.free_slots_mm.len() {
            return;
        }
        let dx = pos_mm.0 - drag.start_pointer_mm.0;
        let dy = pos_mm.1 - drag.start_pointer_mm.1;
        let init = drag.initial_rect_mm;
        let mut next = init;
        let snap = self.snap_enabled;
        let pw = paper_size_mm.width_mm;
        let ph = paper_size_mm.height_mm;
        match drag.kind {
            FreeSlotDragKind::Move => {
                next.x_mm = (init.x_mm + dx).clamp(0.0, (pw - init.width_mm).max(0.0));
                next.y_mm = (init.y_mm + dy).clamp(0.0, (ph - init.height_mm).max(0.0));
                if snap {
                    next.x_mm = next.x_mm.round();
                    next.y_mm = next.y_mm.round();
                    let snap_tol = 2.5_f64;
                    let mut x_targets = vec![
                        printable_rect_mm.x_mm,
                        printable_rect_mm.right_mm(),
                        pw * 0.5,
                    ];
                    let mut y_targets = vec![
                        printable_rect_mm.y_mm,
                        printable_rect_mm.bottom_mm(),
                        ph * 0.5,
                    ];
                    for (i, other) in self.free_slots_mm.iter().enumerate() {
                        if i != drag.slot_index {
                            x_targets.push(other.x_mm);
                            x_targets.push(other.right_mm());
                            x_targets.push(other.x_mm + other.width_mm * 0.5);
                            y_targets.push(other.y_mm);
                            y_targets.push(other.bottom_mm());
                            y_targets.push(other.y_mm + other.height_mm * 0.5);
                        }
                    }
                    for tx in x_targets {
                        if (next.x_mm - tx).abs() <= snap_tol {
                            next.x_mm = tx;
                            self.snap_guide_x_mm = Some(tx);
                            break;
                        } else if (next.right_mm() - tx).abs() <= snap_tol {
                            next.x_mm = tx - next.width_mm;
                            self.snap_guide_x_mm = Some(tx);
                            break;
                        } else if ((next.x_mm + next.width_mm * 0.5) - tx).abs() <= snap_tol {
                            next.x_mm = tx - next.width_mm * 0.5;
                            self.snap_guide_x_mm = Some(tx);
                            break;
                        }
                    }
                    for ty in y_targets {
                        if (next.y_mm - ty).abs() <= snap_tol {
                            next.y_mm = ty;
                            self.snap_guide_y_mm = Some(ty);
                            break;
                        } else if (next.bottom_mm() - ty).abs() <= snap_tol {
                            next.y_mm = ty - next.height_mm;
                            self.snap_guide_y_mm = Some(ty);
                            break;
                        } else if ((next.y_mm + next.height_mm * 0.5) - ty).abs() <= snap_tol {
                            next.y_mm = ty - next.height_mm * 0.5;
                            self.snap_guide_y_mm = Some(ty);
                            break;
                        }
                    }
                }
            }
            FreeSlotDragKind::ResizeE => {
                next.width_mm = (init.width_mm + dx).clamp(12.0, (pw - init.x_mm).max(12.0));
                if snap {
                    next.width_mm = next.width_mm.round();
                }
            }
            FreeSlotDragKind::ResizeS => {
                next.height_mm = (init.height_mm + dy).clamp(12.0, (ph - init.y_mm).max(12.0));
                if snap {
                    next.height_mm = next.height_mm.round();
                }
            }
            FreeSlotDragKind::ResizeW => {
                let mut new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                if snap {
                    new_x = new_x.round();
                }
                next.width_mm = init.right_mm() - new_x;
                next.x_mm = new_x;
            }
            FreeSlotDragKind::ResizeN => {
                let mut new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                if snap {
                    new_y = new_y.round();
                }
                next.height_mm = init.bottom_mm() - new_y;
                next.y_mm = new_y;
            }
            FreeSlotDragKind::ResizeSE => {
                next.width_mm = (init.width_mm + dx).clamp(12.0, (pw - init.x_mm).max(12.0));
                next.height_mm = (init.height_mm + dy).clamp(12.0, (ph - init.y_mm).max(12.0));
                if snap {
                    next.width_mm = next.width_mm.round();
                    next.height_mm = next.height_mm.round();
                }
            }
            FreeSlotDragKind::ResizeNW => {
                let mut new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                let mut new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                if snap {
                    new_x = new_x.round();
                    new_y = new_y.round();
                }
                next.width_mm = init.right_mm() - new_x;
                next.height_mm = init.bottom_mm() - new_y;
                next.x_mm = new_x;
                next.y_mm = new_y;
            }
            FreeSlotDragKind::ResizeNE => {
                let mut new_y = (init.y_mm + dy).clamp(0.0, (init.bottom_mm() - 12.0).max(0.0));
                next.width_mm = (init.width_mm + dx).clamp(12.0, (pw - init.x_mm).max(12.0));
                if snap {
                    new_y = new_y.round();
                    next.width_mm = next.width_mm.round();
                }
                next.height_mm = init.bottom_mm() - new_y;
                next.y_mm = new_y;
            }
            FreeSlotDragKind::ResizeSW => {
                let mut new_x = (init.x_mm + dx).clamp(0.0, (init.right_mm() - 12.0).max(0.0));
                next.height_mm = (init.height_mm + dy).clamp(12.0, (ph - init.y_mm).max(12.0));
                if snap {
                    new_x = new_x.round();
                    next.height_mm = next.height_mm.round();
                }
                next.width_mm = init.right_mm() - new_x;
                next.x_mm = new_x;
            }
        }
        if let Some(slot) = self.free_slots_mm.get_mut(drag.slot_index) {
            *slot = next;
        }
    }

    /// Stage 2: starts dragging the slot under `pos_mm` (or deselects on empty paper).
    pub fn press_free(&mut self, pos_mm: (f64, f64), handle_radius_mm: f64, edge_band_mm: f64) {
        if let Some((idx, kind, rect)) = self.free_slot_hit(pos_mm, handle_radius_mm, edge_band_mm)
        {
            self.selected_free_slot = Some(idx);
            self.active_free_drag = Some(FreeSlotDragState {
                slot_index: idx,
                kind,
                start_pointer_mm: pos_mm,
                initial_rect_mm: rect,
            });
        } else {
            self.selected_free_slot = None;
            self.active_free_drag = None;
        }
    }

    /// Ends a drag of either stage.
    pub fn release(&mut self) {
        self.active_free_drag = None;
        self.drag_start_cell = None;
        self.snap_guide_x_mm = None;
        self.snap_guide_y_mm = None;
    }

    /// Stage 2: adds a slot of `w × h` mm, centered and offset a little per existing slot.
    pub fn add_free_stamp(&mut self, w: f64, h: f64, paper_size_mm: SizeMm) {
        let offset = (self.free_slots_mm.len() as f64 * 6.0) % 40.0;
        let w_clamped = w.min(paper_size_mm.width_mm - 10.0).max(15.0);
        let h_clamped = h.min(paper_size_mm.height_mm - 10.0).max(15.0);
        let x = ((paper_size_mm.width_mm - w_clamped) * 0.5 + offset)
            .clamp(0.0, (paper_size_mm.width_mm - w_clamped).max(0.0));
        let y = ((paper_size_mm.height_mm - h_clamped) * 0.5 + offset)
            .clamp(0.0, (paper_size_mm.height_mm - h_clamped).max(0.0));
        self.free_slots_mm
            .push(RectMm::new(x, y, w_clamped, h_clamped));
        self.selected_free_slot = Some(self.free_slots_mm.len() - 1);
    }

    /// Stage 2: duplicates the selected slot, offset by 8 mm.
    pub fn duplicate_selected(&mut self, paper_size_mm: SizeMm) {
        let Some(s) = self
            .selected_free_slot
            .and_then(|i| self.free_slots_mm.get(i).copied())
        else {
            return;
        };
        let dup = RectMm::new(
            (s.x_mm + 8.0).min(paper_size_mm.width_mm - s.width_mm),
            (s.y_mm + 8.0).min(paper_size_mm.height_mm - s.height_mm),
            s.width_mm,
            s.height_mm,
        );
        self.free_slots_mm.push(dup);
        self.selected_free_slot = Some(self.free_slots_mm.len() - 1);
    }

    /// Stage 2: deletes the selected slot (the last one stays).
    pub fn delete_selected(&mut self) {
        let Some(sel) = self.selected_free_slot else {
            return;
        };
        if self.free_slots_mm.len() <= 1 || sel >= self.free_slots_mm.len() {
            return;
        }
        self.free_slots_mm.remove(sel);
        self.selected_free_slot = if self.free_slots_mm.is_empty() {
            None
        } else {
            Some(sel.saturating_sub(1))
        };
    }

    /// Switches the orientation; free slots are mirrored at the diagonal.
    pub fn set_orientation(&mut self, orientation: Orientation) {
        if orientation != self.orientation && self.is_free_mode {
            for r in &mut self.free_slots_mm {
                std::mem::swap(&mut r.x_mm, &mut r.y_mm);
                std::mem::swap(&mut r.width_mm, &mut r.height_mm);
            }
        }
        self.orientation = orientation;
    }

    /// Stage 1 quick templates: 0 standard grid, 1 one large top + 3 below, 2 one large left +
    /// 2 right, 3 panorama + 2 below.
    pub fn apply_quick_template(&mut self, which: u8) {
        match which {
            1 => {
                self.rows = 3;
                self.cols = 3;
                self.merged_regions = vec![[0, 0, 1, 2]];
                self.selected_cells = Some([0, 0, 1, 2]);
            }
            2 => {
                self.rows = 2;
                self.cols = 3;
                self.merged_regions = vec![[0, 0, 1, 1]];
                self.selected_cells = Some([0, 0, 1, 1]);
            }
            3 => {
                self.rows = 2;
                self.cols = 2;
                self.merged_regions = vec![[0, 0, 0, 1]];
                self.selected_cells = Some([0, 0, 0, 1]);
            }
            _ => self.merged_regions.clear(),
        }
        self.disabled_cells.clear();
    }
}

/// Paper size and printable area the studio edits on, for `orientation` and without borderless
/// expansion.
#[must_use]
pub fn studio_paper_and_printable_mm(
    doc: &PrintJobDocument,
    orientation: Orientation,
) -> (SizeMm, RectMm) {
    let mut warnings = Vec::new();
    resolve_paper_and_printable_area(doc, orientation, BorderlessExpandLevel::None, &mut warnings)
}

/// A fresh studio (stage 1) for "Template studio (new…)".
#[must_use]
pub fn studio_for_new_template(
    doc: &PrintJobDocument,
    spec: &TemplateLayoutSpec,
) -> TemplateStudioState {
    TemplateStudioState {
        orientation: spec.orientation,
        cut_marks: spec.cut_marks,
        caption_mode: spec.caption_mode,
        name: tr!(
            "Studio template #{number}",
            number = doc.user_backup.custom_templates.len() + 1
        ),
        ..TemplateStudioState::default()
    }
}

/// The studio in stage 2 with the slots of the template of `spec` ("Edit current…"). A
/// builtin template becomes a new custom copy; a custom template is edited in place.
#[must_use]
pub fn studio_for_current_template(
    doc: &PrintJobDocument,
    spec: &TemplateLayoutSpec,
) -> TemplateStudioState {
    let builtin = builtin_templates();
    let found = doc
        .user_backup
        .custom_templates
        .iter()
        .chain(builtin.iter())
        .find(|t| t.id == spec.template_id)
        .cloned();
    let (_paper, printable) = studio_paper_and_printable_mm(doc, spec.orientation);
    let (editing_id, name, slots_mm, cut_marks, caption_mode) = if let Some(tpl) = found {
        let is_custom = doc
            .user_backup
            .custom_templates
            .iter()
            .any(|c| c.id == tpl.id);
        let rects: Vec<RectMm> = if tpl.fixed_slots_mm.is_empty() {
            tpl.normalized_slots
                .iter()
                .map(|&[nx, ny, nw, nh]| {
                    RectMm::new(
                        printable.x_mm + nx * printable.width_mm,
                        printable.y_mm + ny * printable.height_mm,
                        nw * printable.width_mm,
                        nh * printable.height_mm,
                    )
                })
                .collect()
        } else {
            tpl.fixed_slots_mm.clone()
        };
        (
            if is_custom { Some(tpl.id) } else { None },
            if is_custom {
                tpl.name
            } else {
                tr!("{name} (free)", name = tpl.name)
            },
            rects,
            spec.cut_marks || tpl.cut_marks,
            if spec.caption_mode == SlotCaptionMode::None {
                tpl.caption_mode
            } else {
                spec.caption_mode
            },
        )
    } else {
        (
            None,
            String::from(tr!("Free template")),
            vec![RectMm::new(20.0, 20.0, 100.0, 150.0)],
            spec.cut_marks,
            spec.caption_mode,
        )
    };
    TemplateStudioState {
        editing_id,
        name,
        orientation: spec.orientation,
        is_free_mode: true,
        free_slots_mm: slots_mm,
        selected_free_slot: Some(0),
        cut_marks,
        caption_mode,
        ..TemplateStudioState::default()
    }
}

#[cfg(test)]
mod kde_studio_tests {
    //! The KDE template studio dialog reads the state as JSON (query "studio") and sends it back
    //! edited (`Studio {"SetState": …}`); these tests pin the JSON shape it relies on.
    use super::*;
    use crate::controller::{Controller, ShellAction, StudioOp};
    use serde_json::{Value, json};

    #[test]
    fn json_shape_matches_the_kde_dialog() {
        let mut s = TemplateStudioState::default();
        s.disabled_cells.push((1, 0));
        s.merged_regions.push([0, 0, 0, 1]);
        s.free_slots_mm.push(RectMm::new(1.0, 2.0, 3.0, 4.0));
        s.selected_free_slot = Some(0);
        let v = serde_json::to_value(&s).unwrap_or(Value::Null);
        assert_eq!(v["orientation"], json!("Portrait"));
        assert_eq!(v["selected_cells"], json!([0, 0, 0, 0]));
        assert_eq!(v["disabled_cells"], json!([[1, 0]]));
        assert_eq!(v["merged_regions"], json!([[0, 0, 0, 1]]));
        assert_eq!(v["margins_mm"]["top_mm"], json!(10.0));
        assert_eq!(v["free_slots_mm"][0]["width_mm"], json!(3.0));
        assert_eq!(v["selected_free_slot"], json!(0));
        assert_eq!(v["caption_mode"], json!("None"));
        assert!(v["active_free_drag"].is_null());
        assert!(v["snap_guide_x_mm"].is_null());
    }

    #[test]
    fn set_state_from_edited_json_round_trips() {
        let mut c = Controller::default();
        c.action(ShellAction::Studio(StudioOp::OpenNew));
        let mut v = serde_json::to_value(&c.studio).unwrap_or(Value::Null);
        v["rows"] = json!(3);
        v["name"] = json!("Mine");
        v["margins_mm"]["left_mm"] = json!(12.5);
        v["caption_mode"] = json!("DimensionsAndPpi");
        let op: StudioOp =
            serde_json::from_value(json!({ "SetState": v })).unwrap_or(StudioOp::Release);
        c.action(ShellAction::Studio(op));
        assert_eq!(c.studio.rows, 3);
        assert_eq!(c.studio.name, "Mine");
        assert!((c.studio.margins_mm.left_mm - 12.5).abs() < 1e-9);
        assert_eq!(c.studio.caption_mode, SlotCaptionMode::DimensionsAndPpi);
    }

    #[test]
    fn ops_parse_from_the_dialog_json() {
        for (text, expected) in [
            (json!("Save"), StudioOp::Save),
            (json!("Merge"), StudioOp::Merge),
            (json!({ "QuickTemplate": 2 }), StudioOp::QuickTemplate(2)),
            (
                json!({ "SetOrientation": "Landscape" }),
                StudioOp::SetOrientation(Orientation::Landscape),
            ),
            (
                json!({ "AddStamp": { "width_mm": 89.0, "height_mm": 127.0 } }),
                StudioOp::AddStamp {
                    width_mm: 89.0,
                    height_mm: 127.0,
                },
            ),
            (
                json!({ "Press": { "x_mm": 1.0, "y_mm": 2.0, "shift": false, "mm_per_px": 0.5 } }),
                StudioOp::Press {
                    x_mm: 1.0,
                    y_mm: 2.0,
                    shift: false,
                    mm_per_px: 0.5,
                },
            ),
        ] {
            let parsed: Option<StudioOp> = serde_json::from_value(text).ok();
            assert_eq!(parsed, Some(expected));
        }
    }

    #[test]
    fn bento_slots_follow_merges_and_empty_cells() {
        // Reference for the C++ port (StudioGrid::bentoSlots in TemplateStudioDialog.cpp).
        let paper = SizeMm {
            width_mm: 210.0,
            height_mm: 297.0,
        };
        let mut s = TemplateStudioState {
            rows: 3,
            cols: 3,
            ..TemplateStudioState::default()
        };
        s.merged_regions.push([0, 0, 1, 1]);
        s.disabled_cells.push((2, 2));
        let slots = s.compute_bento_slots_mm(paper);
        assert_eq!(slots.len(), 9 - 3 - 1);
        assert_eq!(slots.first().map(|(span, _)| *span), Some([0, 0, 1, 1]));
        let cell = s.grid_cell_rect_mm(paper, 0, 0);
        // (210 - 20 - 2 × 5) / 3 = 60 mm per cell.
        assert!((cell.width_mm - 60.0).abs() < 1e-9);
        assert!((cell.x_mm - 10.0).abs() < 1e-9);
    }
}
