# Audit adversarial — PELICULA

## Runda 5 (după alpha.5), 9 decembrie 2026: stocare, bibliotecă, ffmpeg, cursă între procese

### R5.1 Corectate

| # | Gravitate | Defect | Reproducere | Corectură |
|---|---|---|---|---|
| 1 | **Mare (pierdere de date)** | Biblioteca salva căi **relative**. Din alt director, `library remove ID --delete-file` a șters fișierul cu același nume din directorul curent, nu pe cel din bibliotecă; `share` și `audio` acționau pe alt fișier | măsurat: fișier-momeală șters | calea se salvează absolută (`std::path::absolute`); ștergerea refuză intrările vechi cu cale relativă; teste |
| 2 | Mare (pierdere de date) | `links.json` stricat era înlocuit în tăcere la următoarea partajare: toate linkurile dispăreau, fără copie | măsurat: 1 link în loc de toate | copie `links.json.corupt-AAAALLZZ-OOMMSS` înainte de scriere; test |
| 3 | Medie | Indexul bibliotecii stricat între deschidere și scriere era suprascris fără copie (copia exista doar la deschidere) | citire de cod, apoi test | copie datată în tranzacție; test |
| 4 | Medie | Adnotare `pen` cu milioane de puncte: cost pixeli × puncte (2 milioane de puncte pe 100×80 px = 32 s; pe o imagine mare, practic nesfârșit) | măsurat: 32 s | puncte aproape suprapuse eliminate, plafon 20 000; măsurat acum sub 10 s; test |
| 5 | Joasă | `share fisier-inexistent` spunea „identificator invalid”, înșelător | măsurat | „fișierul nu există: …” |
| 6 | Joasă | `trim 0 inf` arăta eroarea brută FFmpeg | măsurat | valori finite cerute, mesaj propriu |
| 7 | Joasă | Fișier criptat trunchiat arăta `failed to fill whole buffer` | măsurat | „fișierul criptat este deteriorat sau trunchiat” |

### R5.2 Încercat și rezistat

- **Injecție prin nume de fișier** în `trim`, `subtitles`, `blur`, `watermark`, `gif`, `frame`: 12 nume ostile (`$(touch …)`, backtick, apostrof, două puncte, virgulă, paranteze drepte, backslash, `-x.mp4`, emoji, spațiu, `%`, `;`), fără execuție de cod și fără eșec.
- **Argumente numerice ostile** (peste 45 de combinații: `nan`, `inf`, `1e308`, valori negative, zero, enorme) la `blur`, `speed`, `trim`, `gif`, `frame`, `convert`, `share`, `qr`: toate refuzate sau limitate, niciun panic.
- **Cursă între procese:** 10 × `share` și 10 × `library add` simultane: toate 20 de intrări păstrate, JSON valid.
- **Permisiuni:** `library.json` și directorul `tmp` cu 0600/0700.

### R5.3 Rămas deschis

1. **Mesajele de eroare din nucleu (123) și din linia de comandă (67), plus ajutorul `--help` (94 de linii) sunt doar în română**; ele apar și în interfața grafică (zona de stare). Pentru traducere sunt necesare: transformarea apelurilor `bail!`/`anyhow!`/`eprintln!` în chei cu substituenți (aproximativ 280 de texte) și traducerea lor în 26 de limbi (aproximativ 7000 de texte).
2. `share /etc/shadow` creează un link: este decizia proprietarului calculatorului; nu există avertisment pentru căi sensibile.
3. Limitele din rundele anterioare rămân valabile (Windows, macOS, Wayland, WASAPI neverificate aici).

---

## Runda 4 (după alpha.5), 9 decembrie 2026: traduceri, server, adnotări, pagină

Metodă: atac prin intrări ostile, fiecare defect reprodus înainte de corectură („măsurat”)
și cu test de regresie care, pe codul vechi, eșuează. Mediul nu are Windows, macOS,
Wayland sau placă audio, deci nimic din ele nu a fost atins aici.

### R4.1 Corectate

