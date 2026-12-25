//! Scripted demo scenes for the documentation screenshots (`--generate-screenshots`).

use crate::*;

/// Number of screenshot scenes per language.
const SCREENSHOT_SCENES: u8 = 9;

/// Time a scene settles before its shot (popup fade-in, texture uploads).
const SCREENSHOT_SETTLE_S: f64 = 0.4;

impl LumaPrintApp {
    /// Starts the automated documentation screenshot sequence (`--generate-screenshots`).
    pub fn enable_screenshot_mode(&mut self) {
        self.set_screenshot_language(lumaprint_i18n::Language::English);
        self.screenshot_step = Some(0);
    }

    pub(crate) fn configure_screenshot_scene(&mut self, idx: u8) {
        let lang = if idx < SCREENSHOT_SCENES {
            lumaprint_i18n::Language::English
        } else {
            lumaprint_i18n::Language::German
        };
        let scene = idx % SCREENSHOT_SCENES;

        let find_ids = |doc: &PrintJobDocument, needle: &str| -> Vec<u64> {
            doc.images
                .iter()
                .filter(|img| img.display_name.contains(needle) || img.path.contains(needle))
                .map(|img| img.id)
                .collect()
        };

        if scene == 0 {
            self.set_screenshot_language(lang);
            self.session = Session::new();
            let _ = self.session.populate_demo_for_screenshots();
            let all_ids: Vec<u64> = self.session.doc.images.iter().map(|i| i.id).collect();
            let col_h_ids = find_ids(&self.session.doc, "format-col-h");
            let first_col_h = find_ids(&self.session.doc, "IMG_7681")
                .first()
                .copied()
                .or_else(|| col_h_ids.first().copied())
                .or_else(|| all_ids.first().copied())
                .unwrap_or(1);
            let _ = self
                .session
                .execute(EngineCommand::SetPaperSizeKey("A4".into()));
            let _ = self
                .session
                .execute(EngineCommand::SetMediaKey("VelvetFineArt".into()));
            let std_spec = StandardLayoutSpec {
                orientation: Orientation::Landscape,
                ..Default::default()
            };
            let _ = self
                .session
                .execute(EngineCommand::SetLayoutMode(LayoutMode::Standard(std_spec)));
            let _ = self.session.execute(EngineCommand::PlacePoolImageOnSheet {
                image_id: first_col_h,
                page_index: 0,
                slot_index: Some(0),
            });
            let second_id = col_h_ids
                .iter()
                .copied()
                .find(|&id| id != first_col_h)
                .or_else(|| all_ids.iter().copied().find(|&id| id != first_col_h));
            if let Some(sec_id) = second_id {
                let _ = self.session.execute(EngineCommand::AddPage {
                    initial_image_id: Some(sec_id),
                });
            }
            let _ = self
                .session
                .execute(EngineCommand::SelectPage { page_index: 0 });
            self.session.doc.show_rulers = true;
            self.session.doc.show_slot_guides = false;
            self.slot_selected = false;
            self.page_texture = None;
            self.page_thumb_textures.clear();
            self.thumbnail_textures.clear();
            self.forced_dock_open = Some(&["printer", "layout", "color"]);
            self.dirty_preview = true;
        } else if scene == 1 {
            let mut horiz_ids: Vec<u64> = find_ids(&self.session.doc, "format-col-h")
                .into_iter()
                .chain(find_ids(&self.session.doc, "format-bw-h"))
                .chain(find_ids(&self.session.doc, "format-sw-h"))
                .collect();
            if horiz_ids.is_empty() {
                horiz_ids = self
                    .session
                    .doc
                    .images
                    .iter()
                    .filter(|img| img.meta.width >= img.meta.height)
                    .map(|img| img.id)
                    .collect();
            }
            if horiz_ids.is_empty() {
                horiz_ids = self.session.doc.images.iter().map(|i| i.id).collect();
            }
            let tpl = TemplateLayoutSpec {
                orientation: Orientation::Landscape,
                template_id: String::from("EPL_ThemeLayout4"),
                cut_marks: false,
                caption_mode: SlotCaptionMode::None,
                ..Default::default()
            };
            let _ = self
                .session
                .execute(EngineCommand::SetLayoutMode(LayoutMode::Template(tpl)));
            if !horiz_ids.is_empty() {
                for slot_index in 0..4 {
                    let image_id = horiz_ids[slot_index % horiz_ids.len()];
                    let _ = self.session.execute(EngineCommand::AssignImageToPageSlot {
                        page_index: 0,
                        slot_index,
                        image_id: Some(image_id),
                    });
                }
            }
            self.session.doc.show_slot_guides = false;
            self.slot_selected = false;
            self.forced_dock_open = Some(&["layout"]);
            self.dirty_preview = true;
        } else if scene == 2 {
            let col_v_id = find_ids(&self.session.doc, "format-col-v")
                .first()
                .copied()
                .or_else(|| self.session.doc.images.first().map(|i| i.id))
                .unwrap_or(1);
            if let Some(img) = self
                .session
                .doc
                .images
                .iter()
                .find(|i| i.id == col_v_id)
                .cloned()
            {
                let mut crop = img.crop;
                crop.rotation_deg = 0;
                let _ = self.session.execute(EngineCommand::SetImageCrop {
                    image_id: col_v_id,
                    crop,
                });
            }
            let _ = self
                .session
                .execute(EngineCommand::ClearPageSlots { page_index: 0 });
            let gw = GalleryWrapSpec {
                canvas_size_mm: SizeMm {
                    width_mm: 130.0,
                    height_mm: 195.0,
                },
                thickness_mm: 20.0,
                back_extension_mm: 5.0,
                cut_marks: true,
                effect: GalleryWrapEffect::MirrorShaded { blur_percent: 35 },
            };
            let _ = self
                .session
                .execute(EngineCommand::SetLayoutMode(LayoutMode::GalleryWrap(gw)));
            let _ = self.session.execute(EngineCommand::AssignImageToPageSlot {
                page_index: 0,
                slot_index: 0,
                image_id: Some(col_v_id),
            });
            self.session.doc.show_slot_guides = false;
            self.slot_selected = false;
            self.forced_dock_open = Some(&["layout"]);
            self.dirty_preview = true;
        } else if scene == 3 {
            let ids: Vec<u64> = self.session.doc.images.iter().map(|i| i.id).collect();
            for &img_id in &ids {
                if let Some(img) = self
                    .session
                    .doc
                    .images
                    .iter()
                    .find(|i| i.id == img_id)
                    .cloned()
                {
                    let mut crop = img.crop;
                    crop.rotation_deg = 0;
                    let _ = self.session.execute(EngineCommand::SetImageCrop {
                        image_id: img_id,
                        crop,
                    });
                }
            }
            let _ = self
                .session
                .execute(EngineCommand::ClearPageSlots { page_index: 0 });
            let comp = FreeComposerSpec {
                orientation: Orientation::Landscape,
                page_margin_mm: 10.0,
                nest_gap_mm: 6.0,
                allow_rotation_in_nest: false,
                cut_marks: false,
                default_size_mm: SizeMm {
                    width_mm: 90.0,
                    height_mm: 60.0,
                },
                ..Default::default()
            };
            let _ = self
                .session
                .execute(EngineCommand::SetLayoutMode(LayoutMode::FreeComposer(comp)));
            for &img_id in &ids {
                let _ = self.session.execute(EngineCommand::PlacePoolImageOnSheet {
                    image_id: img_id,
                    page_index: 0,
                    slot_index: None,
                });
            }
            let _ = self
                .session
                .execute(EngineCommand::SelectPage { page_index: 0 });
            self.session.doc.show_slot_guides = false;
            self.slot_selected = false;
            self.forced_dock_open = Some(&["layout"]);
            self.dirty_preview = true;
        } else if scene == 4 {
            let col_h_id = find_ids(&self.session.doc, "IMG_7681")
                .first()
                .copied()
                .or_else(|| find_ids(&self.session.doc, "format-col-h").first().copied())
                .or_else(|| self.session.doc.images.first().map(|i| i.id))
                .unwrap_or(1);
            while self.session.doc.pages.len() > 2 {
                let last = self.session.doc.pages.len() - 1;
                let _ = self
                    .session
                    .execute(EngineCommand::RemovePage { page_index: last });
            }
            let _ = self
                .session
                .execute(EngineCommand::SelectPage { page_index: 0 });
            let _ = self
                .session
                .execute(EngineCommand::ClearPageSlots { page_index: 0 });
            let std_spec = StandardLayoutSpec {
                orientation: Orientation::Landscape,
                ..Default::default()
            };
            let _ = self
                .session
                .execute(EngineCommand::SetLayoutMode(LayoutMode::Standard(std_spec)));
            let _ = self.session.execute(EngineCommand::AssignImageToPageSlot {
                page_index: 0,
                slot_index: 0,
                image_id: Some(col_h_id),
            });
            let _ = self
                .session
                .execute(EngineCommand::SetColorAdvancedMode(true));
            let _ = self.session.execute(EngineCommand::SetColorMode(
                ColorManagementMode::UseIccProfile,
            ));
            let _ = self.session.execute(EngineCommand::SetOutputSharpening(
                OutputSharpening::Standard,
            ));
            let mut sp = self.session.doc.color.softproof;
            sp.enabled = true;
            sp.simulate_paper_white = true;
            sp.gamut_warning = false;
            let _ = self.session.execute(EngineCommand::SetSoftproof(sp));
            self.session.doc.show_slot_guides = false;
            self.slot_selected = false;
            self.forced_dock_open = Some(&["color", "ink"]);
            self.dirty_preview = true;
        } else if scene == 5 {
            let bw_h_id = find_ids(&self.session.doc, "format-bw-h")
                .into_iter()
                .chain(find_ids(&self.session.doc, "format-sw-h"))
                .next()
                .or_else(|| self.session.doc.images.first().map(|i| i.id))
                .unwrap_or(1);
            let _ = self.session.execute(EngineCommand::AssignImageToPageSlot {
                page_index: 0,
                slot_index: 0,
                image_id: Some(bw_h_id),
            });
            let mut sp = self.session.doc.color.softproof;
            sp.enabled = false;
            let _ = self.session.execute(EngineCommand::SetSoftproof(sp));
            let _ = self
                .session
                .execute(EngineCommand::SetColorAdvancedMode(true));
            let _ = self.session.execute(EngineCommand::SetColorMode(
                ColorManagementMode::AdvancedBwPhoto,
            ));
            let mut abw = self.session.doc.color.abw.clone();
            abw.apply_preset(AbwTonePreset::Warm);
            abw.contrast = 6;
            abw.shadow_toning = 4;
            let _ = self.session.execute(EngineCommand::SetAbwSettings(abw));
            self.session.doc.show_slot_guides = false;
            self.slot_selected = false;
            self.forced_dock_open = Some(&["color"]);
            self.dirty_preview = true;
        } else if (6..=8).contains(&scene) {
            let col_h_id = find_ids(&self.session.doc, "IMG_7681")
                .first()
                .copied()
                .or_else(|| find_ids(&self.session.doc, "format-col-h").first().copied())
                .or_else(|| self.session.doc.images.first().map(|i| i.id))
                .unwrap_or(1);
            let _ = self.session.execute(EngineCommand::SetColorMode(
                ColorManagementMode::UseIccProfile,
            ));
            let (paper_key, unit, frame_w, frame_h) = match lang {
                lumaprint_i18n::Language::English => {
                    ("Letter", DisplayUnit::Inch, 127.0, 177.8) // 5 × 7 in on US Letter
                }
                lumaprint_i18n::Language::German => {
                    ("A4", DisplayUnit::Mm, 150.0, 150.0) // Quadrat 15 × 15 cm on A4
                }
            };
            let _ = self
                .session
                .execute(EngineCommand::SetPaperSizeKey(paper_key.into()));
            self.session.doc.display_unit = unit;
            let std_spec = StandardLayoutSpec {
                orientation: Orientation::Portrait,
                criterion: SizingCriterion::Frame,
                manual_rect_mm: RectMm::new(0.0, 0.0, frame_w, frame_h),
                ..Default::default()
            };
            let _ = self
                .session
                .execute(EngineCommand::SetLayoutMode(LayoutMode::Standard(std_spec)));
            let _ = self.session.execute(EngineCommand::AssignImageToPageSlot {
                page_index: 0,
                slot_index: 0,
                image_id: Some(col_h_id),
            });
            if let Some(img) = self
                .session
                .doc
                .images
                .iter()
                .find(|i| i.id == col_h_id)
                .cloned()
            {
                let mut crop = img.crop;
                crop.fill_slot = true;
                crop.pan_x = 0.0;
                crop.pan_y = 0.0;
                let _ = self.session.execute(EngineCommand::SetImageCrop {
                    image_id: col_h_id,
                    crop,
                });
            }
            self.session.doc.show_slot_guides = false;
            self.slot_selected = false;
            self.forced_dock_open = Some(&["layout"]);
            if scene >= 7 {
                // 7: crop popup (filled, slightly zoomed in); 8: align popup (fitted, top left).
                if let Some(img) = self.session.doc.images.iter().find(|i| i.id == col_h_id) {
                    let mut crop = img.crop;
                    if scene == 7 {
                        crop.slot_zoom = 1.3;
                        crop.pan_y = -0.4;
                    } else {
                        crop.fill_slot = false;
                        crop.slot_zoom = 1.0;
                        crop.pan_x = 0.0;
                        crop.pan_y = 0.0;
                        crop.align = FrameAlign {
                            horizontal: AxisAlign::Start,
                            vertical: AxisAlign::Start,
                        };
                    }
                    let _ = self.session.execute(EngineCommand::SetImageCrop {
                        image_id: col_h_id,
                        crop,
                    });
                }
                let _ = self.session.execute(EngineCommand::SelectSlot {
                    page_index: 0,
                    slot_index: 0,
                });
                self.slot_selected = true;
                self.screenshot_open_crop_popup = scene == 7;
                self.screenshot_open_align_popup = scene == 8;
                // Frame guide visible, so the free space next to the aligned photo shows.
                self.session.doc.show_slot_guides = scene == 8;
            }
            self.dirty_preview = true;
        }
    }

