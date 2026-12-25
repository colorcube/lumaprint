//! German translations of texts that only the KDE shell (`apps/lumaprint-kde/`, `lumaprint-kde`) uses.
//! Texts the egui shell already has are translated in the other tables and reused.
//! This table: the color panel (`apps/lumaprint-kde/src/ColorPanel.cpp`, `crates/shell/src/vm/color.rs`).

pub(crate) static DE: &[(&str, &str)] = &[
    ("Color management", "Farbmanagement"),
    ("Normal", "Normal"),
    ("Neutral", "Neutral"),
    ("Warm", "Warm"),
    ("Sepia", "Sepia"),
    ("No profile", "Kein Profil"),
    ("Choose ICC…", "ICC wählen…"),
    ("Adobe RGB (automatic)", "Adobe RGB (Automatisch)"),
    (
        "Printer LUT active (sRGB, 0x00)",
        "Drucker-LUT aktiv (sRGB, 0x00)",
    ),
    (
        "Printer LUT active (Adobe RGB, 0x06)",
        "Drucker-LUT aktiv (Adobe RGB, 0x06)",
    ),
    (
        "Uncorrected raw data (test charts only)",
        "Unkorrigierte Rohdaten (nur für Testcharts)",
    ),
    ("Advanced B&W in the printer", "Advanced B&W im Drucker"),
    ("Rendering intent:", "Rendering Intent:"),
    ("Dithering:", "Dithering:"),
    ("Viewing light:", "Betrachtungslicht:"),
    (
        "Drag to tone the black & white print: horizontal green – magenta, vertical blue – yellow. Arrow keys move in single steps.",
        "Ziehen, um den Schwarzweißdruck zu tönen: waagerecht Grün – Magenta, senkrecht Blau – Gelb. Pfeiltasten bewegen in Einzelschritten.",
    ),
    (
        "Horizontal toning: green (−) to magenta (+)",
        "Waagerechte Tönung: Grün (−) bis Magenta (+)",
    ),
    (
        "Vertical toning: blue (−) to yellow (+)",
        "Senkrechte Tönung: Blau (−) bis Gelb (+)",
    ),
];