| # | Gravitate | Defect | Reproducere | Corectură |
|---|---|---|---|---|
| 1 | **Critică** | O singură cerere HTTP, fără parolă, cu `Content-Length: 99999999999` oprea tot serverul de partajare (`memory allocation … failed`, SIGABRT). Cauza este în `tiny_http 0.12.0`, la golirea corpului nefolosit al cererii. Valorile 5 GB și 2^64−1 aveau același efect. | măsurat: `POST /v/x` cu antetul, apoi serverul nu mai răspunde | Biblioteca este inclusă în `vendor/tiny_http` cu o singură modificare (tampon de cel mult 8 KiB), legată prin `[patch.crates-io]`; test de regresie în `share.rs` (pe codul vechi: SIGABRT) |
| 2 | Medie | Adnotare `step` cu `radius` uriaș (1e9) bloca procesul peste 40 s (parcurgea tot intervalul, nu doar imaginea) | măsurat: timeout la 40 s | intervalele se taie la imagine; test |
| 3 | Medie | Adnotare `text` cu `size` uriaș (1e9) cerea ~1,6·10^18 octeți și oprea procesul | măsurat: SIGABRT | mărimea se limitează la dublul laturii imaginii (cel mult 4096 px); test |
| 4 | Joasă | Mesajele de eroare ale serverului (404, 401, 403, 405, 410, 416, 429, 503) erau doar în română, deși pagina de vizionare era tradusă | măsurat cu `Accept-Language` | 13 chei noi, traduse în toate cele 27 de limbi; test |
| 5 | Joasă | `Accept-Language` ignora valorile q (`de;q=0, ru` alegea germana) | măsurat | se respectă q, cele cu q=0 sunt excluse, cel mult 32 de intrări; test |
| 6 | Informativă | Antetul CSP din pagina de prezentare conținea `frame-ancestors`, ignorat în `<meta>` și raportat ca avertisment în consolă | Chrome, consolă | scos (protecția împotriva încadrării cere antet HTTP, imposibil pe GitHub Pages) |

### R4.2 Încercat și rezistat (fără defect)

- **Traduceri (27 × 194 chei):** paritate de chei, substituenți, `<`/`>` neașteptate, caractere de control sau bidi ascunse, spații la capete, linii goale, `\n` nepotrivit, lungimi suspecte, scrieri greșite (litere latine în chirilică, greacă, armeană, idiș), texte rămase identice cu româna sau engleza: 0 probleme. Singurele cuvinte latine rămase în limbile cu alt alfabet sunt nume proprii (WebDAV; în greacă „cloud” și „Glitch”).
- **Server:** traversare de cale (`../`, `%2e%2e`, `%00`, cale de 5000 și de 100 000 de caractere), metode (POST, PUT, DELETE, TRACE, OPTIONS, PATCH → 405), antete de 200 KB, mizerie binară, `Content-Length: -1`, 400 de conexiuni inactive simultan (serverul rămâne în picioare), `Range` greșit sau multiplu (416/206 corecte), parolă lipsă sau greșită, blocare după încercări repetate (429), titlu de fișier cu `<img onerror>` (escapat peste tot).
- **Criptare:** fișiere trunchiate la 1, 5, 12, 20, 33 și 50 de octeți, un octet stricat, gunoi aleatoriu, fișier gol: toate dau eroare, niciun panic.
- **Scene JSON:** pânză de 0, 4·10^9 sau 100 000 px, culoare invalidă, 8000 de straturi, cale spre `/etc/passwd`, 5000 de efecte: toate refuzate cu mesaj clar.
- **Pagina de prezentare:** zero erori de consolă (en, yi, hy), zero gestionare inline, zero resurse externe, câte un `<h1>`, toate legăturile interne există, `lang`/`dir` corecte pe toate cele 28 de pagini.

### R4.3 Rămase deschise

1. **Linia de comandă este doar în română**: ajutorul `--help` și cele ~73 de mesaje `eprintln!` nu trec prin traduceri (doar 4 din 77). Interfața grafică, pagina de vizionare și erorile serverului sunt traduse. Rămâne de făcut: aproximativ 100 de chei × 26 de limbi.
2. Adnotare `pen` cu 2 milioane de puncte pe o imagine de 100×80 durează ~32 s (liniar în numărul de puncte); nu blochează, dar un fișier de zeci de milioane de puncte ar ține procesul minute.
3. La decriptarea unui fișier trunchiat între antet și date, mesajul este eroarea brută a bibliotecii (`failed to fill whole buffer`), nu „fișier deteriorat”.
4. Ajutorul generat de clap are texte implicite în engleză („Usage”, „Options”, „Print help”).
5. Traducerile celor 19 limbi noi rămân asistate de AI și nerevizuite de vorbitori nativi (cele mai nesigure: rmy, crh, yi, rue, eo, la); mesajele de server adăugate acum la fel.
6. Neverificat în acest mediu: Windows, macOS, Wayland, WASAPI, GitHub Pages cu domeniu propriu (DNS), Chrome pe telefon.

---

# Rundele anterioare


Trei runde, toate din 9 decembrie 2026. Metodă: recitirea codului cu intenția
de a-l strica (pierdere de date, scurgeri, falsificare, blocare), urmată de
reproducerea practică a problemelor acolo unde mediul a permis. „Măsurat”
înseamnă că defectul și corectura au fost observate rulând programul.

