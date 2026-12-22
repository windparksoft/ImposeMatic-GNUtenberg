# ImposeMatic GNUtenberg

<p align="center"><img src="crates/imposematic-gui/assets/icon/linux/hicolor/256x256/apps/imposematic-gnutenberg.png" width="128" alt="The icon of ImposeMatic GNUtenberg"></p>

ImposeMatic GNUtenberg imposes single-page PDFs onto press sheets for zines and
books: the pages are arranged so that after printing (duplex), folding and
stitching they come out in the right order. It is the version of the macOS
app ImposeMatic 2.1 written in Rust with egui: it runs on Windows, Linux and
macOS, comes without the App Store, and reads and writes the same project
files.

<p align="center"><b><a href="https://github.com/windparksoft/ImposeMatic-GNUtenberg/releases/latest">Download</a></b> for Windows, Linux and macOS · <a href="#install">which package</a></p>

![The main window: the sidebar with binding, signatures, paper and marks on the left, the sheet preview with the print PDF on the right](docs/screenshots/main.webp)

**Status:** development version. The engine and the command line do
everything the macOS app does in imposing and exporting. The window has every
setting of the sidebar, a sheet preview that shows the print PDF itself, the
PDF Links window, projects and the settings of the app.


## What it does

- **Bindings.** Zine and sewn binding (saddle stitch, 4 pages per sheet),
  cross fold (8 pages per sheet, folded twice) and perfect binding (single
  leaves, also front sides only).
- **Signatures.** One signature over everything, fixed signatures of varying
  sizes, or Auto-Split; missing pages are filled with blanks.
- **Multi-up.** N-up and cut & stack, with a fixed grid or as many copies as
  fit on the paper.
- **Print details.** Creep from the paper thickness, bleed from the PDF boxes,
  duplex on the long or the short edge, right binding, offset of front and
  back.
- **Paper sizes.** DIN A, DIN B, JIS B, US sizes and press sheets, or a custom
  size; the status bar names the smallest size the press sheet fits on.
- **Page list.** Pages from several PDFs, in any order, with ranges and blank
  pages, in the PDF Links window.
- **Export without redrawing.** Each source page goes into the print PDF
  unchanged; content, images, fonts and colour spaces pass through byte for
  byte. Output intent, PDF/X and layers are kept; colour values are never
  converted.
- **Marks in the right inks.** Crop and fold marks, the info line and page
  numbers stand only on the plates the sheet side uses.
- **Projects.** `.impo` files in the format of the macOS app, with the page
  list and every setting.
- **Command line.** Everything the window does, also for scripts.
- **And also.** Light and dark appearance, German, English and Japanese, set
  in Noto Sans.

<br>

<p align="center"><sub>cross fold</sub></p>

![The sheet preview of a cross fold: four pages each on front and back, the top row upside down, with the head gap between the rows](docs/screenshots/cross-fold.webp)

<br>

<p align="center"><sub>PDF Links</sub></p>

![PDF Links: the page list from two PDFs with file, page, size and bleed, and the preview of the selected page](docs/screenshots/pdf-links.webp)

<br>

<p align="center"><sub>dark appearance</sub></p>

![The main window in the dark appearance](docs/screenshots/main-dark.webp)

<br>

<p align="center"><sub>settings</sub></p>

<p align="center">
<img src="docs/screenshots/settings-paper-sizes.webp" width="49%" alt="Settings, Paper Sizes: the sizes for the size check in five groups">
<img src="docs/screenshots/settings-export.webp" width="49%" alt="Settings, Export: output profile, where the print PDF goes, its file name and what happens after the export">
</p>

## Limits

ImposeMatic GNUtenberg imposes pages; it does not prepare them for print. The
print PDF contains what the source PDFs contain, placed on the sheet.

- **No colour management.** Colour values are never converted: RGB stays RGB,
  and CMYK made for one printing condition stays as it is. The output profile
  only states which printing condition the colours were made for; a profile
  chosen in the settings applies only when none of the PDFs declares one.
- **No preflight.** Fonts that are not embedded, image resolution, total ink
  coverage, hairlines and overprint settings of the sources are not checked. A
  PDF/X conformance is carried over, not verified.
- **PDF/X only from PDF/X.** The print PDF carries a PDF/X conformance only
  when all sources carry the same one and the same printing condition. Other
  PDFs do not become PDF/X, and transparency is not flattened (PDF/X-4 does
  not become PDF/X-1a).
- **No trapping.** The trapping state of the sources is passed on as it is.
- **The page boxes decide the size.** The trim size comes from the TrimBox. A
  PDF without one is taken at its CropBox or MediaBox, so a bleed inside that
  box becomes part of the trim size. Pages of another size are scaled to fit,
  and pages with less bleed than the sheet leave paper white at the edge; the
  PDF Links window warns about both, the export still runs.
- **Creep only when asked for.** The paper thickness for creep is 0 mm until
  it is set.
- **Annotations as on paper.** Form fields, stamps and comments marked for
  printing appear on the sheet; comments without the print flag and hidden
  annotations do not.
- **Marks.** Crop, fold and signature marks, an info line and page numbers; no
  colour bars or registration targets.
- **Preview.** The preview shows the print PDF on screen in RGB; it simulates
  neither the printing condition nor overprint.
