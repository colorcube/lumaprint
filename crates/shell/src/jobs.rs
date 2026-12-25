//! Long jobs on their own threads: print, export and import.
//!
//! The session stays on the GUI thread. A print or export job gets a
//! prepared [`OutputJob`] (a snapshot of everything it needs) and runs it on a thread; an
//! import job decodes files on a thread and hands each image over through a channel with room
//! for one image (so a folder of huge TIFFs never piles up in memory). The GUI polls
//! ([`Jobs::poll`], for the KDE shell [`Controller::poll_job`]) a few times per second: that
//! reports progress and adds the decoded images through the shell's command path
//! ([`JobHost`]) on the GUI thread. At most one print or export runs at a time; an import may
//! run beside it. Both shells use [`Jobs`]: the egui shell keeps one in its app state.

use crate::controller::{Controller, JobFeedback};
use lumaprint_engine::{
    DecodedImage, EngineCommand, EngineError, ImportPlacement, OutputJob, OutputObserver,
    OutputPhase, OutputProgress, Session, decode_image_file,
};
use lumaprint_i18n::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Kind of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobKind {
    Print,
    Export,
    Import,
}

/// What the GUI shows about a job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobStatus {
    pub id: u64,
    pub kind: JobKind,
    /// `false` once the job is over; `feedback` then says how it ended.
    pub running: bool,
    /// Overall progress 0…1.
    pub fraction: f64,
    /// Short text for a progress bar, e.g. "Sheet 1 of 2: rendering" or "3 of 12 images".
    pub text: String,
    pub cancelling: bool,
    pub feedback: Option<JobFeedback>,
}

/// State a worker thread shares with the GUI thread.
#[derive(Default)]
struct Shared {
    progress: Option<OutputProgress>,
    result: Option<Result<String, EngineError>>,
}

struct Observer {
    cancel: Arc<AtomicBool>,
    shared: Arc<Mutex<Shared>>,
}

impl OutputObserver for Observer {
    fn progress(&self, progress: OutputProgress) {
        if let Ok(mut s) = self.shared.lock() {
            s.progress = Some(progress);
        }
    }
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// One decoded file (or its error) on its way from the import thread to the GUI thread.
struct ImportItem {
    path: String,
    image: Result<DecodedImage, EngineError>,
}

enum Work {
    Output {
        shared: Arc<Mutex<Shared>>,
        export_path: Option<String>,
        dpi: u32,
    },
    Import {
        rx: Receiver<ImportItem>,
        total: usize,
        added: usize,
        failed: usize,
        first_error: Option<String>,
        place: Option<ImportPlacement>,
        finished: bool,
    },
}

struct Job {
    kind: JobKind,
    cancel: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    work: Work,
}

/// The jobs of a controller.
#[derive(Default)]
pub struct Jobs {
    next_id: u64,
    jobs: BTreeMap<u64, Job>,
}

impl Jobs {
    fn add(&mut self, job: Job) -> u64 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = self.next_id;
        self.jobs.insert(id, job);
        id
    }

    /// A print or export runs (only one at a time).
    #[must_use]
    pub fn output_running(&self) -> bool {
        self.jobs
            .values()
            .any(|j| matches!(j.kind, JobKind::Print | JobKind::Export))
    }
}

