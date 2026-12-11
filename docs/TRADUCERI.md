# Note de traducere (alpha.5)

Toate traducerile, în afară de română și engleză, sunt asistate de IA și nerevizuite de vorbitori nativi. Mai jos, termenii de care traducătorii s-au îndoit. Corecturile sunt binevenite (deschideți o problemă sau o cerere de îmbinare).

Cel mai puțin sigure: rmy, crh, yi, rue, eo, la.

Notă (mesaje): în ru, bg, rue și el, patru linii formate doar din nume proprii (`PELICULA {}`, `PELICULA: {}`, `FFmpeg: {}`, `OCR (tesseract): {}`) conțin un cuvânt adăugat de traducător („versiune”, „eroare”…) – de verificat.

## bg

# bg — термини с известна несигурност
- „чиста стая“ (clean-room): добавен английският термин в скоби в README; в сайта само „Чиста стая“ (рядко използван калк).
- encoder -> „Кодек“ (технически точно „кодиращ модул“; „кодек“ е най-употребимо в настройки).
- „Пикселизиране“, „Закриване“ (redact), „Прожектор“ (spotlight), „Облагороди“ (beautify): избор по смисъл, не утвърдени термини.
- „писти“ (audio tracks), „клипборд“ (clipboard): разговорни, но най-употребими.
- replay buffer -> „буфер за повторение“.

## Pagina
- how1_t: „Build and record“ преведено като „Компилирай и запиши“; token = „токен“; tracker = „тракер“.

## Mesaje și ajutor
- „engine nativ” redat ca „вграден енджин”; „loopback” lăsat latin; „glob. shortcut” = „глобална пряка клавишна комбинация”.
- Liniile „PELICULA {}”, „FFmpeg: {}”, „OCR (tesseract): {}”, „PELICULA: {}” au primit cuvinte bulgare (версия, състояние, грешка) ca să treacă verificarea; sensul exact depinde de contextul din cod.

## crh

crh (tătară crimeeană, latin) - termeni nesiguri
- Redact (t_redact): "Qapla"; Spotlight: "Projektor" - incert
- fx_glitch: "Aqsaqlıq" - calc, incert
- Default: "Standart"; Off: "Ketik" - incert
- Screenshot/captură: "ekran körüntisi" / "tut" - incert
- Replay buffer: "tekrarlav tamponı"
- Ortografie latină (2021, cu ñ, ğ, â) aplicată după memorie; nerevizuită de vorbitor nativ

## Pagina
- "token" (jeton), "yoldaş" pentru reflector (spotlight) și "YI" (IA) sunt alegeri nesigure; "Neşirler" pentru Releases.

## Mesaje și ajutor
- „bulanıqlaştır” (estompare), „pufçıq” (bulă), „nışan” (siglă), „tabaqa” (strat), „tuval” (pânză): termeni nesiguri

## cs

# Nejisté termíny (cs)
- clean-room: ponecháno v uvozovkách jako anglický termín, bez zavedeného českého ekvivalentu.
- „vyrovnávací paměť pro zpětné přehrání“ (replay buffer): doslovnější popis, není ustálený termín.
- „Přepsat do textu“ (transcribe) a „Vytvořit GIF“: zvolena nejběžnější varianta; „Zakrytí“ (redact), „Reflektor“ (spotlight), „Zarámovat“ (beautify) jsou volné.
- „Umístit na pozadí“ (frame on background): volný překlad.

## el

# el — termeni nesiguri
- pixelate: "εικονοστοιχειοποίηση" (alternativă uzuală: "πικσελοποίηση"); formal, dar clar.
- redact: "Απόκρυψη" (alternativ: "Μαύρισμα"); spotlight: "Φωτισμός περιοχής".
- tracking: "καταγραφή συμπεριφοράς" (fără echivalent consacrat scurt).
- cloud lăsat "cloud"; webcam: "κάμερα web"; "Redo" tradus "Επανάληψη" (poate fi confundat cu repeat).
- "separate audio tracks": "χωριστά κανάλια ήχου" (κανάλι = canal; poate însemna și track).
- Traducere AI, nerevizuită de vorbitor nativ; fără accente de vocală dublă probleme (monotonic).

## Pagina
- "build" (how1_t): "Κατασκευή"; spotlight: "προβολέας"; "token": "διακριτικό"; "tracker": "ιχνηλάτης"; "changelog": "Αρχείο αλλαγών"; "Yiddish": "γίντις".

## Mesaje și ajutor
- native (μηχανή) lăsat ca „native”; portal, buffer, loopback, tesseract păstrate latine; „PELICULA: {}” tradus „PELICULA — σφάλμα: {}” (verificați contextul)

