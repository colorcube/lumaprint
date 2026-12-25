//! Print and export as a self-contained job ([`OutputJob`]) that can run on another thread.
//!
//! [`Session::prepare_print`] / [`Session::prepare_export`] take everything the job needs while
//! the session is at hand: a copy of the document, the decoded images placed on the sheets
//! (shared, not copied), the ICC profile and the CUPS request. [`OutputJob::run`] then renders
//! and writes or spools sheet by sheet; it reports its progress to an [`OutputObserver`], which
//! may cancel it. The job prints the state at the time it was prepared; later edits do not
//! affect it.

use super::*;
use lumaprint_render::{
    ImageBuffers, RenderObserver, RenderStep, render_cups_spool_page_at_16bit_observed,
    render_export_page_at_16bit_observed,
};

/// What an output job is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputPhase {
    /// Checking that the printer is reachable (may wait for a network timeout).
    CheckingPrinter,
    /// Resampling and colour converting the images of a sheet.
    Rendering,
    /// Output sharpening of a sheet.
    Sharpening,
    /// Writing a sheet file (export).
    Writing,
    /// Handing a sheet to CUPS (`lp`).
    Spooling,
}

/// Progress of an output job: phase, sheet (1-based) of `sheets`, and overall `fraction` 0…1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OutputProgress {
    pub phase: OutputPhase,
    pub sheet: usize,
    pub sheets: usize,
    pub fraction: f64,
}

/// Follows an output job and may cancel it.
pub trait OutputObserver: Sync {
    fn progress(&self, progress: OutputProgress);
    /// Polled before every step; once `true`, the job stops before the next step. A sheet
    /// already handed to CUPS stays in the printer queue.
    fn cancelled(&self) -> bool;
}

/// Observer that only lets the job run (synchronous callers, tests).
pub struct Unobserved;

impl OutputObserver for Unobserved {
    fn progress(&self, _progress: OutputProgress) {}
    fn cancelled(&self) -> bool {
        false
    }
}

enum Target {
    Print {
        dpi: u32,
        queue: String,
        known_uri: Option<String>,
        request: Box<CupsSpoolRequest>,
        ppd_page_sizes: Vec<PrinterOptionChoice>,
        dithering: bool,
    },
    Export {
        path: PathBuf,
        ext: String,
        dpi: u32,
    },
}

/// A prepared print or export: owns everything it needs and is `Send`.
pub struct OutputJob {
    doc: PrintJobDocument,
    pages: Vec<usize>,
    buffers: ImageBuffers,
    icc: Option<IccProfile>,
    target: Target,
}

/// Share of a sheet's progress at the start of a phase (rendering takes the largest part).
fn phase_start(phase: OutputPhase) -> f64 {
    match phase {
        OutputPhase::CheckingPrinter | OutputPhase::Rendering => 0.0,
        OutputPhase::Sharpening => 0.8,
        OutputPhase::Writing | OutputPhase::Spooling => 0.9,
    }
}

/// Passes render steps of one sheet on as output progress.
struct SheetObserver<'a> {
    outer: &'a dyn OutputObserver,
    sheet: usize,
    sheets: usize,
}

impl SheetObserver<'_> {
    fn report(&self, phase: OutputPhase, within_phase: f64) {
        let within_sheet = match phase {
            OutputPhase::Rendering => 0.8 * within_phase,
            other => phase_start(other),
        };
        let sheets = self.sheets.max(1);
        self.outer.progress(OutputProgress {
            phase,
            sheet: self.sheet + 1,
            sheets,
            fraction: ((self.sheet as f64 + within_sheet) / sheets as f64).clamp(0.0, 1.0),
        });
    }
}

impl RenderObserver for SheetObserver<'_> {
    fn step(&self, step: RenderStep) -> bool {
        if self.outer.cancelled() {
            return false;
        }
        match step {
            RenderStep::Image { index, count } => {
                self.report(OutputPhase::Rendering, index as f64 / count.max(1) as f64);
            }
            RenderStep::Sharpening => self.report(OutputPhase::Sharpening, 0.0),
        }
        true
    }
}

/// The sheets a print or export covers (`doc.print_scope`).
fn output_pages(doc: &PrintJobDocument) -> Vec<usize> {
    match doc.print_scope {
        PrintScope::CurrentPage => vec![doc.active_page_index],
        PrintScope::AllPages => {
            let non_empty: Vec<usize> = (0..doc.page_count())
                .filter(|&pi| doc.page_slots(pi).iter().any(Option::is_some))
                .collect();
            if non_empty.is_empty() {
                vec![doc.active_page_index]
            } else {
                non_empty
            }
        }
    }
}

impl Session {
    /// The decoded images placed on `pages` (shared pixel buffers).
    fn placed_buffers(&self, doc: &PrintJobDocument, pages: &[usize]) -> ImageBuffers {
        let mut out = ImageBuffers::new();
        for &pi in pages {
            for id in doc.page_slots(pi).iter().flatten() {
                if let Some(entry) = self.image_buffers.get(id) {
                    out.entry(*id).or_insert_with(|| entry.clone());
                }
            }
        }
        out
    }

