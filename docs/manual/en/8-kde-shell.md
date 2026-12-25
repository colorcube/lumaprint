# 8. KDE Plasma Shell (`lumaprint-kde`)

Besides the egui application, LumaPrint has a second, **native KDE Plasma / Qt Widgets** user
interface: `lumaprint-kde`. Both run the same Rust core: layout, colour management, soft
proof, rendering, printing and export behave identically, because every action goes through
the same engine commands. Only the window around it differs. Menus, toolbars, dialogs,
shortcuts and colour schemes follow the KDE conventions.

![The KDE shell lumaprint-kde](images/ui_overview_kde.png)

!!! note "Status"
    The KDE shell is new. Fedora gets an `.rpm` (`lumaprint-kde`) with each release; on other
    distributions it is built and installed locally with a script (see below).

## Installation (local)

```bash
scripts/install-kde-local.sh          # Release build, installs to ~/.local
scripts/uninstall-kde-local.sh        # removes it again (settings are kept)
```

The script needs CMake, a C++20 compiler, Qt 6.6+ and the KDE Frameworks 6 development
packages (XmlGui, ConfigWidgets, ColorScheme, CoreAddons, I18n, WidgetsAddons), plus lcms2,
wayland-client and the Rust toolchain. Afterwards *LumaPrint (KDE)* appears in the
application menu. Images or folders passed on the command line (`lumaprint-kde *.tif`) go
straight into the image pool.

## Two colour contexts

As in LumaView, the window has two colour contexts:

- **Window and panels** are ordinary sRGB widgets and follow the KDE colour scheme.
- **The sheet canvas** is a surface of its own (OpenGL, 10 bit per channel) that tells KWin
  its colour space through `wp_color_manager_v1`: *Display P3*, *Adobe RGB (1998)* or *sRGB*.
  The sheet preview is rendered in 16 bit, already converted into that space, and uploaded as a
  16-bit texture. KWin then maps it to the monitor profile.

The colour space follows *Settings → Monitor color management (Wayland / KWin)*. *Automatic*
uses the space that the Wayland probe recommends for the monitor (BT.2020 monitors get Display
P3). If the compositor does not apply the requested space, the canvas falls back to sRGB and
renders the preview for sRGB. The status bar always shows the active space (*Canvas: …*).

## Window layout

| egui | KDE shell |
|---|---|
| Image pool dock | **Image pool** dock (list or icon grid, depending on where it is docked) |
| Sheet list | **Sheet list** dock (cards wrap into columns on the left or right, one scrolling row above or below the sheet view whose cards grow with the dock height; the side columns keep the full height) |
| Settings column, sections 1–4 | Docks **Printer**, **Sheet layout**, **Color management**, **Print** and **Export**, as tabs on the right edge |
| Image strip above the sheet | **Image** menu and **Image toolbar** |
| Notices over the canvas | message bar floating over the top of the canvas (it does not move the sheet) |
| Layout warning above the sheet | status bar (red: blocks printing, orange: hint) |

Every dock can be moved, floated, closed and reopened (*View → Panels*); KDE remembers the
arrangement, the window size and the toolbars. Toolbars and shortcuts can be changed under
*Settings → Configure Toolbars / Configure Keyboard Shortcuts*.

## Menus

- **File:** *Add images…* (Ctrl+O), *Add folder…* (Ctrl+Shift+O), *Print* (Ctrl+P),
  *Export 16-bit sheet…* (Ctrl+E), *Quit* (Ctrl+Q).
- **Edit:** *Undo* (Ctrl+Z), *Redo* (Ctrl+Shift+Z, Ctrl+Y), *Delete selection* (Del).
- **View:** *Single sheet* (Ctrl+1), *All sheets* (Ctrl+2), zoom (Ctrl++, Ctrl+−, *Fit to
  window* Ctrl+0, *Actual size (100 %)*), *Slot frames* (Ctrl+G), *Rulers* (Ctrl+R), *Soft
  proof* (Ctrl+Shift+S), *Simulate paper white* (Ctrl+Shift+W), *Gamut warning*
  (Ctrl+Shift+G), unit of measurement, workspace background, panels.
- **Sheet:** new (Ctrl+N), duplicate, clear, remove sheet, distribute pool onto sheets.
- **Image:** fit / fill, position in the frame (3 × 3), crop… (C), rotate, flip, remove image
  from this slot. The actions apply to the image of the selected frame, or to the selected pool
  image.
- **Settings:** monitor colour management with the detected monitor, *Calibrate screen…*,
  *Color Scheme* (all KDE colour schemes), *Reset all settings…*.
- **Help:** *User guide* (F1), *About LumaPrint*, *About KDE*.

## Mouse on the canvas

As in the egui shell: click selects a frame, dragging an image onto another frame swaps the two,
a pool image dropped on a gang sheet is added as a new frame (with Alt it replaces the image of
the frame under the pointer), the handles resize the frame, Shift + drag moves the image section inside the frame,
Shift + wheel zooms it. Ctrl + wheel zooms the view, the wheel or the middle mouse button pans.
A double-click opens *Crop image*. The right mouse button opens the context menu of the frame:
image size (presets, original size, *Custom size…*), *Add image to the gang sheet again*, fit,
position, crop, rotate, flip, remove. In *All sheets* a double-click opens a sheet, and the
context menu of a sheet card offers move, duplicate, clear and remove.

Files and folders can be dropped from Dolphin onto the window, the pool, a sheet or a single
frame.

## Differences from the egui shell

The KDE shell keeps the function of the egui shell, but uses KDE solutions where they fit
better:

