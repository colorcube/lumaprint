# Changelog

## 0.2.0 – 2026-12-25

### New

- **KDE Plasma interface `lumaprint-kde`:** a second, native Qt 6 / KDE Frameworks 6 interface on the same core (layout, colour management, soft proof, printing and export behave identically; both share the settings file). KDE menus and shortcuts, docks for pool, sheet list, printer, sheet layout, colour management, print and export, KDE colour schemes and Breeze icons, a colour-managed canvas (Wayland colour management), crop dialog, template studio, drag and drop. Built with CMake (`apps/lumaprint-kde`), installed locally with `scripts/install-kde-local.sh`; manual chapter 8.
- **Fedora package for the KDE interface:** each release builds `lumaprint-kde-<version>-1.fc45.x86_64.rpm` in a Fedora 45 container (`packaging/nfpm-kde.yaml`).
- **The egui themes as KDE colour schemes:** *LumaPrint Pro* (dark gray, medium gray like EPL, light gray, light) and *LumaPrint Studio* (dark, light) under *Settings → Color Scheme* of the KDE interface; they are not listed in other KDE programs.
- **Print, export and import run in the background** (both interfaces): a progress bar shows sheet and step and can cancel – a cancelled print stops before the next sheet goes to CUPS. The window stays usable; only one print or export runs at a time, and a job prints the state at its start. Imports add their images one by one, show their progress and are one undo step. Closing the window while a job runs asks first.

### Changed

- **egui menus like the KDE interface:** *File | Edit | View | Sheet | Image | Settings | Help* with the same entries in both interfaces: print and export in *File*, *Delete selection* in *Edit*, unit of measurement, workspace background and *Panels* (show/hide and dock positions, formerly *Settings → Arrange docks*) in *View*, new *Sheet* and *Image* menus. New shortcuts `Ctrl+O` (add images), `Ctrl+P` (print), `Ctrl+E` (export), `Ctrl+N` (new sheet).
- **Texts without emoji:** menus, context menus, buttons and messages of the egui interface use plain texts with the same English and German terms as the KDE interface.
- **Language follows the system:** the language menu is gone (German on German systems, English otherwise); a saved language choice is ignored.
- **Fixed frame (sizing *Frame*):** the size menu of the image context menu sets the frame size and keeps the *Frame* mode; rotating an image keeps the frame and only turns the image.
- **No message after a successful import** – the images are visible in the pool anyway; failures are still reported.
- **Repository layout:** the KDE shell lives in `apps/lumaprint-kde/`, `bin/install-desktop` moved to `scripts/install-desktop`, `nfpm.yaml` to `packaging/`, and the CMake build folders to `target/kde*`. The CMake build takes its version from `Cargo.toml`.

- **README:** new section on the sibling app LumaZine (photo zines and booklets).
- **Menus like in KDE apps:** every entry has an icon column on the left (icon, check box or radio mark, or empty, so all texts start at the same place), the text, and the shortcut right-aligned and dimmed, with translated modifier names (*Strg+Umschalt+S*). Submenus and headings line up; context menus (sheet, image slot, pool) too. *Reset all settings* moved to *Settings*; new *File → Quit* (`Ctrl+Q`). Shared with LumaZine as `lumaprint_ui_kit::MenuItem` / `menu_entry` / `menu_check` / `menu_radio` / `menu_sub` / `menu_heading`.
- **Active states look alike:** every on/off control (toolbar toggles, alignment and bold/italic buttons, the position picker) shows "on" like a selected choice – filled with the theme's accent – and "off" in the normal text colour; only unavailable controls are faint.
- **Image action strip:** a little taller (46 pt) with a separator line to the canvas and icon-high dividers (the strip keeps its height), in the theme's toolbar colour (it was a fixed dark tint that turned icons black on light themes); without an image it stays empty instead of showing greyed icons. Icons stay in the text colour (equally bright with a grey accent): the active mode is underlined in the accent, hover shows a background, *remove* turns the danger colour.