impl Jobs {
    /// Cancels every job and waits up to `timeout` for their threads (on quit). An import
    /// thread blocked on its full channel ends once the receiver is dropped here.
    pub fn cancel_all_and_wait(&mut self, timeout: std::time::Duration) {
        let deadline = std::time::Instant::now() + timeout;
        for job in std::mem::take(&mut self.jobs).into_values() {
            job.cancel.store(true, Ordering::Relaxed);
            let Job { handle, work, .. } = job;
            drop(work);
            if let Some(handle) = handle {
                while !handle.is_finished() && std::time::Instant::now() < deadline {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                if handle.is_finished() {
                    let _ = handle.join();
                }
            }
        }
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        // Stop everything; the threads end on their own (an import thread as soon as its
        // channel is gone, an output job before its next step).
        for job in self.jobs.values() {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }
}

fn phase_text(phase: OutputPhase) -> String {
    match phase {
        OutputPhase::CheckingPrinter => tr!("checking the printer").to_string(),
        OutputPhase::Rendering => tr!("rendering").to_string(),
        OutputPhase::Sharpening => tr!("sharpening").to_string(),
        OutputPhase::Writing => tr!("writing the file").to_string(),
        OutputPhase::Spooling => tr!("sending to the printer").to_string(),
    }
}

fn print_error_text(e: EngineError) -> String {
    match e {
        EngineError::Cups(ce) => ce.to_string(),
        EngineError::InvalidParam(msg) => msg,
        other => tr!("Print error: {error}", error = other).to_string(),
    }
}

impl Jobs {
    /// Starts printing the current print scope at 720 dpi on a thread. Fails at once (with the
    /// reason) when another print or export runs, no image is placed or the ICC profile is
    /// missing.
    pub fn start_print(&mut self, session: &Session) -> Result<u64, JobFeedback> {
        if self.output_running() {
            return Err(busy());
        }
        let job = session.prepare_print(720).map_err(|e| JobFeedback {
            ok: false,
            message: print_error_text(e),
        })?;
        Ok(self.spawn_output(JobKind::Print, job, None, 720))
    }

    /// Starts exporting the current print scope as 16-bit file(s) on a thread; adds the
    /// format's extension when `path` has none.
    pub fn start_export(&mut self, session: &Session, path: &str) -> Result<u64, JobFeedback> {
        if self.output_running() {
            return Err(busy());
        }
        let path = export_target(session, path);
        let dpi = session.doc.export.dpi.max(72);
        let job = session.prepare_export(&path, dpi);
        Ok(self.spawn_output(JobKind::Export, job, Some(path), dpi))
    }

    fn spawn_output(
        &mut self,
        kind: JobKind,
        job: OutputJob,
        export_path: Option<String>,
        dpi: u32,
    ) -> u64 {
        let cancel = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(Shared::default()));
        let observer = Observer {
            cancel: Arc::clone(&cancel),
            shared: Arc::clone(&shared),
        };
        let handle = std::thread::Builder::new()
            .name(String::from("lumaprint-output"))
            .spawn(move || {
                let result = job.run(&observer);
                if let Ok(mut s) = observer.shared.lock() {
                    s.result = Some(result);
                }
            });
        let (handle, failed_to_start) = match handle {
            Ok(h) => (Some(h), None),
            Err(e) => (None, Some(e.to_string())),
        };
        if let Some(reason) = failed_to_start
            && let Ok(mut s) = shared.lock()
        {
            s.result = Some(Err(EngineError::InvalidParam(reason)));
        }
        self.add(Job {
            kind,
            cancel,
            handle,
            work: Work::Output {
                shared,
                export_path,
                dpi,
            },
        })
    }

    /// Starts importing `paths` on a thread. With `place`, the images go onto the sheets like
    /// `ImportAndPlaceOnSheet` (the first into `target_slot` if that frame is empty).
    pub fn start_import(&mut self, paths: Vec<String>, place: Option<ImportPlacement>) -> u64 {
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx): (SyncSender<ImportItem>, Receiver<ImportItem>) = sync_channel(1);
        let total = paths.len();
        let stop = Arc::clone(&cancel);
        let handle = std::thread::Builder::new()
            .name(String::from("lumaprint-import"))
            .spawn(move || {
                for path in paths {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let image = decode_image_file(&path);
                    // Blocks while the GUI has not taken the previous image yet; fails once
                    // the job is gone.
                    if tx.send(ImportItem { path, image }).is_err() {
                        break;
                    }
                }
            })
            .ok();
        self.add(Job {
            kind: JobKind::Import,
            cancel,
            handle,
            work: Work::Import {
                rx,
                total,
                added: 0,
                failed: 0,
                first_error: None,
                place,
                finished: false,
            },
        })
    }

