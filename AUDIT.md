# Audit adversarial — PELICULA 0.1.0-alpha.1 → alpha.2

Data: 9 decembrie 2026. Metodă: recitirea întregului cod cu intenția de a-l
strica (pierdere de date, scurgeri, falsificare, blocare), urmată de
reproducerea practică a problemelor acolo unde mediul a permis. „Măsurat”
înseamnă că defectul și corectura au fost observate rulând programul.

Rezumat: **25 de probleme corectate**, **13 rămase deschise** (spuse pe față
mai jos), **7 funcții noi** preluate ca idee din categoria Webcamoid.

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
