//! Image import in two parts, so the slow part can run on another thread:
//! [`decode_image_file`] reads and decodes a file (pure, no session), and
//! [`EngineCommand::AddDecodedImage`] adds the decoded image to the pool and optionally places
//! it on a sheet. All `AddDecodedImage` of one import job that follow each other directly form
//! one undo step.

use super::*;

/// A decoded image ready for the pool: 16-bit pixels in the working colour space (shared) and
/// the file's metadata.
#[derive(Clone)]
pub struct DecodedImage {
    pub buffer: Arc<ImageBuffer16>,
    pub meta: lumaprint_codecs::ImageMetadata,
}

impl std::fmt::Debug for DecodedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DecodedImage")
            .field("width", &self.buffer.width)
            .field("height", &self.buffer.height)
            .finish_non_exhaustive()
    }
}

/// Where an imported image goes besides the pool (drop on the canvas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportPlacement {
    /// Sheet from which the next free frame is searched.
    pub start_page: usize,
    /// Frame `(page, slot)` the image goes into if it is empty (the first dropped image).
    pub target_slot: Option<(usize, usize)>,
}

/// Reads and decodes an image file (8/16-bit TIFF, PNG, JPEG; embedded profiles converted to
/// the working space). Touches no session, so it can run on any thread.
pub fn decode_image_file(path: &str) -> Result<DecodedImage, EngineError> {
    let loaded = load_image_file(path)?;
    Ok(DecodedImage {
        buffer: Arc::new(loaded.buffer),
        meta: loaded.meta,
    })
}

impl Session {
    /// Adds a decoded image to the pool; returns its id and display name.
    pub(crate) fn add_decoded_to_pool(&mut self, path: &str, image: DecodedImage) -> (u64, String) {
        let id = self.next_image_id;
        self.next_image_id += 1;
        let fname = Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(path)
            .to_string();
        let aspect = f64::from(image.meta.width) / f64::from(image.meta.height.max(1));
        self.image_buffers
            .insert(id, (image.buffer, image.meta.color_space));
        self.doc.images.push(SourceImageEntry {
            id,
            path: path.to_string(),
            display_name: fname.clone(),
            meta: image.meta,
            crop: CropSpec::default(),
            composer_size_mm: SizeMm {
                width_mm: 90.0 * aspect.clamp(0.5, 2.0),
                height_mm: 90.0,
            },
            composer_pos_mm: (15.0, 15.0),
        });
        self.doc.active_image_index = self.doc.images.len().saturating_sub(1);
        (id, fname)
    }

    /// Places a freshly imported image like `ImportAndPlaceOnSheet`: into `target_slot` if
    /// that frame is empty, otherwise into the next free frame from `start_page` on.
    pub(crate) fn place_imported(&mut self, image_id: u64, placement: ImportPlacement) {
        let explicit_slot = placement.target_slot.and_then(|(pi, si)| {
            let is_empty = self
                .doc
                .pages
                .get(pi)
                .and_then(|p| p.slot_assignments.get(si))
                .copied()
                .flatten()
                .is_none();
            is_empty.then_some(si)
        });
        let start_page = placement
            .target_slot
            .map_or(placement.start_page, |(pi, _)| pi);
        let (placed_page, placed_slot) =
            self.place_image_id_on_sheet(image_id, start_page, explicit_slot);
        self.doc.active_page_index = placed_page;
        self.doc.active_slot_index = placed_slot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_png(dir: &Path, name: &str) -> String {
        let path = dir.join(name);
        lumaprint_codecs::save_png8_with_dpi(30, 20, &vec![90u8; 30 * 20 * 3], 300, &path).unwrap();
        path.display().to_string()
    }

    fn add(session: &mut Session, job: u64, path: &str, place: Option<ImportPlacement>) {
        session
            .execute(EngineCommand::AddDecodedImage {
                job_id: job,
                path: path.to_string(),
                image: decode_image_file(path).unwrap(),
                place,
            })
            .unwrap();
    }

    #[test]
    fn one_import_job_is_one_undo_step_unless_interrupted() {
        let dir = tempfile::tempdir().unwrap();
        let a = sample_png(dir.path(), "a.png");
        let b = sample_png(dir.path(), "b.png");
        let c = sample_png(dir.path(), "c.png");
        let mut session = Session::new();
        add(&mut session, 1, &a, None);
        add(&mut session, 1, &b, None);
        assert_eq!(session.doc.images.len(), 2);
        session.execute(EngineCommand::Undo).unwrap();
        assert!(session.doc.images.is_empty(), "both images in one step");

        // A user edit in between starts a new step for the rest of the job.
        add(&mut session, 2, &a, None);
        session.execute(EngineCommand::SetCopies(2)).unwrap();
        add(&mut session, 2, &b, None);
        add(&mut session, 2, &c, None);
        session.execute(EngineCommand::Undo).unwrap();
        assert_eq!(session.doc.images.len(), 1);
    }

    #[test]
    fn decoded_images_are_placed_like_import_and_place() {
        let dir = tempfile::tempdir().unwrap();
        let a = sample_png(dir.path(), "a.png");
        let b = sample_png(dir.path(), "b.png");

        let mut direct = Session::new();
        direct
            .execute(EngineCommand::ImportAndPlaceOnSheet {
                paths: vec![a.clone(), b.clone()],
                target_slot: Some((0, 0)),
            })
            .unwrap();

        let mut staged = Session::new();
        add(
            &mut staged,
            1,
            &a,
            Some(ImportPlacement {
                start_page: 0,
                target_slot: Some((0, 0)),
            }),
        );
        add(
            &mut staged,
            1,
            &b,
            Some(ImportPlacement {
                start_page: 0,
                target_slot: None,
            }),
        );
        assert_eq!(staged.doc.pages.len(), direct.doc.pages.len());
        for pi in 0..direct.doc.pages.len() {
            assert_eq!(staged.doc.page_slots(pi), direct.doc.page_slots(pi));
        }
        assert_eq!(staged.doc.active_page_index, direct.doc.active_page_index);
    }
}
