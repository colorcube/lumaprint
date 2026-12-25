use super::*;
use crate::canvas::slots::compute_shift_crop_drag;
use lumaprint_shell::guide::{
    ONLINE_MANUAL_URL_DE, ONLINE_MANUAL_URL_EN, resolve_user_guide_target_in_roots,
};
use lumaprint_ui_kit::DockDropTarget;

#[test]
fn empty_startup_and_menu_demo_images_load_into_pool_only() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new();
    assert!(app.session.doc.images.is_empty());
    assert_eq!(app.session.doc.page_slots(0)[0], None);
    assert!(!app.slot_selected);

    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert!(app.cached_solved.is_some());

    // Menu action: Testbilder in Pool laden -> adds to pool without auto-placing onto Bogen 1
    app.exec(EngineCommand::AddDemoImages);
    assert_eq!(app.session.doc.images.len(), 2);
    assert_eq!(app.session.doc.page_slots(0)[0], None);
}

#[test]
fn headless_egui_frame_runs_without_panicking_and_dock_width_stays_stable() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new_with_demo();
    let mut widths = Vec::new();
    for frame in 0..10 {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::PointerMoved(Pos2::new(
            80.0 + (frame as f32),
            160.0,
        )));
        let _ = ctx.run(input, |ctx| {
            app.render_ui(ctx);
            if let Some(state) = egui::containers::panel::PanelState::load(
                ctx,
                egui::Id::new("left_filmstrip_panel"),
            ) {
                widths.push(state.rect.width());
            }
        });
    }
    assert!(app.cached_solved.is_some());
    assert!(!app.thumbnail_textures.is_empty());
    assert!(widths.len() >= 10);
    let first_settled = widths[1];
    for &w in &widths[1..] {
        assert!(
            (w - first_settled).abs() < 0.5,
            "left_filmstrip_panel width drifted across frames: {widths:?}"
        );
    }
}

#[test]
fn headless_all_pages_overview_and_multi_page_navigator_render_cleanly() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new_with_demo();
    app.exec(EngineCommand::AutoDistributePoolImages {
        only_unassigned: true,
    });
    assert_eq!(app.session.doc.page_count(), 2);
    app.exec(EngineCommand::SetCanvasViewMode(
        CanvasViewMode::AllPagesOverview,
    ));
    app.pending_folder_import = Some((1..=60).map(|i| format!("img_{i}.tif")).collect());

    for _ in 0..3 {
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.render_ui(ctx);
        });
    }
    assert_eq!(app.page_thumb_textures.len(), 2);
    assert_eq!(app.cached_all_solved.len(), 2);
}

#[test]
fn ctrl_plus_minus_zooms_canvas_without_scaling_gui() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new();
    app.show_about_modal = true;

    // Initial frame sets zoom_with_keyboard = false
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert!(!ctx.options(|opt| opt.zoom_with_keyboard));
    assert_eq!(app.view.zoom, lumaprint_ui_kit::CanvasZoom::Fit);

    // Press Ctrl + Plus -> canvas zoom increases, GUI zoom_factor stays 1.0
    let mut input_plus = egui::RawInput::default();
    input_plus.modifiers.ctrl = true;
    input_plus.events.push(egui::Event::Key {
        key: egui::Key::Plus,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    });
    let _ = ctx.run(input_plus, |ctx| {
        app.render_ui(ctx);
    });
    let zoomed_in = app.view.real_factor();
    assert!(matches!(
        app.view.zoom,
        lumaprint_ui_kit::CanvasZoom::Real(_)
    ));
    assert!((ctx.zoom_factor() - 1.0).abs() < 1e-4);

    // Press Ctrl + Minus -> canvas zoom decreases one step
    let mut input_minus = egui::RawInput::default();
    input_minus.modifiers.ctrl = true;
    input_minus.events.push(egui::Event::Key {
        key: egui::Key::Minus,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    });
    let _ = ctx.run(input_minus, |ctx| {
        app.render_ui(ctx);
    });
    assert!(app.view.real_factor() < zoomed_in);
    assert!((ctx.zoom_factor() - 1.0).abs() < 1e-4);
}

