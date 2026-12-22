# ImposeMatic GNUtenberg — Gestaltung

Wie die Oberfläche aussieht und sich verhält, aufgeschrieben, damit jedes neue
Teil — ein Dialog, ein Reiter, ein Abschnitt der Seitenleiste — es übernimmt,
statt es sich neu auszudenken.

**Maßstab ist das Hauptfenster.** Wo etwas Neues entscheiden muss, wie weit
auseinander, wie groß, in welcher Farbe: nachsehen, wie die Seitenleiste es
macht, und es genauso machen. Diese Datei sagt, was das ist; die Zahlen stehen
im Code unter den Namen, die hier genannt sind (`crates/imposematic-gui/src/theme.rs`,
`widgets.rs`). Wo beide sich widersprechen, hat der Code recht — dann diese
Datei richtigstellen.

<p align="center"><img src="design/hauptfenster-hell.png" width="600" alt="Hauptfenster, hell"></p>

## Die Idee

- **Papier und Tinte.** Ein Arbeitswerkzeug für den Druck, kein Schaufenster:
  ruhige Flächen, feine Linien, nichts zur Zierde.
- **Flach.** Flächen und 1-px-Linien, Ecken 0 (Eingabefelder und
  Auswahllisten 2, `FIELD_RADIUS`), keine Schatten, keine Verläufe, keine
  Unschärfe, keine eigenen Animationen.
- **Ein Schnitt.** Nur Regular. Rang entsteht über Größe und Farbe, nie über
  fett.
- **Auswahl ist volle Tinte.** Gewählte Kachel, gewähltes Segment, gesetztes
  Häkchen, markierte Tabellenzeile, Hauptknopf: gefüllt in `selection`, Text in
  `on_selection`. Hell ist das Tinte auf Papier, dunkel Papier auf Tinte.
- **Farbe nur als Signal.** Orange bzw. Gelb nur für Warnungen, Rot nur für
  Fehler. Jede Warnung und jeder Fehler steht auch als Text da.
- **Zeichen aus der Schrift.** `×` `↓` `→` `‹` `›` `−` `+` `≡` — keine
  Symbolsätze. Die einzige Zeichnung ist der Pfeil „Widerrufen" in „PDF Links"
  (`widgets::undo_button`).
- **Kontraste** mindestens WCAG AA: Text 4,5 : 1, Ränder von Bedienelementen
  3 : 1.

## Texte

- Jedes Wort, das das Fenster zeigt, steht in `texts.rs` in Deutsch, Englisch
  und Japanisch (`tr(de, en, ja)`); der Test
  `texts::tests::every_text_in_three_languages` hält das fest.
- Wortlaut und Schreibweise folgen der macOS-App ImposeMatic: gleiche Begriffe,
  gleiche Großschreibung. „PDF Links" heißt in allen Sprachen so.
- Tastenkürzel heißen unter Windows und Linux „Strg", unter macOS „⌘".

## Schrift

Noto Sans Regular, dahinter Noto Sans JP Regular, beide aus
`crates/imposematic-fonts` (OFL) — dieselben, die auf dem Bogen stehen. Die
Schriften von egui nur noch als Rückfall für fehlende Zeichen.

| Rolle | egui | Größe / Zeile | zum Beispiel |
|---|---|---|---|
| Text | `TextStyle::Body` | 13 / 18 | Papierformat, Anschnitt |
| Klein | `TextStyle::Small` | 12 / 16 | „für Bundzuwachs", Eckdaten |
| Knopf | `TextStyle::Button` | 13 / 18 | Druck-PDF exportieren |
| Abschnittstitel | `TextStyle::Heading` | 16 / 20 | Bindung & Falz |
| Titel der Vorschau | `theme::TITLE` | 16 / 22 | Bogen-Vorschau |
| Dateiname | `theme::FILE` | 14 / 20 | werkstattheft.pdf + 1 weitere |
| Bogenüberschrift | `theme::SHEET_CAPTION` | 11 / 15, Versalien, Laufweite `CAPTION_LETTER_SPACING` | DRUCKBOGEN 1 VON 5 · VORDERSEITE |
| Seitenzahl im Bogen | Painter | `PAGE_NUMBER_SIZE` | S. 8 · leer |

- Warnungen und Hinweise unter einem Abschnitt: Klein mit
  `NOTE_LINE_HEIGHT`.
- Versalien mit `to_uppercase()`; Japanisch bleibt, wie es ist.

## Farben (`Palette`)