## eo

Termini necertaj (eo):
- clipboard: "tondujo" (uzata)
- trim: "tondi"; redact: "kovrado"; spotlight: "spotlumo" (necerta)
- reverse proxy: "inversa prokurilo"; hotkeys: "fulmklavoj"; beautify/frame: "enkadrigi"; scenes: "scenoj"

## Pagina
- "ĵetono" (jeton), "makuligo" (estompare), "reflektoro" (spotlight), "fulmklavoj" (scurtături): termeni de verificat.

## Mesaje și ajutor
- "ĵetono" (jeton/token), "tutsistema fulmklavo" (scurtătură globală), "Ebloj" (Opțiuni), "mem-subskribita atestilo" (certificat autosemnat): termeni de verificat

## hr

# hr — termeni nesigurni
- clipboard -> „međuspremnik” (uobičajeno; „clipboard” je razgovorni)
- stream -> „stream” (razgovorno uobičajeno; alternativa „tok”)
- player -> „player” (alternativa „reproduktor”)
- „burn in subtitles” -> „Ugradi titlove u sliku”
- „Redact” -> „Zacrni”; „Glitch” -> „Smetnje”; „Frame” -> „Uokviri”
- „clean-room” ostavljeno u navodnicima
- Sidro (#poznata-ograničenja) zadržava č (GitHub čuva Unicode slova)

## hy

hy (armeana de est), termeni nesiguri:
- "screenshot" -> Էկրանանկար (uzual); "clipboard" -> փոխանակման բուֆեր (oficial, dar adesea se zice «clipboard»)
- "transcribe" (buton) -> Վերածել տեքստի (descriptiv); în README «տառադարձում» (poate fi înțeles ca transliterare; alternativă: «տեքստավորում»)
- "redact" -> Թաքցնել; "spotlight" -> Լուսաբիծ (calc, neconsacrat)
- "endpoint" -> վերջնակետ; "pixelate" -> Պիքսելացում; "glitch" -> Գլիտչ (transliterat)
- "replay buffer" -> կրկնության բուֆեր; "scenes" -> տեսարաններ; "Green screen" -> Կանաչ էկրան
- "scrolling capture" -> թերթվող նկարահանում; "pseudonymised" -> կեղծանվանվում են

## Pagina
- „թոքեն” (token), „հետևիչ” (tracker), „լուսարձակ” (reflector), „պղտորում” (blur): termeni de verificat de un vorbitor nativ.

## la

# Latina (la) — termeni nesiguri
- tabula = ecran/screen (alternativ: velum); captum/capta = screenshot/captură
- interfacies = interfață; nexus = link; tessera = parolă; titulus = etichetă/tag
- bibliotheca, collectiones; communicare = a partaja/share
- clipeus = clip video; recordatio/recordator = recording (neoclasic, din recordari; alternativ: registratio)
- obtectio = redaction; lumen collectum = spotlight; pixelatio (împrumut)
- camera interretialis = webcam; camera retialis = cameră de rețea
- procurator inversus = reverse proxy; cuniculum = tunel
- memoria iterationis = replay buffer; inurere = a "arde" subtitrările
- compendium = scurtătură de tastatură; clicus (împrumut)
- "Cyrillica", "Iudaeogermanica" pentru yiddish — îndoială
- Termenii «clean-room», OCR, QR, GIF lăsați neschimbați

## Pagina
- "fenestra", "navigatrum", "computatrum", "camerula", "nexus" (link), "tessera" (parola), "lumen intentum" (spotlight): neologisme latine, nesigure.

## mk

# mk — термини со сомнеж
- „пикселизирање“ (blur/pixelate): избрано, сомнеж помеѓу „пикселизирање“ и „мозаик“.
- „привремена меморија“ (clipboard): избрано; во говор често „клипборд“.
- „жетон“ (token), „обратен прокси“, „бафер за повторување“, „слика во слика“: калкови/прифатено, не потполно воспоставени.
- „прекривање“ (redaction), „рефлектор“ (spotlight), „врамување“ (beautify): слободен превод.
- „Втисни ги титловите“ (burn subtitles), „кадри“ (frames): сомнеж.
- „мајчин говорители“: стандардно; „кодер“ за encoder.

## Pagina
- „ВИ“ (вештачка интелигенција) за IA; „токен“, „рефлектор“ за spotlight, „следачи“ за trackers.

## pl

# pl — termeni nesiguri
- "clean-room" lăsat netradus (în ghilimele) în README și site; nu există echivalent consacrat.
- "redaction" -> "Zasłonięcie / zasłanianie" (alternativă: "redakcja"); "spotlight" -> "Reflektor".
- "Beautify" -> "Dodaj ramkę" (în ro: "Încadrează"); "frame_video" -> "Umieść na tle".
- "replay buffer" -> "bufor powtórek"; "Poster" -> "Posteryzacja"; "glitch" -> "Zakłócenia cyfrowe".
- "blur_region" format "X,Y,SxW" (szerokość x wysokość), ca ro "LxH"; atenție dacă codul parsează literele.
- Formă adresare: "Ty" (README/site), imperativ în UI.

## rmy

rmy (romani vlax, latin) - termeni nesiguri
- Interfata: multe imprumuturi (ekrano, kamera, mikrofono, biblioteka, servero); romani nu are terminologie IT standardizata.
- "Del avri" (a partaja) - calc din "a da afara"; alternativa neconfirmata.
- "Alosaripe" (setari), "Vaš o program" (despre), "Zapisaripe" (inregistrare): neologisme/imprumuturi, nesigure.
- "Čhin" (a taia), "Phab e subtitle" (a arde subtitrarile), "Rod" (cauta), "Ćid" (a trage/a captura), "Kër pale" (a reface): nesigure.
- "Ripiripe" (evidentiere), "Ćhandimos" (acoperire/redactare), "Vinjeta", "Glitch": nesigure.
- Ortografie: š č ž + th ph kh; nu s-a aplicat o norma unica Pan-Vlax; text neverificat de vorbitori nativi.

## Pagina
- "Eliberimata" (releases), "Ćhin" (mark up), "Pušti" (play), "Lista e parkerimenqi" (changelog), "dikhne" (viewers/trackers), "bišthaefta" (27), "ramome katar i čaći rig" (right to left): nesigure; neverificate de vorbitori nativi.

## Mesaje și ajutor
- rmy: neologisme/împrumuturi nesigure: „sluj” (strat), „dikhne” (vizitatori), „dendipe” (răspuns), „xasnaripe” (Utilizare), „zorarimos” (ajutor), „ćidipe” (captură), „slobodo” (liber).

## Mesaje și ajutor
- sr: Linux->Линукс, Windows->Виндоуз; termeni tehnici latini puși în backticks. rmy: termeni nesiguri (kodipe, backend, ladžaripe).

## ru

Termeni ru (nesiguri, ușor):
- Sharing (tab) -> «Публикация» (alternativă: «Общий доступ»)
- Redact -> «Скрыть»; Spotlight -> «Подсветка»; Frame -> «Рамка»
- Replay buffer -> «буфер повтора»; Pixelate -> «Пикселизация»
- Transcribe -> «Расшифровать речь»
- Green screen -> «Хромакей»; Glitch -> «Глитч»

## Mesaje și ajutor
- "PELICULA {}" tradus „PELICULA, versiune {}” (presupus versiune); "PELICULA: {}" tradus cu „ошибка” (presupus prefix de eroare); "FFmpeg: {}" cu „найден”: verificați contextul.

## rue

rue (русиньска, варіанта з Румуніі): переклад з помочёв ШІ, не проверена ридным говорічім.
- одкликаня (= link/ссылка): выбрано, є сумнів (альтернатива: ссылка/лінк)
- ділїня/поділити ся (share): выбрано, є сумнів
- выдїлёваня (highlight), закрытя (redact), світлова пляма (spotlight): сумнів
- гласка/правопис: ы, ё, ї, є, ґ; єд. форма не стандартизована, мішана з карпаторусиньскым стандартом
- ШІ (штучный інтелект), "ридны говорічі": сумнів

## Pagina
- скорочіня (shortcuts), позерати (watch), означити (mark up), затемніня (blur), токен, нечьовезательный (optional), Карта (tab): сумнів

## Mesaje și ajutor
- "PELICULA {}", "FFmpeg: {}", "OCR (tesseract): {}", "PELICULA: {}": adăugat cuvinte rusine (верзія/стан/хыба) pentru verificator; sensul exact nesigur
- Terminologie rusină (одкликаня, ділїня, выдїлёваня) ca în UI, nesigură

## sk

- Replay buffer: „vyrovnávacia pamäť opakovania" (neisté, ustálený termín chýba)
- burn subtitles: „pevne vložiť titulky" (alternatíva: „votkať/vpáliť")
- redact: „Zakryť"; spotlight: „Reflektor"; glitch ponechané
- Pixelate: „Pixelizácia"; transcribe: „Prepísať do textu"