    /// Prepares printing the current print scope at `dpi`. Fails at once when no image is
    /// placed or the ICC profile is missing; whether the printer is reachable is checked when
    /// the job runs (that check may wait for a network timeout).
    pub fn prepare_print(&self, dpi: u32) -> Result<OutputJob, EngineError> {
        let mut doc = self.doc.clone();
        doc.sync_active_page_to_list();
        let pages = output_pages(&doc);
        let has_placed_image = pages
            .iter()
            .any(|&pi| doc.page_slots(pi).iter().any(Option::is_some));
        if !has_placed_image {
            return Err(EngineError::InvalidParam(
                tr!("No image has been placed on the selected print sheet yet.").to_string(),
            ));
        }
        self.ensure_icc_profile_for_print()?;

        // With firmware ABW the sheet goes out as sRGB; gray conversion and toning happen in the printer.
        if self.driver_handles_abw() {
            doc.color.mode = ColorManagementMode::PrinterManagesColor {
                space: WorkingColorSpace::Srgb,
            };
        }
        let known_uri = self
            .system_printers
            .iter()
            .find(|p| p.queue_name == self.doc.printer.printer_queue)
            .map(|p| p.device_uri.clone());
        let ppd_page_sizes = self
            .active_system_printer()
            .map(|sp| sp.capabilities.page_sizes.clone())
            .unwrap_or_default();
        Ok(OutputJob {
            buffers: self.placed_buffers(&doc, &pages),
            icc: self.active_icc_profile().cloned(),
            target: Target::Print {
                dpi,
                queue: self.doc.printer.printer_queue.clone(),
                known_uri,
                request: Box::new(self.build_cups_spool_request()),
                ppd_page_sizes,
                dithering: SPOOL_DITHERING_OPTION && self.doc.printer.detailed.spool_dithering,
            },
            pages,
            doc,
        })
    }

    /// Prepares exporting the current print scope as 16-bit `.tif`/`.png` file(s) at `dpi`.
    pub fn prepare_export(&self, output_path: impl AsRef<Path>, dpi: u32) -> OutputJob {
        let path = output_path.as_ref().to_path_buf();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_else(|| self.doc.export.format.extension())
            .to_ascii_lowercase();
        let mut doc = self.doc.clone();
        doc.sync_active_page_to_list();
        let pages = output_pages(&doc);
        OutputJob {
            buffers: self.placed_buffers(&doc, &pages),
            icc: self.active_icc_profile().cloned(),
            target: Target::Export { path, ext, dpi },
            pages,
            doc,
        }
    }
}

impl OutputJob {
    /// Number of sheets the job covers.
    #[must_use]
    pub fn sheet_count(&self) -> usize {
        self.pages.len()
    }

    /// `true` for a print job, `false` for an export.
    #[must_use]
    pub fn is_print(&self) -> bool {
        matches!(self.target, Target::Print { .. })
    }

