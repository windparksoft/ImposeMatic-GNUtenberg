#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

usage() {
  cat <<'HILFE'
Signiert das macOS-Paket von ImposeMatic GNUtenberg mit Developer ID und
notarisiert es, auf dem eigenen Mac. Zertifikat und Zugangsdaten bleiben im
Schlüsselbund; dieses Skript liest keine Datei mit Schlüsseln und schreibt
keine, und die CI signiert unter macOS nie.

  packaging/macos/sign.sh <dmg> [--identity <Name>] [--notary-profile <Profil>] [--output <Ordner>]

  <dmg>             das Paket aus der CI oder aus package.sh
                    (imposematic-gnutenberg-<Version>-macos-universal.dmg)
  --identity        die Identität im Schlüsselbund, etwa
                    "Developer ID Application: Vorname Name (TEAMID1234)";
                    ohne Angabe die einzige „Developer ID Application“ dort
  --notary-profile  Profil von notarytool im Schlüsselbund; ohne Angabe wird
                    nur signiert, nicht notarisiert (Gatekeeper warnt dann)
  --output          wohin das signierte Paket kommt (Standard: signiert/
                    neben dem Paket); gleicher Dateiname wie vorher

Einmal vorher: das Zertifikat „Developer ID Application“ im Schlüsselbund
(Xcode › Settings › Accounts oder developer.apple.com) und ein Profil für die
Notarisierung, mit einem App-spezifischen Passwort der Apple-ID:

  xcrun notarytool store-credentials ImposeMatic --apple-id <Apple-ID> --team-id <TEAMID1234>

Danach etwa:

  packaging/macos/sign.sh ~/Downloads/imposematic-gnutenberg-0.1.0-macos-universal.dmg \
    --notary-profile ImposeMatic

Das Skript packt die App aus, signiert von innen nach außen (PDFium, die
Kommandozeile, die App) mit Hardened Runtime und Zeitstempel, prüft die
Signatur, baut das .dmg neu, signiert es, lässt es notarisieren, heftet das
Ticket an (stapler) und fragt zuletzt Gatekeeper. Am Ende steht die neue
SHA-256-Prüfsumme (für SHA256SUMS der Release).
HILFE
}

dmg=""
identity=""
profile=""
output=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --identity) identity=${2:?--identity braucht einen Namen}; shift 2 ;;
    --notary-profile) profile=${2:?--notary-profile braucht ein Profil}; shift 2 ;;
    --output) output=${2:?--output braucht einen Ordner}; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    -*) echo "Unbekannte Option: $1 (--help zeigt die Optionen)" >&2; exit 2 ;;
    *) [[ -z $dmg ]] || { echo "Nur ein Paket auf einmal." >&2; exit 2; }; dmg=$1; shift ;;
  esac
done
[[ -n $dmg ]] || { usage >&2; exit 2; }
[[ -f $dmg ]] || { echo "Nicht gefunden: $dmg" >&2; exit 1; }
[[ $(uname -s) == Darwin ]] || { echo "Signieren geht nur unter macOS." >&2; exit 1; }

app_name="ImposeMatic GNUtenberg"
base=$(basename "$dmg")
version=${base#imposematic-gnutenberg-}
version=${version%-macos-*.dmg}
[[ $version != "$base" ]] || { echo "Unerwarteter Dateiname: $base (imposematic-gnutenberg-<Version>-macos-<Arch>.dmg)" >&2; exit 1; }
output=${output:-$(cd "$(dirname "$dmg")" && pwd)/signiert}

if [[ -z $identity ]]; then
  identities=$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"/\1/p' | sort -u)
  count=$(printf '%s' "$identities" | grep -c . || true)
  case $count in
    0) echo "Keine Identität „Developer ID Application“ im Schlüsselbund (--identity)." >&2; exit 1 ;;
    1) identity=$identities ;;
    *) printf 'Mehrere Identitäten, bitte eine mit --identity wählen:\n%s\n' "$identities" >&2; exit 1 ;;
  esac
fi
echo "Signiere mit: $identity"

work=$(mktemp -d)
mount="$work/mount"
cleanup() {
  hdiutil detach -quiet "$mount" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

mkdir -p "$mount" "$work/dmg"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" "$dmg"
[[ -d "$mount/$app_name.app" ]] || { echo "Keine „$app_name.app“ im Paket." >&2; exit 1; }
ditto "$mount/$app_name.app" "$work/dmg/$app_name.app"
hdiutil detach -quiet "$mount"
app="$work/dmg/$app_name.app"
contents="$app/Contents"

sign() {
  codesign --force --timestamp --options runtime --sign "$identity" "$@"
}
xattr -cr "$app"
if [[ -f "$contents/Frameworks/libpdfium.dylib" ]]; then
  sign "$contents/Frameworks/libpdfium.dylib"
fi
sign "$contents/MacOS/imposematic"
sign "$app"
codesign --verify --deep --strict --verbose=2 "$app"

ln -s /Applications "$work/dmg/Applications"
mkdir -p "$output"
signed="$output/$base"
rm -f "$signed"
hdiutil create -quiet -volname "$app_name $version" -srcfolder "$work/dmg" \
  -fs HFS+ -format UDZO -imagekey zlib-level=9 "$signed"
codesign --force --timestamp --sign "$identity" "$signed"
codesign --verify --verbose=2 "$signed"

if [[ -n $profile ]]; then
  echo "Notarisieren (kann einige Minuten dauern) …"
  result=$(xcrun notarytool submit "$signed" --keychain-profile "$profile" --wait --output-format json)
  echo "$result"
  if ! grep -q '"status" *: *"Accepted"' <<<"$result"; then
    id=$(sed -n 's/.*"id" *: *"\([^"]*\)".*/\1/p' <<<"$result" | head -n1)
    echo "Notarisierung nicht angenommen. Protokoll:" >&2
    [[ -n $id ]] && xcrun notarytool log "$id" --keychain-profile "$profile" >&2 || true
    exit 1
  fi
  xcrun stapler staple "$signed"
  xcrun stapler validate "$signed"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$signed"
else
  echo "Ohne --notary-profile: signiert, aber nicht notarisiert. Gatekeeper warnt beim ersten Start." >&2
fi

echo "Fertig: $signed"
shasum -a 256 "$signed" | sed 's|  .*/|  |'