| | Runda 1 (→ alpha.2) | Runda 2 (→ alpha.3) | Runda 3 (→ alpha.4) |
|---|---|---|---|
| Probleme corectate | 25 | 15 | 5 |
| Funcții noi | 7 | 19 | 13 |

Starea la zi a problemelor deschise este în tabelul R3.3.

# Runda 3 (alpha.3 → alpha.4)

Runda aceasta a fost dedicată celor nouă puncte rămase din propuneri. Modulele
noi au fost scrise de agenți care au lucrat în paralel, fiecare într-un pachet
separat, și au fost apoi legate în aplicație și verificate împreună.

## R3.1 Cele nouă puncte cerute

| # | Punct | Ce există acum | Verificat prin rulare? |
|---|---|---|---|
| 1 | Windows și macOS | Tot spațiul de lucru trece verificarea de tipuri pentru ambele (`scripts/cross-check.sh`, compilator încrucișat Zig). | **Nu a rulat** pe niciunul. Este prima dată când codul este măcar compilat pentru ele. |
| 2 | TLS și jeton | HTTPS integrat pentru partajare și camera de rețea (`serve --tls`, setarea `share_tls`), cu certificat autosemnat și amprentă afișată. Jetonul camerei de rețea exista din alpha.3. | Da: cap-coadă, inclusiv refuzul HTTP simplu pe portul HTTPS. |
| 3 | Wayland prin portal | Pachetul `pelicula-wayland`: cererea către portalul ScreenCast și pornirea unui înregistrator GStreamer; `record --wayland`, doar în construcția cu `--features wayland`. | **Nu.** Aici nu există compozitor Wayland, PipeWire sau GStreamer; codul doar se compilează. |
| 4 | Sunet de sistem pe Windows; scurtături globale | Captură WASAPI în `pelicula-audio`, livrată către FFmpeg printr-un soclu local; folosită automat pe Windows când nu există un dispozitiv de buclă. Scurtăturile globale existau din alpha.3. | Lanțul de livrare: da (ton de probă, durate și niveluri măsurate). Captura WASAPI: **nu**, doar compilată pentru Windows. |
| 5 | Blocare de fișier | Era deja făcută în alpha.3 (corectura 29). | Da. |
| 6 | Compoziție liberă | Scene JSON: ecran, mai multe camere, imagini și text pe o pânză (`record --scene`, `scene-example`). | Da, pe Linux. Doar din linia de comandă; interfața grafică nu are încă editor de scene. |
| 7 | Clicuri și taste; derulare; OCR | Evidențierea clicurilor și a scurtăturilor (`record --clicks --keys`, bife în interfață); captură lungă cu lipire (`scroll-shot`); OCR prin programul tesseract (`ocr`, buton în editor). | Clicuri: da, inel la poziția și momentul corect. Lipire: exactă la pixel pe pagini sintetice, dar **derularea reală nu a putut fi observată**. OCR: da. |
| 8 | Editor vizual de tăiere; pachete | Editor cu film de miniaturi și două mânere. Scripturi pentru AppImage, pachet în format PortableApps și DMG. | Editor: da, cu clicuri. AppImage: construit și rulat. Pachetul portabil: doar cu fișiere de probă. DMG: **niciodată construit**. |
| 9 | Motor nativ | Captură X11 și scriere AVI/MJPEG fără FFmpeg (`record --native`; folosit automat dacă FFmpeg lipsește); capturile de ecran pe Linux nu mai cer FFmpeg. | Da pe Linux. Doar imagine, fără sunet. Varianta Windows este doar compilată; macOS nu este acoperit. |

## R3.2 Corectate în această rundă

| # | Gravitate | Problemă | Corectură |
|---|---|---|---|
| 41 | Medie | Parola linkului circula necriptat (fosta D2). | HTTPS integrat, opțional. **Măsurat:** 200 prin HTTPS, nimic prin HTTP pe același port. |
| 42 | Medie | OCR nu citea nimic de pe o captură de interfață cu fond închis (găsit apăsând butonul nou). | Inversare pe fond închis, mărire, binarizare adaptivă și o a doua încercare în mod „bloc”. **Măsurat:** captura interfeței PELICULA este citită. |
| 43 | Medie | Capturile de ecran depindeau de FFmpeg. | Pe Linux/X11 se fac nativ; FFmpeg rămâne rezervă. |
| 44 | Mică | Un import nefolosit pe Windows și macOS (găsit de prima compilare încrucișată). | Corectat. |
| 45 | Mică | Dependențele noi nu fuseseră auditate. | `cargo audit` reluat: **0 vulnerabilități**, 6 avertismente de biblioteci neîntreținute (3 vin din lanțul opțional Wayland). |

## R3.3 Rămase deschise (starea la zi)

