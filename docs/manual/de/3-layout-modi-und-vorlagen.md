# 3. Layout-Modi & Vorlagen-Studio

Unter **Layout-Einstellungen** (vgl. EPL-Handbuch S. 25–28, 32–35, 43–44) bietet **LumaPrint** alle vier klassischen Modi aus Epson Print Layout sowie den erweiterten **Freien Composer-Modus**.

## 1. Standard (Einzelbild-Layout, S. 25)

- **Ausrichtung:** *Hochformat* oder *Querformat*.
- **Randloser Druck (S. 43–44):**
  - Verfügbar, wenn unter *Papierzufuhr* eine `(Randlos)`-Quelle gewählt ist.
  - **Erweiterung (Auto-Expand):** Vergrößert das Bild definiert über die Papierkante hinaus (Stufe *Min / Mittel / Max* nach den offiziellen 360-dpi-Tabellen des SC-P900), um weiße Blitzer durch Papiertransport-Toleranzen zu vermeiden.
  - **Randlos ohne Erweiterung (Retain Size):** Wenn *Erweiterung* abgewählt und nur *Skalierung anpassen* aktiv ist, wird exakt bis zur nominellen Papierkante gedruckt.
- **Zentrieren:** *Kein* (frei per Maus verschiebbar), *Mitte*, *Vertikal* oder *Horizontal*.
- **Maße:**
  - **Ränder:** Direkte Eingabe von *Oben / Unten* und *Links / Rechts* in `mm` oder `in`.
  - **Bildgröße:** Direkte Eingabe von Position (*Links / Oben*) und *Breite / Höhe* (optional mit *Seitenverhältnis sperren*).
  - **Rahmen:** Legt einen festen Zielrahmen (z. B. `Quadrat 15 × 15 cm` oder `8 × 10 in`) unabhängig vom Seitenverhältnis des Fotos fest (siehe nächster Abschnitt).
  - **Original:** Setzt die Bildgröße auf die Originalgröße aus der Bilddatei (Pixel ÷ gespeicherte Auflösung, z. B. 1600 px bei 360 dpi = 112,9 mm). Gelesen werden die Auflösungsangaben von TIFF, JPEG (JFIF/EXIF) und PNG. Hat die Datei keine Auflösung, erscheint der Button nicht. Dieselbe Funktion gibt es im Kontextmenü einer Bildstelle unter *Bildmaße → Originalgröße*.
- **Randfarbe & Rahmenlinie:**
  - *Randfarbe:* Färbt den Bereich außerhalb des Bildes innerhalb des bedruckbaren Bereichs ein.
  - *Rahmenlinie:* Zeichnet eine feine Linie (einstellbare Farbe und Linienstärke in `mm`, z. B. `0,3 mm`) direkt um das Bild.

### Fester Zielrahmen & Bildausschnitt wählen (z. B. Quadrat oder 8 × 10 in)

![LumaPrint – Standard-Layout mit festem Zielrahmen](images/ui_layout_standard_frame.png)

Wenn ein Foto in ein festes Zielformat (z. B. für einen vorhandenen Bilderrahmen oder ein Passepartout wie `Quadrat 15 × 15 cm`, `13 × 18 cm` oder `8 × 10 in`) eingepasst werden soll, ohne das Bild zu verzerren:

1. Unter **Maße** auf **Rahmen** umschalten.
2. Über **Format** eine Standardgröße wählen (es stehen sowohl metrische Formate als auch US-Zoll-Formate wie `4 × 6 in`, `5 × 7 in`, `8 × 10 in`, `11 × 14 in` bereit – automatisch sortiert nach der gewählten Anzeigeeinheit `mm` / `in`) oder **Breite × Höhe** frei eingeben. Das Kontextmenü des Bildes bietet dasselbe als *Rahmenmaße (… mm)*: Fotoformate, Originalgröße und exakte Breite × Höhe. Sie ändern den Rahmen und behalten den Modus **Rahmen** bei. Drehen um 90° dreht nur das Bild im festen Rahmen; den Rahmen selbst dreht man, indem man unter *Rahmenmaße → Eigene Maße…* Breite und Höhe tauscht. (Bei **Bildgröße** ist der Rahmen das Bild und dreht deshalb mit.)
3. Ein Foto per Drag & Drop in den Rahmen ziehen: Der Rahmen bleibt exakt auf der eingestellten Zielgröße und das Foto wird **nie verzerrt**.
4. In der Symbolleiste über dem Bogen zwischen **Einpassen** (das gesamte Foto bleibt sichtbar) und **Ausfüllen** (der Rahmen wird randlos gefüllt) wechseln.
5. Im **Ausfüllen**-Modus (oder gezoomt) den sichtbaren Bildausschnitt direkt auf dem Bogen feinjustieren:
   - **`Shift + Mausziehen`** im Bild verschiebt den Ausschnitt innerhalb des Rahmens.
   - **`Shift + Mausrad`** zoomt innerhalb des festen Rahmens hinein oder heraus.