### Fixes & Improvements
- **Messages are shown:** notices over the bottom centre of the canvas – imports (failed files as an error), layout applied to all sheets, template or preset saved or loaded, settings reset, automatic switch to the ICC paper profile (soft proof, third-party paper); errors (failed commands, unreadable or unsaved settings, IPP query, user guide) stay until closed and can be copied. Before, these messages went nowhere. Routine messages ("printer selected", "sheet moved", …) are gone.
- **Zoom in real size:** New zoom box in the toolbar (before the soft proof): *Fit* (default) or `25 %`–`600 %` of the real paper size – at `100 %` an A5 sheet on screen is as large as a real A5 sheet. `Ctrl + wheel` zooms around the pointer, `Ctrl++` / `Ctrl+-` step through the levels, `Ctrl+0` fits; a sheet larger than the window moves with the wheel or the middle mouse button. The screen size is read from the monitor's EDID (Linux); *Settings → Calibrate screen…* measures it exactly with a ruler and is saved with the settings. Manual section added.
- **Image position in the frame:** New *Position in the frame* icon above the canvas (and entry in the image's context menu) with a 3 × 3 picker: a fitted image that does not fill its frame can sit at an edge or corner (e.g. at the top edge) instead of always in the middle. Shared with LumaZine through `lumaprint_geom::FrameAlign`. Manual section with screenshot; the other screenshots show the new icon.
- **German wording:** *Lineale anzeigen* (instead of *Zeige Lineal*), *90° nach links/rechts drehen*, and the UI size options in lower case (*90 % (kompakt)*), matching LumaZine.

### Internal
- New crates **`lumaprint-shell`** (toolkit-independent shell logic: selection, canvas interaction, drop rules, template studio state, panel view models as JSON) and **`lumaprint-ffi`** (panic-safe C ABI with JSON commands/queries and 16-bit previews for the KDE interface).
- Background jobs: `lumaprint_shell::jobs::Jobs` (one thread per job, `JobHost` for the shell's command path), engine `Session::prepare_print` / `prepare_export` → `OutputJob` (document copy, placed images as shared `Arc<ImageBuffer16>`, ICC profile, CUPS request), `decode_image_file` + `EngineCommand::AddDecodedImage` (one undo step per import job), `RenderObserver` in `lumaprint-render` for progress and cancelling between steps.
- `lumaprint_ui_kit::kde_scheme` writes the KDE `.colors` files from the egui theme tokens; a test keeps `apps/lumaprint-kde/resources/color-schemes` in sync.
- **Notices in the kit:** `lumaprint_ui_kit::Notices` / `notices_overlay` (shared with LumaZine); the engine reports `EngineNotice`s (`Session::take_notices`) instead of setting `status_message`.
- **Bordered spool crop shared:** cutting a bordered sheet to the PPD's imageable area before `lp` moved from `lumaprint-render` to `lumaprint_cups::bordered_spool_crop` / `ppd_max_imageable_dots` (unchanged), so LumaZine sends its sheets the same way.
- **Text: paragraph spacing.** `lumaprint_text::TextStyle::paragraph_spacing` (in lines, default 0) adds space between paragraphs; layout, rasterizing, measuring, *fit to frame* and the editing geometry all include it.
- **Kit format bar (used by LumaZine):** slimmer bar – bold / italic, size and *Fit*, horizontal alignment, vertical alignment as three buttons (no popup), colour, and *Aa…* with all settings (`text_format_grid_rows`, now with line and paragraph spacing and the vertical position). `TextFormat` gains `line_spacing` and `paragraph_spacing`; `text_format_grid_rows` takes `fitted_size_pt`. No functional change in LumaPrint (it does not show the format bar; paragraph spacing 0 lays out as before).
- Screenshot generator: each scene settles 0.4 s before its shot, so popups are fully faded in.
- `lumaprint-i18n`: applications built on the LumaPrint crates register their own German table (`set_app_translations`); shared texts are translated once by LumaPrint. `tr_literals` is shared for translation tests. LumaZine now uses `lumaprint_i18n::tr!`.
- New crate **`lumaprint-text`** (on `cosmic-text`): text boxes in millimeters with system fonts, word wrap, horizontal/vertical alignment and automatic font size. Text is laid out once in points without hinting, so every resolution (screen, print) gets the same line breaks. Used by LumaZine for its text boxes; LumaPrint's bitmap captions can move to it later.
- `lumaprint-text`: the generic families *Sans*, *Serif*, *Mono* resolve to the fonts the system configures (`fc-match`, else common fonts) – *Serif* used to fall back to a sans-serif font where *Times New Roman* is missing.
- `ui-kit`: the printer settings section (printer, media, paper size, source, borderless, quality, detailed settings) is `printer_settings_section`, returning `PrinterSettingsAction`s; LumaPrint maps them to its engine commands as before. The plain settings changes (queue defaults, media feed, paper source, input slot, quality, media constraints) are `PrinterSettings` methods in `doc`. No functional change in LumaPrint; LumaZine uses both for its cover and inner paper.
- `cups`: `set_sheet_raster_options` sets page size and raster options of a sheet (borderless page size from the PPD with `ppi`, or `print-scaling=fill` without one, which avoids the 2×2 split); used by LumaPrint and LumaZine.
- `ui-kit`: `page_card_thumb_rect` tells where a sheet card shows its thumbnail (to hit-test frames on it).
- `ui-kit`: `text_format_grid_rows` lays out the format controls as labelled grid rows (font, cut, size, alignment, colour), e.g. for editing a format style; the format bar is built from the same parts.
- `ui-kit` format bar: all controls equally high (from the UI font, `bar_control_height`) and vertically centered in groups (`bar_group`); *Fit to frame* is a ⤢ toggle like *B*/*I*; the vertical alignment is one button with a choice; narrower choice boxes so the bar fits above the canvas.
- `ui-kit` format bar: the cut is chosen as weight (*Thin* … *Black*, named as the font names them), width (only for families with several) and the toggles *B* (Regular ↔ Bold) and *I* (italic), instead of one long list of every cut.
- `ui-kit` font list: every name set in its own font (rasterized lazily, a few per frame), recently used fonts first (`remember_font`, list kept by the app).
- `lumaprint-text`: font cuts (`font_faces`, `nearest_face`, `TextStyle` weight/italic/width) with the names the fonts give them – static faces and the named instances of variable fonts (weight axis), e.g. *Light*, *SemiBold Italic*, *Condensed Bold*.
- `lumaprint-text::edit`: caret and selection geometry from the print layout and the editing operations (insert, delete, caret motion by character, word, line, word selection). `lumaprint-ui-kit::text_box`: on-canvas text box editing (keyboard, clipboard, IME, mouse selection, caret drawing) and the format bar for an action strip or, wrapping in groups, a narrow panel (font, cut, size, *fit to frame*, horizontal/vertical alignment, color). `edit_gesture` also groups runs of typing into one undo step.
- Minimum Rust version raised to **1.89** (required by `cosmic-text`); the newly applicable clippy lints (`if let` chains, `is_multiple_of`) are fixed.
- Canvas zoom (`CanvasView`, `zoom_combo`, `zoom_menu_entries`), monitor size from EDID (`ScreenScale`, `detect_screen`) and the calibration window live in `lumaprint-ui-kit` and are shared with LumaZine. `PersistentSettings` gained `screen_pixels_per_mm`.
- Soft proof toolbar controls and *View* menu entries moved to `lumaprint-ui-kit` (`softproof_toolbar`, `softproof_menu_entries`) and shared with LumaZine.

## 0.1.6 – 2026-12-23

### Fixes & Improvements
- **Borderless with Gutenprint (#7):** the driver's own borderless option is sent (e.g. `StpFullBleed=True` instead of `Borderless=True`); without a borderless page size in the PPD the sheet goes out with `print-scaling=fill` instead of `scaling=100`; paper sizes use the exact PPD dimensions (e.g. SuperB 330.2 × 482.6 mm).

## 0.1.5 – 2026-12-16

### Fixes & Improvements
- **Color-managed layout colors:** Margin color (Standard), background color (Template), frame lines, the Gallery Wrap *Color* side fill, cut marks and captions now pass through the same color management as the photos: through the paper ICC profile (or into the driver's color space) when printing, and into the monitor color space (with softproof) in the preview. Previously they were drawn as raw sRGB values, so colored margins printed slightly shifted and looked oversaturated on wide-gamut monitors. Cut marks and captions now print as neutral gray.
- **Slot guides under the photo:** Dashed slot guides are no longer drawn across photos: edges covered by the image are left out, so a photo that fills its slot shows no guide and a fitted photo shows it only along the free sides.
- **Theme-aware canvas icons:** The image action icons above the canvas, the rulers and the template studio cards now use the theme colors instead of fixed light-gray values, so they stay readable in light themes.
- **Image pool:** The context menu of a pool image also offers *Rotate 90° left*, and an empty pool shows a hint to drag images in or click *Add*.
- **Pool drop highlight:** Dragging a placed photo back over the image pool now shows the orange drop frame again (it checked the pool area before it was known in the current frame).
- **Resizable sheet list:** The sheet list docked at the bottom can be resized (120–320 px); the sheet cards grow and shrink with it.
- **Rotate icons:** The *Rotate 90° left/right* icons above the canvas are drawn as clean circular arrows again; the arc ran past the arrowhead and the arrowhead pointed against the direction of rotation.
- **Crop without distortion:** *Crop image* sets the share cut away per edge (left, top, right, bottom) instead of position and size. Previously moving *Top (Y)* or *Left (X)* without reducing the height/width made the crop reach past the image edge; the renderer cut it off but the layout kept the full aspect ratio, so the photo was stretched. Existing crops are now clamped the same way in layout and render.
- **Crop popup:** The crop icon above the canvas opens a popup right below it (like LumaZine) instead of a window: *Image section* (zoom and pan in the frame, reset) and *Crop source image*. Double-clicking the image or *Crop image…* in the pool's context menu still opens the source crop as a window, whose title no longer mentions "EPL crop view".
- **One undo step per gesture:** Dragging a slider, moving or resizing a frame, panning an image (Shift+drag) or a run of wheel steps (Shift+wheel zoom) is now undone in one step. Previously every frame of the drag recorded its own step, so undo had to be pressed many times.
- **Layout warning above the canvas:** A long warning next to the image icons (e.g. low resolution in German) no longer runs over the icons; it is shortened with "…" and shows the full text on hover.
- **Manual:** New section on the crop popup (chapter 3, *Fixed frame*) with a screenshot; chapters 1 and 2 updated, all screenshots refreshed.
- **Selection color:** The selected frame and its handles use the common system blue `#007AFF` (shared with LumaZine) instead of the previous lighter blue, for better contrast on white paper.

### Internal
- New `lumaprint-ui-kit` crate with the UI building blocks shared with LumaZine: themes and KDE typography, locale-aware number/length inputs (`locale_drag`, `locale_slider`, `add_length_drag`, `add_length_slider`), menu entries with shortcuts, Wayland display color space sync and monitor-space thumbnails. The *Roll width* slider (Panorama) now also uses the locale's decimal separator.
- Image placement in frames (Fit / Fill, in-frame zoom and pan) moved to `lumaprint_geom::placement` and the 8 frame resize handles (drawing, hit-test, cursors) to `lumaprint-ui-kit`, so LumaPrint and LumaZine place, zoom, pan and resize photos identically.
- `crates/ui-egui/src/lib.rs` (12,800 lines) split into modules (`canvas`, `docks`, `files`, `input`, `menu`, `screenshot`, `settings_panel/`, `template_studio/`, `tests`). Toolbar buttons (undo/redo, guides, rulers), the canvas action icons, rulers, card frames and dock sections moved to `lumaprint-ui-kit` and are shared with LumaZine.
- The image pool is a shared `lumaprint-ui-kit` widget (`image_pool`): it draws the pool and reports actions, which LumaPrint and LumaZine map to their own commands.
- The dock system (pool and sheet list placement, dock tabs, collapsed strips, drop zones, *View* menu entries) moved to `lumaprint-ui-kit` (`DockLayout`, `left_dock`, `bottom_dock`, `right_dock_header`); LumaZine uses the same docks.
- Image action strip above the canvas (icons, tooltips, dark background) moved into `lumaprint-ui-kit` (`image_action_strip`, `image_action_strip_frame`) and shared with LumaZine.
- Image section popup content (`image_section_controls`) moved into `lumaprint-ui-kit` and shared with LumaZine; `CropSpec::source_rect`, `edges` and `set_edges` in `lumaprint-doc`.
- Undo grouping per edit gesture: `lumaprint_ui_kit::edit_gesture` (mouse held or wheel run) and `Session::set_undo_gesture`, shared with LumaZine. The documentation screenshot generator has a crop popup scene.

## 0.1.4 – 2026-12-15

### Layout
- **Fixed frame sizing:** New *Frame* criterion in the Standard layout: the frame keeps a fixed size (e.g. `8 × 10 in` or `10 × 10 cm`) regardless of the image's aspect ratio; the photo is placed inside with Fit or Fill + pan and is never distorted.
- **US photo size presets** in inches (e.g. `4 × 6 in`, `5 × 7 in`), listed first when the display unit is inch.

### User interface
- **Locale-aware decimals:** Numbers are shown with the system's decimal separator (`LC_NUMERIC`, e.g. `8,5` for `de_DE`, `8.5` for `en_US`); input accepts both comma and point.
- **Menu shortcuts (#2):** Keyboard shortcuts in menus are right-aligned.
- German: *Appearance* is translated as *Erscheinungsbild*.
- Manual: documented the fixed frame mode and the US presets, refreshed screenshots.

## 0.1.3 – 2026-12-07

### Fixes & Improvements
- **PPD access without root:** Printer PPDs are fetched from the local CUPS daemon (Unix socket or `localhost:631`) when `/etc/cups/ppd` is not readable, so media, paper sizes and ICC profiles of the driver are available to normal users.
- **More paper size codes:** Gutenprint (`w864h1296`, `Tabloid`, `TabloidExtra`, …) and IPP/PWG names (`na_ledger_11x17in`, `iso_b4_250x353mm`, …) are resolved to their physical size, also without a readable PPD; the paper size follows the active printer.
- **Inch units** across the UI and on the vertical ruler.
- **X11:** The winit X11 backend is enabled in addition to Wayland.

## 0.1.2 – 2026-11-25

### Fixes & Improvements
- **User ICC profiles persist across restarts:** Profiles chosen from outside the search paths are copied to `~/.local/share/color/icc/epson-scp900/` and stay assigned after a restart; custom media from `ep-media-installer` is re-merged instead of being overwritten by older settings.
- **No more page tiling on A2/A3 (CUPS):** Spooled pages are clamped to the PPD `ImageableArea`, so `cfFilterImageToRaster` no longer splits sheets such as A2, A3, A3+, A5, A6 or 5×7 into 2×2 or 1×2 pages.

## 0.1.1 – 2026-11-08

### Fixes & Improvements
- **Large 16-bit TIFF support (#4):** Disabled the default 256 MiB / 512 MiB decoder allocation limit in `lumaprint-codecs` so large 16-bit TIFF files (e.g. 300+ MB high-resolution scans and camera exports up to `32767 × 32767` px) load cleanly.
- **Import error feedback (#4):** Multi-file and drag-and-drop image imports (`ImportImageFiles`, `ImportAndPlaceOnSheet`) now surface decode/read errors in the status bar instead of silently reporting `0 image(s) imported`.
- **Wide-gamut thumbnail color management:** Image pool thumbnails are now converted to the active monitor color space (`sRGB`, `Display P3`, `Adobe RGB (1998)`), matching the main canvas preview.
- **UI & Documentation:** Removed the synthetic *Load test images* menu item (#3), added documentation and screenshots for the **Gang Sheet (Auto Nesting)** layout mode, and updated the online manual links.

## 0.1.0 – 2026-11-02 (beta)

First public version.

### User interface & desktop integration
- English user interface by default, German as second language. The language follows the system (`LANG`) and can be changed under View → Language; the choice is saved.
- `F1` / Help → User Guide (`📖 User guide  (F1)`) opens the bundled local HTML manual (English or German according to UI language) with online fallback.
- `.deb` and `.rpm` package definitions (`nfpm.yaml`, `.github/workflows/release.yml`), application icon, Wayland/X11 desktop entry (`share/applications/de.colorcube.lumaprint.desktop`), AppStream metainfo (`share/metainfo/de.colorcube.lumaprint.metainfo.xml`), and `./bin/install-desktop` (`--uninstall`) installer.
- Bilingual user guide and technical documentation in English (`docs/manual/en/`, `docs/architecture.md`) and German (`docs/manual/de/`) with Zensical configurations (`zensical.toml`, `zensical.de.toml`).
- Multi-page exports are named `<name>_sheet<n>` (previously `_bogen<n>`).

### Layout
- Image pool, multi-sheet workflow and light-table overview.
- Layout modes Standard, Collection Sheet (free composer with bin-packing), Template (grid/Bento wizard and free slot editor), Gallery Wrap and Panorama.
- Original print size from the resolution stored in TIFF, JPEG (JFIF/EXIF) and PNG files.
- Delete key removes the selected image from its slot or from the pool; undo restores it.

### Color
- 16-bit pipeline with LittleCMS 2: ICC paper profiles (all rendering intents, BPC), softproof with paper white and viewing light, gamut warning.
- Embedded source profiles are converted via their real colorants and tone curves, not classified by name.
- Advanced B&W Photo: with `epson-p900-escpr-cups` the firmware tones (as in Epson Print Layout), other drivers get software toning.
- Printing in ICC mode without a resolvable profile is refused instead of sending unmanaged data.
- Compared with Epson Print Layout print captures: identical printer command headers, ICC mode within 0.16 of 255 levels on average.

### Printing
- CUPS queue and PPD discovery, automatic protection against double color management (Epson, Gutenprint, TurboPrint, generic CUPS).
- Custom media from the `epson-p900-escpr-cups` `custom_media.json`.
- Reachability check before rendering, IPP status and ink levels.

### Application
- Settings, presets, custom media and templates are kept across restarts (`~/.config/lumaprint/settings.json`).
- Default theme "Pro (Mittelgrau — wie EPL)"; status messages readable in light and dark themes; decimal comma accepted in all number fields.