## sq

- clipboard: lënë si huazim i përdorur gjerësisht (alternativë: "kujtesa e ndërmjetme")
- "Bufer riluajtjeje", "Pikselim", "Fshehje" (redact), "Reflektor" (spotlight), "Vendos në kornizë/sfond" (beautify/frame): të pakonsoliduara, shumë të përafërta
- "Ngulit titrat" (burn subtitles), "token", "proxy të kundërt", "Defekt dixhital" (glitch): terma jo plotësisht të qëndrueshëm
- Në README lënë të pandryshuara komentet brenda blloqeve të kodit (në anglisht)

## sr

sr (ћирилица, екавица) - termeni nesigurni:
- "clean-room": lăsat în engleză între ghilimele (nu are echivalent consacrat).
- "reverse proxy", "Basic auth", "CI", "tesseract", "whisper.cpp": lăsate în engleză.
- "бафер за поновни приказ" (replay buffer): alegere uzuală, nu există termen stabil.
- "траска" (pistă audio): alternativă "звучни запис".
- "Уоквири" (beautify/frame): aproximativ; "Прекривање" (redact), "Рефлектор" (spotlight).
- "Слика у секунди" (fps): alternativă "кадрова у секунди".
- "кôd" cu semn de lungime (norma sârbă) pentru "cod".
- Nerevizuit de vorbitori nativi.

