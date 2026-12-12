#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

appimage=1
pdfium=1
for arg in "$@"; do
  case "$arg" in
    --no-appimage) appimage=0 ;;
    --without-pdfium) pdfium=0 ;;
    *) echo "Unbekannte Option: $arg" >&2; exit 2 ;;
  esac
done

root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/packaging/linux"
cd "$root"

id=de.windparksoft.ImposeMaticGNUtenberg
name=imposematic-gnutenberg
version=$(cargo pkgid -p imposematic-gui | sed 's/.*[@#]//')
arch=x86_64
release="$root/target/release"
dist="$root/dist"

for exe in imposematic imposematic-gui; do
  [[ -x "$release/$exe" ]] || { echo "Fehlt: $release/$exe (erst cargo build --release)" >&2; exit 1; }
done
if [[ $pdfium == 1 ]]; then
  pdfium_lib="${PDFIUM_DYNAMIC_LIB_PATH:?PDFIUM_DYNAMIC_LIB_PATH nennt den Ordner mit libpdfium.so}/libpdfium.so"
  pdfium_root=$(dirname "$PDFIUM_DYNAMIC_LIB_PATH")
  [[ -f "$pdfium_lib" ]] || { echo "Fehlt: $pdfium_lib" >&2; exit 1; }
fi

stage_tree() {
  local prefix=$1
  if [[ ${2:-} != --no-bin ]]; then
    install -Dm755 "$release/imposematic" "$prefix/bin/imposematic"
    install -Dm755 "$release/imposematic-gui" "$prefix/bin/imposematic-gui"
  fi
  if [[ $pdfium == 1 ]]; then
    install -Dm755 "$pdfium_lib" "$prefix/lib/$name/libpdfium.so"
  fi
  install -Dm644 "$here/$id.desktop" "$prefix/share/applications/$id.desktop"
  install -Dm644 "$here/$id.metainfo.xml" "$prefix/share/metainfo/$id.metainfo.xml"
  install -Dm644 "$here/$id.xml" "$prefix/share/mime/packages/$id.xml"
  mkdir -p "$prefix/share/icons"
  cp -r crates/imposematic-gui/assets/icon/linux/hicolor "$prefix/share/icons/"
  local doc="$prefix/share/doc/$name"
  install -Dm644 LICENSE "$doc/LICENSE"
  install -Dm644 README.md "$doc/README.md"
  install -Dm644 crates/imposematic-fonts/README.md "$doc/fonts/README.md"
  if [[ $pdfium == 1 ]]; then
    install -Dm644 "$pdfium_root/LICENSE" "$doc/pdfium-licenses/pdfium-binaries.txt"
    cp "$pdfium_root"/licenses/* "$doc/pdfium-licenses/"
  fi
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$dist"

base="$name-$version-linux-$arch"
stage_tree "$work/$base"
install -Dm755 "$here/install.sh" "$work/$base/install.sh"
tar -C "$work" --owner=0 --group=0 --numeric-owner -czf "$dist/$base.tar.gz" "$base"
echo "Gebaut: dist/$base.tar.gz"

if [[ $appimage == 1 ]]; then
  linuxdeploy="${LINUXDEPLOY:?LINUXDEPLOY nennt linuxdeploy (oder --no-appimage)}"
  appdir="$work/AppDir"
  stage_tree "$appdir/usr" --no-bin
  output="ImposeMatic_GNUtenberg-$version-$arch.AppImage"
  (
    cd "$work"
    export APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$arch LDAI_OUTPUT="$output" OUTPUT="$output"
    "$linuxdeploy" --appdir "$appdir" \
      --executable "$release/imposematic-gui" \
      --executable "$release/imposematic" \
      --desktop-file "$here/$id.desktop" \
      --icon-file "$root/crates/imposematic-gui/assets/icon/linux/hicolor/256x256/apps/$name.png" \
      --output appimage
  )
  mv "$work/$output" "$dist/$output"
  chmod 755 "$dist/$output"
  echo "Gebaut: dist/$output"
fi
