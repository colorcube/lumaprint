# 8. KDE-Plasma-Oberfläche (`lumaprint-kde`)

Neben der egui-Anwendung gibt es eine zweite, **native KDE-Plasma-/Qt-Widgets-Oberfläche**:
`lumaprint-kde`. Beide nutzen denselben Rust-Kern: Layout, Farbmanagement, Softproof,
Rendering, Druck und Export arbeiten identisch, weil jede Aktion über dieselben
Engine-Befehle läuft. Nur das Fenster drumherum ist anders – Menüs, Werkzeugleisten, Dialoge,
Tastenkürzel und Farbschemata folgen den KDE-Konventionen.

![Die KDE-Oberfläche lumaprint-kde](images/ui_overview_kde.png)

!!! note "Stand"
    Die KDE-Oberfläche ist neu. Für Fedora gibt es mit jedem Release ein `.rpm`
    (`lumaprint-kde`); auf anderen Distributionen wird sie per Skript lokal gebaut und
    installiert (siehe unten).

## Installation (lokal)

```bash
scripts/install-kde-local.sh          # Release-Build, Installation nach ~/.local
scripts/uninstall-kde-local.sh        # entfernt sie wieder (Einstellungen bleiben)
```

Benötigt werden CMake, ein C++20-Compiler, Qt 6.6+ und die Entwicklerpakete der KDE
Frameworks 6 (XmlGui, ConfigWidgets, ColorScheme, CoreAddons, I18n, WidgetsAddons) sowie lcms2,
wayland-client und die Rust-Toolchain. Danach steht *LumaPrint (KDE)* im Anwendungsmenü.
Bilder oder Ordner auf der Kommandozeile (`lumaprint-kde *.tif`) landen direkt im Bilder-Pool.

## Zwei Farbkontexte

Wie in LumaView hat das Fenster zwei Farbkontexte:

- **Fenster und Bedienfelder** sind gewöhnliche sRGB-Widgets und folgen dem KDE-Farbschema.
- **Die Arbeitsfläche mit dem Bogen** ist eine eigene Oberfläche (OpenGL, 10 Bit pro Kanal),
  die KWin über `wp_color_manager_v1` ihren Farbraum mitteilt: *Display P3*, *Adobe RGB (1998)*
  oder *sRGB*. Die Bogenvorschau wird in 16 Bit bereits in diesen Farbraum umgerechnet und als
  16-Bit-Textur hochgeladen; KWin bildet sie auf das Monitorprofil ab.

Der Farbraum richtet sich nach *Einstellungen → Monitor-Farbmanagement (Wayland / KWin)*.
*Automatisch* nimmt den Farbraum, den die Wayland-Abfrage für den Monitor empfiehlt
(BT.2020-Monitore bekommen Display P3). Setzt der Compositor den gewünschten Farbraum nicht um,
fällt die Arbeitsfläche auf sRGB zurück und rendert die Vorschau für sRGB. Die Statusleiste zeigt
immer den aktiven Farbraum (*Arbeitsfläche: …*).

## Fensteraufbau

| egui | KDE-Oberfläche |
|---|---|
| Dock Bilder-Pool | Dock **Bilder-Pool** (Liste oder Symbolraster, je nach Andockposition) |
| Bogenliste | Dock **Bogenliste** (links oder rechts in Spalten umbrechend, oben oder unten unter der Bogenansicht eine Reihe zum Scrollen, deren Karten mit der Dockhöhe wachsen; die Seitenspalten behalten die volle Höhe) |
| Einstellungsspalte, Abschnitte 1–4 | Docks **Drucker**, **Bogen-Layout**, **Farbmanagement**, **Drucken** und **Exportieren** als Reiter am rechten Rand |
| Bildleiste über dem Bogen | Menü **Bild** und **Bild-Werkzeugleiste** |
| Hinweise über der Arbeitsfläche | Meldungsleiste, die über dem oberen Rand der Arbeitsfläche schwebt (der Bogen verschiebt sich nicht) |
| Layout-Warnung über dem Bogen | Statusleiste (rot: verhindert den Druck, orange: Hinweis) |