6. Alternativ zu den Tastenkürzeln öffnet das Symbol **Bildbeschnitt** (`✂`) in der Symbolleiste über dem Bogen ein Popup mit Reglern (siehe unten).
7. Im **Einpassen**-Modus legt **Position im Rahmen** das Foto an eine Kante oder Ecke des Rahmens (siehe unten).

#### Popup *Bildbeschnitt*

![LumaPrint – Popup Bildbeschnitt mit Bildausschnitt und Quellbild-Beschnitt](images/ui_crop_popup.png)

Rahmen anklicken und in der Symbolleiste über dem Bogen auf **Bildbeschnitt** (`✂`) klicken. Direkt unter dem Symbol öffnet sich ein Popup mit zwei Bereichen; ein Klick daneben schließt es wieder. Alle Änderungen sind sofort auf dem Bogen sichtbar, eine Reglerbewegung lässt sich mit **Rückgängig** in einem Schritt zurücknehmen.

- **Bildausschnitt** – welcher Teil des Fotos im Rahmen zu sehen ist. Das Bild selbst bleibt unverändert.
  - **Zoom** (`1,0`–`8,0`): vergrößert das Bild innerhalb des Rahmens, entspricht `Shift + Mausrad`.
  - **Versatz X / Versatz Y** (`-1`–`1`): verschiebt den Ausschnitt vom linken/oberen (`-1`) über die Mitte (`0`) zum rechten/unteren Rand (`1`), entspricht `Shift + Mausziehen`. Der Versatz wirkt nur in die Richtung, in der das Bild über den Rahmen hinausragt – bei **Einpassen** ohne Zoom also gar nicht; dann erscheint ein Hinweis.
  - **Ausschnitt zurücksetzen:** Zoom `1,0`, Ausschnitt mittig.
- **Quellbild beschneiden** – schneidet vom Foto selbst etwas ab, getrennt für jede Kante (**Links**, **Oben**, **Rechts**, **Unten**, je bis `45 %`).
  - Der Beschnitt gilt für **jede Verwendung** des Bildes und ändert sein **Seitenverhältnis**. Das ist vor allem in Layouts ohne festen Rahmen nützlich (z. B. *Standard* mit *Bildgröße* oder *Panorama*), wo sich die Druckgröße aus dem Bild ergibt.
  - Das Foto wird dabei nie verzerrt.
  - **Beschnitt zurücksetzen:** zeigt wieder das ganze Bild.

#### Position im Rahmen

![LumaPrint – Popup Position im Rahmen, Foto oben links ausgerichtet](images/ui_align_popup.png)

Ein **eingepasstes** Foto, das den Rahmen nicht ganz füllt, sitzt normalerweise mittig. Über das Symbol **Position im Rahmen** (Rahmen mit Bild in der Ecke, rechts neben *Ausfüllen*) oder im Kontextmenü des Bildes (*⊞ Position im Rahmen*) lässt es sich an eine Kante oder Ecke legen – z. B. oben, damit es an der oberen Rahmenkante anliegt, statt zu schweben.

- Ein Klick auf eines der 3 × 3 Felder wählt die Position; das gewählte Feld ist blau.
- Die Position wirkt nur in die Richtung, in der zwischen Bild und Rahmen Platz bleibt (im Bild oben: links/rechts).
- Bei **Ausfüllen** füllt das Foto den Rahmen ganz, die Felder sind dann deaktiviert.

> **Ausschnitt oder Beschnitt?** Für ein Foto in einem festen Rahmen genügt fast immer der **Bildausschnitt**. Der **Quellbild-Beschnitt** ist gedacht, um störende Ränder dauerhaft zu entfernen oder das Seitenverhältnis des Bildes selbst festzulegen.

## 2. Panorama (Rollenpapier & Banner, S. 26)

- Skaliert ein Panorama-Bild automatisch passend zur gewählten **Rollenpapierbreite** (z.B. `17 Zoll / 431,8 mm` beim SC-P900 oder `13 Zoll / 329 mm` beim SC-P700) bzw. zur **Druckbreite** auf Einzelblättern und berechnet die benötigte Papierlänge automatisch.

