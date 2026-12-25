//! German translations of texts that only the printer panel of the KDE shell (`apps/lumaprint-kde/`,
//! `lumaprint-kde`) uses. Texts the egui shell already has are translated in the other tables and
//! reused.

pub(crate) static DE: &[(&str, &str)] = &[
    // Group boxes and buttons (PrinterPanel.cpp)
    ("Presets", "Voreinstellungen"),
    ("Printer", "Drucker"),
    ("Printer status", "Druckerstatus"),
    (
        "Delete the selected preset",
        "Gewählte Voreinstellung löschen",
    ),
    ("Save", "Speichern"),
    (
        "Save printer, layout and color settings as a new preset",
        "Drucker-, Layout- und Farbeinstellungen als neue Voreinstellung speichern",
    ),
    ("Refresh", "Aktualisieren"),
    (
        "Query status and ink levels of the selected printer via IPP",
        "Status und Tintenstände des gewählten Druckers per IPP abfragen",
    ),
    // View model (crates/shell/src/vm/printer.rs)
    (
        "This media prints with Matte Black ink (MK)",
        "Dieses Medium druckt mit Matte-Black-Tinte (MK)",
    ),
    (
        "This media prints with Photo Black ink (PK)",
        "Dieses Medium druckt mit Photo-Black-Tinte (PK)",
    ),
    (
        "No IPP ink levels loaded (query them from the selected printer with 'Refresh').",
        "Keine IPP-Tintenstände geladen (über 'Aktualisieren' vom gewählten Drucker abfragen).",
    ),
];