- **Sheet size.** Many PDF viewers and RIPs stop at 5080 mm (200 in) per side;
  larger custom sizes are only refused above 10 m.

## Privacy

ImposeMatic GNUtenberg works entirely on your own computer and does not go
online by itself. There are no statistics, no crash reports, no ads and no account.

- **PDFs and projects** are only read and written where you open, save or
  export them.
- **Settings and recent projects** are kept in the configuration folder (see
  the [manual](docs/manual.md#files-and-folders)).
- **Links** such as www.windparkbooks.de open only on a click, in the browser.
- **New version:** only a click on “Check” in the “About” tab of the settings
  asks GitHub for the latest release (with the system's `curl`). It sends only
  `ImposeMatic-GNUtenberg/<version>`, nothing else.

## Install

The packages are attached to every release, with `SHA256SUMS`.

| System | Package | |
|---|---|---|
| Windows | `imposematic-gnutenberg-<version>-windows-x86_64.msi` | installs for all users, with Start menu entry, the file type `.impo`, “Open with” for PDFs and `imposematic` in the `PATH` |
| Windows | `…-windows-x86_64.zip` | unpack and start `imposematic-gui.exe` |
| Linux | `ImposeMatic_GNUtenberg-<version>-x86_64.AppImage` | make it executable (`chmod +x`) and start it |
| Linux | `imposematic-gnutenberg-<version>-linux-x86_64.tar.gz` | unpack, then `./install.sh` (to `~/.local`, without root) or `sudo ./install.sh --prefix /usr/local`; `install.sh --uninstall` removes it |
| macOS | `imposematic-gnutenberg-<version>-macos-universal.dmg` | drag “ImposeMatic GNUtenberg” to Applications; macOS 11 or later, Apple Silicon and Intel |

- The Linux packages run on x86_64 with glibc 2.35 or later (Ubuntu 22.04,
  Debian 12, Fedora 36 and later).
- The macOS package from the CI is signed ad hoc only and not notarised: on
  the first start, choose “Open Anyway” under System Settings › Privacy &
  Security (up to macOS 14 also: right-click the app › Open). The command line
  is inside the bundle:
  `ln -s "/Applications/ImposeMatic GNUtenberg.app/Contents/MacOS/imposematic" /usr/local/bin/imposematic`.
- If the macOS app ImposeMatic 2.1 is installed, it stays the default for
  `.impo`; both read the same projects.

Every package brings PDFium for the preview along. How the packages are built
and signed: [packaging/README.md](packaging/README.md).

## Build

You need Rust (stable, 1.95 or later), most easily through
[rustup](https://rustup.rs).

```bash
cargo build --release
```

The programs are then in `target/release/`: `imposematic` (command line) and
`imposematic-gui` (window). On Linux the window needs OpenGL and the X11 or
Wayland libraries (`libxkbcommon-x11`, `libGL`, `libEGL`) at runtime; building
needs no system packages. On macOS, files from the Finder and the Dock icon
come only with the app bundle (`packaging/macos/package.sh --native`).

For the preview, the window loads PDFium at runtime, from
[pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), version
`chromium/8125`; without it, the preview shows the arrangement of the pages
only. Where it is looked for, and how to run the tests: see the
[manual](docs/manual.md#building-and-checking).

## Command line

```bash
imposematic zine.pdf --single                               # one signature, saddle stitch
imposematic book.pdf --auto 12 --thickness 0.1              # Auto-Split, with creep
imposematic zine.pdf --single --cross-fold --signature-marks
imposematic book.pdf --binding perfect --paper SRA3 --nup auto
imposematic cover.pdf:1-2 inside.pdf leer cover.pdf:3-4 --single
imposematic Festschrift.impo                                # a project
```

The print PDF is called `<name>_imposed.pdf` and lies next to the first file;
`-o` names another. `imposematic --help` lists every option, the
[manual](docs/manual.md#the-command-line) explains them.

## More

- The [manual](docs/manual.md) covers the window, the imposition schemes, the
  print PDF, the command line and the tests.
- The [design](docs/design.md) (in German) says how the window looks and
  behaves, for anyone adding to it.
- The [changes](CHANGELOG.md), one summary per release.

## Licence

ImposeMatic GNUtenberg is free software: you can pass it on and change it
under the terms of the [GNU General Public License](LICENSE), version 3 or (at
your choice) any later version. It comes with no warranty.

All dependencies are under GPL-compatible licences; `cargo deny check` checks
this against [deny.toml](deny.toml). The typefaces Noto Sans and Noto Sans JP
are under the SIL Open Font License 1.1 (see
[crates/imposematic-fonts](crates/imposematic-fonts/README.md)).

## Support

If you get something out of ImposeMatic GNUtenberg and want to give back,
there are a few ways:

- donate to [The Internet Archive](https://archive.org/donate), [Wikipedia](https://donate.wikimedia.org/), [egui](https://github.com/sponsors/emilk) or the [Rust Foundation](https://rustfoundation.org/support-us/)
- support independent artists on [Bandcamp](https://bandcamp.com/) or buy directly from them
- have a look at the catalogue of my small independent publishing house and pick up a book at **[windparkbooks.de](https://www.windparkbooks.de/)**
- buy us a coffee at [buymeacoffee.com/windparkbooks](https://buymeacoffee.com/windparkbooks)

Found a bug, have an idea or a wish? Open an issue or send a pull request.

