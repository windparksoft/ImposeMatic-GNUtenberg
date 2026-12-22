# ImposeMatic GNUtenberg — Manual

This manual covers the window, the command line, the imposition schemes and
what the print PDF contains. For a first look, see the [README](../README.md).

- [The window](#the-window)
  - [Opening PDFs](#opening-pdfs)
  - [The sidebar](#the-sidebar)
  - [The sheet preview](#the-sheet-preview)
  - [PDF Links](#pdf-links)
  - [Projects](#projects)
  - [Settings](#settings)
- [Imposition schemes](#imposition-schemes)
- [The print PDF](#the-print-pdf)
- [The command line](#the-command-line)
- [Files and folders](#files-and-folders)
- [Building and checking](#building-and-checking)

## The window

![The main window: sidebar on the left, the sheet preview on the right, the status bar below](screenshots/main.webp)

### Opening PDFs

`imposematic-gui` opens PDFs

- through the file dialog (“or choose a file”, Ctrl+O, on macOS ⌘O),
- by dragging them into the window,
- as arguments when it starts,
- on macOS also from the Finder: double-click, “Open With”, or dropped on the
  Dock icon.

### The sidebar

The sidebar holds every setting of the job, grouped into sections:

| Section | What it sets |
|---|---|
| **Binding & Fold** | Zine, sewn binding or perfect binding; single fold or cross fold |
| **Signatures** | the size of each signature, reordered by dragging the handle `≡`, added, removed, or set by Auto-Split |
| **Paper size** | automatic, a named size from the settings, or a custom size |
| **Bleed** | automatic from the PDF boxes, off, or manual in mm |
| **Paper thickness** | for creep, in mm |
| **Marks** | crop marks, fold marks, their offset and length; cross fold: head gap, fold cross and collating mark |
| **Experimental** (collapsed) | duplex flip, right binding, offset of front and back |

Warnings — blank pages added, signatures of very different sizes, content
larger than the paper — stand below the section they belong to. The status bar
shows the number of sheets and the size of the press sheet; **Export Print PDF**
writes the print PDF in the background. The file takes its place only when it is
complete: if the export fails, on a full disk for example, or is cancelled, a
file that was there before stays as it was. Quitting during an export asks first.

Numbers are typed in the way of the window's language (`0,1` in German,
`0.1` in English and Japanese); the project file always stores them the same
way, so a project reads alike in every language. Measurements go up to 10 m, a
signature up to 9600 pages, a grid up to 50 × 50.

### The sheet preview

The **Sheet Preview** shows the print PDF itself. With every change, a
background thread imposes the job in memory with the same settings as the
export, and PDFium rasterises the sheet sides that are in view. Above each side
stands its caption in the words of the printed info line, for example
“Press sheet 3 of 5 · Front · Signature 2 · Sheet I of II”.

- **Paging:** by signature; with perfect binding and multi-up by press sheet.
  Arrows at the top right, or Page Up / Page Down.
- **Zoom:** 50 to 400 %, with the buttons, Ctrl + and Ctrl −, Ctrl + mouse
  wheel or a two-finger gesture. Ctrl 0 or a double-click on the percentage
  resets it. At 100 %, 308 mm are 360 screen points wide.
- **Without PDFium**, and until a side has been rasterised, the preview draws
  the sheet at the same scale: page fields with their numbers or “blank”, the
  spine and the marks in their real places.

![The preview of a cross fold: the top row upside down, the head gap between the rows](screenshots/cross-fold.webp)

### PDF Links

The **PDF Links** window (the row “PDF Links” in the sidebar, or Ctrl+L)
arranges the page list from one or more PDFs. Its columns are No., File, PDF
page, Width, Height and Bleed.

- Drag rows to reorder them; drag PDFs from the file manager to any place in
  the list.
- Insert a blank page, duplicate rows (context menu), remove them; undo and
  redo with Ctrl+Z and Ctrl+Shift+Z.
- Page sizes that differ from the rest stand in the warning colour; a missing
  bleed is named in the row's message.
- Files changed on disk (modification time, size, if in doubt SHA-256) are
  reported. **Update** reads them again without changing the order,
  **Relink…** points the rows of one file to another, **Show in Folder** opens
  the file manager.
- The **Preview** checkbox on the right shows the selected page with its
  bleed.

The preview, the status bar and the export of the main window follow the list.

![PDF Links: the page list from two PDFs, with the preview of the selected page](screenshots/pdf-links.webp)

### Projects

A project (`.impo`) holds the page list and every setting, in the format of the
macOS app ImposeMatic 2.1; both read the same projects. The PDFs stay linked:
they are looked for relative to the project first, then at their old place.
Opening a project reads no PDF until it is needed.

### Settings

The **Settings** (menu “≡” › Settings… or Ctrl+,) belong to the app, not to the
project.

| Tab | What it holds |
|---|---|
| **General** | appearance (System · Light · Dark) and language (System · Deutsch · English · 日本語), both apply at once; the defaults for new projects (“Use Current” · “Reset”) |
| **Paper Sizes** | the paper sizes for the size check, in five groups, plus sizes of your own |
| **Export** | output profile and “Ask before export”; where the print PDF goes (next to the project, in a subfolder, in a fixed folder); its file name, by default like `2026-10-08_14-32_Festschrift_imposed.pdf`; after the export, show the folder or open the PDF |
| **Advanced** | where new projects are saved |
| **About** | version, licence, and “Check” for a newer version |

With the paper sizes chosen under **Paper Sizes**, the status bar names the
smallest one the press sheet fits on (“< A3”), or warns when it fits on none,
and **Paper size** in the sidebar offers them.

<p align="center">
<img src="screenshots/settings-general.webp" width="49%" alt="Settings, General: appearance, language and the defaults for new projects">
<img src="screenshots/settings-paper-sizes.webp" width="49%" alt="Settings, Paper Sizes: the sizes for the size check in five groups">
</p>

![Settings, Export: output profile, where the print PDF goes, its file name and what happens after the export](screenshots/settings-export.webp)

`IMPOSEMATIC_THEME=light|dark` and `IMPOSEMATIC_LANG=de|en|ja` take precedence
over the settings at start, for example for screenshots. How the window looks
and why is written down in [design.md](design.md) (in German).

## Imposition schemes

**Saddle stitch (single fold):** 4 pages per sheet. For a signature of S pages
and sheet j (0 = outermost), the front carries `S−2j` on the left and `2j+1` on
the right, the back `2j+2` on the left and `S−2j−1` on the right. For S = 8:
`(8,1) (2,7) (6,3) (4,5)`.

**Zine or sewn binding:** one signature over everything (`--single`), fixed
signatures of varying sizes (`--signatures 16,16,8`) or Auto-Split
(`--auto 12`); missing pages are filled with blanks.

**Cross fold:** 8 pages per sheet, folded twice: first across at the head,
then lengthwise at the spine. The outer sheet forms the bottom row, the inner
one the top row, with front and back swapped and turned by 180°:

```
Front               Back
┌─────┬─────┐       ┌─────┬─────┐
│ 5 ↕ │ 4 ↕ │       │ 3 ↕ │ 6 ↕ │   ↕ = upside down
├─────┼─────┤       ├─────┼─────┤   ① fold across (head)
│  8  │  1  │       │  2  │  7  │   ② fold lengthwise (spine)
└─────┴─────┘       └─────┴─────┘
```

With it come the head gap, crop marks in the head gap, the fold cross and the
collating mark.

**Perfect binding:** single leaves, also front sides only.

**Multi-up:** N-up (repetition) and cut & stack, with a fixed grid or as many
copies as fit on the paper size.

Also: **creep** from the paper thickness, **bleed** automatic from the PDF
boxes, off or manual, **duplex** on the long or the short edge, **right
binding** (reading from right to left), an **offset** of front and back.

**Paper sizes:** DIN A, DIN B, JIS B, US sizes and press sheet sizes, plus a
custom size.

## The print PDF

- **No redrawing.** Each source page goes into the print PDF unchanged as a
  form XObject. Content streams, images, fonts and colour spaces pass through
  byte for byte; the output intent of the first file is carried over.
- **Output profile.** Colour values are never converted: an output profile
  only states which printing condition the colours were made for. A profile
  chosen in the settings or with `--output-profile` applies only when none of
  the sources declares an output intent of its own; otherwise the print PDF
  takes the one of the first file. It is written as “Custom”, with the
  profile’s name as the description.
- **Marks in the inks of the sheet side.** A scan of the page content finds
  the separations in use (black, CMYK channels, spot colours). Crop and fold
  marks, the info line and the page numbers stand on these plates only; when in
  doubt (RGB, Lab, anything unreadable) in registration colour. The info line
  ends with the separations.
- **Embedded type** for every text on the sheet: Noto Sans and Noto Sans JP as
  a subset, searchable through ToUnicode.
- **PDF/X:** when all sources carry the same conformance (PDF/X-1a, -3, -4 …)
  and the same printing condition, the print PDF takes it into /Info and XMP,
  with /Trapped and the TrimBox. Printing conditions count as the same when
  their registered identifier matches (FOGRA39, GRACoL2013 …), otherwise when
  the embedded profile does. When the sources declare different ones, the PDF
  Links window and the summary warn, and the print PDF carries no PDF/X
  conformance.
- **Layers** (optional content) of the sources are kept, with their
  visibility; the layer configuration is named after the document, as PDF/X-4
  requires.
- **Annotations.** Annotations marked for printing (form fields, stamps,
  comments) appear on the sheet with their appearance, stretched to their
  rectangle and on their layer, as a printer would show them; the ink scan
  counts their colours. Annotations without the print flag, hidden ones and
  ones without an appearance stay out.
- **PDF version:** the highest of the sources, at least 1.4 (1.3 for
  PDF/X-1a:2001 and PDF/X-3:2002). An output profile of ICC version 4 raises
  it to the version that can carry it (v4.0: 1.5, v4.1: 1.6, from v4.2: 1.7).
- **Texts** on the sheet in German, English or Japanese.

## The command line

```bash
imposematic book.pdf --signatures 16,16,8 --thickness 0.1
imposematic book.pdf --auto 12                      # Auto-Split into signatures of 12
imposematic zine.pdf --single --duplex short-edge --bleed 3 --no-marks
imposematic book.pdf --auto 8 --info-line --page-numbers --info-offset 5
imposematic zine.pdf --single --mark-offset 4      # marks 4 mm from the page edge
imposematic booklet.pdf --single --rtl             # right binding
imposematic book.pdf --auto 8 --nup 2x2 --nup-mode stack   # cut & stack 2 × 2
imposematic zine.pdf --single --nup 2x1 --gutter 8         # N-up, gutter 8 mm
imposematic book.pdf --binding perfect --nup 3x2 --nup-mode stack
imposematic zine.pdf --single --cross-fold                  # cross fold, 8 pages per sheet
imposematic zine.pdf --single --cross-fold --head-gap 6 --signature-marks
imposematic book.pdf --auto 8 --cross-fold --signature-marks --signature-mark-opacity 40
imposematic zine.pdf --single --paper A3                    # paper size A3, content centred
imposematic zine.pdf --single --paper 320x450 --mark-length 6
imposematic book.pdf --binding perfect --paper SRA3 --nup auto
imposematic zine.pdf --single --back-offset 0.5,-1          # offset of the back in mm
imposematic zine.pdf --single --output-profile none         # no output intent
imposematic zine.pdf --single --output-profile profile.icc
imposematic --list-profiles                                 # installed CMYK profiles
imposematic zine.pdf --single --output-profile "ISO Coated v2 (ECI)"
```

Without `-o`, the print PDF is called `<name>_imposed.pdf` and lies next to
the first file. `imposematic --help` lists every option. Messages and the
printed texts are in German; `--lang en` or `--lang ja` switches both.

### Page lists

Several inputs make a page list in the order given: whole files, page ranges
(`file.pdf:3-10`, descending `10-3`, open `5-`) and blank pages (`leer`).

```bash
imposematic cover.pdf:1-2 inside.pdf leer cover.pdf:3-4 --single
```

### Projects

A project file (`.impo`, also from the macOS app) brings its page list and
settings. It stands alone; besides it only `-o`, `--output-profile` and
`--lang` apply. The print PDF is then called `<project>_imposed.pdf` and lies
next to the project; the summary names the PDFs changed since the project was
saved.

```bash
imposematic Festschrift.impo
imposematic Festschrift.impo -o print.pdf --output-profile none
```

### Output profiles

`--output-profile` takes `first` (the default: the output intent of the first
PDF), `none`, an ICC file, or the name of an installed CMYK output profile. An
ICC file or a name applies only when none of the PDFs declares an output intent
of its own.
`--list-profiles` shows those with name and file. They are looked for, with
subfolders, on Windows in `%SystemRoot%\System32\spool\drivers\color`, on Linux
in `/usr/share/color/icc`, `/usr/local/share/color/icc`, `~/.local/share/icc`
and `~/.color/icc`; the environment variable `IMPOSEMATIC_PROFILE_DIRS` (a path
list) replaces these folders. When the sources declare different printing
conditions, the summary points it out (except with `none`).

### A test document

A PDF with numbered pages to try things on:

```bash
cargo run -p imposematic-core --example sample -- test.pdf 16 3   # 16 pages, 3 mm bleed
```

## Files and folders

| What | Where |
|---|---|
| Settings and recent projects (`settings.json`, `recent-projects.json`) | `IMPOSEMATIC_CONFIG_DIR` if set; otherwise Windows `%APPDATA%\ImposeMatic`, Linux `~/.config/imposematic`, macOS `~/Library/Application Support/ImposeMatic` |
| PDFium for the preview (`libpdfium.so`, `pdfium.dll`, `libpdfium.dylib`) | the folder in `PDFIUM_DYNAMIC_LIB_PATH`, next to the program, `../Frameworks` (app bundle), `../lib` next to the program, then the system libraries |

PDFium comes from [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries),
version `chromium/8125`; the packages bring it along.

## Building and checking

### Crates

| Crate | Contents |
|---|---|
| `crates/imposematic-core` | the engine without a window: layout maths, sheet geometry, paper sizes, page list, texts, reading and writing PDF (`lopdf`), the ink scan, embedded type (`subsetter`, `skrifa`), PDF/X and layers, installed output profiles, project files (`serde_json`, `sha2`) |
| `crates/imposematic-fonts` | the typefaces Noto Sans and Noto Sans JP (SIL OFL 1.1) |
| `crates/imposematic-cli` | the command line `imposematic` |
| `crates/imposematic-gui` | the window `imposematic-gui` (egui/eframe), the preview with PDFium (`pdfium-render`), the icon (`assets/icon`) |
| `crates/imposematic-macos` | macOS only: files from the Finder (Apple Events), ⌘Q with a question, the system language (`objc2`); the only crate with `unsafe` |

`packaging/` holds the packages for Windows (WiX), Linux (`.desktop`, file
type, AppStream, `install.sh`, AppImage) and macOS (app bundle, `.dmg`,
`sign.sh` for signing on your own Mac); see
[packaging/README.md](../packaging/README.md) (in German).

### Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

The pixel tests (`crates/imposematic-core/tests/render.rs`) and the preview
test (`crates/imposematic-gui/src/preview.rs`) rasterise print PDFs with
PDFium. They need the PDFium library; its folder goes into
`PDFIUM_DYNAMIC_LIB_PATH`. Without PDFium they are skipped; with
`IMPOSEMATIC_REQUIRE_PDFIUM=1` they fail instead.

```bash
PDFIUM_DYNAMIC_LIB_PATH=/path/to/pdfium/lib IMPOSEMATIC_REQUIRE_PDFIUM=1 cargo test --workspace
```

What the tests cover:

- **The self-tests of the macOS app:** the saddle stitch tables, cross fold
  (`test_cross_layout`, `test_cross_duplex_pairing`, `test_cross_nested_zine`),
  signatures, Auto-Split, perfect binding, multi-up, sheet geometry, paper
  sizes, the reference format of the page list, captions, languages and the
  project file (`test_project_file`, `test_project_paths`).
- **Export:** generated test PDFs are imposed, and the print PDF is checked at
  object level: which page lies where, whether it stands on its head, creep,
  bleed, marks in the head gap, the collating mark, unchanged content streams,
  the output intent, the colours of the marks, the embedded type, PDF/X and
  layers. The pixel tests match the render tests of the macOS app
  (`test_cross_pdf`, `test_real_bleed`, `test_grid_pdf`).
- **Project files** in the format of the macOS app lie as fixtures in
  `crates/imposematic-core/tests/fixtures`; they are read, written back word for
  word and imposed.
- **Command line:** the built program is run (also with a project file), and
  page count and sheet size are checked; on Linux and macOS also that a full disk
  leaves the previous print PDF alone.
- **Window:** status line (with the size check), settings, zoom, paging and
  waiting for input to settle; PDF Links (reordering, undo, file state, update,
  relink, notes) on generated test PDFs; the main window without a screen
  (`app/tests.rs`: quitting during an export, loading, endless digits in a
  field); every text of the window in all three
  languages (`texts::tests::every_text_in_three_languages`); the preview test
  lets the background thread impose and rasterise a test PDF.

### Continuous integration

GitHub Actions run all of this on Ubuntu, Windows and macOS, with PDFium for
the pixel tests, then build the packages and try them:

- the MSI is installed (files, Start menu, file type `.impo`, `PATH`, version
  details of the `.exe`), the installed command line imposes a test PDF, then
  it is removed again;
- the `.tar.gz` is installed with `install.sh`, used and removed; the AppImage
  is unpacked and used; `.desktop` and AppStream file are validated;
- the `.dmg` is mounted (signature, both architectures, version, files in the
  bundle), its command line is used, the app is copied to `~/Applications`, a
  project is opened with `open -a` (as from the Finder) and the app is closed
  with the Apple Event “Quit”.

`release.yml` builds the packages after every push to `main` with the scripts
in `packaging/` and attaches them with `SHA256SUMS` to the release
`v<version>` (`version` in `Cargo.toml`); if it does not exist yet, it is
created with that version's section of `CHANGELOG.md` as its text. With “Run
workflow”, `ci.yml` and `release.yml` also build other branches, then only as
artifacts of the run.
