# Jurnal de modificări

## Nelansat

- Windows: două operații simultane pe aceeași bibliotecă sau pe lista de linkuri (ex. interfața grafică și linia de comandă) puteau da „Access is denied” când una tocmai elibera zăvorul; acum se reîncearcă (găsit de CI).

## 0.1.0-alpha.11 — 2026-12-26

- Verificare manuală a versiunii noi: `pelicula check-update` și butonul „Caută versiune nouă” din Setări. Contactează `api.github.com` (care vede adresa IP) numai la cerere, niciodată la pornire sau în fundal; nu descarcă și nu instalează nimic. Spune „ai cea mai nouă versiune”, „există versiunea X” cu legătura spre lansări sau de ce nu a putut verifica. Ciornele de lansare nu se iau în seamă; dacă nu există lansări publicate, se folosesc etichetele.
- Android și iOS: în Setări, butonul „Caută versiune nouă” doar deschide pagina de lansări în browser (aplicațiile nu au nevoie de permisiunea de internet). Versiunea afișată pe Android este aceeași cu a aplicației de calculator.
- Pagina de prezentare (`site/build.py`): adresă canonică, variantele pe limbi (`hreflang`, fiecare limbă are adresa ei), Open Graph cu captura de ecran a limbii, `twitter:card`, politică de referrer și date structurate `SoftwareApplication`; `robots.txt` și `sitemap.xml` generate odată cu paginile.
- CI: acțiunile GitHub sunt fixate pe SHA-ul complet al versiunii folosite.

## 0.1.0-alpha.10 — 2026-12-12

- Marker de ecran (funcțiile unui marker de ecran, scrise clean-room din descrierea publică): fila „Captură” → „Marker pe ecran înghețat” (sau `pelicula marker`) îngheață ecranul și deschide o fereastră pe tot ecranul cu creion, evidențiator, linie, săgeată, dreptunghi, elipsă (umplute opțional), bifă, text, radieră, 8 culori, grosime, anulare/refacere, ștergere totală (reversibilă), zoom pe 6 niveluri, lupă, Shift pentru 45°/pătrat, salvare PNG, clipboard și tipărire. `pelicula marker-render imagine note.json ieșire.png` aplică adnotările fără interfață. Crate nou `pelicula-marker`; texte în 27 de limbi.

## 0.1.0-alpha.9 — 2026-12-12

- Pagina de prezentare: butoane de descărcare pe platforme chiar în prima secțiune și film demonstrativ de ~30 s în fiecare din cele 27 de limbi (`site/film.py` îl randează din pagina reală și din capturile de ecran).
- Primire de la telefon: o încărcare încheiată putea fi suprascrisă de o alta cu același nume (cursă la redenumire; găsită de CI). Acum fișierul final nu se suprascrie niciodată.
- Audit, runda 2: antetul seifului `redactlive` este validat (dimensiuni și fps), iar coordonatele zonelor nu mai pot depăși i32.
- Audit, runda 2: `c2pa-manifest` pasa lui `c2patool` CALEA certificatului în `C2PA_PRIVATE_KEY` (care cere conținutul cheii) și, fără cheie, `c2patool` ar fi folosit certificatul de TEST inclus în el. Acum cere `--cert` și `--cheie` (PEM, ES256) și le dă prin definiția de semnare scrisă într-un dosar privat temporar.
- Pagina de prezentare și README-urile (27 de limbi): secțiune „Descarcă” cu legături directe pe platforme (Linux AppImage și tar.gz, Windows zip și Portable, macOS dmg, Android APK). Legăturile vin din `site/latest.json`; după fiecare lansare rulați `python3 site/latest.py && python3 site/build.py`. (`/releases/latest` nu merge pentru versiunile alpha, care sunt „prerelease”.)

## 0.1.0-alpha.8 — 2026-12-11

