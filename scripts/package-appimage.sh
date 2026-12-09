#!/usr/bin/env bash
# Construiește PELICULA-<versiune>-x86_64.AppImage.
#   scripts/package-appimage.sh <dosar-binare> <versiune> [dosar-ieșire]
# Variabile opționale:
#   APPIMAGETOOL            cale către un appimagetool deja descărcat
#   APPIMAGETOOL_VERSION    versiunea fixată (implicit 1.9.0)
#   APPIMAGE_RUNTIME_FILE   runtime type2 local (altfel îl descarcă appimagetool)
#   PELICULA_PKG_CACHE      dosarul de cache pentru appimagetool
#   SOURCE_DATE_EPOCH       data lansării din metainfo
set -euo pipefail

usage() { echo "Folosire: $0 <dosar-binare> <versiune> [dosar-ieșire]" >&2; exit 2; }
[ $# -ge 2 ] || usage
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$(cd "$1" && pwd)"
VERSION="${2#v}"
OUT_DIR="${3:-$ROOT/dist}"
ARCH="x86_64"
TOOL_VERSION="${APPIMAGETOOL_VERSION:-1.9.0}"
CACHE="${PELICULA_PKG_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/pelicula-packaging}"
PKG="$ROOT/packaging"
ID="ro.chiuta.pelicula"

[ "$(uname -s)" = "Linux" ] || { echo "AppImage se construiește numai pe Linux." >&2; exit 1; }
[ "$(uname -m)" = "$ARCH" ] || { echo "Scriptul acoperă doar $ARCH (aici: $(uname -m))." >&2; exit 1; }
for b in pelicula pelicula-gui; do
  [ -x "$BIN_DIR/$b" ] || { echo "Lipsește binarul $BIN_DIR/$b" >&2; exit 1; }
done

is_elf() { [ "$(head -c 4 "$1" | od -An -c | tr -d ' \n')" = '177ELF' ]; }

mkdir -p "$OUT_DIR" "$CACHE"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/pelicula-appimage.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
APPDIR="$WORK/PELICULA.AppDir"

# --- AppDir ---------------------------------------------------------------
install -d "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/metainfo" \
           "$APPDIR/usr/share/doc/pelicula" "$APPDIR/usr/share/icons/hicolor/scalable/apps"
install -m 755 "$BIN_DIR/pelicula" "$BIN_DIR/pelicula-gui" "$APPDIR/usr/bin/"
install -m 755 "$PKG/linux/AppRun" "$APPDIR/AppRun"

sed "s/@VERSION@/$VERSION/g" "$PKG/linux/$ID.desktop" > "$APPDIR/usr/share/applications/$ID.desktop"
cp "$APPDIR/usr/share/applications/$ID.desktop" "$APPDIR/$ID.desktop"

case "$VERSION" in *-*) RTYPE=development ;; *) RTYPE=stable ;; esac
if [ -n "${SOURCE_DATE_EPOCH:-}" ]; then
  DATE="$(date -u -d "@$SOURCE_DATE_EPOCH" +%Y-%m-%d)"
else
  DATE="$(date -u +%Y-%m-%d)"
fi
sed -e "s/@VERSION@/$VERSION/g" -e "s/@DATE@/$DATE/g" -e "s/@RELEASE_TYPE@/$RTYPE/g" \
  "$PKG/linux/$ID.appdata.xml.in" > "$APPDIR/usr/share/metainfo/$ID.appdata.xml"

for s in 16 24 32 48 64 128 256 512; do
  install -D -m 644 "$PKG/icons/pelicula_$s.png" "$APPDIR/usr/share/icons/hicolor/${s}x${s}/apps/$ID.png"
done
install -m 644 "$PKG/icons/pelicula.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/$ID.svg"
cp "$PKG/icons/pelicula_256.png" "$APPDIR/$ID.png"
ln -s "$ID.png" "$APPDIR/.DirIcon"
for f in LICENSE NOTICE README.md README.en.md CLEANROOM.md CHANGELOG.md; do
  [ -f "$ROOT/$f" ] && install -m 644 "$ROOT/$f" "$APPDIR/usr/share/doc/pelicula/"
done

# --- validări -------------------------------------------------------------
# appimagetool refuză să lucreze fără desktop-file-validate (desktop-file-utils).
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$APPDIR/$ID.desktop"
  echo "desktop-file-validate: în regulă"
elif [ "${PELICULA_SKIP_DESKTOP_VALIDATE:-0}" = "1" ]; then
  echo "ATENȚIE: desktop-file-validate lipsește; PELICULA_SKIP_DESKTOP_VALIDATE=1 → fișierul .desktop NU este validat." >&2
  mkdir -p "$WORK/shim"
  printf '#!/bin/sh\nexit 0\n' > "$WORK/shim/desktop-file-validate"
  chmod +x "$WORK/shim/desktop-file-validate"
  PATH="$WORK/shim:$PATH"; export PATH
else
  echo "Lipsește desktop-file-validate, cerut de appimagetool." >&2
  echo "  Debian/Ubuntu: sudo apt-get install desktop-file-utils" >&2
  echo "  (sau, pe propria răspundere: PELICULA_SKIP_DESKTOP_VALIDATE=1)" >&2
  exit 1
fi
if command -v appstreamcli >/dev/null 2>&1; then
  appstreamcli validate --no-net "$APPDIR/usr/share/metainfo/$ID.appdata.xml"
else
  echo "notă: appstreamcli nu este instalat; metainfo nu a fost validat."
fi

# --- appimagetool (versiune fixată, cu cache) -----------------------------
TOOL="${APPIMAGETOOL:-$CACHE/appimagetool-$TOOL_VERSION-$ARCH.AppImage}"
if [ ! -s "$TOOL" ]; then
  url="https://github.com/AppImage/appimagetool/releases/download/$TOOL_VERSION/appimagetool-$ARCH.AppImage"
  echo "Descarc appimagetool $TOOL_VERSION…"
  curl -fsSL --retry 3 -o "$TOOL.part" "$url"
  mv "$TOOL.part" "$TOOL"
fi
if ! is_elf "$TOOL"; then
  echo "Fișierul $TOOL nu este un executabil ELF (descărcare stricată?). Ștergeți-l și reluați." >&2
  exit 1
fi
chmod +x "$TOOL"

OUT="$OUT_DIR/PELICULA-$VERSION-$ARCH.AppImage"
args=(--no-appstream)
# Validarea AppStream s-a făcut mai sus, dacă unealta există; --no-appstream
# evită doar o a doua rulare, cu acces la rețea, din appimagetool.
[ -n "${APPIMAGE_RUNTIME_FILE:-}" ] && args+=(--runtime-file "$APPIMAGE_RUNTIME_FILE")
rm -f "$OUT"
( cd "$WORK" && ARCH="$ARCH" VERSION="$VERSION" APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" "${args[@]}" "$APPDIR" "$OUT" )
is_elf "$OUT" || { echo "Rezultatul $OUT nu este un ELF." >&2; exit 1; }
chmod +x "$OUT"
( cd "$OUT_DIR" && sha256sum "$(basename "$OUT")" > "$(basename "$OUT").sha256" )

echo "Gata: $OUT ($(du -h "$OUT" | cut -f1))"
echo "Atenție: FFmpeg NU este inclus în AppImage — vezi packaging/README.md."
