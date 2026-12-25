//! Shared egui building blocks for the LumaPrint family (LumaPrint, LumaZine).
//!
//! Only stateless helpers live here: functions that take `&mut egui::Ui` (or a value) plus
//! plain parameters. No app state, no traits. A helper moves here once both apps need it.
#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unimplemented,
        clippy::todo,
        clippy::unreachable
    )
)]

pub mod display;
pub mod dock;
pub mod guides;
pub mod handles;
pub mod image_section;
pub mod kde_scheme;
pub mod menu;
pub mod notices;
pub mod page_cards;
pub mod pool;
pub mod printer_settings;
pub mod softproof;
pub mod text_box;
pub mod theme;
pub mod toolbar;
pub mod widgets;
pub mod zoom;

pub use display::{build_thumbnail_color_image, sync_wayland_display_space};
pub use dock::{
    DockDropTarget, DockDropZone, DockGeometry, DockInfo, DockLayout, DockOutput, DockPanel,
    DockSide, FilmstripPosition, PageListPosition, RightDockTab, bottom_dock, left_dock,
    measure_tab_width, right_dock_header,
};
pub use guides::{draw_dashed_line, draw_dashed_rect, draw_frame_guide};
pub use handles::{
    ResizeHandle, SELECTION_COLOR, SELECTION_HANDLE_FILL, draw_resize_handles,
    draw_selection_frame, hit_test_resize_handles,
};
pub use image_section::{
    IMAGE_SECTION_POPUP_WIDTH, ImageSection, frame_align_controls, frame_align_menu,
    frame_align_picker, image_section_controls,
};
pub use menu::{
    MENU_ICON_COLUMN, MenuItem, menu_check, menu_entry, menu_heading, menu_note, menu_radio,
    menu_style, menu_sub, shortcut_label,
};
pub use notices::{INFO_SECONDS, MAX_NOTICES, Notice, NoticeKind, Notices, notices_overlay};
pub use page_cards::{
    PAGE_CARD_SPACING, PageCard, page_card_size, page_card_thumb_rect, paint_add_card,
    paint_page_card,
};
pub use pool::{
    PLACED_GREEN, PoolAction, PoolConfig, PoolEntry, PoolOutput, image_pool, truncate_label,
};
pub use printer_settings::{PrinterSettingsAction, PrinterSettingsView, printer_settings_section};
pub use softproof::{softproof_menu_entries, softproof_toolbar};
pub use text_box::{
    RECENT_FONTS_MAX, TEXT_FORMAT_CONTROL_HEIGHT, TextBoxOnScreen, TextEditOutput, TextFormat,
    bar_control_height, bar_group, bar_spacing, paint_text_cursor, remember_font,
    set_more_format_panel_open, text_box_keyboard, text_box_pointer, text_format_bar,
    text_format_grid_rows,
};
pub use theme::{
    KdeTypography, ThemeKind, Tokens, apply_theme_and_typography, install_kde_system_fonts,
    parse_kde_globals_tokens,
};
pub use toolbar::{
    CanvasActionIcon, IMAGE_ACTION_STRIP_HEIGHT, ImageAction, ImageActionState,
    ImageActionStripOutput, canvas_action_icon, card_frame, dock_section, draw_sheet_rulers,
    image_action_strip, image_action_strip_frame, rulers_toggle, slot_guides_toggle,
    undo_redo_button,
};
pub use widgets::{
    add_length_drag, add_length_drag_enabled, add_length_slider, edit_gesture, fmt_mm,
    format_size_in_unit, locale_drag, locale_slider, menu_checkbox_with_shortcut,
    menu_radio_with_shortcut, parse_decimal, unit_suffix,
};
pub use zoom::{
    CanvasView, CanvasZoom, DetectedScreen, NOMINAL_POINTS_PER_MM, ScreenScale, ZOOM_MAX, ZOOM_MIN,
    ZOOM_PRESETS, detect_screen, screen_calibration_controls, screen_calibration_window,
    zoom_combo, zoom_menu_entries,
};
