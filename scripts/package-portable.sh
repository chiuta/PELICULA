#!/usr/bin/env bash
# Construiește PELICULAPortable_<versiune>.zip (structură PortableApps.com Format).
#   scripts/package-portable.sh <dosar-binare> <versiune> [dosar-ieșire]
# <dosar-binare> trebuie să conțină pelicula.exe și pelicula-gui.exe.
# Dacă acolo există și PELICULAPortable.exe (un lansator propriu), el este pus
# la rădăcină și devine ținta din [Control] Start; altfel se folosește
# PELICULAPortable.cmd.
# NU este un instalator oficial .paf.exe și nu conține PortableApps.com Launcher.
set -euo pipefail

usage() { echo "Folosire: $0 <dosar-binare> <versiune> [dosar-ieșire]" >&2; exit 2; }
[ $# -ge 2 ] || usage
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$(cd "$1" && pwd)"
VERSION="${2#v}"
OUT_DIR="${3:-$ROOT/dist}"
PKG="$ROOT/packaging"

for b in pelicula.exe pelicula-gui.exe; do
  [ -f "$BIN_DIR/$b" ] || { echo "Lipsește $BIN_DIR/$b" >&2; exit 1; }
done

# 0.1.0-alpha.3 → PackageVersion 0.1.0.3 ; 1.2.3 → 1.2.3.0
core="${VERSION%%[-+]*}"
if ! [[ "$core" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Versiune neașteptată: $VERSION (aștept x.y.z[-pre.n])" >&2; exit 1
fi
pre=""
case "$VERSION" in *-*) pre="${VERSION#*-}"; pre="${pre%%+*}" ;; esac
build="$(printf '%s' "$pre" | grep -oE '[0-9]+' | tail -n 1 || true)"
PACKAGE_VERSION="$core.${build:-0}"
DISPLAY_VERSION="$VERSION"

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/pelicula-portable.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
P="$WORK/PELICULAPortable"

mkdir -p "$P/App/AppInfo" "$P/App/PELICULA" "$P/App/ffmpeg" "$P/Data" "$P/Other/Source" "$P/Other/Help"

cp "$BIN_DIR/pelicula.exe" "$BIN_DIR/pelicula-gui.exe" "$P/App/PELICULA/"

START="PELICULAPortable.cmd"
if [ -f "$BIN_DIR/PELICULAPortable.exe" ]; then
  cp "$BIN_DIR/PELICULAPortable.exe" "$P/"
  START="PELICULAPortable.exe"
fi

crlf() { sed -e 's/\r$//' -e 's/$/\r/' "$1" > "$2"; }
subst() {
  sed -e "s/@PACKAGE_VERSION@/$PACKAGE_VERSION/g" -e "s/@DISPLAY_VERSION@/$DISPLAY_VERSION/g" -e "s/@START@/$START/g" "$1"
}

subst "$PKG/portable/appinfo.ini.in" > "$WORK/appinfo.ini"
crlf "$WORK/appinfo.ini" "$P/App/AppInfo/appinfo.ini"
cp "$PKG/icons/appicon.ico" "$P/App/AppInfo/appicon.ico"
for s in 16 32 128; do cp "$PKG/icons/pelicula_$s.png" "$P/App/AppInfo/appicon_$s.png"; done

crlf "$PKG/portable/PELICULAPortable.cmd" "$P/PELICULAPortable.cmd"
crlf "$PKG/portable/PELICULAPortable-cli.cmd" "$P/PELICULAPortable-cli.cmd"
crlf "$PKG/portable/ffmpeg-CITESTE.txt" "$P/App/ffmpeg/CITESTE.txt"
subst "$PKG/portable/help.html.in" > "$P/help.html"
# Dosarul Data trebuie să existe în arhivă, deci primește un fișier.
printf 'Aici se tin setarile si biblioteca PELICULA Portable.\r\nSettings and library of PELICULA Portable live here.\r\n' > "$P/Data/CITESTE.txt"

for f in LICENSE NOTICE README.md README.en.md CLEANROOM.md CHANGELOG.md; do
  [ -f "$ROOT/$f" ] && cp "$ROOT/$f" "$P/Other/Source/"
done
printf 'Codul sursa / Source code: https://github.com/chiuta/PELICULA (versiunea %s)\r\n' "$VERSION" > "$P/Other/Source/SURSA.txt"

OUT="$OUT_DIR/PELICULAPortable_$VERSION.zip"
rm -f "$OUT"
if command -v zip >/dev/null 2>&1; then
  ( cd "$WORK" && zip -q -r -X "$OUT" PELICULAPortable )
elif command -v 7z >/dev/null 2>&1; then
  ( cd "$WORK" && 7z a -tzip -bso0 "$OUT" PELICULAPortable >/dev/null )
elif command -v python3 >/dev/null 2>&1 || command -v python >/dev/null 2>&1; then
  py="$(command -v python3 || command -v python)"
  ( cd "$WORK" && "$py" -c 'import shutil,sys; shutil.make_archive(sys.argv[1][:-4], "zip", ".", "PELICULAPortable")' "$OUT" )
else
  echo "Nu am găsit zip, 7z sau python pentru a crea arhiva." >&2; exit 1
fi

echo "Gata: $OUT"
echo "  PackageVersion=$PACKAGE_VERSION  DisplayVersion=$DISPLAY_VERSION  Start=$START"
echo "Atenție: structură compatibilă PortableApps.com Format, dar NU instalator oficial .paf.exe;"
echo "         FFmpeg nu este inclus (se pune ffmpeg.exe în App/ffmpeg/)."
