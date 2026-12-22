# Changes

What changed from one release to the next, newest first. A test checks that
the topmost version is the one being built.

A line starting with `## ` is a version; one starting with `- ` is a change.

## 0.1.7

- **Export**: the print PDF takes its place only when it is complete. If an
  export fails, on a full disk for example, the file that was there before
  stays as it was; until now it was replaced by an incomplete PDF.
- **Quitting during an export**: the app asks first ("Continue Exporting" or
  "Quit Anyway"). A cancelled export leaves no incomplete PDF behind.
- **Signatures**: they fit the fold scheme again after the binding is
  changed, also when they were edited by hand; until now the export could stay
  blocked. A newly loaded PDF is always split into signatures afresh.
- **Number fields**: an endless row of digits, from a stuck key for example, no
  longer crashes the app. Measurements go up to 10 m, a signature up to 9600
  pages, a grid up to 50 × 50; the command line and project files have the
  same limits.
- **Speed**: the inks of the pages are read on several processor cores at once,
  so complex drawings appear faster in the preview, and their print PDF is
  written faster. The export needs less memory.
- **Inks**: a form without resources of its own counts with the colours of the
  page it stands on; until now those of the first page applied everywhere.

## 0.1.6

<p align="center"><img src="https://raw.githubusercontent.com/windparksoft/ImposeMatic-GNUtenberg/main/docs/release/placeholder.png" width="280" alt="a grey placeholder"></p>

The first public release of ImposeMatic GNUtenberg, the version of the macOS
app ImposeMatic 2.1 written in Rust, for Windows, Linux and macOS and without
the App Store.

- **Bindings**: zine and sewn binding, cross fold and perfect binding;
  signatures, Auto-Split, N-up and cut & stack.
- **Print PDF**: source pages go in unchanged, without redrawing; output
  intent, PDF/X, layers and printed annotations are kept, colour values are
  never converted. Marks stand only on the plates the sheet side uses.
- **Window**: the sidebar with every setting, a sheet preview of the print
  PDF itself, the "PDF Links" window, projects and the settings of the app;
  light and dark, German, English and Japanese.
- **Projects**: `.impo` files in the format of the macOS app.
- **Command line**: `imposematic` does everything the window does.
- **Packages**: MSI for Windows, AppImage and `.tar.gz` for Linux, `.dmg`
  for macOS.