Audit adversarial (11 dec 2026), reparat:
- Cosemnături, proveniență, amprentă și lanț de blocuri: verificare strictă Ed25519. Înainte, opt chei de ordin mic cu semnătură zero treceau drept aprobări valide pentru orice clip, deci `verify-cosign --prag` putea fi trecut fără niciun aprobator real.
- Bilet: fiecare conexiune are o sare nouă; o reluare după o cădere nu mai refolosește aceeași cheie și aceleași nonce-uri pe date posibil diferite. Fișierul parțial se creează exclusiv. Biletele alpha.6 nu sunt compatibile cu alpha.7+.
- Releu: salut cu limită totală de 10 s, cel mult 256 de saluturi simultane, 8 oferte per adresă, transfer închis după 2 minute fără octeți (înainte, un client putea bloca cele 64 de locuri).
- Partajare cu parolă: încercarea se numără înainte de verificare (o rafală paralelă nu mai ghicește parola în bloc), IPv6 pe prefix /64, tabelă mărginită.
- Primire de la telefon: încărcarea se oprește la expirarea sesiunii.
- Server MCP: nu urmează linkuri simbolice din dosarul de ghiduri.
- Acoperire: IBAN tipărit în grupuri de 4 și etichete de parolă în încă 15 limbi.

## 0.1.0-alpha.7 — 2026-12-11

Corecturi pentru Windows și traduceri; fără funcții noi.
- CI verde pe Linux, macOS și Windows: scrierea audio are timp-limită, testele sunt portabile (căi, nume de fișier, UTF-8), testele Wayland rulează doar pe Unix.
- Ghidurile (`docs/GUIDES.<cod>.md`) în 27 de limbi, cu legături din toate README-urile.
- Ajutorul din linia de comandă (`--help`) tradus în toate cele 27 de limbi (asistat de IA, nerevizuit de vorbitori nativi).

## 0.1.0-alpha.6 — 2026-12-11

Trei runde de funcții noi (a treia, a patra și a cincea recenzie comparativă) pe lângă cele din alpha.5; 393 de teste automate. Pagina de prezentare și README-urile (27 de limbi) au o secțiune nouă despre ghiduri și dovezi.

### Încă opt funcții (din a cincea recenzie comparativă)
- `--pronuntie FIȘIER` (global) și `pronuntie.txt` din dosarul de date: dicționar de pronunție (`termen = pronunție`) aplicat textului înainte de voce (narare, dublaj, audiodescriere). Doar cuvinte întregi, fără deosebire între litere mari și mici.
- `guide-hotspot`: demo interactiv într-un HTML; cititorul apasă pe imagine locul clicului (zona NU e încadrată), greșelile se numără, pașii cu tastă cer „Am făcut”. Verificat în Chrome (clic greșit, apoi corecte).
- `guide-versions snapshot|history|show|publish|diff`: instantanee ale textului pașilor legate prin hash SHA-256 (`<clip>.versiuni.json`); o versiune veche modificată se vede cu numărul ei. Marcajul „publicat” nu intră în hash.
- `guide-access`: verifică o pagină HTML (lang, title, h1, viewport, alt la imagini), ieșire cu eroare pentru CI. Paginile generate (ghid, quiz, ramuri, demo) au acum `lang` și `dir`. Nu verifică contrastul și nu înlocuiește un cititor de ecran.
- `c2pa-manifest`: scrie `<clip>.c2pa.json` pentru `c2patool` și, dacă e instalat și s-a dat `--cert`, îl rulează. PELICULA NU implementează C2PA și NU semnează singură; `c2patool` nu a putut fi încercat în mediul de test, deci doar definiția a fost verificată.
- `fingerprint` și `match-copy`: amprentă perceptuală (dHash 17×16, o amprentă semnată Ed25519) și căutare a unei copii cu decalaj. Măsurat: pe un clip bogat în imagine, copia redusă la jumătate și recodată se regăsește 12/12, o copie tăiată 9/12, clipuri fără legătură 0/12. LIMITĂ: ecranele cu puțin text dau amprente aproape identice între clipuri diferite (2 biți diferență din 256), de aceea cadrele sărace nu se numără și, dacă nu rămân destule, comanda spune că nu poate decide.
- `mcp`: server MCP local, doar citire, pe stdin/stdout (`list_guides`, `get_guide`, `check_policy`); numele cerut trebuie să fie un `*.ghid*.html` din dosarul dat. Verificat cu mesaje JSON-RPC reale, nu cu un client MCP real.
- `coach`: ghid în direct pe ecranul real (OCR la câteva secunde) care spune la ce pas ați ajuns; nu mișcă mouse-ul. Verificat pe un ecran Xvfb cu Chrome; pașii fără etichetă se sar.
- GUI: butoanele „Demo interactiv” și „Amprentă perceptuală”.
- Textele de ajutor (`--help`) ale comenzilor noi nu sunt traduse încă în celelalte limbi; mesajele de rulare sunt traduse în toate cele 27.

