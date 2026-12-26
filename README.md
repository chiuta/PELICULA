# PELICULA

**Înregistrare de ecran, capturi adnotate și partajare auto-găzduită — în Rust, fără cont, fără nor, fără urmărire.**

<!-- langbar -->
Română · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA este o implementare *clean-room*, scrisă de la zero, a categoriei de
programe „înregistrez ecranul și trimit imediat un link”. Diferența de fond:
linkul duce la **calculatorul sau serverul tău**, nu la norul altcuiva.

> Stare: `0.1.0-alpha.11`. Verificat cap-coadă pe Linux/X11. Windows și macOS
> sunt scrise și acoperite de teste unitare, dar **nu au fost încă rulate pe
> mașini reale** — vezi [Limitări cunoscute](#limitări-cunoscute).

## Ce face

| Funcție | Cum este făcută în PELICULA |
|---|---|
| Înregistrare dintr-un clic, fără limită de timp | `pelicula record` / butonul din interfață; durata maximă e opțională |
| Ecran întreg, un monitor, o zonă aleasă cu mouse-ul, o fereastră | selector de zonă pe captură înghețată; `--region`, `--monitor`, `--window` |
| Microfon + sunetul calculatorului, mixate | surse alese în interfață sau `--mic`, `--system` |
| Cameră web: doar camera sau ecran + cameră (imagine în imagine) | colț și mărime reglabile |
| Capturi de ecran cu adnotări | săgeată, linie, dreptunghi, elipsă, evidențiere, pixelare, creion, text, pași numerotați |
| Link de partajare copiat în clipboard | server HTTP propriu, jeton aleator de 128 de biți |
| Acces privat | parolă pe link (Argon2id), termen de expirare, retragere |
| Cine a vizionat, când și cât timp | statistică locală pe fiecare link |
| Cod de încorporare | `<iframe>` către pagina de redare |
| Etichete și colecții | bibliotecă locală cu căutare |
| Criptare | XChaCha20-Poly1305 pe blocuri, cu parolă, pentru fișierele din bibliotecă |
| Dictare / transcriere | subtitrări `.vtt` generate local printr-un executabil whisper.cpp (opțional) |
| Windows, macOS, Linux; 27 de limbi | ro, en, fr, it, es, pt, de, hu + 19 limbi adăugate în alpha.5 (vezi mai jos) |

### În plus față de categoria de bază

- **Pauză și reluare** (segmente lipite fără recodificare).
- **Tampon de reluare**: înregistrează continuu și salvează doar ultimele N secunde.
- **Transmisie live RTMP** către propriul server (PeerTube, Owncast etc.).
- **GIF animat** cu paletă optimizată, **tăiere** fără recodificare, **conversie** MP4/WebM/MKV, **extragere audio**, **schimbarea vitezei**.
- **Numărătoare inversă**, ascunderea cursorului, FPS și calitate reglabile, codificare hardware (NVENC, QSV, VideoToolbox) cu degradare automată.
- **Înregistrare doar audio.**
- **Efecte pentru cameră** (16, combinabile): oglindă, alb-negru, sepia, contururi, film vechi etc.
- **Orice sursă drept cameră**: un fișier video, o imagine sau un flux de rețea; cameră rotundă în imaginea-în-imagine.
- **Fotografie cu camera** (`pelicula photo`).
- **Cameră de rețea**: imaginea în direct ca MJPEG prin HTTP, pentru browser sau VLC, mai mulți clienți deodată.
- **Cameră virtuală** pe Linux (v4l2loopback): ecranul sau camera cu efecte apar ca o cameră în alte programe.
- **Transmisie către mai multe destinații RTMP** deodată.
- **Recuperare** după o oprire forțată (`pelicula recover`).
- **Scurtături globale** în interfața grafică: Ctrl+Alt+F9 pornește/oprește, Ctrl+Alt+F10 pauză, Ctrl+Alt+F8 captură.
- **Sunet**: reducerea zgomotului pe microfon, microfon și sunet de sistem pe piste separate, fișier sau flux ca sursă audio.
- **Prelucrări noi**: estomparea unei zone, siglă, subtitrări arse în imagine, curățarea sunetului, încadrare pe fundal, lipirea clipurilor, animații APNG/WebP.
- **Editor**: acoperire opacă (pentru date sensibile), reflector, „refă”, încadrare cu colțuri rotunjite și umbră.
- **Partajare**: cod QR, număr limitat de vizionări, pagină fără buton de descărcare, viteză de redare, pagină în limba vizitatorului.
- **HTTPS integrat** pentru partajare și camera de rețea (`pelicula serve --tls`), cu certificat propriu.
- **Scene**: ecran, mai multe camere, imagini și text așezate pe o pânză (`pelicula record --scene scena.json`).
- **Evidențierea clicurilor și a scurtăturilor apăsate** (`--clicks --keys`), **captură lungă cu derulare** (`scroll-shot`), **OCR** pe capturi (`ocr`, cere tesseract).
- **Editor vizual de tăiere** în interfață, cu film de miniaturi.
- **Motor nativ fără FFmpeg** pe Linux (`record --native`; capturile de ecran nu mai cer FFmpeg).
- **Pachete**: AppImage, pachet în format PortableApps, DMG (vezi `packaging/`).
- **Siguranță**: fișierele produse sunt private (0600), pornirea este refuzată când discul e aproape plin, pornire programată, mărime maximă de fișier, ecran verde pentru cameră.
- **Încărcare pe infrastructura proprie**: WebDAV (Nextcloud) sau un punct HTTP personalizat.
- **Control din alt proces**: `pelicula stop|pause|resume|toggle|cancel` — se leagă la scurtăturile globale ale sistemului.
- **Rezistență la întreruperi**: se înregistrează în Matroska și se mută în MP4 abia la final; dacă finalizarea eșuează, segmentul brut rămâne pe disc.
- **Mod portabil**: un dosar `Data/` lângă executabil ține setările și biblioteca.
- **Ghid, transcript, căutare, proveniență, bilet** (CLI): `guide` (pași cu cadre din clicurile înregistrate), `words` + `edit-text` (montaj prin ștergerea cuvintelor), `index` + `find` (căutare în textul de pe ecran), `zoom --voice`, `compact --score`, `record --deny-window`, `sign` + `verify` (semnătură Ed25519 locală, **nu C2PA**), `ticket` + `fetch` (transfer direct, o descărcare, criptat; `relay` pentru NAT, fără hole punching). Detalii și limite în CHANGELOG.
- **Încă opt**: `bundle` (pachet cu lista a ce nu s-a făcut), `ramp` (viteză adaptivă), `seal` + `verify-chain` (lanț de blocuri semnat), `guide --check` (ghid verificat pe ecran viu), `describe` și `narrate` (descriere WebVTT și voce locală), curba de reținere în `stats`, `record-safe` (acoperire la sursă, Linux/X11). Limite în CHANGELOG.
- **Încă opt (a treia rundă)**: `guide --check --junit`, `verifica.html` în pachet, `audit-redact`, `guide-diff`, `anchor` / `verify-anchor` (RFC 3161), `dub` (subtitrări și voce în mai multe limbi), `record-safe --seif` + `restore-safe`, `guide-branch` (ghid interactiv cu ramuri). Limite în CHANGELOG.
- **Încă opt (a patra rundă)**: `guide-quiz`, `guide-policy`, `audio-description`, `guide-scorm`, `guide-track` + `heatmap`, `guide --check --raport` + `guide-heal`, `cosign-key` / `cosign` / `verify-cosign`; butoane în GUI pentru ele (fără `heatmap`). Limite în CHANGELOG.
- **Documentație**: [docs/GHIDURI.md](docs/GHIDURI.md) (ro) și [docs/GUIDES.en.md](docs/GUIDES.en.md) (en) descriu ghidurile, dovezile și accesul local pentru IA.
- **Încă opt (a cincea rundă)**: `--pronuntie`, `guide-hotspot`, `guide-versions`, `guide-access`, `c2pa-manifest`, `fingerprint` + `match-copy`, `mcp`, `coach`; butoane în GUI pentru demo și amprentă. Limite în CHANGELOG.

### Nou în alpha.6: ghiduri și dovezi

Înregistrați o procedură o singură dată. PELICULA o face ghid pas cu pas, quiz, demo interactiv sau pachet SCORM și o ține la zi, totul pe calculatorul dumneavoastră.

- **Ghiduri, quiz-uri și demo-uri interactive.** Pași din clicurile și tastele dumneavoastră, cu textul de pe ecran drept etichetă; ghid HTML, quiz, demo „apăsați locul potrivit”, pachet SCORM, istoric de versiuni, verificări de accesibilitate și audiodescriere.
- **Dovada că o înregistrare este a dumneavoastră.** Proveniență semnată, lanț de blocuri sigilat, ancoră de timp, mai multe semnături de la persoane diferite, o amprentă perceptuală care recunoaște o copie recodată și un manifest C2PA pentru c2patool. PELICULA nu semnează C2PA singură.
- **Ghid în direct și acces local pentru IA.** Coach-ul citește ecranul real și spune la ce pas ați ajuns; un server MCP local, doar pentru citire, lasă un asistent AI să vă citească ghidurile fără ca ele să plece de pe calculator.

📖 Documentație: [GHIDURI.md](docs/GHIDURI.md)

🔒 Versiunea 0.1.0-alpha.8 vine după un audit de securitate adversarial: verificare strictă a semnăturilor la cosemnături, sare nouă a cheii la fiecare transfer cu bilet, limite pe releu, frână la ghicirea parolei pentru linkurile partajate și acoperire mai completă a IBAN-urilor și parolelor.

⬇️ [Descarcă PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS (neverificate pe mașini reale) · Android și iOS (variante mobile, vezi [mobile/README.md](mobile/README.md); neverificate pe dispozitive reale)

🔎 **Versiune nouă:** `pelicula check-update` sau butonul „Caută versiune nouă” din Setări. Contactează `api.github.com` (care vede adresa IP) numai când cereți, nu la pornire; nu descarcă și nu instalează nimic. Pe telefon, butonul doar deschide pagina de lansări în browser.

### Limbi (alpha.5)

Interfața, acest README și pagina de prezentare există în 27 de limbi: ro, en,
fr, it, es, pt, de, hu și, adăugate în alpha.5, limbile minorităților naționale
din România — uk, rmy, tr, crh, ru, sr (chirilică), sk, bg, hr, el, yi (de la
dreapta la stânga), cs, pl, hy, rue, sq, mk — plus esperanto (eo) și latină
(la). Interfața grafică încorporează fontul DejaVu Sans, ca armeana și idișul
să se afișeze pe orice sistem.

## Instalare

Este nevoie de [FFmpeg](https://ffmpeg.org) în `PATH`, lângă executabil sau indicat în Setări.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
# target/release/pelicula       — linia de comandă
# target/release/pelicula-gui   — interfața grafică
pelicula doctor                 # verifică mediul
```

## Folosire rapidă

```bash
pelicula record                              # tot ecranul, până la Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula record --replay                     # la `pelicula stop` salvează ultimele secunde
pelicula record --stream rtmp://server/live/cheie

pelicula record --mode screen-cam --effect mirror --effect sepia --circle
pelicula record --mode cam --cam prezentare.mp4 --netcam    # cameră de rețea la http://…:8090/
pelicula record --virtual-cam                # Linux, cere modulul v4l2loopback
pelicula record --mic default --system default --separate-audio --denoise
pelicula record --start-at 14:30 --duration 3600 --max-size 2000
pelicula blur a1b2 100,50,400x120            # ascunde definitiv o zonă din clip
pelicula subtitles a1b2 && pelicula audio-fix a1b2 && pelicula frame a1b2
pelicula join a1b2 c3d4                      # lipește clipuri
pelicula beautify captura.png                # captură pe fundal, cu umbră
pelicula share a1b2 --max-views 3 --no-download --qr
pelicula record --clicks --keys              # inel la fiecare clic, scurtăturile apăsate
pelicula scene-example > scena.json && pelicula record --scene scena.json
pelicula record --native --region 0,0,1280x720    # fără FFmpeg: doar imagine, AVI
pelicula scroll-shot 100,100,800x600         # captură lungă (Linux/X11)
pelicula ocr captura.png --lang ron          # cere tesseract cu datele limbii
pelicula serve --tls                         # HTTPS cu certificat autosemnat
pelicula photo --effect gray                 # fotografie cu camera
pelicula effects                             # lista efectelor
pelicula recover                             # după o pană de curent

pelicula shot --delay 3                      # captură după 3 secunde
pelicula shot --annotate forme.json          # captură cu adnotări

pelicula library list '#tutorial'
pelicula gif a1b2 --width 640                # elementele se pot numi prin prefixul identificatorului
pelicula trim a1b2 5 42.5                    # exact la cadru; --fast copiază fără recodificare
pelicula encrypt a1b2                        # parola: PELICULA_PASSWORD sau întrebare

pelicula share a1b2 --hours 48 --password -  # parola din PELICULA_PASSWORD sau cerută, nu din lista de procese
pelicula serve                               # servește linkurile
pelicula links                               # vizionări, vizitatori, timp vizionat
```

Scurtături în interfața grafică: **F9** pornește/oprește, **F10** pauză, **F8** captură.
Pentru scurtături valabile în tot sistemul, legați `pelicula toggle` și `pelicula stop`
la combinațiile dorite din setările mediului de lucru.

### Partajarea, pe scurt

Linkurile sunt servite de PELICULA însăși (implicit portul 7878), în rețeaua
locală. Pentru acces din internet puneți în față propriul proxy invers cu HTTPS
(Caddy, nginx, YunoHost) sau un tunel; parola linkului călătorește ca „Basic
auth”, deci **în afara rețelei locale folosiți numai HTTPS**. Alternativ,
încărcați fișierul pe WebDAV-ul propriu și trimiteți acea adresă.

Despre vizitatori se păstrează implicit doar un pseudonim nereversibil, nu
adresa IP. După cinci parole greșite, adresa respectivă așteaptă un minut.
Adresa camerei de rețea conține un jeton aleator: o vede doar cine primește adresa.
Pentru date sensibile din capturi folosiți unealta **Acoperire**, nu pixelarea, care poate fi inversată.

## Arhitectură

```
crates/pelicula-core   nucleu: comenzi de captură, înregistrare, adnotare, bibliotecă, criptare, partajare, i18n
crates/pelicula-cli    binarul `pelicula`
crates/pelicula-gui    binarul `pelicula-gui` (egui/eframe)
scripts/e2e.sh         test cap-coadă într-un afișaj virtual
```

Captura și codificarea sunt făcute de FFmpeg, pornit ca proces extern (x11grab
pe Linux, gdigrab/dshow pe Windows, AVFoundation pe macOS). Restul — construirea
comenzilor, segmentele, rasterizorul de adnotări, serverul de partajare,
criptarea — este cod Rust propriu.

## Limitări cunoscute

- **Windows și macOS nu au rulat niciodată.** De la alpha.4 tot codul trece verificarea de compilare pentru ambele (`scripts/cross-check.sh`), dar prima rulare reală vă aparține; rapoartele sunt binevenite.
- **Wayland**: captura obișnuită folosește X11. Există o cale prin portalul sistemului (`pelicula record --wayland`, doar în construcția cu `--features wayland`, cere GStreamer), dar **nu a fost rulată niciodată**; până la confirmare, folosiți o sesiune Xorg.
- **Sunetul calculatorului**: pe Linux merge direct (monitorul PulseAudio/PipeWire). Pe Windows se ia nativ prin WASAPI când nu există „Stereo Mix” (cod neverificat la rulare). Pe macOS cere un dispozitiv de buclă precum BlackHole.
- **Camerele reale, microfonul, sunetul de sistem, camera virtuală și transcrierea** nu au putut fi verificate în mediul de construcție (fără dispozitive); căile lor sunt acoperite doar de teste pe comenzile generate. Efectele și imaginea-în-imagine au fost verificate cu un fișier folosit drept cameră, iar RTMP cu un server local.
- **Scorul perceptual** (`compact --score`) a fost verificat doar cu SSIM; calea VMAF nu a rulat (FFmpeg-ul de test nu are libvmaf). **Paza ferestrelor** a fost verificată pe X11; pe Windows și macOS nu a rulat. Ghidul, indexul și căutarea depind de tesseract, iar editarea prin transcript de whisper.cpp (neverificat aici cu un model real; testele folosesc timpi dați).
- Lista completă a problemelor cunoscute este în [AUDIT.md](AUDIT.md).
- **Scurtăturile globale** din interfață sunt înregistrate la sistem, dar declanșarea lor nu a putut fi verificată în mediul de construcție; ca rezervă, legați `pelicula toggle` și `pelicula stop` în setările sistemului.
- Minimizarea ferestrei la înregistrare depinde de administratorul de ferestre.
- Traducerile (interfață, README, pagină de prezentare) în toate limbile în afară de română și engleză sunt asistate de IA și **nerevizuite de vorbitori nativi**; cel mai puțin sigure: rmy, crh, yi, rue, eo, la. Corecturile sunt binevenite.

## Foaie de parcurs

Funcțiile din „Ce face” (inclusiv TLS integrat, scene, evidențierea clicurilor, captura cu derulare, OCR, editorul de tăiere, pachetele PortableApps/AppImage/DMG, scurtăturile globale și pagina `pelicula.chiuta.ro`) **sunt scrise în cod**; ce nu e verificat la rulare este spus în [Limitări cunoscute](#limitări-cunoscute). Ce rămâne de făcut:

- rularea și validarea pe Windows și macOS reale, inclusiv sunetul de sistem (WASAPI, BlackHole) și pachetele DMG/PortableApps;
- confirmarea căii Wayland (portal + GStreamer/PipeWire) și a scurtăturilor globale pe sisteme reale;
- verificarea cu camere, microfoane și cameră virtuală reale, și a transcrierii cu un model whisper.cpp real;
- revizuirea traducerilor de către vorbitori nativi.

## Licență și proveniență

[Apache-2.0](LICENSE). Vezi [CLEANROOM.md](CLEANROOM.md) pentru regulile de
proveniență și [NOTICE](NOTICE) pentru componentele terțe. Numele produselor
altor firme sunt mărci ale deținătorilor lor și apar doar ca termen de comparație.

Parte din familia de aplicații „fără frontiere” de pe [chiuta.ro](https://chiuta.ro).

## Calitate și securitate

Verificări rulate local (18 dec. 2026):

- cargo fmt --check: ok; clippy și test: nerulate (depășire de timp în mediul de verificare).
- `cargo audit`: nerulat (nu este instalat în mediul de verificare); dependențele sunt urmărite prin Dependabot.
- Raportarea vulnerabilităților: vezi [SECURITY.md](SECURITY.md) (alexio@trom.tf).
