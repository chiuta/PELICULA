#!/usr/bin/env bash
# Test cap-coadă pe Linux: înregistrare reală într-un afișaj virtual (Xvfb).
# Cere: ffmpeg, Xvfb. Rulare: scripts/e2e.sh [cale/către/pelicula]
set -euo pipefail
P="${1:-target/debug/pelicula}"
WORK="$(mktemp -d)"
export PELICULA_HOME="$WORK/home" DISPLAY=":97" PELICULA_PASSWORD="parola-de-test"
mkdir -p "$PELICULA_HOME" "$WORK/out"
Xvfb "$DISPLAY" -screen 0 1280x720x24 >/dev/null 2>&1 &
XVFB=$!
trap 'kill $XVFB 2>/dev/null || true; rm -rf "$WORK"' EXIT
sleep 1
printf '{"output_dir":"%s","countdown_secs":0,"copy_link":false}' "$WORK/out" > "$PELICULA_HOME/settings.json"

echo "1. înregistrare de 2 s pe o zonă"
CLIP="$("$P" record --duration 2 --region 100,50,641x481 2>/dev/null)"
test -s "$CLIP"

echo "2. pauză/reluare și oprire din alt proces"
"$P" record --fps 15 > "$WORK/rec.out" 2>/dev/null &
sleep 2.5; "$P" toggle; sleep 1; "$P" toggle; sleep 2; "$P" stop; wait $!
CLIP2="$(cat "$WORK/rec.out")"
test -s "$CLIP2"

echo "3. captură adnotată"
cat > "$WORK/forme.json" <<'JSON'
[{"kind":"arrow","a":[100,100],"b":[400,300],"color":[229,57,53,255],"width":6},
 {"kind":"text","at":[110,405],"text":"Test ăîâșț","size":32,"color":[255,255,255,255]},
 {"kind":"step","at":[760,180],"number":1,"radius":22,"color":[229,57,53,255]}]
JSON
"$P" shot --annotate "$WORK/forme.json" --out "$WORK/out/captura.png" >/dev/null
test -s "$WORK/out/captura.png"

echo "4. GIF, tăiere, etichete"
test -s "$("$P" gif "$CLIP2" --width 320)"
test -s "$("$P" trim "$CLIP2" 1 3)"
ID="$("$P" library list | grep "$(basename "${CLIP2%.*}")" | head -1 | cut -d' ' -f1)"
"$P" library tag "$ID" test
"$P" library list '#test' | grep -q "$ID"

echo "5. criptare și decriptare"
ENC="$("$P" encrypt "$CLIP" --keep)"
rm "$CLIP"
DEC="$("$P" decrypt "$ENC")"
test -s "$DEC"
if PELICULA_PASSWORD=gresit "$P" decrypt "$ENC" 2>/dev/null; then echo "decriptarea cu parolă greșită ar fi trebuit să eșueze"; exit 1; fi

echo "6. partajare, interval de octeți, statistici"
URL="$("$P" share "$CLIP2" --hours 1 2>/dev/null)"
"$P" serve 2>/dev/null &
SRV=$!
sleep 1
TOKEN="${URL##*/}"; BASE="http://127.0.0.1:7878"
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' "$BASE/v/$TOKEN")" = 200
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' -H 'Range: bytes=0-99' "$BASE/f/$TOKEN")" = 206
"$P" links | grep -q "vizionări: 1"
"$P" revoke "${TOKEN:0:8}"
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' "$BASE/v/$TOKEN")" = 410
kill -INT $SRV; wait $SRV 2>/dev/null || true
echo "TOATE VERIFICĂRILE AU TRECUT"