#[test]
fn ctrl_wheel_and_shift_wheel_and_fit_fill_flip_work_cleanly() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new_with_demo();

    // Run initial frame to populate last_canvas_rect and last_slot_screen_rects
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert!(!app.last_slot_screen_rects.is_empty());
    let slot_center = app.last_slot_screen_rects[0].2.center();

    // 1. Ctrl + Mouse Wheel over canvas -> zooms app.zoom
    let mut input_ctrl_wheel = egui::RawInput::default();
    input_ctrl_wheel.modifiers.ctrl = true;
    input_ctrl_wheel
        .events
        .push(egui::Event::PointerMoved(slot_center));
    input_ctrl_wheel.events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: Vec2::new(0.0, 1.0),
        modifiers: egui::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    });
    let _ = ctx.run(input_ctrl_wheel, |ctx| {
        app.render_ui(ctx);
    });
    assert!(
        app.view.relative_to_fit() > 1.01,
        "expected Ctrl+Wheel to zoom in, got {}",
        app.view.relative_to_fit()
    );

    // 2. Shift + Mouse Wheel over occupied slot -> zooms image in slot (crop.slot_zoom)
    let mut input_shift_wheel = egui::RawInput::default();
    input_shift_wheel.modifiers.shift = true;
    input_shift_wheel
        .events
        .push(egui::Event::PointerMoved(slot_center));
    input_shift_wheel.events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: Vec2::new(0.0, 1.0),
        modifiers: egui::Modifiers {
            shift: true,
            ..Default::default()
        },
    });
    let _ = ctx.run(input_shift_wheel, |ctx| {
        app.render_ui(ctx);
    });
    let active_img = &app.session.doc.images[1];
    assert!(
        active_img.crop.slot_zoom > 1.05,
        "expected Shift+Wheel to increase slot_zoom, got {}",
        active_img.crop.slot_zoom
    );

    // 3. Test Fill / Fit / FlipVertical helpers
    app.set_image_fit_mode(2, true);
    assert!(app.session.doc.images[1].crop.fill_slot);
    assert!((app.session.doc.images[1].crop.slot_zoom - 1.0).abs() < 1e-5);
    app.toggle_flip_vertical(2);
    assert!(app.session.doc.images[1].crop.flip_vertical);
    app.set_image_fit_mode(2, false);
    assert!(!app.session.doc.images[1].crop.fill_slot);
}

#[test]
fn internal_drag_from_pool_to_sheet_places_and_adds_pages() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new_with_demo();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert_eq!(app.session.doc.page_count(), 1);

    // Simulate dragging PoolImage(1) and dropping onto the general canvas area (outside slot, or when Bogen 1 is already full)
    app.active_drag = Some(DragPayload::PoolImage(1));
    app.last_drag_pos = Some(app.last_canvas_rect.left_top() + Vec2::new(5.0, 5.0));
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    // Since Bogen 1 already had image 2 in its only slot, dropping PoolImage(1) onto the Bogen adds Bogen 2!
    assert_eq!(app.session.doc.page_count(), 2);
    assert_eq!(app.session.doc.page_slots(1)[0], Some(1));
}

#[test]
fn os_drag_and_drop_with_deferred_xdnd_cursor_and_native_dialog_rx_work() {
    let dir = tempfile::tempdir().unwrap();
    let img_path = dir.path().join("dropped_test.png");
    let chart = lumaprint_codecs::generate_test_chart_16bit(32, 24).unwrap();
    lumaprint_codecs::save_png16(&chart.buffer, &img_path).unwrap();

    let ctx = Context::default();
    let mut app = LumaPrintApp::new_with_demo();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert_eq!(app.session.doc.images.len(), 2);
    assert_eq!(app.session.doc.page_count(), 1);

    // Simulate X11 XDND drop where Frame 1 has dropped_files and hover_pos = None (pointer grab held by file manager),
    // and Frame 2 delivers PointerMoved over the Bogen once the grab releases.
    let mut drop_frame = egui::RawInput::default();
    drop_frame.dropped_files.push(egui::DroppedFile {
        path: Some(img_path.clone()),
        ..Default::default()
    });
    let _ = ctx.run(drop_frame, |ctx| {
        app.render_ui(ctx);
    });
    assert!(app.pending_os_dropped_paths.is_some());

    let mut enter_frame = egui::RawInput::default();
    enter_frame
        .events
        .push(egui::Event::PointerMoved(app.last_canvas_rect.center()));
    let _ = ctx.run(enter_frame, |ctx| {
        app.render_ui(ctx);
    });
    // Dropped onto Bogen -> imported into pool (now 3 images) AND placed onto a new sheet (now 2 pages)!
    run_until_jobs_end(&mut app, &ctx);
    assert_eq!(app.session.doc.images.len(), 3);
    assert_eq!(app.session.doc.page_count(), 2);

    // Also test unified native dialog channel result polling (both file and folder)
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialog_rx = Some(rx);
    tx.send(NativeDialogResult::AddPaths(vec![
        img_path,
        dir.path().to_path_buf(),
    ]))
    .unwrap();
    run_until_jobs_end(&mut app, &ctx);
    assert_eq!(app.session.doc.images.len(), 5);
}

