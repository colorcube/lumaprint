# 3. Layout Modes & Template Studio

Under **2. Sheet layout** (cf. EPL User Guide pp. 25–28, 32–35, 43–44), **LumaPrint** offers all four classic layout modes from Epson Print Layout as well as the extended **Gang sheet (auto nesting)** composer mode.

## 1. Standard (Single-Image Layout, p. 25)

- **Orientation:** *Portrait* or *Landscape*.
- **Borderless Printing (pp. 43–44):**
  - Available when a `(borderless)` source is selected under *Paper source*.
  - **Borderless expansion (Auto-Expand):** Enlarges the image slightly beyond the paper edges (level *Min / Mid / Max* according to the official 360 dpi expansion tables of the SC-P900) to prevent white slivers caused by paper transport tolerances.
  - **Borderless without expansion (Retain Size):** When *Borderless expansion* is set to *Off* and *Fit to paper* is active, the image is printed strictly up to the nominal paper edge.
- **Centering:** *None (free placement)* (freely movable by mouse), *Center (horizontal & vertical)*, *Centered vertically*, or *Centered horizontally*.
- **Size:**
  - **Margins:** Direct input of *Top / bottom* and *Left / right* margins in `mm` or `in`.
  - **Image size:** Direct input of *Position (L / T)* and *Width / height* (optionally with *Lock aspect ratio*).
  - **Frame:** Defines a fixed target frame (e.g., `8 × 10 in` or `Square 15 × 15 cm`) independent of the photo's aspect ratio (see next section).
  - **Original:** Sets the image size to the physical dimensions stored in the image file (pixels ÷ embedded resolution, e.g., 1600 px at 360 dpi = 112.9 mm). Resolution metadata is read from TIFF, JPEG (JFIF/EXIF), and PNG files. If the file has no embedded resolution, the button is hidden. The same action is available in the slot context menu under *Image size → Original size*.
- **Frame Color & Frame Line:**
  - *Frame color:* Fills the area outside the image within the printable area or draws a colored border.
  - *Frame line:* Draws a fine rule (configurable color and line *Width* in `mm`, e.g., `0.3 mm`) directly around the image.

### Fixed Frame & Cropping inside the Frame (e.g., 8 × 10 in or Square)

![LumaPrint – Standard Layout with Fixed Frame](images/ui_layout_standard_frame.png)

When printing a photo to fit a specific frame or mat opening (such as `8 × 10 in`, `11 × 14 in`, or `Square 15 × 15 cm`) without distorting the image:

1. Under **Size**, switch to **Frame**.
2. Choose a standard size from **Format** (both US inch presets such as `4 × 6 in`, `5 × 7 in`, `8 × 10 in`, `11 × 14 in`, `16 × 20 in` and metric/DIN presets are included, automatically ordered by your active display unit `mm` / `in`) or enter **Width × Height** directly. The context menu of the image offers the same as *Frame size (… mm)*: photo formats, original size and exact width × height. They change the frame and keep the **Frame** mode. Rotating the image by 90° turns only the image inside the fixed frame; to turn the frame itself, swap width and height under *Frame size → Custom size…*. (With **Image size** the frame is the image, so it turns along.)
3. Drag a photo into the frame: the frame stays at the exact target dimensions and the photo is **never stretched or distorted**.
4. Use the canvas toolbar above the sheet to toggle between **Fit** (entire image visible inside the frame) and **Fill** (fills the entire frame edge to edge).
5. In **Fill** mode (or when zoomed in), fine-tune the visible crop directly on the sheet:
   - **`Shift + drag`** inside the image pans the visible area within the fixed frame.
   - **`Shift + scroll wheel`** zooms in or out inside the frame.
6. Instead of the shortcuts, the **Crop** icon (`✂`) in the toolbar above the sheet opens a popup with sliders (see below).
7. In **Fit** mode, **Position in the frame** moves the photo to an edge or corner of the frame (see below).

#### The *Crop* popup

![LumaPrint – Crop popup with image section and source crop](images/ui_crop_popup.png)

Click the frame, then click **Crop** (`✂`) in the toolbar above the sheet. A popup opens right below the icon with two parts; clicking anywhere else closes it. Every change shows on the sheet immediately, and one slider drag is undone in a single **Undo** step.

- **Image section** – which part of the photo is visible in the frame. The image itself is not changed.
  - **Zoom** (`1.0`–`8.0`): enlarges the image inside the frame, same as `Shift + scroll wheel`.
  - **Pan X / Pan Y** (`-1`–`1`): moves the visible area from the left/top edge (`-1`) through the center (`0`) to the right/bottom edge (`1`), same as `Shift + drag`. Panning only works in the direction in which the image overflows the frame – in **Fit** without zoom, not at all; a hint says so.
  - **Reset section:** zoom `1.0`, section centered.
- **Crop source image** – cuts away part of the photo itself, separately per edge (**Left**, **Top**, **Right**, **Bottom**, up to `45 %` each).
  - The crop applies to **every use** of the image and changes its **aspect ratio**. This is mostly useful in layouts without a fixed frame (e.g. *Standard* with *Image size*, or *Panorama*), where the print size follows the image.
  - The photo is never distorted.
  - **Reset crop:** shows the whole image again.

