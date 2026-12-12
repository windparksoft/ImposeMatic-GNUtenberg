# Pakete

Aus den Release-Builds (`cargo build --release --locked -p imposematic-cli -p
imposematic-gui`) entstehen hier die Pakete von ImposeMatic GNUtenberg, jeweils
mit PDFium (`chromium/8125`, aus
[pdfium-binaries](https://github.com/bblanchon/pdfium-binaries)) samt dessen
Lizenzen. Die CI baut sie bei jedem Lauf, installiert sie probehalber und legt
sie als Artefakte ab; `.github/workflows/release.yml` hängt sie nach jedem Push
auf `main` mit `SHA256SUMS` an die GitHub-Release `v<Version>`.

| Paket | Inhalt |
|---|---|
| `imposematic-gnutenberg-<V>-windows-x86_64.msi` | Installer für Windows (alle Benutzer) |
| `imposematic-gnutenberg-<V>-windows-x86_64.zip` | dieselben Programme ohne Installation |
| `ImposeMatic_GNUtenberg-<V>-x86_64.AppImage` | Linux, eine Datei, ohne Installation |
| `imposematic-gnutenberg-<V>-linux-x86_64.tar.gz` | Linux, mit `install.sh` |
| `imposematic-gnutenberg-<V>-macos-universal.dmg` | macOS ab 11, Apple Silicon und Intel; App zum Hineinziehen nach „Programme“ |

Kennung der App (Wayland `app_id`, X11 `WM_CLASS`, `.desktop`, AppStream):
`de.windparksoft.ImposeMaticGNUtenberg` (`src/icon.rs`, `APP_ID`). Das Icon
heißt im hicolor-Thema `imposematic-gnutenberg`. Dateityp der Projektdateien:
`application/x-imposematic-project` (`*.impo`, JSON), unter Windows die ProgId
`ImposeMatic.Project`, unter macOS der Typ `de.windparksoft.imposematic.project`
der Swift-Fassung.

## Windows (`windows/`)

`package.sh` (Git Bash) baut MSI und `.zip`; dazu das WiX Toolset 5:

```bash
dotnet tool install --global wix --version 5.0.2
wix extension add -g WixToolset.UI.wixext/5.0.2
PDFIUM_DYNAMIC_LIB_PATH=…/pdfium/bin packaging/windows/package.sh
```

Das MSI (`imposematic-gnutenberg.wxs`) installiert für alle Benutzer nach
`C:\Program Files\ImposeMatic GNUtenberg`:

- `imposematic-gui.exe` mit `pdfium.dll` daneben, Startmenü-Eintrag
  „ImposeMatic GNUtenberg“;
- `bin\imposematic.exe`, der Ordner `bin` kommt in den `PATH` des Systems (dort
  liegt nur die Kommandozeile, nicht PDFium);
- `.impo` gehört ImposeMatic GNUtenberg (Icon der App, Doppelklick öffnet das
  Projekt); PDFs bekommen nur einen Eintrag unter „Öffnen mit“, der Standard
  für PDFs bleibt, wie er ist;
- `LICENSE.txt`, `README.md`, `pdfium-licenses\`.

Der Installer zeigt die GPL (`License.rtf`, beim Bauen aus `LICENSE` erzeugt),
installiert und ist fertig; Texte auf Deutsch (`-culture de-DE`). Bilder:
`dialog.bmp` (493 × 312) und `banner.bmp` (493 × 58), aus den PNG des Icons.
Eine neue Version ersetzt die alte (fester `UpgradeCode`); entfernt wird über
Einstellungen › Apps. Windows Installer kennt nur Zahlen als Version: Aus
`0.2.0-beta.1` wird im MSI `0.2.0`.

Das Icon steckt zusätzlich als Ressource in `imposematic-gui.exe`, mit
Versionsangaben (`crates/imposematic-gui/build.rs`, Crate `winresource`).

**Signieren** (optional, nur in `release.yml`): Stehen in den Secrets des Repos
`WINDOWS_CERTIFICATE` (PFX-Datei, Base64) und `WINDOWS_CERTIFICATE_PASSWORD`,
signiert `package.sh` beide `.exe` und das MSI mit `signtool` (SHA-256,
Zeitstempel). Ohne Zertifikat bleibt alles unsigniert; Windows SmartScreen warnt
dann beim ersten Start.

## Linux (`linux/`)

`package.sh` baut `.tar.gz` und AppImage; für das AppImage nennt `LINUXDEPLOY`
das Programm [linuxdeploy](https://github.com/linuxdeploy/linuxdeploy) (die CI
lädt `1-alpha-20251107-1` mit Prüfsumme):

```bash
PDFIUM_DYNAMIC_LIB_PATH=…/pdfium/lib LINUXDEPLOY=…/linuxdeploy-x86_64.AppImage \
  packaging/linux/package.sh
packaging/linux/package.sh --no-appimage --without-pdfium   # nur zum Ausprobieren
```

Beide haben denselben Aufbau (im AppImage unter `usr/`):

```
bin/imposematic, bin/imposematic-gui
lib/imposematic-gnutenberg/libpdfium.so      (außerhalb des Suchpfads des Systems)
share/applications/de.windparksoft.ImposeMaticGNUtenberg.desktop
share/metainfo/de.windparksoft.ImposeMaticGNUtenberg.metainfo.xml
share/mime/packages/de.windparksoft.ImposeMaticGNUtenberg.xml
share/icons/hicolor/<n>x<n>/apps/imposematic-gnutenberg.png, scalable/…svg
share/doc/imposematic-gnutenberg/   (LICENSE, README, Lizenzen von PDFium und Schriften)
```

Das `.tar.gz` installiert sich mit `./install.sh` nach `~/.local` (ohne Root) oder
mit `sudo ./install.sh --prefix /usr/local` für alle; danach stehen
ImposeMatic GNUtenberg im Anwendungsmenü und `.impo` als Dateityp bereit.
`install.sh --uninstall` (auch die Kopie unter
`<Präfix>/lib/imposematic-gnutenberg/`) entfernt genau die installierten Dateien.

Das AppImage läuft ohne Installation (`chmod +x`, starten). Es braucht wie alle
AppImages FUSE; ohne FUSE startet es mit `--appimage-extract-and-run`. Gebaut
wird es unter Ubuntu 22.04 und läuft damit auf Systemen mit glibc ab 2.35.

`desktop-file-validate` und `appstreamcli validate` prüfen die Dateien in der
CI; der Test `icon::tests::linux_paket_passt_zum_programm` prüft, dass Kennung,
Icon, Dateityp und Version zum Programm passen. **Neue Version:** `version` in
`Cargo.toml` und ein `<release>` oben in `<releases>` der `.metainfo.xml`
(sonst schlagen Test und Release-Workflow fehl).

## macOS (`macos/`)

`package.sh` baut unter macOS das `.dmg`, aus Release-Builds für beide
Architekturen (die CI: `macos-latest`) und dem universellen PDFium
(`pdfium-mac-univ.tgz`):

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release --locked -p imposematic-cli -p imposematic-gui --target aarch64-apple-darwin
cargo build --release --locked -p imposematic-cli -p imposematic-gui --target x86_64-apple-darwin
PDFIUM_DYNAMIC_LIB_PATH=…/pdfium/lib packaging/macos/package.sh
packaging/macos/package.sh --native --without-pdfium   # nur zum Ausprobieren
```

Im `.dmg` liegen „ImposeMatic GNUtenberg.app“ und ein Verweis auf `/Applications`.
Das Bundle:

```
Contents/Info.plist, PkgInfo
Contents/MacOS/ImposeMatic GNUtenberg     Oberfläche (imposematic-gui; der Name
                                          steht im App-Menü)
Contents/MacOS/imposematic                Kommandozeile
Contents/Frameworks/libpdfium.dylib       (die Vorschau sucht ../Frameworks)
Contents/Resources/imposematic-gnutenberg.icns
Contents/Resources/{de,en,ja}.lproj/InfoPlist.strings
Contents/Resources/LICENSE, README.md, fonts/README.md, pdfium-licenses/
```

`Info.plist`: Kennung `de.windparksoft.ImposeMaticGNUtenberg` (die Swift-Fassung:
`de.windparksoft.imposematic`), ab macOS 11, Kategorie Grafik & Design. `.impo`
ist der Typ `de.windparksoft.imposematic.project` der Swift-Fassung; sie führt ihn
(`UTExportedTypeDeclarations`, Owner), diese Fassung importiert ihn mit derselben
Kennung (`UTImportedTypeDeclarations`, Rang Default). Sind beide installiert,
öffnet ein Doppelklick die Swift-Fassung, GNUtenberg steht unter „Öffnen mit“.
PDFs nur als Alternative („Öffnen mit“). Der Name des Dateityps steht deutsch in
`Info.plist` und übersetzt in `*.lproj/InfoPlist.strings`, wie in der
Swift-Fassung. Die Version ohne Vorabkennung: Aus `0.2.0-beta.1` wird
`0.2.0`. Der Test `icon::tests::macos_paket_passt_zum_programm` prüft Kennung,
Programmname, Icon, Dateityp und Übersetzungen gegen das Programm.

Dateien aus dem Finder, ⌘Q und „Beenden“ im Dock kommen als Apple Events an,
die eframe/winit nicht weiterreichen; das übernimmt `crates/imposematic-macos`.

**Signatur:** `package.sh` signiert nur ad hoc (`codesign --sign -`). Das
verlangt macOS auf Apple Silicon, um Programme überhaupt zu starten; Gatekeeper
genügt es nicht. Zertifikate und Zugangsdaten gibt es weder im Repo noch in der
CI. Signiert und notarisiert wird auf dem eigenen Mac mit `sign.sh`, alles aus
dem Schlüsselbund:

```bash
# einmal: Zertifikat „Developer ID Application“ im Schlüsselbund, dazu
xcrun notarytool store-credentials ImposeMatic --apple-id <Apple-ID> --team-id <TEAMID>
# je Version, mit dem .dmg aus der Release (oder aus package.sh):
packaging/macos/sign.sh imposematic-gnutenberg-<V>-macos-universal.dmg --notary-profile ImposeMatic
```

`sign.sh` packt die App aus, signiert PDFium, die Kommandozeile und die App mit
Hardened Runtime und Zeitstempel, baut und signiert das `.dmg` neu, lässt es
notarisieren, heftet das Ticket an und fragt Gatekeeper (`spctl`). Das Ergebnis
liegt unter `signiert/` mit demselben Namen; die neue Prüfsumme gibt das Skript
aus. In der Release ersetzt man damit das `.dmg` und die Zeile in
`SHA256SUMS`. Ohne `--notary-profile` wird nur signiert. Die Identität wählt das
Skript selbst, wenn es genau eine „Developer ID Application“ gibt, sonst
`--identity "Developer ID Application: … (TEAMID)"`.

Die CI hängt das `.dmg` ein, prüft Signatur, beide Architekturen (`lipo`),
Version und Dateien, benutzt die Kommandozeile (unter Rosetta auch die
Intel-Hälfte), kopiert die App nach `~/Applications`, öffnet ein Projekt mit
`open -a` (Apple Event wie aus dem Finder; es muss danach unter „Benutzte
Dokumente“ stehen) und beendet die App mit dem Apple Event „Beenden“.