### Încă opt funcții (din a patra recenzie comparativă)

- `guide-quiz`: quiz HTML din pașii ghidului („după pasul X, ce urmează?”), scor local, fără model de limbă.
- `guide-policy`: reguli (`interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`) aplicate pe ghid; ieșire cu eroare la încălcări (pentru CI).
- `audio-description`: scrie textul audiodescrierii (pas, etichetă OCR, zona ecranului în care s-a dat clic) și, dacă există voce locală, clipul cu voce. Elementele fără text nu pot fi descrise.
- `guide-scorm`: pachet SCORM 1.2 (ZIP scris de mână) cu ghid și quiz care raportează scorul. Probat cu un API SCORM fals în Chrome; nu cu un LMS real.
- `guide-track` și `heatmap`: ghid HTML care notează local pasul atins și exportă un JSON; `heatmap` adună fișierele. Nimic nu pleacă singur.
- `guide --check --raport` și `guide-heal`: raportul abaterilor și reînlocuirea porțiunii stricate cu o înregistrare nouă. Redarea clicurilor exista deja (`--check --replay`).
- `cosign-key`, `cosign`, `verify-cosign --prag M [--cheie PUB]`: aprobare cu mai multe chei Ed25519. Nu e integrată în `verifica.html`.
- Test: `help_strings_are_collected` rulează pe un fir cu stivă mai mare (enumul de comenzi a crescut).
- 53 de mesaje noi traduse în toate cele 27 de limbi (cele mai slabe: rmy, crh, yi, rue, eo, la). GUI: butoane pentru quiz, SCORM, ghid cu urmărire, audiodescriere, politică (dacă există `<clip>.reguli.txt`), aprobare și verificare cosemnături (cheia în dosarul de date) și reparare ghid (cu clipul marcat ca bază); butoanele nu au fost apăsate într-o sesiune grafică reală. `heatmap` rămâne doar în CLI.

- GUI: parolă mascată și bifa „Seif criptat” la înregistrarea sigură, „Readu zonele”, „Verifică ancora”, „Marchează clipul”, „Diferențe față de marcat” și „Ghid cu ramuri” (ultimele două cer două clipuri). `--junit` rămâne doar în CLI (pentru CI). Butoanele nu au fost apăsate într-o sesiune grafică reală.

