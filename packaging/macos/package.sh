#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

native=0
pdfium=1
for arg in "$@"; do
  case "$arg" in
    --native) native=1 ;;
    --without-pdfium) pdfium=0 ;;
    *) echo "Unbekannte Option: $arg" >&2; exit 2 ;;
  esac
done

[[ $(uname -s) == Darwin ]] || { echo "Das macOS-Paket lässt sich nur unter macOS bauen." >&2; exit 1; }

root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/packaging/macos"
cd "$root"

app_name="ImposeMatic GNUtenberg"
name=imposematic-gnutenberg
version=$(cargo pkgid -p imposematic-gui | sed 's/.*[@#]//')
bundle_version=${version%%-*}
dist="$root/dist"

if [[ $native == 1 ]]; then
  arch=$(uname -m)
  [[ $arch == arm64 ]] || arch=x86_64
  builds=("$root/target/release")
else
  arch=universal
  builds=("$root/target/aarch64-apple-darwin/release" "$root/target/x86_64-apple-darwin/release")
fi
for build in "${builds[@]}"; do
  for exe in imposematic imposematic-gui; do
    [[ -x "$build/$exe" ]] || { echo "Fehlt: $build/$exe (erst cargo build --release, siehe oben)" >&2; exit 1; }
  done
done
if [[ $pdfium == 1 ]]; then
  pdfium_lib="${PDFIUM_DYNAMIC_LIB_PATH:?PDFIUM_DYNAMIC_LIB_PATH nennt den Ordner mit libpdfium.dylib}/libpdfium.dylib"
  pdfium_root=$(dirname "$PDFIUM_DYNAMIC_LIB_PATH")
  [[ -f "$pdfium_lib" ]] || { echo "Fehlt: $pdfium_lib" >&2; exit 1; }
  if [[ $native == 0 ]]; then
    for a in arm64 x86_64; do
      lipo "$pdfium_lib" -verify_arch "$a" || { echo "$pdfium_lib enthält kein $a (universelles PDFium: pdfium-mac-univ.tgz)" >&2; exit 1; }
    done
  fi
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$dist"

merge() {
  local exe=$1 out=$2
  local inputs=()
  for build in "${builds[@]}"; do inputs+=("$build/$exe"); done
  if [[ ${#inputs[@]} == 1 ]]; then
    install -m755 "${inputs[0]}" "$out"
  else
    lipo -create -output "$out" "${inputs[@]}"
    chmod 755 "$out"
  fi
}

app="$work/$app_name.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
merge imposematic-gui "$contents/MacOS/$app_name"
merge imposematic "$contents/MacOS/imposematic"
if [[ $pdfium == 1 ]]; then
  mkdir -p "$contents/Frameworks"
  install -m755 "$pdfium_lib" "$contents/Frameworks/libpdfium.dylib"
fi

sed -e "s/@VERSION@/$bundle_version/g" \
  "$here/Info.plist" > "$contents/Info.plist"
plutil -lint "$contents/Info.plist" >/dev/null
printf 'APPL????' > "$contents/PkgInfo"

resources="$contents/Resources"
install -m644 crates/imposematic-gui/assets/icon/macos/$name.icns "$resources/$name.icns"
for lproj in "$here"/*.lproj; do
  mkdir -p "$resources/$(basename "$lproj")"
  plutil -convert binary1 -o "$resources/$(basename "$lproj")/InfoPlist.strings" "$lproj/InfoPlist.strings"
done
install -m644 LICENSE "$resources/LICENSE"
install -m644 README.md "$resources/README.md"
mkdir -p "$resources/fonts"
install -m644 crates/imposematic-fonts/README.md "$resources/fonts/README.md"
if [[ $pdfium == 1 ]]; then
  mkdir -p "$resources/pdfium-licenses"
  install -m644 "$pdfium_root/LICENSE" "$resources/pdfium-licenses/pdfium-binaries.txt"
  cp "$pdfium_root"/licenses/* "$resources/pdfium-licenses/"
fi

xattr -cr "$app"
if [[ $pdfium == 1 ]]; then
  codesign --force --sign - "$contents/Frameworks/libpdfium.dylib"
fi
codesign --force --sign - "$contents/MacOS/imposematic"
codesign --force --sign - "$app"
codesign --verify --strict "$app"

stage="$work/dmg"
mkdir -p "$stage"
mv "$app" "$stage/"
ln -s /Applications "$stage/Applications"
output="$name-$version-macos-$arch.dmg"
rm -f "$dist/$output"
hdiutil create -quiet -volname "$app_name $version" -srcfolder "$stage" \
  -fs HFS+ -format UDZO -imagekey zlib-level=9 "$dist/$output"
echo "Gebaut: dist/$output"