Jedes Dock lässt sich verschieben, abtrennen, schließen und wieder öffnen (*Ansicht →
Bedienfelder*); KDE merkt sich die Anordnung, die Fenstergröße und die Werkzeugleisten.
Werkzeugleisten und Kürzel lassen sich unter *Einstellungen → Werkzeugleisten einrichten /
Kurzbefehle festlegen* anpassen.

## Menüs

- **Datei:** *Bilder hinzufügen…* (Strg+O), *Ordner hinzufügen…* (Strg+Umschalt+O), *Drucken*
  (Strg+P), *16-Bit-Bogen exportieren…* (Strg+E), *Beenden* (Strg+Q).
- **Bearbeiten:** *Rückgängig* (Strg+Z), *Wiederherstellen* (Strg+Umschalt+Z, Strg+Y),
  *Auswahl löschen* (Entf).
- **Ansicht:** *Einzelbogen* (Strg+1), *Alle Bögen* (Strg+2), Zoom (Strg++, Strg+−, *In Fenster
  einpassen* Strg+0, *Originalgröße (100 %)*), *Bildrahmen* (Strg+G), *Lineale* (Strg+R),
  *Softproof* (Strg+Umschalt+S), *Papierweiß simulieren* (Strg+Umschalt+W), *Gamut-Warnung*
  (Strg+Umschalt+G), Maßeinheit, Hintergrund des Arbeitsbereichs, Bedienfelder.
- **Bogen:** neu (Strg+N), duplizieren, leeren, Bogen entfernen, Pool auf Bögen verteilen.
- **Bild:** einpassen / ausfüllen, Position im Rahmen (3 × 3), Bildbeschnitt… (C), drehen,
  spiegeln, Bild von dieser Stelle entfernen. Die Aktionen wirken auf das Bild des gewählten
  Rahmens oder auf das gewählte Pool-Bild.
- **Einstellungen:** Monitor-Farbmanagement mit dem erkannten Monitor, *Bildschirm
  kalibrieren…*, *Farbschema* (alle KDE-Farbschemata), *Alle Einstellungen zurücksetzen…*.
- **Hilfe:** *Benutzerhandbuch* (F1), *Über LumaPrint*, *Über KDE*.

## Maus auf der Arbeitsfläche

Wie in der egui-Oberfläche: Klick wählt einen Rahmen, ein Bild auf einen anderen Rahmen ziehen
tauscht die beiden, ein Pool-Bild auf einem Sammelbogen wird als neuer Rahmen ergänzt (mit Alt
ersetzt es das Bild des Rahmens unter dem Zeiger), die Griffe ändern die Rahmengröße,
Umschalt + Ziehen verschiebt den Bildausschnitt im Rahmen, Umschalt + Mausrad zoomt ihn.
Strg + Mausrad zoomt die Ansicht, Mausrad oder mittlere Maustaste verschieben sie. Ein
Doppelklick öffnet den *Bildbeschnitt*. Die rechte Maustaste öffnet das Kontextmenü des
Rahmens: Bildmaße (Standardformate, Originalgröße, *Eigene Maße…*), *Bild nochmals auf
Sammelbogen hinzufügen*, einpassen, Position, Beschnitt, drehen, spiegeln, entfernen. In *Alle
Bögen* öffnet ein Doppelklick einen Bogen; das Kontextmenü einer Bogenkarte bietet
Verschieben, Duplizieren, Leeren und Entfernen.

Dateien und Ordner lassen sich aus Dolphin auf das Fenster, den Pool, einen Bogen oder einen
einzelnen Rahmen ziehen.

## Unterschiede zur egui-Oberfläche

Die KDE-Oberfläche behält die Funktion der egui-Oberfläche, nutzt aber KDE-Lösungen, wo sie
besser passen:

- **Schriftgröße** und **Themes** kommen von KDE (*Systemeinstellungen*, *Einstellungen →
  Farbschema*); die egui-Menüs für Theme und Oberflächenskalierung entfallen. *Farbschema*
  bietet zusätzlich die egui-Themes als KDE-Farbschemata an: *LumaPrint Pro* in Dunkelgrau,
  Mittelgrau (wie EPL), Hellgrau und Hell sowie *LumaPrint Studio* Dunkel und Hell. Sie werden
  mit LumaPrint installiert (`share/lumaprint-kde/color-schemes`) und erscheinen nicht in anderen
  KDE-Programmen.