- **Încă opt funcții** (din a treia recenzie comparativă):
  - `guide --check --junit raport.xml`: raport JUnit (pas = caz de test; abaterea e eșec) pentru integrare continuă.
  - `bundle` adaugă `verifica.html`: verificator autonom (SHA-256 și Ed25519 cu WebCrypto, fără rețea) cu manifestul și lanțul încorporate. Verificat cu un cod JS independent, pe clip intact și modificat. Unde browserul nu are Ed25519, spune „nu pot verifica”, nu tace.
  - `pelicula audit-redact`: OCR pe clipul FINAL; caută e-mail, IBAN, token, **CNP cu cifră de control**, telefon românesc, numere lungi. Raportul arată doar tipul, momentul și două litere. Pe un clip de probă: 4 găsiri în original, 0 după `redact`. **Zero găsiri nu dovedește că nu a rămas nimic** (OCR ratează text mic sau stilizat).
  - `pelicula guide-diff VECHI NOU`: pașii dispăruți și apăruți între două înregistrări (cel mai lung subșir comun, etichete tolerante la diacritice); iese cu eroare dacă diferă. Fără capturi alăturate.
  - `pelicula anchor` + `verify-anchor [--ca]`: ancorare externă RFC 3161; se trimite doar capătul lanțului (32 de octeți). Verificat cu o autoritate locală făcută cu openssl: amprentă, semnătura autorității (cu `--ca`) și cazul în care lanțul s-a schimbat. **Nu am putut încerca autoritatea implicită (freetsa.org)**: mediul nu are acces la ea. Fără `--ca` semnătura autorității NU se verifică și comanda spune asta.
  - `pelicula dub --langs ro,en,fr`: subtitrări WebVTT și clip narat pentru fiecare limbă; limbile fără voce locală primesc doar subtitrări. Se traduce formularea pașilor, **nu etichetele din interfața clipului**. Rulat cu ciot de voce (nu există motor TTS în mediul de test).
  - `record-safe --seif` + `restore-safe`: zonele acoperite se păstrează într-un seif criptat cu parolă (XChaCha20-Poly1305, Argon2id) și se pot readuce. **Seiful e o a doua copie a datelor sensibile**, oprită implicit; imaginea readusă trece printr-o a doua codificare cu pierderi. Verificat pe Xvfb: în clip nu se citește e-mailul și CNP-ul, după `restore-safe` se citesc; parolă greșită refuzată; seif trunchiat detectat.
  - `pelicula guide-branch A B…`: ghid interactiv dintr-un HTML, cu alegere de variantă unde înregistrările diferă și revenire pe calea comună. Verificat într-un Chrome real (Playwright): alegere, ramură, revenire, sfârșit, fără erori. Îmbinarea se bazează pe etichete OCR; etichete diferite pentru același buton dau ramuri false.
  - 53 de mesaje noi, traduse în toate cele 27 de limbi (automat; cele mai slabe: rmy, crh, yi, rue, eo, la). Nu am adăugat butoane în interfața grafică pentru aceste opt funcții.
- **Încă opt funcții** (din a doua recenzie comparativă):
  - `pelicula bundle`: dosar cu clip, ghid, descriere, index, transcript, proveniență și lanț, plus `CITESTE.txt` cu **ce NU s-a făcut** în față (tesseract lipsă, whisper neconfigurat, `--redact` necerut).
  - `pelicula ramp`: accelerează porțiunile în care ecranul stă nemișcat (`freezedetect`), revine la normal la clic/tastă, pătrat portocaliu ca indicator. Memoria crește cu clipul (graf `trim`+`concat`), maxim 40 de porțiuni.
  - `pelicula seal` + `verify-chain`: lanț de blocuri (1 MiB) semnat Ed25519; blocul scos sau mutat se vede, cu octetul. **Se calculează după înregistrare**, nu în timpul ei (FFmpeg rescrie antetul la sfârșit); dovedește integritatea, nu autenticitatea.
  - `pelicula guide --check [--replay]`: verifică pe ecran viu (X11) că eticheta de sub fiecare clic s-a păstrat; fără `--replay` doar primul clic, cu `--replay` redă clicurile (XTEST) și se oprește la prima abatere. Tastele nu se redau. Verificat pe Xvfb, inclusiv cazul cu abatere.
  - `pelicula describe` (+ `--speak`): pistă WebVTT din OCR și clicuri/taste. Fără model de vedere: doar text și poziții.
  - `pelicula narrate`: pașii ghidului citiți cu un motor de voce local (espeak-ng, espeak, `say`) și amestecați în clip; refuză limbile fără voce (rmy, crh, yi, rue). **Conducta a rulat doar cu un ciot de probă în loc de voce reală**: în mediul de test nu există niciun motor TTS.
  - Curba de reținere în `pelicula stats` (intervale de 10 s, doar de la 5 vizionări). Serverul avea deja vizionări și vizitatori; se adaugă intervalele redate.
  - `pelicula record-safe`: captură X11 în memorie, OCR pe eșantioane, zone sensibile înnegrite înainte de codificare; cadrele brute nu ating discul (imaginile ajung la tesseract pe stdin). Reduce riscul, nu îl elimină: text care apare între două eșantioane (~0,6 s la 5 fps) sau pe care OCR nu-l citește scapă; fără sunet; doar Linux/X11. Cu OCR rămas în urmă, cadrele ies complet negre. Verificat pe Xvfb: e-mailul nu se mai citește în clip, meniul rămâne.
  - Mesajele noi (61) sunt traduse în toate cele 27 de limbi (traduceri automate; cele mai slabe rămân rmy, crh, yi, rue, eo, la).
