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
# Cinci parole greșite blochează temporar adresa.
LOCKED="$("$P" share "$CLIP2" --password corecta 2>/dev/null)"; LT="${LOCKED##*/}"
"$P" serve 2>/dev/null &
SRV=$!
sleep 1
TOKEN="${URL##*/}"; BASE="http://127.0.0.1:7878"
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' "$BASE/v/$TOKEN")" = 200
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' -H 'Range: bytes=0-99' "$BASE/f/$TOKEN")" = 206
"$P" links | grep -q "vizionări: 1"
for i in 1 2 3 4 5; do curl -s --noproxy '*' -o /dev/null -u "x:gresit$i" "$BASE/f/$LT"; done
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' -u "x:corecta" "$BASE/f/$LT")" = 429
# Un semnal de vizionare pentru o sesiune neemisă de server nu schimbă statistica.
curl -s --noproxy '*' -o /dev/null -X POST "$BASE/b/$TOKEN?v=abababababababab&s=9999"
"$P" links | grep "$TOKEN" | grep -q "timp: 00:00:00"
"$P" revoke "${TOKEN:0:8}"
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' "$BASE/v/$TOKEN")" = 410
kill -INT $SRV; wait $SRV 2>/dev/null || true
echo "7. cameră din fișier: imagine în imagine rotundă cu efecte, fotografie, cameră de rețea"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i testsrc2=size=640x480:rate=30 -t 3 -pix_fmt yuv420p "$WORK/cam.mp4"
PIP="$("$P" record --mode screen-cam --cam "$WORK/cam.mp4" --effect mirror --effect sepia --circle --duration 2 2>/dev/null)"
test -s "$PIP"
if "$P" record --mode screen-cam --cam "$WORK/cam.mp4" --effect 'hflip;movie=/etc/passwd' --duration 1 2>/dev/null; then echo "efectul necunoscut ar fi trebuit respins"; exit 1; fi
"$P" photo --cam "$WORK/cam.mp4" --effect edges --out "$WORK/out/foto.png" >/dev/null
test -s "$WORK/out/foto.png"
"$P" record --netcam --mode cam --cam "$WORK/cam.mp4" >"$WORK/nc.out" 2>/dev/null &
NC=$!
sleep 3
NCURL="$(head -1 "$WORK/nc.out")"; NCURL="http://127.0.0.1:8090/${NCURL##*8090/}"
test "$(curl -s --noproxy '*' -o "$WORK/cadru.jpg" -w '%{http_code}' "${NCURL}cadru.jpg")" = 200
# Fără jetonul din adresă, camera de rețea nu arată nimic.
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' http://127.0.0.1:8090/cadru.jpg)" = 404
test "$(head -c 2 "$WORK/cadru.jpg" | od -An -tx1 | tr -d ' ')" = ffd8
"$P" stop; wait $NC