#[test]
fn clicking_sheet_outside_image_deselects_slot_and_clicking_image_reselects_it() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new_with_demo();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert!(app.slot_selected);
    assert!(!app.last_slot_screen_rects.is_empty());

    // Click on the top-left corner of the canvas backdrop (outside the image slot)
    let bg_pos = app.last_canvas_rect.left_top() + Vec2::new(6.0, 6.0);
    let mut click_bg = egui::RawInput::default();
    click_bg.events.push(egui::Event::PointerMoved(bg_pos));
    click_bg.events.push(egui::Event::PointerButton {
        pos: bg_pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    click_bg.events.push(egui::Event::PointerButton {
        pos: bg_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(click_bg, |ctx| {
        app.render_ui(ctx);
    });
    assert!(
        !app.slot_selected,
        "Clicking on Bogen outside the image should deselect the slot"
    );

    // Now click in the center of the occupied image slot to re-select it
    let img_center = app.last_slot_screen_rects[0].2.center();
    let mut click_img = egui::RawInput::default();
    click_img.events.push(egui::Event::PointerMoved(img_center));
    click_img.events.push(egui::Event::PointerButton {
        pos: img_center,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    click_img.events.push(egui::Event::PointerButton {
        pos: img_center,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(click_img, |ctx| {
        app.render_ui(ctx);
    });
    assert!(
        app.slot_selected,
        "Clicking on the occupied image should re-select the slot"
    );
}

#[test]
fn two_stage_template_studio_bento_and_free_mode_with_cut_marks_and_captions() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new();
    app.show_template_builder_modal = true;
    app.template_studio.name = String::from("Bento 1+3 Frei");
    app.template_studio.rows = 3;
    app.template_studio.cols = 3;
    app.template_studio.selected_cells = Some([0, 0, 1, 2]);
    app.template_studio.merge_selected_cells();
    app.template_studio.cut_marks = true;
    app.template_studio.caption_mode = SlotCaptionMode::NumberAndFilename;

    let (paper_mm, printable_mm) =
        app.studio_paper_and_printable_mm(app.template_studio.orientation);
    // 3x3 grid with top 2x3 merged -> 1 large hero slot + 3 bottom slots = 4 slots total
    assert_eq!(
        app.template_studio.compute_bento_slots_mm(paper_mm).len(),
        4
    );

    // Render Stage 1 modal across 8 frames with mouse movements and verify the modal footer bar never shifts downward
    let mut footer_tops = Vec::new();
    for frame in 0..8 {
        let mut input = egui::RawInput::default();
        input.events.push(egui::Event::PointerMoved(Pos2::new(
            450.0 + (frame as f32) * 10.0,
            320.0 + (frame as f32) * 5.0,
        )));
        let _ = ctx.run(input, |ctx| {
            app.render_ui(ctx);
            if let Some(state) = egui::containers::panel::PanelState::load(
                ctx,
                egui::Id::new("studio_modal_bottom_bar"),
            ) {
                footer_tops.push(state.rect.min.y);
            }
        });
    }
    assert!(footer_tops.len() >= 7);
    let settled_top = footer_tops[1];
    for &y in &footer_tops[1..] {
        assert!(
            (y - settled_top).abs() < 0.5,
            "studio_modal_bottom_bar shifted vertically across hover frames: {footer_tops:?}"
        );
    }

    // Switch one-way into Stage 2 Free Mode and adjust slot 0 manually to 100x150 mm
    app.template_studio.enter_free_mode(paper_mm);
    assert!(app.template_studio.is_free_mode);
    assert_eq!(app.template_studio.free_slots_mm.len(), 4);
    app.template_studio.free_slots_mm[0] = RectMm::new(15.0, 15.0, 100.0, 150.0);

    // Render Stage 2 modal frame
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });

    // Save custom template and verify solver + 16-bit renderer
    let tpl = app
        .template_studio
        .build_layout_template(paper_mm, printable_mm);
    app.exec(EngineCommand::SaveCustomTemplate(tpl));
    assert!(matches!(app.session.doc.layout, LayoutMode::Template(_)));

    let solved = lumaprint_layout::solve_page_layout(&app.session.doc);
    assert_eq!(solved.slots.len(), 4);
    assert!(solved.slots[0].cut_marks);
    assert!(
        solved.slots[0]
            .caption_text
            .as_deref()
            .is_some_and(|c| c.starts_with("#01"))
    );
    assert!((solved.slots[0].slot_rect_mm.width_mm - 100.0).abs() < 0.01);
    assert!((solved.slots[0].slot_rect_mm.height_mm - 150.0).abs() < 0.01);
}

#[test]
fn dock_placements_tabs_and_collapsible_edges_render_cleanly() {
    let ctx = Context::default();
    let mut app = LumaPrintApp::new();

    // 1. Default: Pool Left, Bogenliste BottomInCanvas
    assert_eq!(app.session.doc.filmstrip_position, FilmstripPosition::Left);
    assert_eq!(
        app.session.doc.page_list_position,
        PageListPosition::BottomInCanvas
    );
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert!(!app.last_nav_card_rects.is_empty());

    // 2. Bogenliste BottomFullWidth + Pool Bottom (shared Bottom Dock with tabs)
    app.set_page_list_position(PageListPosition::BottomFullWidth);
    app.set_pool_position(FilmstripPosition::Bottom);
    assert_eq!(app.bottom_dock_tab, DockPanel::Pool);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    app.bottom_dock_tab = DockPanel::PageList;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert!(!app.last_nav_card_rects.is_empty());

    // 3. Both Pool and Bogenliste on Left (shared Left Dock with tabs)
    app.set_pool_position(FilmstripPosition::Left);
    app.set_page_list_position(PageListPosition::Left);
    assert_eq!(app.left_dock_tab, DockPanel::PageList);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert!(!app.last_nav_card_rects.is_empty());

    // 4. Pool in Right Dock as Tab next to Druck-Einstellungen
    app.set_pool_position(FilmstripPosition::RightTabbed);
    assert_eq!(app.right_dock_tab, RightDockTab::Pool);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert!(app.last_pool_rect.width() > 100.0);

    // 5. Collapse Left, Right, and Bottom docks -> slim edge handles render cleanly
    app.set_page_list_position(PageListPosition::BottomInCanvas);
    app.set_pool_position(FilmstripPosition::Left);
    app.session.doc.left_dock_collapsed = true;
    app.session.doc.right_dock_collapsed = true;
    app.session.doc.bottom_dock_collapsed = true;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
        assert!(
            egui::containers::panel::PanelState::load(
                ctx,
                egui::Id::new("left_dock_collapsed_strip")
            )
            .is_some()
        );
        assert!(
            egui::containers::panel::PanelState::load(
                ctx,
                egui::Id::new("right_dock_collapsed_strip")
            )
            .is_some()
        );
    });
    assert!(app.last_nav_card_rects.is_empty());

    app.set_page_list_position(PageListPosition::BottomFullWidth);
    app.session.doc.bottom_dock_collapsed = true;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
        assert!(
            egui::containers::panel::PanelState::load(
                ctx,
                egui::Id::new("bottom_dock_collapsed_strip")
            )
            .is_some()
        );
    });

    // 6. Drag & Drop a Dock header/tab onto a target drop zone (KDE / JetBrains IDEA style)
    app.session.doc.left_dock_collapsed = false;
    app.session.doc.right_dock_collapsed = false;
    app.session.doc.bottom_dock_collapsed = false;
    app.set_pool_position(FilmstripPosition::Left);
    app.set_page_list_position(PageListPosition::BottomInCanvas);

    let right_zone_center = app
        .dock_layout()
        .drop_zones(&app.dock_geometry(&ctx), DockPanel::Pool)
        .into_iter()
        .find(|z| z.target == DockDropTarget::Pool(FilmstripPosition::RightTabbed))
        .map(|z| z.hit_rect.center())
        .unwrap_or(Pos2::new(900.0, 300.0));

    app.active_drag = Some(DragPayload::DockPanel(DockPanel::Pool));
    app.last_drag_pos = Some(right_zone_center);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert_eq!(
        app.session.doc.filmstrip_position,
        FilmstripPosition::RightTabbed
    );

    let left_zone_center = app
        .dock_layout()
        .drop_zones(&app.dock_geometry(&ctx), DockPanel::PageList)
        .into_iter()
        .find(|z| z.target == DockDropTarget::PageList(PageListPosition::Left))
        .map(|z| z.hit_rect.center())
        .unwrap_or(Pos2::new(100.0, 300.0));

    app.active_drag = Some(DragPayload::DockPanel(DockPanel::PageList));
    app.last_drag_pos = Some(left_zone_center);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert_eq!(app.session.doc.page_list_position, PageListPosition::Left);

    // 7. When Bogenliste is Left, dragging Pool to BottomFullWidth docks Pool across full width
    let full_bottom_pool_center = app
        .dock_layout()
        .drop_zones(&app.dock_geometry(&ctx), DockPanel::Pool)
        .into_iter()
        .find(|z| z.target == DockDropTarget::Pool(FilmstripPosition::BottomFullWidth))
        .map(|z| z.hit_rect.center())
        .unwrap_or(Pos2::new(500.0, 740.0));

    app.active_drag = Some(DragPayload::DockPanel(DockPanel::Pool));
    app.last_drag_pos = Some(full_bottom_pool_center);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert_eq!(
        app.session.doc.filmstrip_position,
        FilmstripPosition::BottomFullWidth
    );
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
        assert!(
            egui::containers::panel::PanelState::load(ctx, egui::Id::new("full_bottom_dock_panel"))
                .is_some()
        );
    });

    // 8. Sticky bottom footer [ 🖨 Drucken | 💾 Export ] tabs & print feedback
    assert_eq!(app.print_footer_tab, PrintFooterTab::Print);
    app.print_footer_tab = PrintFooterTab::Export;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        app.render_ui(ctx);
    });
    assert_eq!(app.print_footer_tab, PrintFooterTab::Export);

    app.print_footer_tab = PrintFooterTab::Print;
    app.session.doc.pages[0].slot_assignments = vec![None; 25];
    app.session.doc.load_active_page_from_list();
    // Printing an empty sheet is refused before a job starts.
    app.start_print_job();
    assert!(app.jobs.ids().is_empty());
    assert!(
        matches!(app.print_job_ui_state, PrintJobUiState::Error(ref msg) if msg.contains("No image has been placed")),
        "expected PrintJobUiState::Error on empty sheet, got {:?}",
        app.print_job_ui_state
    );

    // 9. KDE Plasma color scheme parser (`~/.config/kdeglobals`)
    let sample_kdeglobals = r#"