- **Opt funcții noi** (din recenzia comparativă):
  - `compact --score N` / `--crf N`: alege CRF-ul cel mai mare care atinge scorul pe 1–3 fragmente (căutare binară). **Verificat doar cu SSIM**: FFmpeg-ul din mediul de test nu are libvmaf, deci calea VMAF nu a rulat niciodată; fără libvmaf se folosește SSIM și se avertizează.
  - `record --deny-window TEXT` (și `deny_windows` în setări): pune înregistrarea în pauză cât fereastra activă conține textul (titlu sau clasă) și o reia singură. Verificat pe X11 (Xvfb); codul pentru Windows și macOS nu a fost rulat.
  - `pelicula guide`: ghid pas cu pas (HTML autonom sau `--markdown`) din clicurile și tastele înregistrate, cu cadre, zona clicului încadrată, etichete prin OCR și date sensibile acoperite. Tastele tipărite nu intră niciodată.
  - `pelicula words` + `edit-text`: transcriere cu timpi pe cuvânt (whisper.cpp), editare ștergând cuvinte din text sau `--fillers`; nedistructiv, doar ștergeri.
  - `pelicula index` + `find`: căutare în textul de pe ecran al clipurilor (OCR); cuvintele sensibile nu intră în index.
  - `zoom --voice`: apropie și la „aici”, „look here” etc. din narațiune.
  - `pelicula sign` / `verify`: amprentă SHA-256 și pași declarați, semnate Ed25519 cu o cheie locală. **Nu este C2PA** și nu dovedește autorul.
  - `pelicula ticket` / `fetch`: transfer direct, o singură descărcare, cu amprentă verificată. Criptat (ChaCha20-Poly1305, cheie din secretul biletului). `pelicula relay` + `ticket --relay ADRESĂ:PORT` pentru părți fără port deschis: releul vede doar octeți criptați; nu există hole punching și niciun releu public, releul trebuie pornit de cineva pe o adresă accesibilă (verificat doar local, între procese pe aceeași mașină).
  Interfața grafică: butoane „Ghid”, „Indexează”, „Semnează” și câmpul „Ferestre interzise” în Setări (compilate și testate prin teste de paritate; butoanele nu au fost apăsate într-o sesiune grafică reală).
  Mesajele noi sunt traduse în toate cele 27 de limbi (AI-asistat, fără verificare nativă).