## 3. Gallerie Wrap (Leinwand-Keilrahmen, S. 26–27)

![LumaPrint – Galerie Wrap Layout](images/ui_layout_gallery_wrap.png)

Für den Druck auf Canvas-Medien, die anschließend auf einen Holz-Keilrahmen gespannt werden:
- **Leinwandgröße:** Stirnfläche des Keilrahmens (`Breite × Höhe`).
- **Dicke:** Rahmentiefe (z.B. `18 mm`, `20 mm`, `38 mm` oder benutzerdefiniert).
- **Erweiterung (Rückseiten-Umschlag):** Zusätzlicher Saum (`0,0 .. 12,7 mm`), der um die Rückseite des Keilrahmens geklappt und getackert wird.
- **Erforderliches Format & Live-Prüfung:** LumaPrint berechnet sofort das benötigte Mindest-Papierformat:
  $$W_{\text{req}} = W_{\text{canvas}} + 2 \cdot (\text{Dicke} + \text{Erweiterung})$$
  Ist das eingelegte Blatt zu klein, erscheint eine rote Warnmeldung im Nachrichtenbereich.
- **Schnittmarkierung:** Druckt präzise Eck- und Faltmarken für den Zuschnitt der Keilrahmen-Ecken.
- **6 Kanten-Effekte für die Seitenflächen:**
  1. *Kein:* Seitenflächen bleiben unbedruckt (weiß).
  2. *Farbe:* Seitenflächen werden einfarbig mit einer frei wählbaren Farbe gefüllt.
  3. *Bild spiegeln:* Spiegelt den äußeren Bildrand an der Faltkante nach außen.
  4. *Spiegelbild (Schattierungen):* Spiegelt den Bildrand und wendet eine einstellbare Gauß-Unschärfe/Weichzeichnung (`0..100 %`) auf die Seitenfläche an.
  5. *Wrap Bild:* Zieht das Hauptbild über die Seitenkanten weiter.
  6. *Wrap Bild (Schattierungen):* Zieht das Bild über die Seitenkanten und zeichnet den umgeschlagenen Rand weich.

## 4. Vorlage (Multi-Bild-Templates & Vorlagen-Editor, S. 28, 32–35)

![LumaPrint – Vorlagen-Layout](images/ui_layout_template.png)

- Enthält alle originalen Layout-Vorlagen aus Epson Print Layout (`AirAssetsTempleteJson`).
- **Vorlagen-Editor:** Erstellt eigene Raster-Vorlagen mit **1 bis 5 Zeilen** und **1 bis 5 Spalten**, anpassbaren Slot-Größen, *Hintergrundfarbe* und der Option *Bilder ganz anzeigen* (Fit vs. Fill).
- Vorlagen lassen sich als `.json`-Datei exportieren und importieren.

## 5. Sammel (Sammelbogen & Auto-Nesting)

![LumaPrint – Sammelbogen-Layout](images/ui_layout_gang.png)

- Platziert mehrere Bilder gleicher oder unterschiedlicher Zielgrößen platzsparend auf einem gemeinsamen Druckbogen (oder verteilt sie bei Platzmangel automatisch auf Folge-Bögen).
- **Zielgröße (`Größe (Slot #)` / `Größe (neu)`):** Millimeter- bzw. zollgenaue Vorgabe oder Auswahl gängiger metrischer und US-Fotoformate (`9 × 13 cm`, `10 × 15 cm`, `13 × 18 cm`, `15 × 20 cm`, `20 × 30 cm`, `Quadrat 10 × 10 cm` sowie `4 × 6 in`, `5 × 7 in`, `8 × 10 in`, `11 × 14 in`, `16 × 20 in` – je nach gewählter Einheit automatisch oben sortiert) pro Bild oder für alle Bilder des Bogens (*Auf alle*).
- **Auto-Nesting & Drehung:** Packt alle zugewiesenen Bilder unter Berücksichtigung von *Bogenrand*, *Abstand* und optionaler 90°-Drehung (*Bilder bei Bedarf automatisch um 90° drehen (bessere Ausnutzung)*) optimal auf das Blatt.
- **Schnittmarken & Rahmenlinie:** Optionale Eck-Schnittmarken (*Eck-Schnittmarken um jedes Bild*) und Rahmenlinien für den präzisen Zuschnitt.
