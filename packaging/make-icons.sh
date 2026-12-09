#!/usr/bin/env bash
# Regenerează PNG-urile și appicon.ico din packaging/icons/pelicula.svg.
# Rezultatele sunt păstrate în depozit, deci scripturile de împachetare nu au
# nevoie de un rasterizor SVG pe mașinile de CI.
# Cere: rsvg-convert (librsvg) și Python 3 cu Pillow (pentru .ico).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
svg="$here/icons/pelicula.svg"
command -v rsvg-convert >/dev/null || { echo "Lipsește rsvg-convert (pachetul librsvg2-bin)." >&2; exit 1; }
for s in 16 24 32 48 64 128 256 512 1024; do
  rsvg-convert -w "$s" -h "$s" "$svg" -o "$here/icons/pelicula_$s.png"
done
python3 - "$here/icons" <<'PY'
import sys
from pathlib import Path
from PIL import Image
d = Path(sys.argv[1])
sizes = [16, 24, 32, 48, 64, 256]
imgs = [Image.open(d / f"pelicula_{s}.png").convert("RGBA") for s in sizes]
imgs[-1].save(d / "appicon.ico", format="ICO", sizes=[(s, s) for s in sizes], append_images=imgs[:-1])
PY
echo "Pictograme regenerate în $here/icons"