- **Audit adversarial, reparații**: montajul și scoaterea pauzelor se fac acum într-o singură trecere (500 de segmente în 129 MB; înainte, 60 de segmente dintr-un clip de 20 de minute în 160×120 foloseau 1,9 GB), cu intervale semideschise și marcaje de timp deplasate exact (audio și video rămân sincrone); grafurile lungi merg printr-un fișier script, nu ca argument. `redact` analizează tot clipul (înainte, doar primele 30 de minute, fără avertisment) și ține cadrele într-un director privat 0700. `pair`: cota se scade atomic (două încărcări simultane o puteau depăși), încărcările cu același nume nu mai împart un fișier, fișierele se creează direct cu 0600, textele din pagină sunt escapate, jetonul se compară în timp constant. Nume de fișier care încep cu „-” merg în `compact`, `chapters`, `redact` și `zoom`. `compact` refuză un rezultat mai mare decât originalul și nu mai rupe parametrii x265 cu o cale Windows. Buton „Capitole” în interfață.

- **`pelicula chapters`**: împarte un clip în capitole după schimbările de scenă (euristic, titluri „Capitolul N”), fără recodificare; scrie capitolele în fișier și un `.vtt` alăturat. Funcționează în mp4, mkv, mov și webm. Verificat pe un clip cu 3 scene.

- Butonul de zoom din GUI urmărește acum și mișcarea cursorului, când înregistrarea a fost făcută cu `--cursor-track`. Blocarea fișierelor nu mai șterge o blocare proaspătă a altui proces. Avertizarea `pair` e tradusă în toate limbile.

- **`pelicula pair`**: primește fișiere de pe telefon — cod QR în terminal, iar telefonul trimite înregistrări din browser (fără aplicații) direct în folder și în bibliotecă. Jeton aleator de 128 de biți, sesiune cu expirare, limită de octeți, extensii permise; HTTP simplu doar în rețeaua locală. Aplicațiile Android/iOS nu s-au modificat. **Montaj în editorul vizual**: segmente adăugate din selecție, listate și șterse individual, apoi asamblate cu `cut`. Mesajul de avertizare al `pair` este tradus doar în română și engleză.

- **`pelicula-media`** (crate nou, Rust pur, fără dependențe): redimensionare, conversie RGBA→YUV420, estompare și suprapunere pe mai multe fire, cu teste și măsurători față de FFmpeg (`cargo run --release -p pelicula-media --example bench`). Nu înlocuiește FFmpeg: nu are containere și codecuri.

- **Cursor neted**: `record --cursor-track` notează poziția indicatorului (~20 Hz, doar la mișcare), iar `pelicula zoom` urmărește lin cursorul cât ține apropierea. **GUI**: butoane pentru scoaterea pauzelor, format vertical 9:16, auto-zoom pe clicuri și acoperirea datelor sensibile.

- **`pelicula silence`** scoate pauzele dintr-un clip (prag și durată reglabile, cu o gură de aer la margini); **`pelicula reframe <clip> 9:16|1:1|4:5`** refă clipul pentru rețele sociale, cu fundal estompat în loc de benzi negre. Mesajele noi (`redact`, `zoom`, `cut`, `silence`, `reframe`) sunt traduse în toate cele 27 de limbi (AI-asistat, fără verificare nativă).

- **Auto-zoom** (`pelicula zoom <clip>`): apropiere lină spre fiecare clic din `nume.evenimente.json` (creat de `record --clicks`), cu netezire exponențială; **montaj** (`pelicula cut <clip> --keep 0-5 --keep 12-20`): păstrează și lipește intervale, exact la cadru; **`compact --codec hw`**: codificator hardware (NVENC, QSV, AMF, VideoToolbox) cu revenire automată la software. Codificarea hardware nu a putut fi testată pe un GPU real; mesajele noi sunt traduse doar în română și engleză.

- **Estompare automată a datelor sensibile** (`pelicula redact <clip>`): OCR pe un cadru pe secundă; acoperă e-mailuri, numere de card, IBAN, chei/token-uri și valoarea de după „parola:” doar cât sunt vizibile. Euristică: verificați rezultatul. Butonul „Compact” în interfață; mesajele de comprimare sunt traduse în toate limbile (cele trei mesaje de `redact` rămân deocamdată doar în română și engleză).

