# Împachetarea PELICULA

Trei scripturi, toate cu aceeași formă: `<dosar-binare> <versiune> [dosar-ieșire]`
(ieșirea implicită este `dist/`, ignorat de git). Versiunea poate avea prefixul `v`.

| Script | Rezultat | Unde rulează |
|---|---|---|
| `scripts/package-appimage.sh` | `PELICULA-<versiune>-x86_64.AppImage` (+ `.sha256`) | Linux x86_64 |
| `scripts/package-portable.sh` | `PELICULAPortable_<versiune>.zip` | oriunde există bash (în CI: Windows, Git Bash) |
| `scripts/package-dmg.sh` | `PELICULA-<versiune>-macos-<arh>.dmg` | numai macOS |

```bash
cargo build --workspace --release
scripts/package-appimage.sh target/release 0.1.0-alpha.3
```

**Niciun pachet nu conține FFmpeg.** PELICULA îl pornește ca proces extern.
Motivele: FFmpeg are altă licență decât Apache-2.0 (LGPL sau GPL, după cum a
fost compilat — o versiune cu x264 este GPL), iar distribuirea lui ne-ar obliga
să publicăm sursele și opțiunile exacte de compilare; în plus ar adăuga
aproximativ 80–100 MB la un pachet de sub 10 MB.

## Linux — AppImage

- `linux/AppRun`: fără argumente pornește interfața grafică; `cli …` (sau o
  legătură simbolică numită `pelicula` către AppImage) pornește linia de comandă.
- **Mod portabil**: dacă lângă fișierul AppImage există dosarul
  `<nume fișier AppImage>.Data` (are prioritate) sau `Data`, `AppRun` pune
  `PELICULA_HOME` pe el. Un `PELICULA_HOME` deja stabilit de utilizator rămâne neatins.
- **FFmpeg**: instalați-l din distribuție (`sudo apt install ffmpeg`,
  `sudo dnf install ffmpeg` etc.) — este găsit în `PATH`. Alternativ, puneți un
  executabil `ffmpeg` (sau `ffmpeg/ffmpeg`) lângă fișierul AppImage: `AppRun` îl
  indică prin `PELICULA_FFMPEG`. Verificare: `./PELICULA-…AppImage cli doctor`.
- Nu sunt incluse biblioteci de sistem: binarele depind dinamic doar de glibc
  (versiunea minimă este cea a mașinii pe care s-a compilat — în CI,
  Ubuntu 26.04, deci AppImage-ul **nu** pornește pe distribuții mai vechi), iar
  interfața încarcă la rulare bibliotecile X11/Wayland/OpenGL ale sistemului.
- Unelte: `appimagetool` 1.9.0 este descărcat de pe GitHub, verificat că este
  ELF și păstrat în `~/.cache/pelicula-packaging` (`PELICULA_PKG_CACHE`).
  Runtime-ul type2 este descărcat de appimagetool din lansarea sa „continuous”
  (nefixată); pentru construcții reproductibile dați `APPIMAGE_RUNTIME_FILE`.
  appimagetool cere `desktop-file-validate` (pachetul `desktop-file-utils`);
  `PELICULA_SKIP_DESKTOP_VALIDATE=1` sare peste validare acolo unde pachetul nu
  poate fi instalat. `appstreamcli validate` rulează dacă este instalat.
- AppImage-ul nu este semnat și nu conține informații de actualizare (zsync).

## Windows — structură PortableApps.com Format

```
PELICULAPortable/
  PELICULAPortable.cmd        lansator: interfața grafică
  PELICULAPortable-cli.cmd    lansator: linia de comandă
  help.html
  App/AppInfo/appinfo.ini, appicon.ico, appicon_16.png, appicon_32.png, appicon_128.png
  App/PELICULA/pelicula.exe, pelicula-gui.exe
  App/ffmpeg/                 gol; aici se pune ffmpeg.exe
  Data/                       setări și bibliotecă
  Other/Source/               licență, NOTICE, README
```

**Cum funcționează modul portabil.** Programul caută `Data` *lângă executabil*,
adică ar căuta `App\PELICULA\Data`, nu `Data` de la rădăcină. De aceea pornirea
se face prin lansatoarele `.cmd`, care stabilesc `PELICULA_HOME=%~dp0Data` și,
dacă există `App\ffmpeg\ffmpeg.exe`, `PELICULA_FFMPEG`. Pornit direct,
`App\PELICULA\pelicula-gui.exe` funcționează, dar își ține datele în `%APPDATA%`.

**Ce nu este.** Nu este un instalator oficial `.paf.exe`, nu conține
PortableApps.com Launcher și nu este verificat de PortableApps.com. Abateri de
la specificație: `[Control] Start` indică un `.cmd`, nu un `.exe`, deci meniul
PortableApps.com Platform nu va afișa aplicația. Dacă în `<dosar-binare>` există
un `PELICULAPortable.exe` (un lansator propriu, deocamdată inexistent), scriptul
îl pune la rădăcină și îl trece în `Start`.

`PackageVersion` se obține din versiune: `0.1.0-alpha.3` → `0.1.0.3`, `1.2.3` → `1.2.3.0`.

## macOS — DMG

`package-dmg.sh` construiește `PELICULA.app` (`Contents/MacOS/pelicula-gui` și
`pelicula`, `Info.plist` din `macos/Info.plist.in`, `PELICULA.icns` făcut cu
`iconutil`, texte localizate ro/en) și un DMG comprimat cu legătură către
`/Applications`.

- **Nesemnat și nenotarizat.** Scriptul aplică doar o semnătură ad-hoc. La
  prima pornire: clic dreapta → Open; pe macOS 15+: Configurări sistem →
  Intimitate și securitate → „Open Anyway”.
- **FFmpeg**: `brew install ffmpeg`. Aplicațiile pornite din Finder nu moștenesc
  `PATH`-ul din terminal, așa că `Info.plist` adaugă prin `LSEnvironment`
  `/opt/homebrew/bin`, `/usr/local/bin` și `/opt/local/bin`.
- `NSScreenCaptureUsageDescription` este doar informativ; permisiunea
  „Înregistrare ecran” o cere sistemul la prima captură.
- `scripts/package-dmg.sh --plist-only <versiune> [fișier]` generează doar
  `Info.plist` și merge pe orice sistem (folosit în CI pe Linux).
- Scriptul nu a fost încă rulat pe un Mac real; prima rulare va fi în
  fluxul de lansare.

## Pictograma

`icons/pelicula.svg` este un desen original (cadru de film cu vizor și punct de
înregistrare), sub aceeași licență ca proiectul. PNG-urile și `appicon.ico` din
`icons/` sunt generate cu `packaging/make-icons.sh` (rsvg-convert + Pillow) și
păstrate în depozit, ca împachetarea să nu aibă nevoie de un rasterizor.
