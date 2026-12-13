# Changes

What changed from one release to the next, newest first. A test checks that
the topmost version is the one being built.

A line starting with `## ` is a version; one starting with `- ` is a change.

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