- **Comprimare compactă** (`pelicula compact <clip> [--codec auto|x265|x264|av1] [--target-mib N] [--denoise]`): analizează clipul (cât din imagine se schimbă, cu `mpdecimate`) și alege singur codecul, CRF-ul, presetul și filtrele; ecranele statice primesc cadre variabile fără dubluri. Cu `--target-mib` se face codare în două treceri spre dimensiunea cerută. Optimizarea este euristică (analiză de conținut), nu o rețea neuronală. Mesajele noi sunt traduse doar în română și engleză deocamdată (restul folosesc textul român ca rezervă).

- Variante mobile: aplicație Android (telefon și tabletă; înregistrare, captură, bibliotecă, interfață adaptivă) și aplicație iOS (iPhone și iPad; extensie ReplayKit, bibliotecă), în 27 de limbi, cu CI propriu (`mobile/`). Netestate pe dispozitive reale.

- Mesajele din nucleu, linia de comandă, ajutorul și bibliotecile mici (≈420 de șabloane) sunt traduse în toate cele 27 de limbi (crate nou `pelicula-msg`, macro `tr!`); erorile proprii ale clap rămân în engleză. Traduceri asistate de IA, nerevizuite de vorbitori nativi.

- Securitate: o cerere cu `Content-Length` uriaș oprea serverul de partajare; `tiny_http` este inclus în `vendor/` cu corectura. Adnotările cu `radius` sau `size` uriașe nu mai blochează sau opresc procesul.
- Erorile serverului de partajare sunt în limba vizitatorului (27 de limbi) și `Accept-Language` respectă valorile q.
- Biblioteca salvează căi absolute (o cale relativă putea duce la ștergerea altui fișier cu `remove --delete-file`); indexurile de partajare și de bibliotecă stricate sunt păstrate înainte de a fi înlocuite; adnotarea `pen` cu multe puncte este plafonată.
- Raport: rundele 4 și 5 din `AUDIT.md`.

## 0.1.0-alpha.5 — 2026-12-09

- Interfața în 27 de limbi (ro, en, fr, it, es, pt, de, hu + uk, rmy, tr, crh, ru, sr, sk, bg, hr, el, yi, cs, pl, hy, rue, sq, mk, eo, la): textele sunt acum fișiere `crates/pelicula-core/i18n/<cod>.tsv`, cu teste de completitudine, de scriere și de marcatori.
- Idiș (de la dreapta la stânga) în interfața grafică și în pagina de vizionare (`dir="rtl"`); font DejaVu Sans încorporat pentru armeană și idiș.
- README în 27 de limbi (`README.<cod>.md`, bară de limbi generată de `scripts/langbar.py`).
- Pagină de prezentare în 27 de limbi (`site/`, construită cu `site/build.py`; fără scripturi externe, cu CSP prin hash).
- Pagină de prezentare refăcută în stilul paginilor aplicațiilor Rust de pe chiuta.ro: erou cu povestea înregistrare → marcare → partajare → vizionare, capturi reale ale interfeței în fiecare limbă, comenzi copiabile, avertismente sincere; flux GitHub Pages (`.github/workflows/pages.yml`).
- Variabila `PELICULA_TAB` (record, capture, library, share, settings) alege fila de pornire a interfeței grafice.
- Traducerile noi sunt asistate de IA și nerevizuite de vorbitori nativi.

## 0.1.0-alpha.4 — 2026-12-09

Cele nouă puncte din propuneri, lucrate cu agenți în pachete separate (vezi AUDIT.md, runda 3).

