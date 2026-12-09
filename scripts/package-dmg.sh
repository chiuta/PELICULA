#!/usr/bin/env bash
# Construiește PELICULA.app și PELICULA-<versiune>-macos-<arh>.dmg (pe macOS).
#   scripts/package-dmg.sh <dosar-binare> <versiune> [dosar-ieșire]
#   scripts/package-dmg.sh --plist-only <versiune> [fișier-ieșire]   (merge pe orice sistem)
# Pachetul NU este semnat cu Developer ID și NU este notarizat.
# Variabile opționale: PELICULA_MIN_MACOS (implicit 11.0), PELICULA_DMG_ARCH.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PKG="$ROOT/packaging"
MIN_MACOS="${PELICULA_MIN_MACOS:-11.0}"

usage() {
  echo "Folosire: $0 <dosar-binare> <versiune> [dosar-ieșire]" >&2
  echo "          $0 --plist-only <versiune> [fișier-ieșire]" >&2
  exit 2
}

# gen_plist <versiune> → Info.plist la ieșirea standard
gen_plist() {
  local version="${1#v}" core pre build
  core="${version%%[-+]*}"
  if ! [[ "$core" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Versiune neașteptată: $version (aștept x.y.z[-pre.n])" >&2; return 1
  fi
  pre=""
  case "$version" in *-*) pre="${version#*-}"; pre="${pre%%+*}" ;; esac
  build="$(printf '%s' "$pre" | grep -oE '[0-9]+' | tail -n 1 || true)"
  # CFBundleShortVersionString: trei întregi. CFBundleVersion: numărul de
  # pre-lansare ca al patrulea câmp (0.1.0-alpha.3 → 0.1.0.3), altfel x.y.z.
  local bundle="$core"
  [ -n "$build" ] && bundle="$core.$build"
  sed -e "s/@SHORT_VERSION@/$core/g" -e "s/@BUNDLE_VERSION@/$bundle/g" \
      -e "s/@VERSION@/$version/g" -e "s/@MIN_MACOS@/$MIN_MACOS/g" "$PKG/macos/Info.plist.in"
}

if [ "${1:-}" = "--plist-only" ]; then
  [ $# -ge 2 ] || usage
  if [ -n "${3:-}" ]; then gen_plist "$2" > "$3"; else gen_plist "$2"; fi
  exit 0
fi

[ $# -ge 2 ] || usage
if [ "$(uname -s)" != "Darwin" ]; then
  echo "package-dmg.sh rulează numai pe macOS (are nevoie de iconutil și hdiutil); aici: $(uname -s)." >&2
  echo "Pentru a verifica doar Info.plist: $0 --plist-only <versiune>" >&2
  exit 1
fi
for t in iconutil hdiutil; do
  command -v "$t" >/dev/null 2>&1 || { echo "Lipsește $t." >&2; exit 1; }
done

BIN_DIR="$(cd "$1" && pwd)"
VERSION="${2#v}"
OUT_DIR="${3:-$ROOT/dist}"
for b in pelicula pelicula-gui; do
  [ -x "$BIN_DIR/$b" ] || { echo "Lipsește binarul $BIN_DIR/$b" >&2; exit 1; }
done
case "${PELICULA_DMG_ARCH:-$(uname -m)}" in
  arm64|aarch64) ARCH=arm64 ;;
  x86_64) ARCH=x86_64 ;;
  *) ARCH="${PELICULA_DMG_ARCH:-$(uname -m)}" ;;
esac

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/pelicula-dmg.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/stage"
APP="$STAGE/PELICULA.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/ro.lproj" "$APP/Contents/Resources/en.lproj"

install -m 755 "$BIN_DIR/pelicula-gui" "$BIN_DIR/pelicula" "$APP/Contents/MacOS/"
gen_plist "$VERSION" > "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"
plutil -lint "$APP/Contents/Info.plist"
cp "$PKG/macos/ro.lproj/InfoPlist.strings" "$APP/Contents/Resources/ro.lproj/"
cp "$PKG/macos/en.lproj/InfoPlist.strings" "$APP/Contents/Resources/en.lproj/"
for f in LICENSE NOTICE; do cp "$ROOT/$f" "$APP/Contents/Resources/"; done

# .icns din PNG-urile păstrate în depozit
ICONSET="$WORK/PELICULA.iconset"
mkdir -p "$ICONSET"
icon() { cp "$PKG/icons/pelicula_$1.png" "$ICONSET/icon_$2.png"; }
icon 16 16x16;     icon 32 16x16@2x
icon 32 32x32;     icon 64 32x32@2x
icon 128 128x128;  icon 256 128x128@2x
icon 256 256x256;  icon 512 256x256@2x
icon 512 512x512;  icon 1024 512x512@2x
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/PELICULA.icns"

# Semnătură ad-hoc (fără identitate): sigilează resursele, dar NU înlocuiește
# semnătura Developer ID și nici notarizarea.
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "$APP" || echo "avertisment: semnătura ad-hoc a eșuat; continui." >&2
fi

ln -s /Applications "$STAGE/Applications"
cp "$PKG/macos/CITESTE.txt" "$STAGE/CITESTE.txt"
for f in LICENSE NOTICE; do cp "$ROOT/$f" "$STAGE/"; done

OUT="$OUT_DIR/PELICULA-$VERSION-macos-$ARCH.dmg"
rm -f "$OUT"
hdiutil create -volname "PELICULA $VERSION" -srcfolder "$STAGE" -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$OUT"
hdiutil verify "$OUT" >/dev/null && echo "hdiutil verify: în regulă"

echo "Gata: $OUT"
echo "ATENȚIE: aplicația NU este semnată cu Developer ID și NU este notarizată."
echo "         La prima pornire: clic dreapta pe PELICULA → Open (sau Open Anyway în Configurări sistem)."
echo "         FFmpeg nu este inclus: brew install ffmpeg."
