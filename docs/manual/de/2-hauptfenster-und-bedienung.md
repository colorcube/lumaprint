# 2. Hauptfenster, Bilder-Pool & Docks

Der Hauptbildschirm von **LumaPrint** orientiert sich direkt am klaren Workflow von **Epson Print Layout** (vgl. EPL-Handbuch S. 15–17, 45).

![LumaPrint – Hauptfenster, Bilder-Pool & Docks](images/ui_overview_standard.png)

## Aufbau des Hauptbildschirms

1. **Hauptmenü & Werkzeugleiste (Oben):**
   - **Bild öffnen / Ordner laden:** Lädt 8/16-Bit TIFF-, PNG- oder JPEG-Dateien in die Originalbildliste.
   - **Bildbeschnitt (`✂`):** Das Symbol über dem Bogen öffnet für den gewählten Rahmen ein Popup mit Bildausschnitt (Zoom, Versatz) und Quellbild-Beschnitt, siehe [Popup *Bildbeschnitt*](3-layout-modi-und-vorlagen.md#popup-bildbeschnitt). Ein **Doppelklick** auf das Bild oder *Bildbeschnitt…* im Kontextmenü des Bilder-Pools öffnet den Quellbild-Beschnitt als eigenes Fenster.
   - **Zoom (`Einpassen (43 %)` / `100 %`):** Das Zoom-Feld vor dem Softproof zeigt den Bogen entweder ins Fenster eingepasst (**Einpassen**, Standard) oder als Vielfaches seiner echten Größe: Bei **`100 %`** ist ein A5-Blatt auf dem Bildschirm genau so groß wie ein echtes A5-Blatt. Siehe [Zoom und Originalgröße](#zoom-und-originalgröße).
   - **Softproof & Gamut-Warnung:** Schaltet die Live-Papier-Simulation (inkl. Papierweiß und Umgebungslicht `D50` / `D65` / `3200K Galerie`) sowie die Warnmarkierung für nicht druckbare Farben ein/aus.
   - **Probestreifen (`Test-Strip`):** Wählt einen schmalen Bildausschnitt aus, um ihn im 1:1-Originalmaßstab eines großen Ausdrucks kostensparend auf einem kleineren Blatt zu testen.
   - **Durchsuchen / Einstellungen ein-/ausblenden:** Blendet die Originalbildliste oder das rechte Einstellungs-Panel für maximale Vorschaufläche ein oder aus.
2. **Originalbildliste (Links oder Unten andockbar):**
   - Zeigt geladene Bilder mit Miniaturansicht, Dateiname, Pixelauflösung (`px`), Bittiefe (`8/16 Bit`) und eingebettetem Quell-ICC-Profil (`sRGB`, `AdobeRGB`, `ProPhoto RGB`).
   - Bilder können per Klick oder Drag & Drop in den Bearbeitungsbereich (bzw. in Vorlagen-Rahmen) gezogen werden.
   - Über *Ansicht → Bedienfelder* lässt sich die Leiste wie in EPL (Handbuch S. 45) zwischen **Links** und **Unten** umschalten.
3. **Bearbeitungsbereich (Zentrales Blatt-Canvas):**
   - Zeigt das exakte Papierformat mit Linealen (`mm` oder `inch`), nicht bedruckbaren Rändern, Rahmenlinien bzw. Gallery-Wrap-Faltlinien.
   - **Direktes Ziehen der 4 Bildecken:** Skaliert das Bild bzw. passt die Ränder live auf dem Blatt an.
   - **Hintergrundfarbe des Arbeitsbereichs:** Einstellbar zwischen *Dunkelgrau (Standard)*, *Mittelgrau*, *Hellgrau* und *Weiß*.
4. **Einstellungsbereich (Rechts, aufklappbare Sektionen):**
   - **Voreinstellung (Presets):** Schnelles Laden, Speichern, Exportieren und Importieren kompletter Konfigurationen (`.json`).
   - **1. Druckereinstellungen:** Drucker, Medium, Papierformat, Papierzufuhr, Qualität und *Detaillierte Einstellungen*.
   - **2. Layout-Einstellungen:** *Standard*, *Panorama*, *Gallerie Wrap*, *Vorlage* und *Freies Layout (Auto-Nesting)*.
   - **3. Farbeinstellungen:** *ICC-Profil verwenden*, *Advanced B&W Photo (ABW)*, *Drucker verwaltet Farben*, *Vibrant* und *Kein Farbmanagement (Kalibrierung)*.
5. **Status- & Druckleiste (Unten):**
   - **Nachrichtenbereich:** Zeigt Warnungen in Echtzeit (z.B. wenn bei *Gallerie Wrap* das Papierformat kleiner als das erforderliche Format ist oder wenn die effektive Bildauflösung unter `180 ppi` fällt).
   - **Papierformat & Effektive Auflösung (`ppi`):** Zeigt live die resultierende Druckauflösung des skalierten Bildes auf dem Papier.
   - **Seitennavigation (`< 1 / N >`), Kopien & Drucken-Button.**

## Menüs

Die Menüleiste ist in beiden Oberflächen (egui und KDE) gleich aufgebaut:

- **Datei:** Bilder oder Ordner hinzufügen (`Strg+O`), Drucken (`Strg+P`), 16-Bit-Bogen exportieren (`Strg+E`), Beenden (`Strg+Q`).
- **Bearbeiten:** Rückgängig (`Strg+Z`), Wiederherstellen (`Strg+Y`), Auswahl löschen (`Entf`).
- **Ansicht:** Einzelbogen / Alle Bögen (`Strg+1` / `Strg+2`), Zoom, Slot-Rahmen (`Strg+G`), Lineale (`Strg+R`), Softproof, Papierweiß und Gamut-Warnung, Maßeinheit, Hintergrund der Arbeitsfläche und *Bedienfelder* (ein-/ausblenden mit `F8`–`F10` und Position der Docks).
- **Bogen:** Neuer Bogen (`Strg+N`), duplizieren, leeren, entfernen (die Bilder bleiben im Pool), Pool auf Bögen verteilen.
- **Bild:** Aktionen für das Bild im ausgewählten Rahmen: einpassen, Fläche ausfüllen, Position im Rahmen, Bildbeschnitt, drehen, spiegeln und aus dem Rahmen entfernen.
- **Einstellungen:** Erscheinungsbild (Theme, Schriftgröße; nur egui), Monitor-Farbmanagement, Bildschirm kalibrieren, alle Einstellungen zurücksetzen.
- **Hilfe:** Benutzerhandbuch (`F1`), Über LumaPrint.

Die Sprache folgt der Systemsprache (Deutsch auf deutschen Systemen, sonst Englisch); ein Sprachmenü gibt es nicht.

## Zoom und Originalgröße

- **Zoom-Feld in der Werkzeugleiste:** *Einpassen* (Standard: der ganze Bogen passt ins Fenster) oder `25 %` bis `600 %` der echten Papiergröße. `100 %` zeigt das Papier in Originalgröße.
- **`Strg + Mausrad`** (oder Zwei-Finger-Zoom am Touchpad) zoomt um den Mauszeiger; **`Strg++` / `Strg+-`** schalten durch die Zoomstufen, **`Strg+0`** kehrt zu *Einpassen* zurück. Dieselben Einträge stehen im Menü *Ansicht*.
- Ist der Bogen größer als das Fenster, verschiebt ihn das **Mausrad** (am Touchpad auch seitlich) oder Ziehen mit der **mittleren Maustaste**. `Shift + Mausrad` über einem Bild zoomt weiterhin im Rahmen.
- **Bildschirmgröße:** LumaPrint liest die Größe des Monitors aus dessen EDID-Daten (Linux). Haben mehrere Monitore dieselbe Auflösung, aber verschiedene Größen, nimmt es den Mittelwert. Für exakte `100 %` öffnen Sie *Einstellungen → Bildschirm kalibrieren…*, messen den 100-mm-Balken mit einem Lineal nach und tragen die gemessene Länge ein; *Zurücksetzen* kehrt zur Größe zurück, die der Monitor meldet. Die Kalibrierung wird mit den Einstellungen gespeichert.

## Bild entfernen mit `Entf`

- Ist auf dem Bogen eine Bildstelle ausgewählt, entfernt `Entf` das Bild von dieser Bildstelle; es bleibt im Bilder-Pool.
- Wurde zuletzt ein Bild im Bilder-Pool angeklickt, entfernt `Entf` es aus dem Pool (und von allen Bögen).
- Beides lässt sich mit `Strg+Z` rückgängig machen. Während ein Eingabefeld aktiv ist, hat `Entf` keine Wirkung auf Bilder.

## Einstellungen bleiben erhalten

LumaPrint merkt sich beim Beenden – und laufend etwa einmal pro Sekunde nach jeder Änderung – alle Einstellungen in `~/.config/lumaprint/settings.json` (bzw. `$XDG_CONFIG_HOME/lumaprint/settings.json`):

- Drucker, Medium, Papierformat, Papierzufuhr, Qualität und *Detaillierte Einstellungen* (Overcoat …)
- Farbeinstellungen (Farbmodus, ICC-Profil, Rendering Intent, BPC, ABW-Regler, Druck-Schärfung) und Export-Einstellungen
- Ansicht (Einheiten, Lineale, Dock-Positionen, Hintergrund, Bildschirmkalibrierung) sowie Theme und Skalierung
- Voreinstellungen, eigene Papiere, Papier- und Leinwandformate, Vorlagen, ABW-Tonungen und Rahmenfarben

Bilder, Bögen und Layouts gehören zum jeweiligen Druckauftrag und werden nicht gespeichert. Ist der gespeicherte Drucker nicht mehr vorhanden, wird der Standarddrucker verwendet. Eine beschädigte Einstellungsdatei wird beim Start als `settings.json.bak` zur Seite gelegt und LumaPrint startet mit Standardwerten.
