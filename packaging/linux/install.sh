#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail

name=imposematic-gnutenberg
id=de.windparksoft.ImposeMaticGNUtenberg
prefix="$HOME/.local"
uninstall=0

usage() {
  cat <<'HILFE'
Installiert ImposeMatic GNUtenberg aus dem entpackten .tar.gz:

  ./install.sh                         nach ~/.local (ohne Root)
  sudo ./install.sh --prefix /usr/local
  ./install.sh --uninstall [--prefix …]

Programme nach <Präfix>/bin, PDFium nach <Präfix>/lib/imposematic-gnutenberg,
Startmenü-Eintrag, Icons, Dateityp .impo und AppStream-Beschreibung nach
<Präfix>/share. Die Liste der installierten Dateien steht danach in
<Präfix>/lib/imposematic-gnutenberg/installed-files; --uninstall entfernt
genau diese (das geht auch mit der Kopie dieses Skripts dort).
HILFE
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) prefix=${2:?--prefix braucht einen Ordner}; shift 2 ;;
    --prefix=*) prefix=${1#--prefix=}; shift ;;
    --uninstall) uninstall=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unbekannte Option: $1 (--help zeigt die Optionen)" >&2; exit 2 ;;
  esac
done
prefix=${prefix%/}
manifest="$prefix/lib/$name/installed-files"

refresh() {
  if command -v update-mime-database >/dev/null; then
    update-mime-database "$prefix/share/mime" >/dev/null 2>&1 || true
  fi
  if command -v update-desktop-database >/dev/null; then
    update-desktop-database -q "$prefix/share/applications" 2>/dev/null || true
  fi
  if command -v gtk-update-icon-cache >/dev/null && [[ -f "$prefix/share/icons/hicolor/index.theme" ]]; then
    gtk-update-icon-cache -q -t "$prefix/share/icons/hicolor" 2>/dev/null || true
  fi
}

if [[ $uninstall == 1 ]]; then
  [[ -f "$manifest" ]] || { echo "Keine Installation unter $prefix gefunden ($manifest fehlt)." >&2; exit 1; }
  while IFS= read -r file; do
    rm -f "$prefix/$file"
  done < "$manifest"
  rm -f "$manifest"
  rmdir "$prefix/lib/$name" "$prefix/share/doc/$name/pdfium-licenses" \
    "$prefix/share/doc/$name/fonts" "$prefix/share/doc/$name" 2>/dev/null || true
  refresh
  echo "ImposeMatic GNUtenberg unter $prefix entfernt."
  exit 0
fi

src=$(cd "$(dirname "$0")" && pwd)
[[ -x "$src/bin/imposematic-gui" ]] || { echo "install.sh liegt nicht im entpackten Paket." >&2; exit 1; }

files=()
while IFS= read -r -d '' file; do
  files+=("${file#"$src"/}")
done < <(find "$src/bin" "$src/lib" "$src/share" -type f -print0 2>/dev/null | sort -z)

for file in "${files[@]}"; do
  mode=644
  [[ -x "$src/$file" ]] && mode=755
  install -Dm"$mode" "$src/$file" "$prefix/$file"
done

desktop="$prefix/share/applications/$id.desktop"
sed -i "s|^Exec=imposematic-gui |Exec=\"$prefix/bin/imposematic-gui\" |" "$desktop"

install -Dm755 "$src/install.sh" "$prefix/lib/$name/install.sh"
printf '%s\n' "${files[@]}" "lib/$name/install.sh" > "$manifest"
refresh

echo "ImposeMatic GNUtenberg installiert unter $prefix."
case ":$PATH:" in
  *":$prefix/bin:"*) ;;
  *) echo "Hinweis: $prefix/bin steht nicht im PATH; die Kommandozeile heißt $prefix/bin/imposematic." ;;
esac
echo "Entfernen: $prefix/lib/$name/install.sh --uninstall --prefix $prefix"
