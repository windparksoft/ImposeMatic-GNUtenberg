# App-Icon „ImposeMatic GNUtenberg“

Papier, invertiert, mit „GNU“.

Abgeleitet vom Mac-Icon von ImposeMatic 2.1 (fünf Bögen in drei Ebenen), aber
mit eigener Farbgebung, damit man die Rust-Fassung nicht mit der Swift-Fassung
verwechselt. Das Mac-Icon selbst liegt nicht im Repo.

`vorschau.png`: macOS, Windows, Linux in 256 px, darunter die kleinen Größen,
oben rechts die Pixelfassungen dreifach; oben heller, unten dunkler Grund.

## Farben

Flach, ohne Verlauf und ohne Deckkraft; Werte aus dem dunklen Erscheinungsbild
(`docs/design.md`).

| Ebene | Farbe |
|---|---|
| Grund | `#141414` (Tinte) |
| Außen | `#2F2D2B` |
| Mitte | `#6F6B68` |
| Kern und „GNU“ | `#FDF9F8` (Papier) |

## Form je System

| System | Form | Dateien |
|---|---|---|
| Windows | Quadrat, Ecken rund 11 % (110 von 1024) | `windows/imposematic-gnutenberg.ico` (16, 24, 32, 48, 64, 128, 256), `windows/png/` |
| Linux | Quadrat, Ecken rund 5 % (56 von 1024) | `linux/hicolor/<n>x<n>/apps/imposematic-gnutenberg.png` (16 bis 512), `linux/hicolor/scalable/apps/imposematic-gnutenberg.svg` |
| macOS | Superellipse auf dem Apple-Raster (824 von 1024), Lichtrand, Glanz, Schatten | `macos/imposematic-gnutenberg.icns` (16 bis 1024, auch @2x), `macos/png/` |

Der Ordner `linux/hicolor` hat den Aufbau des freedesktop-Icon-Themas und kann so
nach `share/icons/hicolor` kopiert werden; Icon-Name in der `.desktop`-Datei:
`Icon=imposematic-gnutenberg`. Die macOS-Fassung steckt im App-Bundle.

## Kleine Größen und „GNU“

- 16, 24, 32 und 48 px (Windows, Linux) sind eigene Pixelfassungen auf ganzen
  Pixeln, keine verkleinerten Vektoren. Quellen: `quelle/<system>-<n>.svg`.
  48 px zeigt alle drei Ebenen, 32 und 24 px Kern und Mitte, 16 px den Kern mit
  einer Kuppe in der Mittenfarbe.
- „GNU“ steht ab 32 px (eigene Pixelschrift 3 × 5 bzw. 4 × 6). In 16 und 24 px
  fehlt es: Dort wäre es nicht lesbar und schnitte den mittleren Bogen an.
- macOS verkleinert die Vektorfassung (`quelle/macos.svg`), wie die Swift-Fassung.

## Quellen

`quelle/windows.svg`, `quelle/linux.svg` und `quelle/macos.svg` sind die
Vektorfassungen (1024 × 1024); alle PNG, `.ico` und `.icns` sind daraus bzw. aus
den Pixelquellen gerastert (Chromium, ohne Kantenglättung bei den Pixelfassungen).

## Im Programm

`src/icon.rs` bettet `windows/png/256.png` (Windows) bzw. die 256-px-Fassung
aus `linux/hicolor` (sonst) als Fenstericon ein, für alle Fenster und für
„Über ImposeMatic GNUtenberg“. Dazu setzt es die Kennung
`de.windparksoft.ImposeMaticGNUtenberg` (Wayland `app_id`, X11 `WM_CLASS`).
Unter Wayland zeigt die Shell das Icon der `.desktop`-Datei mit diesem Namen
(`packaging/linux`, `Icon=imposematic-gnutenberg`).

`windows/imposematic-gnutenberg.ico` steckt als Ressource in
`imposematic-gui.exe` (`build.rs`): Explorer, Verknüpfungen, Startmenü und der
Dateityp `.impo` zeigen es. Die Linux-Pakete installieren `linux/hicolor` nach
`share/icons/hicolor`; das MSI zeigt das `.ico` in der Liste der Programme.
`packaging/windows/dialog.bmp` und `banner.bmp` (Bilder des Installers) sind aus
`windows/png/128.png` und `48.png` zusammengesetzt.

`macos/imposematic-gnutenberg.icns` liegt im App-Bundle
(`packaging/macos`, `CFBundleIconFile`): Finder, Launchpad und „Öffnen mit“
zeigen es. Im Dock zeigt macOS das Bild, das eframe zur Laufzeit setzt; unter
macOS bettet `src/icon.rs` dafür `macos/png/256.png` ein (statt der Fassung für
Linux).
