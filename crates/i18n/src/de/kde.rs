//! German translations of texts that only the KDE shell (`apps/lumaprint-kde/`, `lumaprint-kde`) uses.
//! Texts the egui shell already has are translated in the other tables and reused; the KDE
//! shell drops the emoji prefixes of egui (it shows theme icons instead).

pub(crate) static DE: &[(&str, &str)] = &[
    ("Not placed", "Nicht platziert"),
    ("Placed ({pages})", "Platziert ({pages})"),
    // Main window: menus and actions
    ("Add images…", "Bilder hinzufügen…"),
    ("Add folder…", "Ordner hinzufügen…"),
    ("Images", "Bilder"),
    ("Delete selection", "Auswahl löschen"),
    (
        "Empties the selected frame, or removes the selected image from the pool",
        "Leert den gewählten Rahmen oder entfernt das gewählte Bild aus dem Pool",
    ),
    (
        "Remove sheet (images stay in the pool)",
        "Bogen entfernen (Bilder bleiben im Pool)",
    ),
    ("All sheets", "Alle Bögen"),
    ("Zoom", "Zoom"),
    (
        "Shows the paper in its real size (calibrate under Settings)",
        "Zeigt das Papier in Originalgröße (unter Einstellungen kalibrieren)",
    ),
    ("Panels", "Bedienfelder"),
    ("Image toolbar", "Bild-Werkzeugleiste"),
    ("Main toolbar", "Haupt-Werkzeugleiste"),
    // Background jobs (import, quit while a job runs)
    ("Importing…", "Wird importiert…"),
    ("Importing: {progress}", "Import: {progress}"),
    (
        "Cancel the import (images added so far stay in the pool)",
        "Import abbrechen (bereits hinzugefügte Bilder bleiben im Pool)",
    ),
    (
        "A print, export or import is still running. Cancel it and quit?",
        "Ein Druck, Export oder Import läuft noch. Abbrechen und beenden?",
    ),
    ("Cancel and quit", "Abbrechen und beenden"),
    ("Keep running", "Weiterlaufen lassen"),
    ("Shee&t", "B&ogen"),
    ("&Image", "B&ild"),
    ("Fit image", "Bild einpassen"),
    ("Fill area", "Fläche ausfüllen"),
    ("Position in the frame", "Position im Rahmen"),
    ("Top left", "Oben links"),
    ("Top center", "Oben mittig"),
    ("Top right", "Oben rechts"),
    ("Center left", "Mitte links"),
    ("Center right", "Mitte rechts"),
    ("Bottom left", "Unten links"),
    ("Bottom center", "Unten mittig"),
    ("Bottom right", "Unten rechts"),
    ("Rotate 90° left", "90° nach links drehen"),
    ("Rotate 90° right", "90° nach rechts drehen"),
    (
        "Remove image from this slot",
        "Bild von dieser Stelle entfernen",
    ),
    ("Display P3 (wide gamut)", "Display P3 (großer Farbraum)"),
    (
        "Adobe RGB (1998) (wide gamut)",
        "Adobe RGB (1998) (großer Farbraum)",
    ),
    ("sRGB (standard)", "sRGB (Standard)"),
    ("Reset all settings…", "Alle Einstellungen zurücksetzen…"),
    (
        "Reset all settings to their defaults? The images in the pool and the sheets stay.",
        "Alle Einstellungen auf die Standardwerte zurücksetzen? Die Bilder im Pool und die Bögen bleiben erhalten.",
    ),
    ("Canvas: {space}", "Arbeitsfläche: {space}"),
    (
        "Colour space of the canvas surface (the rest of the window is sRGB)",
        "Farbraum der Arbeitsfläche (der Rest des Fensters ist sRGB)",
    ),
    ("Sheet layout", "Bogen-Layout"),
    (
        "Sheet layout ({page}/{total})",
        "Bogen-Layout ({page}/{total})",
    ),
    (
        "Import a large folder into the image pool?",
        "Einen großen Ordner in den Bilder-Pool importieren?",
    ),
    (
        "Yes, import {count} images",
        "Ja, {count} Bilder importieren",
    ),
    // Context menu of a frame
    (
        "Image size ({width} × {height} mm)",
        "Bildmaße ({width} × {height} mm)",
    ),
    (
        "Frame size ({width} × {height} mm)",
        "Rahmenmaße ({width} × {height} mm)",
    ),
    ("Frame size", "Rahmenmaße"),
    ("Custom size…", "Eigene Maße…"),
    (
        "Apply size to all images on the sheet",
        "Größe auf alle Bilder des Bogens anwenden",
    ),
    (
        "Add image to the gang sheet again",
        "Bild nochmals auf Sammelbogen hinzufügen",
    ),
    ("Place '{name}' here", "'{name}' hier platzieren"),
    // Canvas
    ("Slot {slot}", "Bildstelle {slot}"),
    // Image pool
    ("Add…", "Hinzufügen…"),
    ("Distribute onto sheets", "Auf Bögen verteilen"),
    (
        "Place on the active sheet",
        "Auf dem aktiven Bogen platzieren",
    ),
    (
        "Put on sheet {page} · slot {slot}",
        "Auf Bogen {page} · Bildstelle {slot} legen",
    ),
    ("Put on a new sheet", "Auf einen neuen Bogen legen"),
    ("Remove from image pool", "Aus dem Bilder-Pool entfernen"),
    // Sheet list
    (
        "Click to edit a sheet, drag to reorder, drop pool images onto a sheet",
        "Klicken zum Bearbeiten, Ziehen zum Umsortieren, Pool-Bilder auf einen Bogen ziehen",
    ),
    ("Move left", "Nach links verschieben"),
    ("Move right", "Nach rechts verschieben"),
    ("Clear all slots", "Alle Bildstellen leeren"),
    // Command line and about
    (
        "Fine-art print layout and color management studio",
        "Fine-Art-Drucklayout- und Farbmanagement-Studio",
    ),
    (
        "Images or folders to add to the image pool",
        "Bilder oder Ordner für den Bilder-Pool",
    ),
];