- **Font size** and **themes** come from KDE (*System Settings*, *Settings → Color Scheme*);
  the egui theme and UI scale menus do not exist here. *Color Scheme* also offers the egui
  themes as KDE colour schemes: *LumaPrint Pro* in dark gray, medium gray (like EPL), light
  gray and light, and *LumaPrint Studio* dark and light. They come with LumaPrint
  (`share/lumaprint-kde/color-schemes`) and are not listed in other KDE programs.
- **Settings file:** both shells share `~/.config/lumaprint/settings.json`. The KDE shell keeps
  the egui-only values (theme, UI scale) unchanged.
- **Breeze icons:** menus and buttons show Breeze icons; the texts are the same as in egui.
- **Docks instead of one settings column:** printer, sheet layout, colour management, print and
  export are separate docks (tabs). Their sections are always open; as in KDE's System Settings
  they are bold headings divided by a line, not framed group boxes.
- **Crop:** *Crop image…* is a dialog with a preview in which the edges can be dragged, plus
  sliders and spin boxes per edge. The image section of a frame (zoom/offset) is changed on the
  canvas with Shift + drag and Shift + wheel.
- **Image size of a frame:** the presets are a submenu of the context menu; *Custom size…*
  opens a small dialog (width × height, lock aspect ratio, for gang sheets *Apply size to all
  images on the sheet*). With the sizing **Frame** the submenu is *Frame size* and has no aspect
  lock: it sets the fixed frame, as in the egui shell.
- **Printer panel:** ink levels are horizontal bars; presets can also be deleted there.
- **Template studio** is a resizable dialog; the steps, quick templates, stamps, inspector,
  snapping and keyboard behaviour match egui.
- **Thumbnails** in the pool and the sheet list are sRGB (they are part of the sRGB window);
  only the canvas is colour managed.
- **Notices:** confirmations of what is visible anyway (e.g. "3 images imported") are not
  shown; information and errors are. Information closes after a few seconds, errors stay
  until closed.
- **Large folders** (more than 50 images) ask in a KDE message box before they are imported.
- **Background jobs:** print and export run in the background as in the egui shell (chapter
  1); the progress bar and Cancel sit in the Print and Export docks, import progress in the
  status bar, and quitting asks in a KDE message box.

## For developers

The KDE shell consists of three parts:

- `crates/shell` (**lumaprint-shell**, L6): toolkit-independent shell logic shared by both
  shells: selection rules, canvas pointer interaction (hit tests, frame drag, shift crop, drop
  rules), template studio state, photo size presets, user guide lookup, and the JSON view models
  of the four panels (`vm/`).
- `crates/ffi` (**lumaprint-ffi**): a small C ABI (`include/lumaprint_ffi.h`) around a
  `Controller`. Commands, shell actions and queries travel as JSON; sheet previews come back as
  16-bit RGBA. This crate and `lumaprint-cms` are the only ones allowed to use `unsafe`.
- `apps/lumaprint-kde/` (C++ / Qt 6 / KF6): the widgets. `CMakeLists.txt` in the repository root builds
  the Rust core with Cargo as a static library and links it.

Translations: C++ code uses `T("…")` / `Tf("…", {{"name", value}})`, which look the text up in
`lumaprint-i18n` (the same tables as the egui shell; KDE-only texts live in
`crates/i18n/src/de/kde*.rs`). The test `all_kde_shell_texts_are_translated` scans the C++
sources and fails for any text without a German translation.

Checks without a person at the screen: `LUMAPRINT_KDE_DEMO=2` loads the demo images and
distributes them, and `LUMAPRINT_KDE_SNAPSHOT=<dir>` writes `window.png` and `canvas.png` after
four seconds and quits (works with `QT_QPA_PLATFORM=offscreen`).
`scripts/kde-syntax-check.sh <file.cpp>` compiles single files with `-fsyntax-only`.
Drag and drop problems: `QT_FORCE_STDERR_LOGGING=1 QT_LOGGING_RULES="lumaprint.dnd.debug=true"`
logs every drag event, mouse press and dock move.

Two Qt details matter on Wayland. The canvas is a native window (`QOpenGLWindow` in a window
container); the application sets `Qt::AA_DontCreateNativeWidgetSiblings`, otherwise the docks
would become native too and could not be moved (Qt reports "origin window could not be
found"). Widgets cannot be stacked above the canvas, so notices are drawn by the canvas itself.
And `QListView::setViewMode()`/`setMovement()` switch dragging off: the pool and the sheet list
enable it again after every change of their view mode.

Moving a dock is a platform drag on Wayland. Over the canvas its events reach the canvas
window, which forwards them to the main window: first a `DragEnter` (Qt delivers `DragMove`
and `Drop` only to the widget that accepted the enter), then the moves. Passing between the
canvas and the main window sends a leave followed by an enter; the main window holds a leave
back for 80 ms so the drop gap does not close and reopen, and docks do not slide
(`AnimatedDocks` off) because a sliding gap keeps moving the canvas edge under the pointer.
A dock restored as floating is shown again once the main window is up, otherwise it stays
invisible on Wayland.

Print, export and import are jobs on their own threads (`lumaprint-shell::jobs`); the
controller and its session stay on the GUI thread. `Session::prepare_print` /
`prepare_export` build an `OutputJob`: a copy of the document, the placed images as shared
`Arc<ImageBuffer16>`, the ICC profile and the CUPS request. The renderer reports its steps per
sheet (`RenderObserver`) and can be cancelled between them. An import decodes on a thread
(`decode_image_file`) and passes each image through a channel with room for one image;
`EngineCommand::AddDecodedImage` adds it on the GUI thread, and consecutive images of one job
share an undo step. The KDE shell starts jobs with the queries `job.print`, `job.export` and
`job.import` and polls them every 100 ms (`job.poll`); no callback crosses threads. The egui
shell keeps a `Jobs` of its own and polls it every frame (`JobHost` adds the images through
its command path).