    /// Runs the job: renders each sheet and writes or spools it. Returns the CUPS message for a
    /// print (empty for an export). On cancel: [`EngineError::Cancelled`] with the number of
    /// sheets already handed to CUPS or written.
    pub fn run(&self, observer: &dyn OutputObserver) -> Result<String, EngineError> {
        let sheets = self.pages.len();
        let cancelled = |done: usize| EngineError::Cancelled { sheets_done: done };
        let render_err = |e: RenderError, done: usize| match e {
            RenderError::Cancelled => cancelled(done),
            other => EngineError::Render(other),
        };
        match &self.target {
            Target::Print {
                dpi,
                queue,
                known_uri,
                request,
                ppd_page_sizes,
                dithering,
            } => {
                observer.progress(OutputProgress {
                    phase: OutputPhase::CheckingPrinter,
                    sheet: 1,
                    sheets,
                    fraction: 0.0,
                });
                verify_printer_reachable(queue, known_uri.as_deref())?;
                let mut last_msg = String::new();
                for (idx, &pi) in self.pages.iter().enumerate() {
                    if observer.cancelled() {
                        return Err(cancelled(idx));
                    }
                    let sheet = SheetObserver {
                        outer: observer,
                        sheet: idx,
                        sheets,
                    };
                    sheet.report(OutputPhase::Rendering, 0.0);
                    let (buf, _) = render_cups_spool_page_at_16bit_observed(
                        &self.doc,
                        pi,
                        &self.buffers,
                        self.icc.as_ref(),
                        *dpi,
                        &sheet,
                    )
                    .map_err(|e| render_err(e, idx))?;
                    let rgb8 = if *dithering {
                        buf.to_rgb8_dithered_vec()
                    } else {
                        buf.to_rgb8_vec()
                    };
                    let tmp = tempfile::Builder::new()
                        .prefix(&format!("lumaprint_p{}_", pi + 1))
                        .suffix(".png")
                        .tempfile()
                        .map_err(|e| {
                            EngineError::Codec(CodecError::Io {
                                path: String::from("tempfile"),
                                reason: e.to_string(),
                            })
                        })?;
                    save_png8_with_dpi(buf.width, buf.height, &rgb8, *dpi, tmp.path())?;
                    drop(buf);

                    // Last point to stop: once handed to `lp`, the sheet is in the CUPS queue.
                    if observer.cancelled() {
                        return Err(cancelled(idx));
                    }
                    sheet.report(OutputPhase::Spooling, 0.0);
                    let mut req = (**request).clone();
                    set_sheet_raster_options(&mut req, ppd_page_sizes, *dpi);
                    if sheets > 1 {
                        req.job_title = format!("LumaPrint FineArt Sheet ({})", pi + 1);
                    }
                    last_msg = submit_cups_job(&req, tmp.path())?;
                }
                Ok(if sheets > 1 {
                    tr!(
                        "{count} sheets sent — {message}",
                        count = sheets,
                        message = last_msg
                    )
                } else {
                    last_msg
                })
            }
            Target::Export { path, ext, dpi } => {
                for (idx, &pi) in self.pages.iter().enumerate() {
                    if observer.cancelled() {
                        return Err(cancelled(idx));
                    }
                    let sheet = SheetObserver {
                        outer: observer,
                        sheet: idx,
                        sheets,
                    };
                    sheet.report(OutputPhase::Rendering, 0.0);
                    let (buf, _) = render_export_page_at_16bit_observed(
                        &self.doc,
                        pi,
                        &self.buffers,
                        self.icc.as_ref(),
                        *dpi,
                        &sheet,
                    )
                    .map_err(|e| render_err(e, idx))?;
                    let target_path = if idx == 0 {
                        path.clone()
                    } else {
                        let stem = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("lumaprint_sheet");
                        let parent = path.parent().unwrap_or_else(|| Path::new("."));
                        parent.join(format!("{stem}_sheet{}.{ext}", pi + 1))
                    };
                    sheet.report(OutputPhase::Writing, 0.0);
                    match ext.as_str() {
                        "png" => save_png16(&buf, &target_path)?,
                        _ => save_tiff16(&buf, &target_path)?,
                    }
                }
                Ok(String::new())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Recorder {
        phases: Mutex<Vec<OutputPhase>>,
        cancel_after_first_sheet: AtomicBool,
        cancel: AtomicBool,
    }

    impl OutputObserver for Recorder {
        fn progress(&self, progress: OutputProgress) {
            if let Ok(mut p) = self.phases.lock() {
                p.push(progress.phase);
            }
            if progress.phase == OutputPhase::Writing
                && self.cancel_after_first_sheet.load(Ordering::Relaxed)
            {
                self.cancel.store(true, Ordering::Relaxed);
            }
        }
        fn cancelled(&self) -> bool {
            self.cancel.load(Ordering::Relaxed)
        }
    }

    fn two_sheets() -> Session {
        let mut session = Session::new();
        session.execute(EngineCommand::AddDemoImages).unwrap();
        let ids: Vec<u64> = session.doc.images.iter().map(|i| i.id).collect();
        session
            .execute(EngineCommand::AssignImageToSlot {
                slot_index: 0,
                image_id: Some(ids[0]),
            })
            .unwrap();
        session
            .execute(EngineCommand::AddPage {
                initial_image_id: Some(ids[1]),
            })
            .unwrap();
        session.doc.print_scope = PrintScope::AllPages;
        session
    }

    #[test]
    fn a_job_keeps_the_state_it_was_prepared_with() {
        let mut session = two_sheets();
        let dir = tempfile::tempdir().unwrap();
        let job = session.prepare_export(dir.path().join("out.png"), 30);
        assert_eq!(job.sheet_count(), 2);
        assert_eq!(job.buffers.len(), 2, "only the placed images are shared");

        // Later edits do not change the prepared job.
        session
            .execute(EngineCommand::RemovePage { page_index: 1 })
            .unwrap();
        session.doc.images.clear();
        session.image_buffers.clear();
        assert_eq!(job.run(&Unobserved).unwrap(), "");
        assert!(dir.path().join("out.png").exists());
        assert!(dir.path().join("out_sheet2.png").exists());
    }

    #[test]
    fn a_job_reports_phases_and_stops_when_cancelled() {
        let session = two_sheets();
        let dir = tempfile::tempdir().unwrap();
        let job = session.prepare_export(dir.path().join("out.tif"), 30);
        let recorder = Recorder {
            phases: Mutex::new(Vec::new()),
            cancel_after_first_sheet: AtomicBool::new(true),
            cancel: AtomicBool::new(false),
        };
        let result = job.run(&recorder);
        assert!(matches!(
            result,
            Err(EngineError::Cancelled { sheets_done: 1 })
        ));
        assert!(dir.path().join("out.tif").exists());
        assert!(!dir.path().join("out_sheet2.tif").exists());
        let phases = recorder.phases.lock().unwrap().clone();
        assert_eq!(phases.first(), Some(&OutputPhase::Rendering));
        assert!(phases.contains(&OutputPhase::Writing));
    }

    #[test]
    fn printing_without_a_placed_image_fails_before_the_job() {
        let session = Session::new();
        assert!(matches!(
            session.prepare_print(720),
            Err(EngineError::InvalidParam(_))
        ));
    }
}