    pub(crate) fn handle_screenshot_step(&mut self, ctx: &Context) {
        let Some(step) = self.screenshot_step else {
            return;
        };
        let idx = step / 4;
        let sub = step % 4;
        if idx >= 2 * SCREENSHOT_SCENES {
            self.screenshot_step = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let shot = ctx.input(|i| {
            i.events.iter().find_map(|ev| {
                if let egui::Event::Screenshot { image, .. } = ev {
                    Some(std::sync::Arc::clone(image))
                } else {
                    None
                }
            })
        });

        match sub {
            0 => {
                self.configure_screenshot_scene(idx);
                self.screenshot_settle_from = ctx.input(|i| i.time);
                self.screenshot_step = Some(step + 1);
                ctx.request_repaint();
            }
            1 => {
                // Let fade-ins (popups) finish before the shot.
                if ctx.input(|i| i.time) - self.screenshot_settle_from >= SCREENSHOT_SETTLE_S {
                    self.screenshot_step = Some(step + 1);
                }
                ctx.request_repaint();
            }
            2 => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                self.screenshot_step = Some(step + 1);
                ctx.request_repaint();
            }
            _ => {
                if let Some(img) = shot {
                    let lang_dir = if idx < SCREENSHOT_SCENES { "en" } else { "de" };
                    let scene = idx % SCREENSHOT_SCENES;
                    // The crop popup is shown as a detail: strip and popup only.
                    let img = match (scene, self.strip_popup_area) {
                        (7 | 8, Some(area)) => {
                            let ppp = ctx.pixels_per_point();
                            let screen = Rect::from_min_size(
                                Pos2::ZERO,
                                Vec2::new(img.width() as f32, img.height() as f32) / ppp,
                            );
                            let area = Rect::from_min_max(
                                area.min - Vec2::new(8.0, 0.0),
                                // The align popup is small: also show the aligned photo below it.
                                area.max + Vec2::new(0.0, if scene == 8 { 360.0 } else { 16.0 }),
                            )
                            .intersect(screen);
                            std::sync::Arc::new(img.region(&area, Some(ppp)))
                        }
                        _ => img,
                    };
                    let filename = match scene {
                        0 => "ui_overview_standard.png",
                        1 => "ui_layout_template.png",
                        2 => "ui_layout_gallery_wrap.png",
                        3 => "ui_layout_gang.png",
                        4 => "ui_color_softproof.png",
                        5 => "ui_color_abw.png",
                        6 => "ui_layout_standard_frame.png",
                        7 => "ui_crop_popup.png",
                        _ => "ui_align_popup.png",
                    };
                    let path = format!("docs/manual/{lang_dir}/images/{filename}");
                    save_color_image_png(&img, Path::new(&path));
                    let next_idx = idx + 1;
                    if next_idx >= 2 * SCREENSHOT_SCENES {
                        self.screenshot_step = None;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        self.screenshot_step = Some(next_idx * 4);
                        ctx.request_repaint();
                    }
                } else {
                    ctx.request_repaint();
                }
            }
        }
    }
}