    /// Asks a job to stop. A print stops before the next sheet goes to CUPS; sheets already
    /// sent stay in the printer queue.
    pub fn cancel(&self, id: u64) {
        if let Some(job) = self.jobs.get(&id) {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Ids of the jobs that have not been reported as finished yet.
    #[must_use]
    pub fn ids(&self) -> Vec<u64> {
        self.jobs.keys().copied().collect()
    }

    /// Progress of job `id`; takes over decoded images (import). A finished job is reported
    /// once with its feedback and then forgotten. `None` for an unknown id.
    pub fn poll(&mut self, id: u64, host: &mut dyn JobHost) -> Option<JobStatus> {
        let kind = self.jobs.get(&id)?.kind;
        let status = match kind {
            JobKind::Import => self.poll_import(id, host),
            JobKind::Print | JobKind::Export => self.poll_output(id),
        }?;
        if !status.running
            && let Some(mut job) = self.jobs.remove(&id)
            && let Some(handle) = job.handle.take()
        {
            let _ = handle.join();
        }
        Some(status)
    }

    fn poll_output(&mut self, id: u64) -> Option<JobStatus> {
        let job = self.jobs.get(&id)?;
        let Work::Output {
            shared,
            export_path,
            dpi,
        } = &job.work
        else {
            return None;
        };
        let cancelling = job.cancel.load(Ordering::Relaxed);
        let (progress, result) = match shared.lock() {
            Ok(mut s) => (s.progress, s.result.take()),
            Err(_) => (
                None,
                Some(Err(EngineError::InvalidParam(String::from(
                    "job state lost",
                )))),
            ),
        };
        let print = job.kind == JobKind::Print;
        let feedback = result.map(|r| match r {
            Ok(message) if print => JobFeedback { ok: true, message },
            Ok(_) => JobFeedback {
                ok: true,
                message: tr!(
                    "Sheet ({dpi} dpi) exported to '{path}'.",
                    dpi = dpi,
                    path = export_path.clone().unwrap_or_default()
                )
                .to_string(),
            },
            Err(EngineError::Cancelled { sheets_done }) if print => JobFeedback {
                ok: false,
                message: tr!(
                    "Printing cancelled; {count} sheet(s) had already been sent to the printer.",
                    count = sheets_done
                )
                .to_string(),
            },
            Err(EngineError::Cancelled { sheets_done }) => JobFeedback {
                ok: false,
                message: tr!(
                    "Export cancelled after {count} sheet(s).",
                    count = sheets_done
                )
                .to_string(),
            },
            Err(e) if print => JobFeedback {
                ok: false,
                message: print_error_text(e),
            },
            Err(e) => JobFeedback {
                ok: false,
                message: tr!("Export error: {error}", error = e).to_string(),
            },
        });
        let (fraction, text) = match progress {
            Some(p) if p.sheets > 1 => (
                p.fraction,
                tr!(
                    "Sheet {sheet} of {sheets}: {phase}",
                    sheet = p.sheet,
                    sheets = p.sheets,
                    phase = phase_text(p.phase)
                )
                .to_string(),
            ),
            Some(p) => (p.fraction, phase_text(p.phase)),
            None => (0.0, String::new()),
        };
        Some(JobStatus {
            id,
            kind: job.kind,
            running: feedback.is_none(),
            fraction: if feedback.is_some() { 1.0 } else { fraction },
            text,
            cancelling,
            feedback,
        })
    }

    fn poll_import(&mut self, id: u64, host: &mut dyn JobHost) -> Option<JobStatus> {
        // Take over everything that is ready (at most a few images per poll).
        let mut items = Vec::new();
        {
            let job = self.jobs.get_mut(&id)?;
            let Work::Import { rx, finished, .. } = &mut job.work else {
                return None;
            };
            for _ in 0..4 {
                match rx.try_recv() {
                    Ok(item) => items.push(item),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        *finished = true;
                        break;
                    }
                }
            }
        }
        for item in items {
            let (place, first) = match self.jobs.get(&id).map(|j| &j.work) {
                Some(Work::Import { place, added, .. }) => (*place, *added == 0),
                _ => (None, false),
            };
            match item.image {
                Ok(image) => {
                    // Only the first image goes into the target frame; the others follow.
                    let place = place.map(|p| ImportPlacement {
                        target_slot: if first { p.target_slot } else { None },
                        ..p
                    });
                    let ok = host.exec_job_command(EngineCommand::AddDecodedImage {
                        job_id: id,
                        path: item.path,
                        image,
                        place,
                    });
                    if let Some(Work::Import { added, failed, .. }) =
                        self.jobs.get_mut(&id).map(|j| &mut j.work)
                    {
                        if ok {
                            *added += 1;
                        } else {
                            *failed += 1;
                        }
                    }
                }
                Err(e) => {
                    if let Some(Work::Import {
                        failed,
                        first_error,
                        ..
                    }) = self.jobs.get_mut(&id).map(|j| &mut j.work)
                    {
                        *failed += 1;
                        if first_error.is_none() {
                            *first_error = Some(e.to_string());
                        }
                    }
                }
            }
        }

        let job = self.jobs.get(&id)?;
        let Work::Import {
            total,
            added,
            failed,
            first_error,
            finished,
            ..
        } = &job.work
        else {
            return None;
        };
        let (total, added, failed) = (*total, *added, *failed);
        let cancelling = job.cancel.load(Ordering::Relaxed);
        let feedback = finished.then(|| {
            if failed == 0 {
                JobFeedback {
                    ok: true,
                    message: String::new(),
                }
            } else {
                JobFeedback {
                    ok: false,
                    message: tr!(
                        "{count} image(s) imported into the image pool ({failed} failed: {error}).",
                        count = added,
                        failed = failed,
                        error = first_error.clone().unwrap_or_default()
                    )
                    .to_string(),
                }
            }
        });
        if let Some(fb) = &feedback
            && !fb.ok
        {
            let message = fb.message.clone();
            host.job_error(message);
        }
        let done = added + failed;
        Some(JobStatus {
            id,
            kind: JobKind::Import,
            running: feedback.is_none(),
            fraction: if total == 0 {
                1.0
            } else {
                done as f64 / total as f64
            },
            text: tr!("{done} of {total} images", done = done, total = total).to_string(),
            cancelling,
            feedback,
        })
    }
}

fn export_target(session: &Session, path: &str) -> String {
    let mut p = std::path::PathBuf::from(path);
    if p.extension().is_none() {
        p.set_extension(session.doc.export.format.extension());
    }
    p.to_string_lossy().into_owned()
}

/// What a shell gives the jobs when they are polled: imported images are added through its
/// command path (so selection and preview follow), failures go to its notices.
pub trait JobHost {
    fn exec_job_command(&mut self, cmd: EngineCommand) -> bool;
    fn job_error(&mut self, message: String);
}

impl JobHost for Controller {
    fn exec_job_command(&mut self, cmd: EngineCommand) -> bool {
        self.exec(cmd)
    }
    fn job_error(&mut self, message: String) {
        self.error(message);
    }
}

/// The job API of the KDE shell's controller (the FFI queries `job.*`).
impl Controller {
    /// Starts printing the state as it is now (720 dpi); refused while a print or export runs.
    pub fn start_print(&mut self) -> Result<u64, JobFeedback> {
        let id = self.jobs.start_print(&self.session);
        self.touch();
        id
    }