[Colors:Window]
BackgroundNormal=42,46,50
ForegroundNormal=252,252,252
ForegroundInactive=161,169,177

[Colors:View]
BackgroundNormal=27,30,32
BackgroundAlternate=35,38,41
DecorationFocus=61,174,233

[Colors:Button]
BackgroundNormal=49,54,59

[Colors:Selection]
BackgroundNormal=61,174,233
"#;
    let kde_tokens = parse_kde_globals_tokens(sample_kdeglobals)
        .unwrap_or_else(|| Tokens::for_kind(ThemeKind::BreezeDark));
    assert!(kde_tokens.is_dark());
    assert_eq!(kde_tokens.dock, Color32::from_rgb(42, 46, 50));
    assert_eq!(kde_tokens.field, Color32::from_rgb(27, 30, 32));
    assert_eq!(kde_tokens.accent, Color32::from_rgb(61, 174, 233));

    // 10. Interactive Shift-Crop handle dragging (inward crop + outward uncrop)
    let init_rect = RectMm::new(20.0, 30.0, 120.0, 80.0);
    let init_crop = CropSpec::default();
    let (cropped, rect_cropped) = compute_shift_crop_drag(
        init_rect,
        init_crop,
        false,
        FreeSlotDragKind::ResizeE,
        -30.0,
        0.0,
        210.0,
        297.0,
    );
    assert!((cropped.norm_x - 0.0).abs() < 1e-6);
    assert!((cropped.norm_w - 0.75).abs() < 1e-6);
    assert!((rect_cropped.x_mm - 20.0).abs() < 1e-6);
    assert!((rect_cropped.width_mm - 90.0).abs() < 1e-6);

    // Dragging East handle back outward by +30 mm restores (`uncrops`) full width
    let (uncropped, rect_uncropped) = compute_shift_crop_drag(
        rect_cropped,
        cropped,
        false,
        FreeSlotDragKind::ResizeE,
        30.0,
        0.0,
        210.0,
        297.0,
    );
    assert!((uncropped.norm_x - 0.0).abs() < 1e-6);
    assert!((uncropped.norm_w - 1.0).abs() < 1e-6);
    assert!((rect_uncropped.width_mm - 120.0).abs() < 1e-6);

    // 11. Embedded 128x128 RGBA application icon + desktop & AppStream metainfo validation
    let icon = app_icon_data();
    assert_eq!(icon.width, 128);
    assert_eq!(icon.height, 128);
    assert_eq!(icon.rgba.len(), 128 * 128 * 4);

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let desktop_file = root.join("share/applications/de.colorcube.lumaprint.desktop");
    let metainfo_file = root.join("share/metainfo/de.colorcube.lumaprint.metainfo.xml");
    let svg_icon = root.join("share/icons/hicolor/scalable/apps/de.colorcube.lumaprint.svg");
    assert!(desktop_file.is_file());
    assert!(metainfo_file.is_file());
    assert!(svg_icon.is_file());
    if let Ok(out) = std::process::Command::new("desktop-file-validate")
        .arg(&desktop_file)
        .output()
    {
        assert!(
            out.status.success(),
            "desktop-file-validate failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    if let Ok(out) = std::process::Command::new("appstreamcli")
        .args(["validate", "--no-net"])
        .arg(&metainfo_file)
        .output()
    {
        assert!(
            out.status.success(),
            "appstreamcli validate failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // 12. User guide URL resolution (local site/ HTML vs. online fallback)
    if let Ok(tmp) = tempfile::tempdir() {
        let roots = vec![tmp.path().to_path_buf()];
        assert_eq!(
            resolve_user_guide_target_in_roots(lumaprint_i18n::Language::English, &roots),
            ONLINE_MANUAL_URL_EN
        );
        assert_eq!(
            resolve_user_guide_target_in_roots(lumaprint_i18n::Language::German, &roots),
            ONLINE_MANUAL_URL_DE
        );

        let local_en = tmp.path().join("site/manual/index.html");
        let local_de = tmp.path().join("site/handbuch/index.html");
        if let Some(p) = local_en.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(&local_en, "<html></html>");
        let res_en = resolve_user_guide_target_in_roots(lumaprint_i18n::Language::English, &roots);
        assert!(res_en.starts_with("file://") && res_en.ends_with("/site/manual/index.html"));

        // German falls back to local English HTML if only site/manual exists
        let res_de_fallback =
            resolve_user_guide_target_in_roots(lumaprint_i18n::Language::German, &roots);
        assert!(res_de_fallback.ends_with("/site/manual/index.html"));

        if let Some(p) = local_de.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(&local_de, "<html></html>");
        let res_de = resolve_user_guide_target_in_roots(lumaprint_i18n::Language::German, &roots);
        assert!(res_de.starts_with("file://") && res_de.ends_with("/site/handbuch/index.html"));
    }
}

/// Runs frames until no job is left (or fails after a minute).
fn run_until_jobs_end(app: &mut LumaPrintApp, ctx: &egui::Context) {
    let start = std::time::Instant::now();
    loop {
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.render_ui(ctx));
        if app.jobs.ids().is_empty() {
            return;
        }
        assert!(start.elapsed().as_secs() < 60, "job hangs");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn export_runs_as_a_job_and_reports_in_the_footer() {
    let mut app = LumaPrintApp::new_with_demo();
    let ctx = egui::Context::default();
    app.session.doc.export.dpi = 72;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sheet.tif");
    app.start_export_job(&path.display().to_string());
    assert!(matches!(
        app.print_job_ui_state,
        PrintJobUiState::Running(_)
    ));
    assert!(app.jobs.output_running());
    run_until_jobs_end(&mut app, &ctx);
    assert!(
        matches!(app.print_job_ui_state, PrintJobUiState::Success(_)),
        "{:?}",
        app.print_job_ui_state
    );
    assert!(path.exists());
}

#[test]
fn dropped_files_are_imported_as_a_job_onto_the_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.png");
    lumaprint_codecs::save_png8_with_dpi(40, 30, &vec![90u8; 40 * 30 * 3], 300, &path).unwrap();
    let mut app = LumaPrintApp::default();
    let ctx = egui::Context::default();
    app.start_import(
        vec![path.display().to_string()],
        Some(ImportPlacement {
            start_page: 0,
            target_slot: Some((0, 0)),
        }),
    );
    run_until_jobs_end(&mut app, &ctx);
    assert_eq!(app.session.doc.images.len(), 1);
    assert!(app.import_status.is_none());
    assert!(app.slot_selected);
    assert_eq!(
        app.session.doc.page_slots(0).first().copied().flatten(),
        Some(app.session.doc.images[0].id)
    );
}
