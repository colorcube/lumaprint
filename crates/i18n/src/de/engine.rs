//! German translations of the texts in `lumaprint-engine`.

pub(crate) static DE: &[(&str, &str)] = &[
    ("Baryta A3+ · Ultra quality", "Baryta A3+ · Ultra-Qualität"),
    (
        "{count} image(s) imported into the image pool.",
        "{count} Bild(er) in den Bilder-Pool importiert.",
    ),
    (
        "{count} image(s) imported into the image pool ({failed} failed: {error}).",
        "{count} Bild(er) in den Bilder-Pool importiert ({failed} fehlgeschlagen: {error}).",
    ),
    (
        "{count} image(s) imported and placed on sheets ({pages} sheet(s) in total).",
        "{count} Bild(er) importiert und auf Bögen platziert ({pages} Bogen/Bögen insgesamt).",
    ),
    (
        "{count} image(s) imported and placed on sheets ({pages} sheet(s) in total; {failed} failed: {error}).",
        "{count} Bild(er) importiert und auf Bögen platziert ({pages} Bogen/Bögen insgesamt; {failed} fehlgeschlagen: {error}).",
    ),
    (
        "All settings reset to defaults.",
        "Alle Einstellungen auf Standardwerte zurückgesetzt.",
    ),
    (
        "Custom media '{name}' selected (switched to ICC paper profile automatically for third-party paper).",
        "Eigenes Medium '{name}' gewählt (für Fremdpapier automatisch auf ICC-Papierprofil umgeschaltet).",
    ),
    (
        "Layout '{layout}' applied to all {count} sheets.",
        "Layout '{layout}' auf alle {count} Bögen angewendet.",
    ),
    ("Color {hex}", "Farbe {hex}"),
    (
        "Template name must not be empty.",
        "Der Vorlagenname darf nicht leer sein.",
    ),
    (
        "A template must contain at least one slot.",
        "Eine Vorlage muss mindestens eine Bildstelle enthalten.",
    ),
    (
        "Template '{name}' ({count} slots) saved in the template studio and activated.",
        "Vorlage '{name}' ({count} Bildstellen) im Vorlagen-Studio gespeichert und aktiviert.",
    ),
    (
        "Image size {width} × {height} mm applied to all images of the gang sheet.",
        "Bildmaße {width} × {height} mm auf alle Bilder des Sammelbogens angewendet.",
    ),
    (
        "Soft proof enabled: switched to ICC paper profile automatically for a color-accurate preview.",
        "Softproof aktiviert: Für eine farbverbindliche Vorschau automatisch auf ICC-Papierprofil umgeschaltet.",
    ),
    (
        "Preset name must not be empty.",
        "Der Name der Voreinstellung darf nicht leer sein.",
    ),
    (
        "Preset '{name}' saved.",
        "Voreinstellung '{name}' gespeichert.",
    ),
    (
        "Preset '{name}' loaded.",
        "Voreinstellung '{name}' geladen.",
    ),
    (
        "16-bit calibration test chart.tif",
        "16-Bit Kalibrierungs-Testchart.tif",
    ),
    (
        "IPP query for '{uri}' failed: {reason}",
        "IPP-Abfrage für '{uri}' fehlgeschlagen: {reason}",
    ),
    (
        "No ICC profile found for paper '{paper}'. Please select a profile or use a different color mode.",
        "Für das Papier '{paper}' wurde kein ICC-Profil gefunden. Bitte ein Profil wählen oder einen anderen Farbmodus verwenden.",
    ),
    (
        "No image has been placed on the selected print sheet yet.",
        "Auf dem gewählten Druckbogen ist noch kein Bild platziert.",
    ),
    (
        "{count} sheets sent — {message}",
        "{count} Bögen gesendet — {message}",
    ),
];