| # | Gravitate | Problemă |
|---|---|---|
| D1 | Mare | Windows și macOS: codul se compilează, dar **nu a rulat niciodată**. Captura GDI, sunetul WASAPI, scurtăturile și pachetele pentru aceste sisteme sunt neverificate. |
| D20 | Mare | Captura Wayland nu a rulat niciodată; cere GStreamer cu `pipewiresrc`, nu are sunet și este în afara construcției implicite. |
| D21 | Medie | HTTPS folosește un certificat autosemnat: browserul cere o confirmare, iar amprenta trebuie comparată de mână. |
| D14 | Medie | Declanșarea scurtăturilor globale rămâne neverificată. |
| D15 | Medie | Conexiunile lente pot ține ocupat serverul de partajare. |
| D22 | Medie | Momentul clicurilor este aproximativ (se presupune că FFmpeg începe captura la circa 150 ms de la pornire); cu pauze, evidențierea nu se mai aplică. Jurnalul există doar pe Linux/X11. |
| D23 | Medie | `--all-keys` scrie în clip și în fișierul de evenimente tot ce se tastează, inclusiv parole. Este oprit implicit și nu există în interfața grafică. |
| D4 | Medie | Blocarea la ghicirea parolei este pe adresă; prin HTTPS, dacă adresa reală nu poate fi aflată, toți clienții împart același contor. |
| D6 | Medie | Ștergerea originalului după criptare nu îl suprascrie. |
| D16 | Medie | Parola WebDAV stă în setări ca text (0600). |
| D17 | Medie | Biblioteci neîntreținute: `chrono`, `ttf-parser`, `paste`, `tiny_http` și lanțul `zbus` al portalului. |
| D24 | Mică | Motorul nativ: doar imagine, MJPEG (fișiere mari), cel mult circa 1,9 GiB pe fișier. |
| D25 | Mică | Captura cu derulare nu a fost văzută derulând o aplicație reală; merge doar în jos. |
| D26 | Mică | OCR în română cere datele `ron` ale tesseract (aici lipsesc, deci diacriticele au ieșit greșit la probă). |
| D27 | Mică | Scenele se scriu de mână în JSON; cu flux RTMP sau cameră virtuală sunt acoperite doar de teste pe comandă. |
| D28 | Mică | Pachetul portabil nu este un `.paf.exe` oficial; DMG-ul este nesemnat; AppImage-ul cere glibc 2.39 și nu include FFmpeg. |
| D9 | Mică | Camere reale, microfon, sunet de sistem, cameră virtuală, transcriere: neverificate. |
| D10 | Mică | În interfață, bifele noi (HTTPS, evidențierea clicurilor) sunt compilate, dar neîncercate cu clicuri. |
| D11 | Mică | Linia de comandă este doar în română; traducerile nu sunt revizuite. |
| D12 | Mică | Fluxurile CI nu au rulat niciodată (depozitul nu este publicat). |

## R3.4 Ce trebuie făcut de un om, în ordine

1. Publicarea depozitului și prima rulare a CI pe Windows și macOS.
2. Pe Windows: o înregistrare cu sunet de sistem, o captură, scurtăturile globale, pachetul portabil.
3. Pe o sesiune Wayland (GNOME, KDE): `pelicula doctor`, apoi `pelicula record --wayland` construit cu `--features wayland`.
4. Pe macOS: construirea DMG-ului și o înregistrare.
5. Instalarea datelor `ron` pentru tesseract și o probă de OCR în română.

# Runda 2 (alpha.2 → alpha.3)

## R2.1 Corectate

> Actualizare la #27: `redact` și «estompează zona» folosesc acum umplere neagră opacă; mozaicul 8×8 anterior era reversibil.

