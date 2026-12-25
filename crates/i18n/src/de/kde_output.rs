//! German translations of texts that only the KDE shell (`apps/lumaprint-kde/`, `lumaprint-kde`) uses.
//! Texts the egui shell already has are translated in the other tables and reused.

pub(crate) static DE: &[(&str, &str)] = &[
    // Output panel (print / export).
    ("Export 16-bit TIFF…", "16-Bit TIFF exportieren…"),
    ("Export 16-bit PNG…", "16-Bit PNG exportieren…"),
    ("Copies:", "Kopien:"),
    (
        "Number of copies of each sheet",
        "Anzahl der Kopien jedes Bogens",
    ),
    ("Export", "Exportieren"),
    // Crop dialog.
    ("Left:", "Links:"),
    ("Top:", "Oben:"),
    ("Right:", "Rechts:"),
    ("Bottom:", "Unten:"),
    ("Crop image", "Bildbeschnitt"),
    (
        "Drag the edges of the frame in the preview or use the sliders.",
        "Rahmenkanten in der Vorschau ziehen oder die Schieberegler nutzen.",
    ),
    (
        "Share of the image cut away at this edge",
        "Anteil des Bildes, der an dieser Kante abgeschnitten wird",
    ),
    (
        "The image is no longer in the pool.",
        "Das Bild ist nicht mehr im Bilder-Pool.",
    ),
    ("Preparing…", "Wird vorbereitet…"),
    ("Cancelling…", "Wird abgebrochen…"),
];
