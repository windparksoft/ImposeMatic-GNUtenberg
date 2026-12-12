#!/usr/bin/env bash
set -euo pipefail

case "$RUNNER_OS" in
  Linux)
    archive=pdfium-linux-x64.tgz
    sum=e1c3ce6e270cb5e0c20816b379ad9f2c1309972697c505f508de92bf5e7d6659
    libdir=lib ;;
  Windows)
    archive=pdfium-win-x64.tgz
    sum=9a964261760cff52570aabf038ab346d3a5034dd8b30d0d5fe8861235d356b8b
    libdir=bin ;;
  macOS)
    archive=pdfium-mac-univ.tgz
    sum=0cf06803b9a4acc489fc967a1b05990622ca1cf41fa027ff9cc89eeab9b19279
    libdir=lib ;;
  *)
    echo "Kein PDFium für $RUNNER_OS hinterlegt" >&2
    exit 1 ;;
esac

curl -sSLf --retry 3 -o "$archive" \
  "https://github.com/bblanchon/pdfium-binaries/releases/download/${PDFIUM_RELEASE/\//%2F}/$archive"
if command -v sha256sum >/dev/null; then
  echo "$sum  $archive" | sha256sum -c -
else
  echo "$sum  $archive" | shasum -a 256 -c -
fi
mkdir -p .pdfium
tar xzf "$archive" -C .pdfium
rm "$archive"
echo "PDFIUM_DYNAMIC_LIB_PATH=$GITHUB_WORKSPACE/.pdfium/$libdir" >> "$GITHUB_ENV"