| # | Gravitate | Problemă | Corectură |
|---|---|---|---|
| 26 | Mare | Înregistrările, capturile, fișierele derivate și cele decriptate erau citibile de orice utilizator al calculatorului (0644), deși conțin adesea parole și mesaje. | Tot ce produce PELICULA este 0600, iar dosarul de lucru 0700. **Măsurat.** |
| 27 | Mare | Pixelarea unui text poate fi inversată; era singura unealtă de ascundere. | Unealtă nouă de acoperire opacă; estomparea unei zone video folosește culoarea medie, nu pixeli măriți. |
| 28 | Mare | Calitatea „fără pierderi” pierdea culoare (subeșantionare 4:2:0). | H.264 RGB cu cuantizare zero. **Măsurat:** format `gbrp`. |
| 29 | Mare | Interfața și linia de comandă își suprascriau una alteia biblioteca și linkurile (fosta D5). | Tranzacții sub zăvor: reîncărcare, modificare, salvare. Test: 200 de actualizări concurente, niciuna pierdută. |
| 30 | Medie | Camera de rețea nu avea nicio protecție (fosta D3). | Jeton aleator în adresă și plafon de conexiuni. **Măsurat:** 404 fără jeton. |
| 31 | Medie | Serverul recitea fișierul de linkuri la fiecare cerere, iar interfața recitea tot jurnalul pentru fiecare link, la fiecare cadru. | Memorie-tampon cu verificarea datei, statistici dintr-o singură trecere, compactarea jurnalului peste 4 MiB. |
| 32 | Medie | Dacă fișierul era înlocuit după partajare, linkul servea noul conținut. | Linkul reține mărimea fișierului și răspunde 410 dacă s-a schimbat. |
| 33 | Medie | Corectura din runda 1 sincroniza setările pe disc la fiecare tastă. | Salvare amânată cu 0,6 s. |
| 34 | Medie | `recover` putea lua dosarul de lucru al unei înregistrări vii a altui profil. | Dosarele scrise în ultimele 15 s sunt lăsate în pace și semnalate. |
| 35 | Medie | Nicio apărare la disc plin. | Pornirea este refuzată sub 300 MiB liberi; sub 120 MiB înregistrarea se oprește și se salvează. **Neverificat practic** (nu am umplut discul). |
| 36 | Medie | La finalizare se păstra o singură pistă audio (găsit testând pistele separate). | Se păstrează toate pistele. **Măsurat:** 2 piste. |
| 37 | Mică | `revoke` cu un prefix scurt putea retrage mai multe linkuri. | Cel puțin 6 caractere. |
| 38 | Mică | Resturi în dosarul temporar după o oprire forțată. | Curățate după o zi. |
| 39 | Mică | Pagina de vizionare era doar în română. | 8 limbi, după preferința vizitatorului. |
| 40 | Mică | Nu fusese rulat `cargo audit` (fosta D7). | Rulat: **0 vulnerabilități**, 3 avertismente de biblioteci neîntreținute (`chrono`, `paste`, `ttf-parser`). |

## R2.2 Funcții noi și de la cine vine ideea

| Funcție | Categorie de referință | Stare |
|---|---|---|
| Scurtături globale Ctrl+Alt+F8/F9/F10 | OBS, ShareX, vokoscreenNG | Înregistrate (verificat că tastele sunt rezervate); **declanșarea nu a putut fi verificată** aici |
| Cod QR pentru link (fereastră și terminal) | ShareX | Verificat |
| Partajare automată după înregistrare | ShareX („după captură”) | Compilat, neîncercat |
| Reducerea zgomotului pe microfon | OBS | Verificat cu sunet din fișier |
| Microfon și sunet pe piste separate | OBS, Cap | Verificat |
| Fișier sau flux ca sursă audio | OBS | Verificat |
| Zona urmărește cursorul; chenarul zonei | SimpleScreenRecorder, vokoscreenNG | Rulează; efectul vizual nu a fost inspectat |
| Mărime maximă de fișier; pornire programată (`--start-in`, `--start-at`) | Bandicam | Calculul orei verificat prin teste |
| Ecran verde pentru cameră | Bandicam | Verificat |
| Estomparea unei zone în tot clipul | Cap, Screenity | Verificat |
| Siglă peste clip | Bandicam, ShareX | Verificat |
| Subtitrări arse în imagine | Loom, Screen Studio | Verificat, cu diacritice |
| Curățarea sunetului (zgomot, volum) | OBS, Tella | Verificat |
| Încadrare pe fundal (clip și captură, cu colțuri rotunjite și umbră) | Cap, Screen Studio, CleanShot X | Verificat |
| Lipirea mai multor clipuri | Camtasia | Verificat |
| Animații APNG și WebP | ScreenToGif | Verificat |
| Acoperire opacă, reflector, „refă” în editor | Flameshot, ksnip, Cap | Acoperite de teste; neîncercate cu clicuri |
| Linkuri cu număr limitat de vizionări; fără buton de descărcare | Zight, Loom | Verificat |
| Miniatură și viteză de redare pe pagina de vizionare | Loom | Viteza verificată în pagină; miniatura neverificată |

## R2.3 Rămase deschise