- HTTPS integrat pentru partajare și camera de rețea, cu certificat autosemnat și amprentă afișată.
- Scene: ecran, camere, imagini și text pe o pânză (`record --scene`).
- Evidențierea clicurilor și a scurtăturilor; captură lungă cu derulare; OCR prin tesseract.
- Editor vizual de tăiere în interfață.
- Motor nativ fără FFmpeg pe Linux/X11 (imagine, AVI/MJPEG); capturi de ecran native.
- Sunet de sistem nativ pe Windows prin WASAPI (compilat, nerulat).
- Captură Wayland prin portal, opțională (`--features wayland`; compilată, nerulată).
- Pachete: AppImage (construit și rulat), format PortableApps și DMG (scripturi).
- Tot spațiul de lucru trece verificarea de compilare pentru Windows și macOS (`scripts/cross-check.sh`).

## 0.1.0-alpha.3 — 2026-12-09

A doua rundă de audit (vezi AUDIT.md): 15 corecturi și 19 funcții noi, după funcțiile publice a 17 programe din categorie.

- Corecturi: fișiere produse private (0600), acoperire opacă în locul pixelării pentru date sensibile, „fără pierderi” real (RGB), tranzacții sub zăvor pentru bibliotecă și linkuri, jeton pentru camera de rețea, linkul nu servește un fișier înlocuit, apărare la disc plin, toate pistele audio păstrate la finalizare, `cargo audit` rulat (0 vulnerabilități).
- Nou la înregistrare: scurtături globale, reducerea zgomotului, piste audio separate, fișier ca sursă audio, zona urmărește cursorul, mărime maximă, pornire programată, ecran verde.
- Nou la prelucrare: estomparea unei zone, siglă, subtitrări arse, curățarea sunetului, încadrare, lipire, APNG/WebP.
- Nou la partajare: cod QR, vizionări limitate, fără descărcare, viteză de redare, miniatură, pagină în 8 limbi, partajare automată.
- Nou în editor: acoperire, reflector, „refă”, încadrare cu umbră.

## 0.1.0-alpha.2 — 2026-12-09

Audit adversarial (vezi AUDIT.md): 25 de corecturi și 7 funcții noi.

- Corecturi de pierdere de date: scriere continuă pe disc și `pelicula recover`, confirmare la ștergere, parolă repetată la criptare, identificatori de cel puțin 3 caractere.
- Securitate: semnale de vizionare doar pentru sesiuni emise de server, frână la ghicirea parolei, plafon de cereri simultane, fișiere de date 0600, dosar temporar privat, refuzul parolei WebDAV prin http, căi absolute către FFmpeg, parolă ascunsă la tastare.
- Confidențialitate: pseudonim în locul adresei IP a vizitatorilor (adresa reală doar la cerere).
- Tăiere exactă la cadru (implicit), tampon de reluare tăiat la durata cerută, sesiuni rămase curățate, a doua înregistrare simultană refuzată.
- Nou: efecte pentru cameră, fișier/imagine/flux drept cameră, cameră rotundă, fotografie cu camera, cameră de rețea MJPEG, cameră virtuală Linux, RTMP către mai multe destinații, rezoluție și cadență pentru cameră.

## 0.1.0-alpha.1 — 2026-12-09

Prima versiune.

- Înregistrare ecran / ecran + cameră / doar cameră / doar audio; tot ecranul, monitor, zonă, fereastră.
- Pauză și reluare, tampon de reluare, transmisie RTMP, durată maximă, numărătoare inversă.
- Capturi de ecran și editor de adnotări (9 unelte).
- Bibliotecă locală cu etichete, colecții, note și căutare.
- Tăiere, GIF, conversie, extragere audio, viteză, transcriere locală opțională.
- Criptare cu parolă (Argon2id + XChaCha20-Poly1305 STREAM).
- Server de partajare cu parolă, expirare, retragere, statistici de vizionare și cod de încorporare.
- Încărcare WebDAV și HTTP personalizat.
- Interfață grafică și linie de comandă în 8 limbi; mod portabil.
- Verificat cap-coadă pe Linux/X11; Windows și macOS netestate pe mașini reale.
