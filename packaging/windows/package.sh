#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"

version=$(cargo pkgid -p imposematic-gui | sed 's/.*[@#]//')
msi_version=${version%%[-+]*}
base="imposematic-gnutenberg-$version-windows-x86_64"
release="$root/target/release"
dist="$root/dist"
pdfium_dir="${PDFIUM_DYNAMIC_LIB_PATH:?PDFIUM_DYNAMIC_LIB_PATH nennt den Ordner mit pdfium.dll}"
pdfium_root=$(dirname "$pdfium_dir")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
stage="$work/$base"
mkdir -p "$stage/pdfium-licenses" "$dist"

cp "$release/imposematic-gui.exe" "$release/imposematic.exe" "$stage/"
cp "$pdfium_dir/pdfium.dll" "$stage/"
cp LICENSE "$stage/LICENSE.txt"
cp README.md "$stage/"
cp "$pdfium_root/LICENSE" "$stage/pdfium-licenses/pdfium-binaries.txt"
cp "$pdfium_root"/licenses/* "$stage/pdfium-licenses/"

sign() {
  [[ -n "${WINDOWS_CERTIFICATE:-}" ]] || return 0
  local signtool
  signtool=$(ls "/c/Program Files (x86)/Windows Kits/10/bin/"*/x64/signtool.exe | sort -V | tail -1)
  "$signtool" sign /fd SHA256 /td SHA256 /tr http://timestamp.digicert.com \
    /f "$(cygpath -w "$work/cert.pfx")" /p "$WINDOWS_CERTIFICATE_PASSWORD" \
    /d "ImposeMatic GNUtenberg" "$@"
}
if [[ -n "${WINDOWS_CERTIFICATE:-}" ]]; then
  echo "$WINDOWS_CERTIFICATE" | base64 -d > "$work/cert.pfx"
  sign "$(cygpath -w "$stage/imposematic-gui.exe")" "$(cygpath -w "$stage/imposematic.exe")"
else
  echo "Ohne Zertifikat: .exe und MSI bleiben unsigniert."
fi

rm -f "$dist/$base.zip"
(cd "$work" && 7z a -tzip -mx=9 "$(cygpath -w "$dist/$base.zip")" "$base" >/dev/null)
echo "Gebaut: dist/$base.zip"

awk '
  BEGIN { printf "{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0\\fswiss Segoe UI;}}\\f0\\fs16\n" }
  {
    gsub(/\\/, "\\\\"); gsub(/\{/, "\\{"); gsub(/\}/, "\\}")
    sub(/^[ \t]+/, "")
    if ($0 == "") { if (para != "") { printf "%s\\par\\par\n", para; para = "" } }
    else { para = (para == "" ? $0 : para " " $0) }
  }
  END { if (para != "") printf "%s\\par\n", para; print "}" }
' LICENSE > "$stage/License.rtf"

{
  echo '<?xml version="1.0" encoding="UTF-8"?>'
  echo '<Include xmlns="http://wixtoolset.org/schemas/v4/wxs">'
  for file in "$stage"/pdfium-licenses/*; do
    echo "  <Component><File Source=\"$(cygpath -w "$file")\" KeyPath=\"yes\" /></Component>"
  done
  echo '</Include>'
} > "$stage/pdfium-licenses.wxi"

wix build -arch x64 -culture de-DE -ext WixToolset.UI.wixext \
  -d Version="$msi_version" \
  -d StageDir="$(cygpath -w "$stage")" \
  -d PackagingDir="$(cygpath -w "$root/packaging/windows")" \
  -o "$(cygpath -w "$dist/$base.msi")" \
  "$(cygpath -w "$root/packaging/windows/imposematic-gnutenberg.wxs")"
rm -f "$dist/$base.wixpdb"
sign "$(cygpath -w "$dist/$base.msi")"
echo "Gebaut: dist/$base.msi"
