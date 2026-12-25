//! German translations of texts that only the KDE shell (`apps/lumaprint-kde/`, `lumaprint-kde`) uses.
//! Texts the egui shell already has are translated in the other tables and reused.
//! This table: the template studio dialog (`apps/lumaprint-kde/src/TemplateStudioDialog.cpp`).

pub(crate) static DE: &[(&str, &str)] = &[
    (
        "Template studio – bento wizard & free slot editor",
        "Vorlagen-Studio – Bento-Wizard & Freier Slot-Editor",
    ),
    (
        "Step 1: grid & bento wizard",
        "Stufe 1: Raster- & Bento-Wizard",
    ),
    (
        "Step 2: free slot editor (one-way)",
        "Stufe 2: Freier Slot-Editor (Einbahnstraße)",
    ),
    (
        "Save template & apply to sheet",
        "Vorlage speichern & auf Bogen anwenden",
    ),
    ("Link all 4 sides", "Alle 4 Seiten koppeln"),
    ("Merge cells", "Zellen verbinden"),
    ("Split", "Trennen"),
    ("Cell empty / active", "Zelle leer / aktiv"),
    (
        "Switch to free mode (no way back)",
        "In freien Modus wechseln (kein Zurück)",
    ),
    (
        "Magnetic snapping (edges, center & slots)",
        "Magnetisches Einrasten (Ränder, Mitte & Slots)",
    ),
    ("Position X / Y:", "Position X / Y:"),
    ("Center horizontally", "Horizontal zentrieren"),
    ("Center vertically", "Vertikal zentrieren"),
    ("Duplicate", "Duplizieren"),
    ("Delete", "Löschen"),
    ("Cut marks & caption", "Schnittmarken & Bildunterschrift"),
];