| # | Gravitate | Problemă |
|---|---|---|
| D1 | Mare | **Windows și macOS nu au fost compilate sau rulate.** |
| D2 | Mare | Parola linkului circulă prin HTTP simplu; în afara rețelei locale este nevoie de un proxy invers cu HTTPS. |
| D14 | Medie | Scurtăturile globale: în afișajul virtual nici un test de control nu a primit tastele sintetice, deci declanșarea rămâne de verificat pe un calculator real. |
| D15 | Medie | 48 de conexiuni lente pot ține ocupat serverul de partajare (biblioteca HTTP nu are limită de timp la scriere). |
| D4 | Medie | Blocarea la ghicirea parolei este pe adresă (NAT comun, IPv6). |
| D6 | Medie | Ștergerea originalului după criptare nu îl suprascrie. |
| D8 | Medie | Wayland nesuportat; sunetul de sistem pe Windows/macOS cere un dispozitiv de buclă. |
| D16 | Medie | Parola WebDAV stă în setări ca text (0600), nu în portcheiul sistemului. |
| D17 | Medie | Biblioteci neîntreținute: `chrono`, `ttf-parser`, `paste`; `tiny_http` rar întreținut. |
| D9 | Mică | Camere reale, microfon, sunet de sistem, cameră virtuală, transcriere: neverificate (fără dispozitive). |
| D18 | Mică | Tăierea și conversia păstrează o singură pistă audio dintr-un fișier cu piste separate. |
| D19 | Mică | Tamponul de reluare scrie continuu pe disc (uzură pe SSD); ar trebui ținut în memorie. |
| D10 | Mică | Din interfață au fost încercate cu clicuri: înregistrarea, captura, selectorul de zonă, ștergerea cu confirmare, camera de rețea, partajarea cu fereastra QR. Restul controalelor noi sunt doar compilate. |
| D11 | Mică | Linia de comandă este doar în română; traducerile nu sunt revizuite de vorbitori nativi. |
| D12 | Mică | Acțiunile CI sunt fixate pe etichetă; eticheta `ubuntu-26.04` nu a putut fi confirmată. |

## R2.4 Propuneri neimplementate, în ordinea valorii

1. Rulare pe Windows și macOS (D1) și verificarea scurtăturilor globale (D14).
2. TLS integrat pentru partajare (D2); limite de timp pe conexiuni (D15).
3. Evidențierea clicurilor și a tastelor apăsate; desen pe ecran în timpul înregistrării (Bandicam, vokoscreenNG, Screenity). Cer urmărirea cursorului, pe care FFmpeg nu o oferă.
4. Mărire automată pe clicuri și netezirea cursorului (Screen Studio, Cap) — aceeași dependență.
5. Captură Wayland prin PipeWire; sunet de sistem nativ pe Windows.
6. Comentarii și reacții pe pagina de vizionare (Loom, Zight). Lăsate deoparte deliberat: ar deschide o suprafață de scriere neautentificată; merită făcute abia împreună cu TLS și moderare.
7. Captură cu derulare și recunoaștere de text (ShareX, CleanShot X); legătură cu LegatorOCR.
8. Scene și compoziție liberă (OBS, Webcamoid); text și marcaj de timp peste imagine.
9. Programare zilnică/săptămânală; încărcare S3/SFTP; codificare VAAPI și AV1; portcheiul sistemului pentru parole.

# Runda 1 (alpha.1 → alpha.2)

Numerotarea „D” de mai jos este cea de la data rundei 1; starea la zi este în tabelul R2.3.

## 1. Corectate

### Pierdere de date

| # | Gravitate | Problemă | Corectură |
|---|---|---|---|
| 1 | Mare | „Rezistența la întreruperi” din README era falsă: FFmpeg ținea datele în tampoane. **Măsurat:** după 4 s de înregistrare și o oprire forțată, fișierul avea 0 octeți. | Scriere pe disc după fiecare pachet, grupuri de 1 s, plus comanda `pelicula recover`. **Măsurat:** 3,1 s recuperate din 4. |
| 2 | Mare | Interfața ștergea fișierul de pe disc dintr-un singur clic. | A doua apăsare de confirmare. |
| 3 | Mare | Criptarea cerea parola o singură dată și apoi ștergea originalul: o greșeală de tastare făcea fișierul irecuperabil. | Parola se cere de două ori (interfață și linie de comandă). |
| 4 | Mare | `pelicula library remove "" --delete-file` potrivea orice element; cu un singur element în bibliotecă îi ștergea fișierul. | Identificatorii cer cel puțin 3 caractere hexazecimale. |
| 5 | Medie | Criptarea scria direct în fișierul final; întreruptă, lăsa un `.pelicula` trunchiat cu nume valid. | Fișier temporar, sincronizare, apoi redenumire. |
| 6 | Medie | Setările corupte erau înlocuite în tăcere cu cele implicite și apoi suprascrise. | Se păstrează o copie `.corupt`. |
| 7 | Medie | Scrierea „atomică” folosea un nume temporar comun firelor aceluiași proces, fără sincronizare pe disc. | Sufix aleator, `fsync`, curățare la eșec. |
| 8 | Mică | La ștergere, indexul din memorie era modificat chiar dacă ștergerea fișierului eșua. | Ordinea inversată. |