- **Einstellungsdatei:** Beide Oberflächen teilen sich `~/.config/lumaprint/settings.json`. Die
  KDE-Oberfläche lässt die egui-eigenen Werte (Theme, Skalierung) unverändert.
- **Breeze-Symbole:** Menüs und Knöpfe zeigen Breeze-Symbole; die Texte sind dieselben wie in
  egui.
- **Docks statt einer Einstellungsspalte:** Drucker, Bogen-Layout, Farbmanagement, Drucken und
  Exportieren sind eigene Docks (Reiter). Ihre Abschnitte sind immer aufgeklappt; wie in den
  KDE-Systemeinstellungen sind sie fette Überschriften mit einer Trennlinie, keine gerahmten Gruppen.
- **Beschnitt:** *Bildbeschnitt…* ist ein Dialog mit Vorschau, in der sich die Kanten ziehen
  lassen, dazu Schieberegler und Zahlenfelder je Kante. Den Bildausschnitt eines Rahmens
  (Zoom/Versatz) ändert man auf der Arbeitsfläche mit Umschalt + Ziehen und Umschalt + Mausrad.
- **Bildmaße eines Rahmens:** Die Standardformate sind ein Untermenü des Kontextmenüs;
  *Eigene Maße…* öffnet einen kleinen Dialog (Breite × Höhe, Seitenverhältnis sperren, auf
  Sammelbögen *Größe auf alle Bilder des Bogens anwenden*). Bei den Maßen **Rahmen** heißt das
  Untermenü *Rahmenmaße* und hat keine Seitenverhältnis-Sperre: Es setzt den festen Rahmen, wie
  in der egui-Oberfläche.
- **Drucker-Dock:** Tintenstände sind waagrechte Balken; Voreinstellungen lassen sich dort auch
  löschen.
- **Vorlagen-Studio** ist ein frei skalierbarer Dialog; Schritte, Schnellvorlagen, Stempel,
  Inspektor, Magnetfang und Tastaturverhalten entsprechen egui.
- **Miniaturen** im Pool und in der Bogenliste sind sRGB (sie gehören zum sRGB-Fenster); nur die
  Arbeitsfläche ist farbverwaltet.
- **Meldungen:** Bestätigungen von ohnehin Sichtbarem (z. B. „3 Bilder importiert“) entfallen;
  Hinweise und Fehler erscheinen. Hinweise schließen sich nach einigen Sekunden, Fehler bleiben
  stehen, bis man sie schließt.
- **Große Ordner** (mehr als 50 Bilder) fragen vor dem Import in einem KDE-Dialog nach.
- **Hintergrund-Aufträge:** Drucken, Export und Import laufen wie in der egui-Oberfläche im
  Hintergrund (Kapitel 1); Fortschrittsbalken und Abbrechen sitzen in den Docks „Drucken“ und
  „Exportieren“, der Importfortschritt in der Statusleiste, und beim Beenden fragt ein
  KDE-Dialog nach.

## Für Entwickler

Die KDE-Oberfläche besteht aus drei Teilen:

- `crates/shell` (**lumaprint-shell**, L6): toolkit-unabhängige Oberflächenlogik für beide
  Oberflächen – Auswahlregeln, Zeiger-Interaktion auf der Arbeitsfläche (Trefferprüfung, Rahmen
  ziehen, Umschalt-Beschnitt, Ablegeregeln), Zustand des Vorlagen-Studios, Fotoformat-Vorlagen,
  Handbuchsuche und die JSON-View-Models der vier Docks (`vm/`).
- `crates/ffi` (**lumaprint-ffi**): eine kleine C-Schnittstelle (`include/lumaprint_ffi.h`) um
  einen `Controller`. Befehle, Oberflächenaktionen und Abfragen laufen als JSON; Bogenvorschauen
  kommen als 16-Bit-RGBA zurück. Neben `lumaprint-cms` ist das die einzige Crate mit `unsafe`.
- `apps/lumaprint-kde/` (C++ / Qt 6 / KF6): die Widgets. `CMakeLists.txt` im Wurzelverzeichnis baut den
  Rust-Kern mit Cargo als statische Bibliothek und linkt ihn.