echo "8. tăiere exactă și recuperare după oprire forțată"
CUT="$("$P" trim "$CLIP2" 1 3)"
D="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$CUT")"
awk -v d="$D" 'BEGIN { exit !(d > 1.9 && d < 2.2) }'
setsid "$P" record >/dev/null 2>&1 &
sleep 4
pkill -9 -x ffmpeg || true; pkill -9 -x pelicula || true
# Dosarele scrise în ultimele 15 secunde sunt lăsate în pace (ar putea fi o înregistrare vie).
test -z "$("$P" recover 2>/dev/null)"
sleep 16
REC="$("$P" recover)"
test -s "$REC"
echo "9. sunet din fișiere pe piste separate, fișiere private, prelucrări, cod QR, vizionări limitate"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "sine=frequency=440:duration=5" "$WORK/voce.wav"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "anoisesrc=d=5:c=pink:a=0.2" "$WORK/fond.mp3"
SEP="$("$P" record --mic "$WORK/voce.wav" --system "$WORK/fond.mp3" --separate-audio --denoise --duration 2 2>/dev/null)"
test "$(ffprobe -v error -select_streams a -show_entries stream=index -of csv=p=0 "$SEP" | wc -l)" = 2
test "$(stat -c %a "$SEP")" = 600
MIX="$("$P" record --mic "$WORK/voce.wav" --system "$WORK/fond.mp3" --duration 2 2>/dev/null)"
test "$(ffprobe -v error -select_streams a -show_entries stream=index -of csv=p=0 "$MIX" | wc -l)" = 1
test -s "$("$P" blur "$MIX" 100,100,300x200)"
test -s "$("$P" audio-fix "$MIX")"
test -s "$("$P" frame "$MIX" --padding 8 --color 0f766e)"
JOINED="$("$P" join "$MIX" "$SEP")"
awk -v d="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$JOINED")" 'BEGIN { exit !(d > 3.5 && d < 4.8) }'
printf 'WEBVTT\n\n00:00.000 --> 00:01.500\nTest ăîâșț\n' > "${MIX%.mp4}.vtt"
test -s "$("$P" subtitles "$MIX")"
test -s "$("$P" convert "$MIX" webp)"
"$P" beautify "$WORK/out/captura.png" --out "$WORK/out/incadrat.png" >/dev/null
test -s "$WORK/out/incadrat.png"
"$P" qr "http://exemplu.ro/v/abc" | grep -q "█"
GREEN="$("$P" record --mode screen-cam --cam "$WORK/cam.mp4" --effect greenscreen --duration 1 2>/dev/null)"
test -s "$GREEN"
ONCE="$("$P" share "$MIX" --max-views 1 --no-download 2>/dev/null)"; OT="${ONCE##*/}"
"$P" serve 2>/dev/null &
SRV=$!
sleep 1
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' "$BASE/f/$OT")" = 403
PAGE="$(curl -s --noproxy '*' -H 'Accept-Language: de-DE' "$BASE/v/$OT")"
echo "$PAGE" | grep -q 'lang="de"'
if echo "$PAGE" | grep -q 'dl=1'; then echo "pagina nu trebuia să ofere descărcarea"; exit 1; fi
test "$(curl -s --noproxy '*' -o /dev/null -w '%{http_code}' "$BASE/v/$OT")" = 410
kill -INT $SRV; wait $SRV 2>/dev/null || true
echo "10. motor nativ, sunet PCM intern, scenă, evidențiere, HTTPS, OCR"
NAT="$("$P" record --native --duration 2 --region 0,0,640x360 2>/dev/null)"
test "$(ffprobe -v error -select_streams v -show_entries stream=codec_name,width,height -of csv=p=0 "$NAT")" = "mjpeg,640,360"
printf '{"output_dir":"%s","countdown_secs":0,"copy_link":false,"system_audio":{"device":"pelicula-ton"}}' "$WORK/out" > "$PELICULA_HOME/settings.json"
TONE="$("$P" record --duration 2 2>/dev/null)"
test "$(ffprobe -v error -select_streams a -show_entries stream=index -of csv=p=0 "$TONE" | wc -l)" = 1
LEVEL="$(ffmpeg -hide_banner -i "$TONE" -af volumedetect -vn -f null - 2>&1 | sed -n 's/.*mean_volume: \(-\?[0-9]*\).*/\1/p')"
test "$LEVEL" -gt -40
printf '{"output_dir":"%s","countdown_secs":0,"copy_link":false}' "$WORK/out" > "$PELICULA_HOME/settings.json"
printf '{"canvas":{"width":800,"height":450,"background":"102030"},"layers":[{"kind":"screen","x":0,"y":0,"w":800},{"kind":"camera","source":"%s","x":600,"y":290,"w":180,"circle":true},{"kind":"text","text":"Lecția 1 — ăîâșț","x":20,"y":20,"size":28,"color":"ffffff","background":"aa0000","padding":8}]}' "$WORK/cam.mp4" > "$WORK/scena.json"
SCN="$("$P" record --scene "$WORK/scena.json" --duration 2 2>/dev/null)"
test "$(ffprobe -v error -select_streams v -show_entries stream=width,height -of csv=p=0 "$SCN")" = "800,450"
printf '[{"t_ms":500,"type":"click","x":200,"y":150,"button":1},{"t_ms":900,"type":"key","label":"Ctrl+S"}]' > "${MIX%.mp4}.evenimente.json"
test -s "$("$P" highlight "$MIX")"
"$P" serve --tls 2>/dev/null &
SRV=$!
sleep 2
LINK="$("$P" share "$MIX" 2>/dev/null)"
test "$(curl -sk --noproxy '*' -o /dev/null -w '%{http_code}' "https://127.0.0.1:7878/v/${LINK##*/}")" = 200
kill -INT $SRV; wait $SRV 2>/dev/null || true
if command -v tesseract >/dev/null; then
  ffmpeg -hide_banner -loglevel error -y -f lavfi -i color=c=white:s=900x200 -frames:v 1 -update 1 "$WORK/alb.png"
  printf '[{"kind":"text","at":[40,50],"text":"PELICULA 2026","size":90,"color":[0,0,0,255]}]' > "$WORK/text.json"
  "$P" annotate "$WORK/alb.png" "$WORK/text.json" --out "$WORK/cu-text.png" >/dev/null
  "$P" ocr "$WORK/cu-text.png" | grep -q "PELICULA"
fi
echo "TOATE VERIFICĂRILE AU TRECUT"