### Securitate și confidențialitate

| # | Gravitate | Problemă | Corectură |
|---|---|---|---|
| 9 | Mare | Oricine avea un link putea trimite semnale de vizionare cu identificatori inventați: statistici falsificate și jurnal umflat fără limită. | Se acceptă doar sesiuni emise de server, pentru acel link, cu plafon de semnale. |
| 10 | Mare | Parola unui link putea fi ghicită fără nicio frână, iar fiecare încercare costa o verificare Argon2 (blocare prin epuizare). | 5 greșeli → adresa așteaptă 60 s (HTTP 429); cel mult 48 de cereri simultane. |
| 11 | Medie | `settings.json` (cu parola WebDAV), linkurile și jurnalul de vizionări erau citibile de orice utilizator al calculatorului. | Fișierele de date se scriu cu drepturi 0600. |
| 12 | Medie | Parola WebDAV putea pleca necriptată prin `http://`. | Refuzat, cu excepția adreselor locale. |
| 13 | Medie | Capturile și sunetul pentru transcriere treceau prin `/tmp`, comun tuturor utilizatorilor. | Dosar temporar propriu, 0700. |
| 14 | Medie | O cale relativă care începe cu „-” ajungea la FFmpeg ca opțiune (injectare de argumente). | Toate căile sunt făcute absolute. |
| 15 | Medie | Adresele IP ale vizitatorilor erau păstrate implicit. | Implicit se păstrează un pseudonim nereversibil (SHA-256 cu sare locală); adresa reală doar la cerere. |
| 16 | Mică | `share --password X` apărea în lista de procese. | `--password -` citește parola din mediu sau o cere. |
| 17 | Mică | Parola tastată în terminal era afișată. | Introducere ascunsă. |
| 18 | Mică | Adresele RTMP multiple puteau strica sintaxa destinațiilor. | Caracterele `| [ ]` sunt respinse. |

### Corectitudine și robustețe

| # | Gravitate | Problemă | Corectură |
|---|---|---|---|
| 19 | Medie | Tăierea nu era exactă. **Măsurat:** cerut 1–3 s, obținut 3 s. | Implicit exactă la cadru (**măsurat:** 2,0 s); `--fast` păstrează copierea rapidă. |
| 20 | Medie | Tamponul de reluare salva mai mult decât s-a cerut. | Se păstrează doar coada. **Măsurat:** 6,0 s pentru 6 s cerute. |
| 21 | Medie | O sesiune rămasă după o oprire forțată era luată drept vie; identificatorul de proces putea fi refolosit sau putea fi un proces zombi. Două înregistrări simultane împărțeau canalul de comenzi. | Verificare că procesul există, nu e zombi și este PELICULA; a doua înregistrare este refuzată. |
| 22 | Medie | Pe un desktop cu mai multe monitoare, captura putea depăși latura maximă a unei texturi. | Copie micșorată pentru afișare; decuparea rămâne pe original. |
| 23 | Mică | Interfața nu vedea schimbările făcute bibliotecii din linia de comandă. | Reîncărcare când fișierul se modifică. |
| 24 | Mică | O zonă care ieșea din ecran făcea FFmpeg să eșueze. | Zona este adusă în interiorul desktopului (când geometria e cunoscută). |
| 25 | Mică | Erorile obișnuite afișau urme de stivă; `pelicula … | head` se termina cu panică. | Mesaj scurt; ieșire curată. |

## 2. Rămase deschise

| # | Gravitate | Problemă | De ce nu este corectată acum |
|---|---|---|---|
| D1 | Mare | **Windows și macOS nu au fost compilate sau rulate.** | Mediul de lucru nu are compilatoare încrucișate pentru dependențele native; prima verificare reală va fi CI-ul. |
| D2 | Mare | Parola linkului circulă prin HTTP simplu (autentificare Basic); în rețeaua locală poate fi interceptată. | Cere TLS integrat sau un proxy invers; documentat în README. |
| D3 | Medie | Camera de rețea nu are autentificare: cât rulează, oricine din rețea o poate vedea. | Prin proiectare, dar merită un jeton în adresă. |
| D4 | Medie | Blocarea la ghicirea parolei este pe adresă: un vecin din același NAT poate bloca un vizitator legitim, iar IPv6 o poate ocoli. | Compromis acceptat pentru alpha. |
| D5 | Medie | Interfața și linia de comandă pot scrie simultan același index: ultimul câștigă. | Lipsește blocarea de fișier. |
| D6 | Medie | Ștergerea originalului după criptare nu îl suprascrie; pe SSD pot rămâne urme. | Ștergerea sigură nu poate fi garantată la nivel de aplicație. |
| D7 | Medie | `tiny_http` este întreținut rar; `ureq` este pe ramura 2.x. Nu am rulat `cargo audit`. | De evaluat înlocuirea; adăugat Dependabot. |
| D8 | Medie | Wayland nesuportat; sunetul de sistem pe Windows/macOS cere un dispozitiv de buclă. | Foaie de parcurs. |
| D9 | Mică | Camera virtuală, camerele reale, microfonul, sunetul de sistem și transcrierea nu au fost verificate (fără dispozitive, fără modulul v4l2loopback). | Acoperite doar de teste pe comenzile generate. |
| D10 | Mică | Confirmarea ștergerii a fost încercată cu clicuri (prima apăsare nu șterge, a doua șterge); câmpul de parolă repetată din interfață este compilat, dar neîncercat. | De verificat manual. |
| D11 | Mică | Mesajele liniei de comandă sunt doar în română; traducerile interfeței nu sunt revizuite de vorbitori nativi. | — |
| D12 | Mică | Acțiunile CI sunt fixate pe etichetă, nu pe sumă de control; eticheta `ubuntu-26.04` nu a putut fi confirmată. | — |
| D13 | Mică | Calitatea „fără pierderi” produce un profil H.264 pe care unele programe nu îl redau. | De etichetat în interfață sau de trecut pe alt codec. |