Eine Farbe je Art, hell (`LIGHT`) und dunkel (`DARK`), dem System folgend
oder in den Einstellungen gewählt:

| Art | wofür | hell | dunkel |
|---|---|---|---|
| `ground` | Seitenleiste, Kopfzeile, Statusleiste, Fenster | `#FDF9F8` | `#1A1918` |
| `surface` | die Vorschaufläche; die rechte Spalte in „PDF Links" | `#E8ECED` | `#222628` |
| `field` | Eingabefelder, Auswahllisten | `#FFFFFF` | `#121211` |
| `text` | alles, was man liest | `#141414` | `#F2EEEC` |
| `text_weak` | Eckdaten, Unterzeilen, das `×` | `#666666` | `#A8A39F` |
| `text_on_surface` | Bogenüberschrift, leere Vorschau | `#595E60` | `#A8A39F` |
| `disabled` | was gerade nicht geht | `#A3A09E` | `#6F6B68` |
| `line` | Trenner, Listen- und Tabellenzeilen | `#E2DEDC` | `#2F2D2B` |
| `border` | Rand der Bedienelemente, Kopflinie, Tooltip | `#141414` | `#CFCAC6` |
| `hover` | unter dem Zeiger | `#F1ECEE` | `#2A2826` |
| `selection` / `on_selection` | Auswahl, Hauptknopf / Text darauf | `#141414` / `#FDF9F8` | `#F2EEEC` / `#1A1918` |
| `error` | Fehler | `#B3301C` | `#FF8B78` |
| `warn` | Warnungen | `#A05000` | `#F4C500` |
| `warn_on_selection` | Warnung in einer markierten Zeile | `#F4C500` | `#A05000` |
| `scrollbar` | Griff der Bildlaufleiste | `#8F8B88` | `#6F6B68` |

- Auf dem Bogen gelten feste Farben, hell wie dunkel (`theme::sheet`): Papier
  weiß, Seitenrand `#D6D6D6`, Bund gestrichelt `#BDBDBD`, Marken `#141414`,
  Seitenzahl `#6E6E6E`.
- Das Rot ist dunkler als ein Signalrot, damit es auf Papier 4,5 : 1 erreicht;
  Gelb ist auf hellem Grund nicht lesbar, darum dort Orange.

## Abstände und Maße

| Element | Wert (px) | im Code |
|---|---|---|
| Fenster | Start 1200 × 760, mindestens 720 × 480 | `main.rs` |
| Abstand zwischen Elementen | 10 × 10 | `GAP` |
| Felder, Auswahllisten, Knöpfe | 30 hoch | `FIELD_HEIGHT` |
| Seitenleiste | 344 breit, fest; innen 20 oben und unten, 22 seitlich | `SIDEBAR_WIDTH`, `SIDEBAR_MARGIN` |
| Abschnitt | 24 davor, Kopflinie, 8 bis zum Titel, 12 bis zum Inhalt | `SECTION_GAP`, `SECTION_TITLE_GAP`, `SECTION_CONTENT_GAP` |
| Kacheln | gleich breit, 40 hoch, 8 Abstand | `TILE_HEIGHT`, `TILE_GAP` |
| Segmente | 30 hoch, Teile gleich breit | `SEGMENT_HEIGHT` |
| Listenzeile | 30, Zahlenfeld 40 × 23 | `LIST_ROW_HEIGHT`, `LIST_FIELD` |
| Beschriftung vor einem Wert | 108 breit | `LABEL_WIDTH` |
| Häkchen | 16 × 16, Zeile 26 (mit Unterzeile 36) | `CHECK_SIZE`, `CHECK_ROW`, `CHECK_ROW_WITH_SUBTITLE` |
| Kopfzeile der Vorschau | 48 hoch; Gruppen 28 hoch, 12 Abstand | `HEADER_HEIGHT`, `GROUP_HEIGHT`, `GROUP_GAP` |
| Vorschau | 24 oben, 24 zwischen Vorder- und Rückseite, 28 zwischen Druckbögen, 8 von der Überschrift zum Bogen | `PREVIEW_TOP`, `FACE_GAP`, `SHEET_GAP`, `CAPTION_GAP` |
| Bogen bei 100 % | 308 mm sind 360 px | `PX_PER_MM` |
| Statusleiste | 40 hoch, Knopf 28 hoch | `STATUS_HEIGHT`, `STATUS_BUTTON_HEIGHT` |
| Tooltip | innen 8 × 6, höchstens 300 breit | `TOOLTIP_MARGIN`, `TOOLTIP_WIDTH` |
| Dialog | 420 breit, fest | `dialogs::DIALOG_WIDTH` |
| Menü „≡" | mindestens 240 breit | `MENU_WIDTH` |