Übersetzungen: Der C++-Code nutzt `T("…")` / `Tf("…", {{"name", wert}})`, die den Text in
`lumaprint-i18n` nachschlagen (dieselben Tabellen wie egui; nur von KDE genutzte Texte stehen in
`crates/i18n/src/de/kde*.rs`). Der Test `all_kde_shell_texts_are_translated` durchsucht die
C++-Quellen und schlägt bei jedem Text ohne deutsche Übersetzung fehl.

Prüfen ohne Bildschirm: `LUMAPRINT_KDE_DEMO=2` lädt die Demobilder und verteilt sie,
`LUMAPRINT_KDE_SNAPSHOT=<ordner>` schreibt nach vier Sekunden `window.png` und `canvas.png` und
beendet das Programm (funktioniert mit `QT_QPA_PLATFORM=offscreen`).
`scripts/kde-syntax-check.sh <datei.cpp>` übersetzt einzelne Dateien mit `-fsyntax-only`.
Probleme mit Drag & Drop: `QT_FORCE_STDERR_LOGGING=1 QT_LOGGING_RULES="lumaprint.dnd.debug=true"`
protokolliert jedes Drag-Ereignis, jeden Mausklick und jedes Verschieben eines Docks.

Zwei Qt-Details sind unter Wayland wichtig. Die Arbeitsfläche ist ein natives Fenster
(`QOpenGLWindow` in einem Fenster-Container); die Anwendung setzt
`Qt::AA_DontCreateNativeWidgetSiblings`, sonst würden auch die Docks nativ und ließen sich nicht
verschieben (Qt meldet „origin window could not be found“). Widgets lassen sich nicht über die
Arbeitsfläche legen, deshalb zeichnet die Arbeitsfläche die Meldungen selbst. Außerdem schalten
`QListView::setViewMode()`/`setMovement()` das Ziehen ab: Pool und Bogenliste schalten es nach
jedem Wechsel der Ansicht wieder ein.

Das Verschieben eines Docks ist unter Wayland ein Plattform-Drag. Über der Arbeitsfläche kommen
seine Ereignisse beim Fenster der Arbeitsfläche an, das sie ans Hauptfenster weiterleitet:
zuerst ein `DragEnter` (Qt stellt `DragMove` und `Drop` nur dem Widget zu, das das Enter
angenommen hat), dann die Bewegungen. Beim Wechsel zwischen Arbeitsfläche und Hauptfenster
kommt ein Leave und gleich danach ein Enter; das Hauptfenster hält ein Leave 80 ms zurück,
damit sich die Andocklücke nicht schließt und wieder öffnet, und Docks gleiten nicht
(`AnimatedDocks` aus), weil eine gleitende Lücke die Kante der Arbeitsfläche laufend unter dem
Zeiger verschiebt. Ein abgekoppelt wiederhergestelltes Dock wird nach dem Erscheinen des
Hauptfensters noch einmal gezeigt, sonst bliebe es unter Wayland unsichtbar.

Drucken, Export und Import sind Aufträge in eigenen Threads (`lumaprint-shell::jobs`); Controller
und Session bleiben im GUI-Thread. `Session::prepare_print` / `prepare_export` bauen einen
`OutputJob`: eine Kopie des Dokuments, die platzierten Bilder als geteilte `Arc<ImageBuffer16>`,
das ICC-Profil und den CUPS-Auftrag. Der Renderer meldet seine Schritte pro Bogen
(`RenderObserver`) und lässt sich dazwischen abbrechen. Ein Import dekodiert in einem Thread
(`decode_image_file`) und reicht jedes Bild durch einen Kanal mit Platz für ein Bild weiter;
`EngineCommand::AddDecodedImage` übernimmt es im GUI-Thread, und aufeinanderfolgende Bilder eines
Auftrags teilen sich einen Rückgängig-Schritt. Die KDE-Oberfläche startet Aufträge mit den
Abfragen `job.print`, `job.export` und `job.import` und fragt sie alle 100 ms ab (`job.poll`);
kein Callback wechselt den Thread. Die egui-Oberfläche hält ein eigenes `Jobs` und fragt es in
jedem Frame ab (`JobHost` übernimmt die Bilder über ihren Befehlsweg).