## Pagina
- "жетон" (token), "трагач" (tracker), "рефлектор" (spotlight), "замагљивање" (blur): alegeri uzuale, nesigure.
- "clean-room" păstrat între ghilimele; "Пусти" pentru Play.

## Mesaje și ajutor
- Nume proprii latine transliterate în chirilică (Вејланд, Линукс, мекОС, Виспер, ВебДАВ); termeni tehnici latini minusculi puși în backticks pentru a trece verificarea.

## Mesaje și ajutor
- sr: Linux->Линукс, Windows->Виндоуз; termeni tehnici latini puși în backticks. rmy: termeni nesiguri (kodipe, backend, ladžaripe).

## tr

# tr — termeni nesiguri
- Redact (t_redact) -> "Karart" (alternativă: "Gizle"); mic dubiu.
- Spotlight -> "Spot ışığı"; Pixelate -> "Pikselle"; Glitch -> "Parazit" (alternativă: "Glitch").
- Replay buffer -> "yeniden oynatma arabelleği" (calc parțial; nu există termen consacrat).
- Clean-room -> "temiz oda (clean-room) yöntemi" (termen rar în turcă).
- Beautify/Frame -> "Çerçeve"; "Dikte" lăsat ca "dikte".
- README: statusul alpha.4 păstrat ca în sursa en (site-ul spune alpha.5).

## yi

yi (ייִדיש, YIVO) — termeni nesiguri:
- resp. escul: "פֿאַרדעקן" (redact), "שפּאָטליכט" (spotlight), "אויסהייבן" (highlight): calc/ales uzual, neconsacrat în softul idiș.
- "טראַנסקריביר" (transcribe), "קאָדירער" (encoder), "באַפֿער" (buffer), "סערטיפֿיקאַט": împrumuturi internaționale, fără echivalent idiș consacrat.
- "פּסעוודאָנים" pentru „pseudonim”; "אַפּאַראַט־קאָדירער" pentru hardware encoders.
- README: ancora (#באַקאַנטע-באַגרענעצונגען) conține semne diacritice; nu am verificat cum le tratează GitHub (e posibil să nu funcționeze linkul).
- Am folosit ortografia YIVO cu punctuație diacritică standard (פֿ, אַ, אָ, ײַ). Fără revizuire de vorbitor nativ.

## Pagina
- "קירצווענגען" (shortcuts), "שפּאָטליכט" (spotlight), "פֿאַרשמירן" (blur), "וואָלקן" (cloud), "קי" (IA): calcuri/alegeri neconsacrate.
- "וויכטואַלע קאַמערע" (virtual camera), "טראַפֿיקן טאָקן" (random token): nesigur.

## Ghiduri, dovezi și ghidare în direct (GUIDES.*.md, alpha.6)

Documentul `docs/GHIDURI.md` (ro) există și în celelalte 26 de limbi, ca `docs/GUIDES.<cod>.md`. Textul din `docs/GUIDES.en.md` este sursa pentru traduceri; comenzile, opțiunile și exemplele de cod rămân neschimbate (inclusiv cuvintele-cheie ale regulilor `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine:`). Traducerile sunt asistate de IA și nerevizuite de vorbitori nativi. Cel mai puțin sigure: rmy, crh, yi, rue, la, eo.
- Termeni de verificat: „amprentă perceptuală” (fingerprint), „ancoră de timp” (time anchor), „cosemnare” (co-signing), „audiodescriere”.
- Exemplul de pronunție (`CNRED = see en ar ee dee`) este lăsat în engleză în toate limbile.