#### Position in the frame

![LumaPrint – Position in the frame popup, photo aligned top left](images/ui_align_popup.png)

A **fitted** photo that does not fill its frame sits in the middle by default. The **Position in the frame** icon (frame with the image in a corner, right of *Fill*) or the image's context menu (*⊞ Position in the frame*) moves it to an edge or corner – e.g. to the top, so it lines up with the top edge of the frame instead of floating.

- Click one of the 3 × 3 cells to choose the position; the chosen cell is blue.
- The position only acts in the direction in which space is left between image and frame (in the picture above: left/right).
- In **Fill** the photo covers the whole frame and the cells are disabled.

> **Section or crop?** For a photo in a fixed frame the **image section** is almost always enough. The **source crop** is meant to remove distracting edges for good or to set the aspect ratio of the image itself.

## 2. Panorama (Roll Paper & Banner, p. 26)

- Automatically scales a panoramic image to fit the selected **Roll width** (e.g., `17 inch / 431.8 mm` on the SC-P900 or `13 inch / 329 mm` on the SC-P700) or the printable width on cut sheets, and calculates the required banner length automatically.

## 3. Gallery Wrap (Canvas Stretcher Frame, pp. 26–27)

Designed for printing on canvas media that will subsequently be stretched onto a wooden stretcher frame:

![LumaPrint – Gallery Wrap Layout](images/ui_layout_gallery_wrap.png)

- **Canvas (W × H):** Front face dimensions of the stretcher frame (`Width × Height`).
- **Stretcher depth:** Frame thickness (e.g., `18 mm`, `20 mm`, `38 mm`, or custom).
- **+ back (Back-Side Wrap Extension):** Additional margin (`0.0 .. 12.7 mm`) folded around the back of the stretcher bar for stapling.
- **Required Paper & Live Check:** LumaPrint immediately computes the minimum required paper size:
  $$W_{\text{req}} = W_{\text{canvas}} + 2 \cdot (\text{Stretcher depth} + \text{Back extension})$$
  If the selected sheet is too small, a red warning message appears in the status bar.
- **Cut marks (`Print corner fold marks`):** Prints precise corner and fold marks for trimming the stretcher frame corners.
- **6 Edge Effects for the Side Flaps:**
  1. *None (white edge):* Side flaps remain unprinted (white).
  2. *Color:* Side flaps are filled with a solid user-selectable color.
  3. *Mirror image:* Mirrors the outer image border outward across the fold line.
  4. *Mirrored image (shading / blur):* Mirrors the image border and applies an adjustable Gaussian blur/softening (`0..100 %`) to the side flaps.
  5. *Wrap image:* Extends the main image continuously over the side edges.
  6. *Wrap image (shading / blur):* Extends the image over the side edges and softens the wrapped border.

## 4. Template (Multi-Image Templates & Template Studio, pp. 28, 32–35)

![LumaPrint – Template Multi-Image Layout](images/ui_layout_template.png)

- Includes all original layout templates from Epson Print Layout (`AirAssetsTempleteJson`) as well as multi-image grids.
- **📐 Template studio (new…):** Two-step template editor:
  1. *Step 1: grid & bento wizard:* Creates custom grid layouts with **1 to 5 rows** and **1 to 5 columns**, adjustable outer margins and gutters (`Gutter H / V`), cell merging (*⊞ Merge cells*) for Bento layouts, and quick presets.
  2. *Step 2: free slot editor (one-way):* Free mouse placement, exact millimeter dimensions, magnetic snapping, corner cut marks (`✂ Corner cut marks at slots`), captions, and fit mode (*Show entire images* vs. *Fill area*).
- Templates can be saved, edited (`✎ Edit current…`), and exported/imported as `.json` files.

## 5. Gang Sheet (Auto Nesting / Collection Sheet)

![LumaPrint – Gang Sheet Layout](images/ui_layout_gang.png)

- Combines multiple images of equal or mixed sizes onto a single sheet (or automatically across multiple sheets) to minimize paper waste.
- **Target Size (`Size (slot #)` / `Size (next)`):** Set individual dimensions in `mm` or `in`, or select standard US inch and metric photo sizes (`4 × 6 in`, `5 × 7 in`, `8 × 10 in`, `11 × 14 in`, `16 × 20 in`, as well as `9 × 13 cm`, `10 × 15 cm`, `13 × 18 cm`, `15 × 20 cm`, `20 × 30 cm`, `Square 10 × 10 cm` — automatically ordered by your active display unit) per slot or apply them to all images on the sheet (`Apply to all`).
- **Auto Nesting & Orientation:** Automatically packs placed images onto the sheet according to *Sheet margin*, *Gap*, and optional automatic 90° rotation (*Rotate images 90° automatically if they fit better*). If additional images exceed the current sheet's capacity, LumaPrint automatically overflows them onto a new sheet.
- **Cut Marks & Frame Line:** Optional corner cut marks (`Corner cut marks around each image`) and frame lines for easy trimming.
