# 2. Main Window, Image Pool & Docks

The main window of **LumaPrint** is modeled directly after the clear workflow of **Epson Print Layout** (cf. EPL User Guide pp. 15–17, 45).

![LumaPrint – Main Window, Image Pool & Docks](images/ui_overview_standard.png)

## Main Window Layout

1. **Main Menu & Toolbar (Top):**
   - **Add images or folders:** Loads 8/16-bit TIFF, PNG, or JPEG files into the image pool.
   - **Crop (`✂`):** The icon above the sheet opens a popup for the selected frame with the image section (zoom, pan) and the source crop, see [The *Crop* popup](3-layout-modes-and-templates.md#the-crop-popup). A **double-click** on the image or *Crop image…* in the image pool's context menu opens the source crop as a separate window.
   - **Zoom (`Fit (43 %)` / `100 %`):** The zoom box before the soft proof shows the sheet either fitted to the window (**Fit**, default) or at a factor of its real size: at **`100 %`** an A5 sheet on screen is exactly as large as a real A5 sheet. See [Zoom and actual size](#zoom-and-actual-size).
   - **Soft proof & Gamut warning (`Soft proof` / `Gamut warning`):** Toggles live paper simulation (including `Paper white` and viewing light temperature `D50` / `D65` / `3200K`) as well as the warning overlay for non-printable colors.
   - **Test strip (`Print a 1:1 section`):** Selects a narrow strip of the image to test-print at the exact 1:1 original scale of a large print on a smaller sheet to save paper.
   - **Show/hide docks (`F8` / `F9` / `F10`):** Collapses or expands the image pool, sheet list, or the right-hand print settings dock for maximum preview space.
2. **Image Pool (Dockable on the Left, Bottom, or Right):**
   - Shows loaded images with thumbnail, file name, pixel resolution (`px`), bit depth (`8/16-bit`), and embedded source ICC profile (`sRGB`, `Adobe RGB`, `ProPhoto RGB`).
   - Images can be placed onto the sheet (or into template slots) by clicking or via drag & drop.
   - Via *View → Panels*, the `Image pool position` and `Sheet list position` can be freely docked on the **Left edge**, **Right (tab next to print settings)**, **Below the sheet only**, or **Full width at the bottom**.
3. **Editing Canvas (Central Sheet View):**
   - Displays the exact paper size with rulers (`mm` or `inch`), non-printable margins, frame lines, or Gallery Wrap fold lines.
   - **Direct dragging of the 4 image corners:** Scales the image or adjusts margins live on the sheet.
   - **Workspace background color:** Configurable between *Dark gray (default)*, *Medium gray*, *Light gray*, and *White*.
4. **Print Settings Panel (Right Dock, Collapsible Sections):**
   - **Presets:** Quickly load, save, export, and import complete configurations (`.json`).
   - **1. Printer settings:** Printer, Media type, Paper size, Paper source, Print quality, and *Detailed settings*.
   - **2. Sheet layout:** *Standard (single image)*, *Panorama (roll paper / banner)*, *Gallery Wrap (canvas stretcher frame)*, *Template (multiple images)*, and *Gang sheet (auto nesting)*.
   - **3. Color settings:** *Color-managed (ICC paper profile)*, *Printer automatic*, *Black & white (Advanced B&W)*, and *Calibration (no color management)*.
   - **4. Printer status & ink levels (IPP):** Live ink levels via IPP (`Refresh IPP`).
5. **Status & Print Bar:**
   - **Message area:** Displays real-time warnings (e.g., when the selected paper size in *Gallery Wrap* is smaller than the required size, or when the effective image resolution drops below `240 ppi`).
   - **Paper size & Effective resolution (`ppi`):** Shows the resulting print resolution of the scaled image on the paper in real time.
   - **Sheet navigation (`< 1 / N >`), Range, Copies & `Print` button.**

## Menus

The menu bar has the same structure in both interfaces (egui and KDE):

- **File:** add images or folders (`Ctrl+O`), print (`Ctrl+P`), export 16-bit sheet (`Ctrl+E`), quit (`Ctrl+Q`).
- **Edit:** undo (`Ctrl+Z`), redo (`Ctrl+Y`), delete selection (`Del`).
- **View:** single sheet / all sheets (`Ctrl+1` / `Ctrl+2`), zoom, slot frames (`Ctrl+G`), rulers (`Ctrl+R`), soft proof, paper white and gamut warning, unit of measurement, workspace background and *Panels* (show/hide with `F8`–`F10` and where the docks sit).
- **Sheet:** new sheet (`Ctrl+N`), duplicate, clear, remove (the images stay in the pool), distribute pool onto sheets.
- **Image:** actions for the image in the selected frame: fit, fill area, position in the frame, crop, rotate, flip and remove from the frame.
- **Settings:** appearance (theme, font size; egui only), monitor color management, calibrate screen, reset all settings.
- **Help:** user guide (`F1`), about LumaPrint.

The language follows the system language (German on German systems, English otherwise); there is no language menu.

## Zoom and actual size

- **Zoom box in the toolbar:** *Fit* (default: the whole sheet fits the window) or `25 %` to `600 %` of the real paper size. `100 %` shows the paper in its actual size.
- **`Ctrl + scroll wheel`** (or a touchpad pinch) zooms around the mouse pointer; **`Ctrl++` / `Ctrl+-`** step through the zoom levels, **`Ctrl+0`** returns to *Fit*. The same entries are in the *View* menu.
- When the sheet is larger than the window, the **scroll wheel** (on a touchpad also sideways) or dragging with the **middle mouse button** moves it. `Shift + scroll wheel` over an image keeps zooming inside the frame.
- **Screen size:** LumaPrint reads the size of the monitor from its EDID data (Linux). If several monitors have the same resolution but different sizes, it uses their average. For an exact `100 %`, open *Settings → Calibrate screen…*, measure the 100 mm bar with a ruler and enter the measured length; *Reset* returns to the size the monitor reports. The calibration is saved with the settings.

## Removing Images with `Del`

- If an image slot is selected on the sheet, pressing `Del` removes the image from that slot while keeping it in the image pool.
- If an image in the image pool was clicked last, pressing `Del` removes it from the pool (and from all sheets).
- Both actions can be undone with `Ctrl+Z`. While a text input field has focus, `Del` does not affect images.

## Persistent Settings

LumaPrint automatically saves all settings on exit — and continuously about once per second after any change — to `~/.config/lumaprint/settings.json` (or `$XDG_CONFIG_HOME/lumaprint/settings.json`):

- Printer, Media type, Paper size, Paper source, Print quality, and *Detailed settings* (Overcoat, etc.)
- Color settings (Color mode, ICC profile, Rendering intent, BPC, ABW controls, Output sharpening) and export settings
- View preferences (Unit of measurement, rulers, dock positions, background color, screen calibration) as well as UI theme and font scaling
- Presets, custom media, custom paper and canvas sizes, templates, ABW toning presets, and custom frame colors

Images, sheets, and sheet layouts belong to the current print job and are not persisted across restarts. If the previously saved printer is no longer available, the system default printer is used. If a corrupted settings file is encountered at startup, it is backed up as `settings.json.bak` and LumaPrint starts with default values.