    /// Starts exporting to `path` (the format's extension is added when missing).
    pub fn start_export(&mut self, path: &str) -> Result<u64, JobFeedback> {
        let id = self.jobs.start_export(&self.session, path);
        self.touch();
        id
    }

    /// Starts importing `paths`; with `place` the images go onto the sheets.
    pub fn start_import(&mut self, paths: Vec<String>, place: Option<ImportPlacement>) -> u64 {
        let id = self.jobs.start_import(paths, place);
        self.touch();
        id
    }

    pub fn cancel_job(&mut self, id: u64) {
        self.jobs.cancel(id);
        self.touch();
    }

    #[must_use]
    pub fn job_ids(&self) -> Vec<u64> {
        self.jobs.ids()
    }

    #[must_use]
    pub fn output_job_running(&self) -> bool {
        self.jobs.output_running()
    }

    /// Progress of job `id`; the final status (with feedback) comes once, then the job is gone.
    pub fn poll_job(&mut self, id: u64) -> Option<JobStatus> {
        let mut jobs = std::mem::take(&mut self.jobs);
        let status = jobs.poll(id, self);
        self.jobs = jobs;
        if status.as_ref().is_some_and(|s| !s.running) {
            self.touch();
        }
        status
    }
}

fn busy() -> JobFeedback {
    JobFeedback {
        ok: false,
        message: tr!("A print or export is still running.").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumaprint_doc::PrintScope;
    use std::time::{Duration, Instant};

    fn wait(c: &mut Controller, id: u64) -> JobStatus {
        let start = Instant::now();
        loop {
            let status = c.poll_job(id).expect("job known");
            if !status.running {
                return status;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "job hangs");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn png(dir: &std::path::Path, name: &str) -> String {
        let path = dir.join(name);
        lumaprint_codecs::save_png8_with_dpi(40, 30, &vec![120u8; 40 * 30 * 3], 300, &path)
            .unwrap();
        path.display().to_string()
    }

    #[test]
    fn export_runs_in_the_background_and_reports_once() {
        let mut c = Controller::default();
        c.exec(EngineCommand::AddDemoImages);
        c.session.doc.export.dpi = 72;
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("sheet");
        let id = c.start_export(&target.display().to_string()).unwrap();
        assert!(c.output_job_running());
        // A second print or export is refused until the first was reported finished.
        assert!(c.start_export(&target.display().to_string()).is_err());
        assert!(c.start_print().is_err());
        let status = wait(&mut c, id);
        let feedback = status.feedback.expect("feedback");
        assert!(feedback.ok, "{}", feedback.message);
        assert!(std::fs::read_dir(dir.path()).unwrap().next().is_some());
        assert!(c.poll_job(id).is_none(), "reported once, then forgotten");
        assert!(!c.output_job_running());
    }

    #[test]
    fn a_cancelled_export_stops_before_the_next_sheet() {
        let mut c = Controller::default();
        c.exec(EngineCommand::AddDemoImages);
        let ids: Vec<u64> = c.session.doc.images.iter().map(|i| i.id).collect();
        c.exec(EngineCommand::AddPage {
            initial_image_id: Some(ids[0]),
        });
        c.session.doc.print_scope = PrintScope::AllPages;
        c.session.doc.export.dpi = 72;
        let dir = tempfile::tempdir().unwrap();
        let id = c
            .start_export(&dir.path().join("out.tif").display().to_string())
            .unwrap();
        c.cancel_job(id);
        let status = wait(&mut c, id);
        let feedback = status.feedback.expect("feedback");
        assert!(!feedback.ok);
        assert!(!dir.path().join("out_sheet2.tif").exists());
    }

    #[test]
    fn quitting_cancels_and_joins_a_blocked_import() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<String> = (0..4)
            .map(|i| png(dir.path(), &format!("{i}.png")))
            .collect();
        let mut jobs = Jobs::default();
        // Never polled: the decoder thread blocks on the full channel.
        jobs.start_import(paths, None);
        std::thread::sleep(Duration::from_millis(100));
        let start = Instant::now();
        jobs.cancel_all_and_wait(Duration::from_secs(10));
        assert!(jobs.ids().is_empty());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn an_import_job_adds_and_places_images_in_one_undo_step() {
        let dir = tempfile::tempdir().unwrap();
        let paths = vec![
            png(dir.path(), "a.png"),
            png(dir.path(), "b.png"),
            png(dir.path(), "c.png"),
            dir.path().join("missing.png").display().to_string(),
        ];
        let mut c = Controller::default();
        let id = c.start_import(
            paths,
            Some(ImportPlacement {
                start_page: 0,
                target_slot: Some((0, 0)),
            }),
        );
        let status = wait(&mut c, id);
        assert_eq!(c.session.doc.images.len(), 3);
        assert_eq!(
            c.session.doc.page_slots(0).first().copied().flatten(),
            Some(c.session.doc.images[0].id)
        );
        let feedback = status.feedback.expect("feedback");
        assert!(!feedback.ok, "the missing file is reported");
        assert!(c.take_notices().iter().any(|n| n.error));
        c.exec(EngineCommand::Undo);
        assert!(
            c.session.doc.images.is_empty(),
            "one undo step for the whole import"
        );
    }
}