## 3. Funcții noi (idei din categoria Webcamoid, realizate independent)

| Funcție | Stare |
|---|---|
| 16 efecte pentru cameră, combinabile (`--effect`, comutatoare în interfață) | Verificat cu o „cameră” din fișier |
| Fișier video, imagine sau flux de rețea folosit drept cameră | Verificat (fișier video) |
| Cameră rotundă („bulă”) în imaginea-în-imagine | Verificat |
| Fotografie cu camera (`pelicula photo`) | Verificat |
| Cameră de rețea: MJPEG prin HTTP pentru mai mulți clienți (`--netcam`) | Verificat: 58 de cadre în 2 s |
| Transmisie RTMP către mai multe destinații deodată | O destinație verificată cu un server local; varianta multiplă doar prin test pe comandă |
| Cameră virtuală pe Linux prin v4l2loopback (`--virtual-cam`) | **Neverificat** (D9) |

Rezoluția și cadența camerei sunt acum reglabile.

## 4. Propuneri pentru etapele următoare (în ordinea valorii)

1. Rulare pe Windows și macOS și corectarea a ce iese la iveală (D1).
2. TLS integrat sau jeton pentru server și pentru camera de rețea (D2, D3).
3. Captură Wayland prin portalul PipeWire.
4. Sunet de sistem nativ pe Windows (WASAPI loopback) și scurtături globale native.
5. Blocare de fișier pentru index și linkuri (D5).
6. Compoziție liberă, ca la Webcamoid: mai multe camere, imagini și text așezate pe o pânză.
7. Evidențierea clicurilor și a tastelor, captură cu derulare, OCR pe capturi.
8. Editor vizual de tăiere; pachete PortableApps, AppImage, DMG.
9. Motor nativ de captură, pentru a nu mai depinde de FFmpeg.

### Runda 5 — încheiere
Cataloagele `msg/*.tsv` (27 × ≈420 șabloane) au test de paritate (chei și marcaje `{}`); GUI-ul setează limba la fiecare cadru; tiny_http vendorizat are `allow(unused_imports, dead_code)` în `lib.rs`.

### alpha.6 — ce a fost verificat și ce nu (11 dec 2026)
Verificat prin rulare reală pe Linux/X11: ghiduri, quiz (în Chrome, cu API SCORM fals), demo „apăsați locul potrivit” (în Chrome), pachet SCORM (ZIP deschis cu Python), urmărire, politică, versiuni cu lanț de hash, verificare de accesibilitate, cosemnare, reparare de ghid, amprentă și căutare de copii (pe clipuri bogate în imagine: copie redusă și recodată 12/12, tăiată 9/12, fără legătură 0/12), `coach` pe un ecran Xvfb cu Chrome, server MCP cu mesaje JSON-RPC proprii. 393 de teste automate.
Neverificat: voce reală (nu există motor TTS în mediul de test), LMS real, `c2patool` și semnarea C2PA, client MCP real, butoanele GUI într-o sesiune grafică, Windows și macOS. Amprenta perceptuală nu poate decide pe ecrane cu puțin text (măsurat: diferență de 2 biți din 256 între ghiduri diferite); astfel de cadre sunt excluse. Textele de ajutor (`--help`) ale comenzilor adăugate după alpha.5 nu sunt traduse în celelalte limbi; mesajele de rulare sunt traduse în toate cele 27. Capturile de ecran de pe pagina de prezentare nu au fost refăcute pentru butoanele noi.