- Linien 1 px, Fokus 2 px in `border`.
- Bildlaufleiste 4 breit, eckig, schwebend.

## Bedienelemente (`widgets.rs`)

egui zeichnet seine Standardelemente anders; darum gibt es eigene, und jedes
neue Teil nimmt sie:

- **Abschnitt** (`section`, `collapsible_section`): Kopflinie über die volle
  Breite in `border`, darunter der Titel. Eingeklappt steht `›` davor.
- **Kacheln** (`tiles`) für eine Wahl unter wenigen Gleichrangigen, **Segmente**
  (`segments`) für eine Wahl in einer Zeile; innen durch 1-px-Linien getrennt.
- **Häkchen** (`checkbox`): gefülltes Quadrat mit Haken in `on_selection`, mit
  Unterzeile in Klein und `text_weak`.
- **Knöpfe** (`button`): Rand 1 px, der Hauptknopf gefüllt. Ein Knopf nur aus
  einem Zeichen (`symbol_button`) bekommt einen Namen für die Bedienungshilfen
  („Vergrößern", „Vorige Signatur").
- **Textknöpfe** (`text_link`) unterstrichen: „oder auswählen", „+ Signatur
  hinzufügen".
- **Gruppen** (`button_group`): Teile in einem gemeinsamen Rand, innen
  getrennt — Zoom „− | 100 % | +", Blättern „‹ | Signatur 1 von 3 | ›".
- **Gestrichelt** (`dashed_rect`) nur für die Ablagefläche, den Bund und den
  Umriss eines zu großen Inhalts.

## Hauptfenster

### Seitenleiste

Von oben nach unten, jeder Abschnitt im selben Muster:

1. **Datei** — ohne Kopflinie, sie ist der Kopf der Leiste. Name in
   `theme::FILE` („werkstattheft.pdf + 1 weitere"), rechts `≡` und `×` in
   `text_weak`; darunter zweizeilig die Eckdaten in Klein. Die Zeile „PDF
   Links" als Knopf, 44 hoch (`LINKS_BUTTON_HEIGHT`), zweizeilig, rechts `→`.
   Ohne PDF stattdessen die Ablagefläche (`DROP_AREA_HEIGHT`), gestrichelt,
   mittig „PDF hierher ziehen" und „oder auswählen".
2. **Bindung & Falz** — Kacheln Zine · Fadenheftung · Klebebindung, darunter
   Einfachfalz | Kreuzfalz; was das heißt, in zwei Zeilen („4 Seiten je
   Bogen", „Einmal längs am Bund falzen.").
3. **Signaturen** (nur bei Fadenheftung) — rechts im Kopf „+ Signatur
   hinzufügen"; je Zeile `≡` zum Ziehen, „Signatur n", Zahlenfeld, `×`.
4. **Maße, Marken, Seiteninfos, Mehrfachnutzen** — Beschriftung links
   (`LABEL_WIDTH`), Wert rechts.
5. **Experimentell** — eingeklappt.

Warnungen stehen unter ihrem Abschnitt in `warn`. Die Leiste scrollt, wenn
das Fenster niedriger ist als ihr Inhalt; das ist gewollt.

### Vorschau

- Fläche in `surface`. Je Druckbogen eine Reihe, Vorderseite links, Rückseite
  rechts; ist die Fläche zu schmal, untereinander.
- Über jeder Bogenseite ihre Beschriftung im Wortlaut der gedruckten Infozeile,
  in Versalien („DRUCKBOGEN 1 VON 5 · VORDERSEITE · SIGNATUR 1 · BOGEN I VON
  II"); reicht eine Zeile nicht, zwei.
- Gezeigt wird das Druck-PDF selbst, mit PDFium gerastert. Ohne PDFium, und
  bis eine Bogenseite gerastert ist, steht an derselben Stelle im selben
  Maßstab die Zeichnung: weißes Papier ohne Rand und Schatten, Seitenfelder,
  Bund gestrichelt, „S. 8" bzw. „leer", Marken an ihren echten Stellen.
- Ist der Inhalt größer als das Papier, steht sein Umriss gestrichelt in
  `warn` darum.
- Die Kopfzeile: links „Bogen-Vorschau", rechts Zoom und Blättern. Reicht die
  Breite nicht, entfällt der Titel.

### Statusleiste

Eine Zeile Text, am Ende mit `…` gekürzt; rechts „Druck-PDF exportieren"
gefüllt.

| Zustand | Text | Farbe |
|---|---|---|
| normal | „20 Seiten · 5 Bögen · doppelseitig · 308 × 222 mm (< A3)" | `text` |
| Warnung | dasselbe und „ · Inhalt größer als der Druckbogen" | Zusatz in `warn` |
| Fehler | „Fehler: …" | `error` |
| Eingabefehler | „Gültige Papierdicke (mm) eingeben" | `error` |
| beim Export | „Wird exportiert…", Knopf aus | `text` |
| kein PDF | Hinweis, Knopf aus | `text_weak` |

<p align="center"><img src="design/statusleiste.png" width="600" alt="Statusleiste in allen Zuständen"></p>

## Fenster „PDF Links"

Eigenes Fenster, 960 × 600, Titel „PDF Links — {Projekt}".

- **Kopf** (`LINKS_HEADER_HEIGHT`): links die Zusammenfassung („20 Seiten ·
  2 PDFs") und klein darunter das Referenzformat; rechts die Knöpfe
  Aktualisieren, + PDF, + Leerseite, Entfernen, Widerrufen.
- **Tabelle**: Kopf in Klein und `text_weak`, Linie darunter in `border`;
  Zeilen mit `line`. Spalten Nr. · Datei · PDF-Seite · Breite · Höhe ·
  Anschnitt (`LINKS_COLUMNS`), Zahlen rechtsbündig und ohne Einheit — die
  steht im Kopf. Eine Leerseite ist ganz in `text_weak`, ein abweichendes
  Format in `warn`, eine fehlende Datei in `error`.
- **Rechte Spalte** (Häkchen „Vorschau"), `SIDE_COLUMN_WIDTH` breit, in
  `surface`: die markierte Seite (`THUMB_WIDTH`) und darunter ihre Eckdaten und
  die Meldung zur Zeile.
- **Fuß** (`LINKS_FOOTER_HEIGHT`): links „Vorschau", rechts „OK" gefüllt.

<p align="center"><img src="design/pdf-links-hell.png" width="600" alt="Fenster PDF Links, hell"></p>

## Einstellungen und Dialoge

- **Einstellungen**: eigenes Fenster, 900 × 620; oben die Reiter Allgemein,
  Formate, Export, Erweitert und ganz rechts Über, jeder in voller Breite.
  Die Zeilen folgen dem Muster der Seitenleiste: Abschnitte mit Kopflinie,
  Beschriftung links, Auswahlliste rechts (260 breit).
- **Dialoge** sind Modale mit fester Breite: Überschrift wie ein
  Abschnittstitel, Text, rechts unten der Hauptknopf gefüllt, „Abbrechen" mit
  Rand. Beim Beenden während eines Exports ist „Weiter exportieren" der
  Hauptknopf, damit die Eingabetaste nichts abbricht.
- **Menü „≡"** oben rechts in der Seitenleiste, neben dem `×`: Neu, Öffnen…,
  Benutzte Dokumente, Sichern, Sichern unter…, Druck-PDF exportieren…; der
  gewählte Eintrag eines Untermenüs gefüllt wie eine Auswahl.
- **„Über"** ohne ©; Links öffnen sich erst auf Klick im Browser.

## Bilder

Die Bildschirmfotos in [design/](design/) sind unter Linux (X11) mit
Skalierung 2 aufgenommen, mit `IMPOSEMATIC_THEME` und `IMPOSEMATIC_LANG` für
Farbe und Sprache:

| Bild | zeigt |
|---|---|
| `hauptfenster-hell.png`, `hauptfenster-dunkel.png` | Fadenheftung mit drei Signaturen |
| `hauptfenster-hell-gescrollt.png` | Seitenleiste bis zum Ende |
| `hauptfenster-hell-ohne-pdfium.png` | die Zeichnung, wenn PDFium fehlt |
| `leer-hell.png` | ohne PDF |
| `warnung-dunkel.png` | Papierformat zu klein, mit Tooltip |
| `mindestgroesse-hell.png` | 720 × 480 |
| `pdf-links-hell.png`, `pdf-links-dunkel.png` | „PDF Links" mit abweichendem Seitenformat |
| `statusleiste.png` | die Statusleiste in ihren Zuständen |
| `einstellungen-*.png` | die Reiter der Einstellungen |
| `ueber-hell.png` | der Reiter „Über" |

Ändert sich, was ein Bild zeigt, kommt ein neues Bild dazu oder an seine
Stelle.
