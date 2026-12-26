# PELICULA

**Nahrávanie obrazovky, anotované snímky obrazovky a zdieľanie z vlastného počítača — v jazyku Rust, bez účtu, bez cloudu a bez sledovania.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · Slovenčina · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA je implementácia kategórie nástrojov „nahraj obrazovku a hneď pošli
odkaz“ vytvorená od nuly metódou clean-room. Hlavný rozdiel: odkaz vedie na
**váš vlastný počítač alebo server**, nie do cudzieho cloudu.

> Stav: `0.1.0-alpha.11`. Overené od začiatku do konca na Linux/X11. Kódové
> cesty pre Windows a macOS sú napísané a otestované jednotkovými testami, ale
> **zatiaľ neboli spustené na skutočných strojoch** — pozri [Známe obmedzenia](#známe-obmedzenia).

## Funkcie

| Funkcia | Ako ju rieši PELICULA |
|---|---|
| Nahrávanie jedným kliknutím, bez časového limitu | `pelicula record` / tlačidlo v grafickom rozhraní; maximálna dĺžka je voliteľná |
| Celá obrazovka, jeden monitor, oblasť vybraná myšou, okno | výber oblasti na zmrazenom zábere; `--region`, `--monitor`, `--window` |
| Mikrofón + zvuk počítača, zmiešané | zdroje vyberiete v grafickom rozhraní alebo cez `--mic`, `--system` |
| Iba webkamera, alebo obrazovka + webkamera (obraz v obraze) | nastaviteľný roh a veľkosť |
| Anotované snímky obrazovky | šípka, čiara, obdĺžnik, elipsa, zvýraznenie, pixelizácia, pero, text, číslované kroky |
| Odkaz na zdieľanie skopírovaný do schránky | vstavaný HTTP server, náhodný 128-bitový token |
| Súkromný prístup | heslo pre každý odkaz (Argon2id), platnosť, zrušenie |
| Kto pozeral, kedy a ako dlho | lokálne štatistiky pre každý odkaz |
| Kód na vloženie | `<iframe>` na stránku prehrávača |
| Značky a zbierky | lokálna knižnica s vyhľadávaním |
| Šifrovanie | po blokoch XChaCha20-Poly1305 s prístupovou frázou pre súbory knižnice |
| Diktovanie / prepis | lokálne titulky `.vtt` cez spustiteľný súbor whisper.cpp (voliteľné) |
| Windows, macOS, Linux; 27 jazykov | ro, en, fr, it, es, pt, de, hu + 19 jazykov pridaných v alpha.5 (pozri nižšie) |

### Okrem základov

Pozastavenie/pokračovanie · vyrovnávacia pamäť opakovania („ulož posledných N
sekúnd“) · živé vysielanie RTMP na váš vlastný server · optimalizovaný export
GIF · bezstratové orezanie · konverzia MP4/WebM/MKV · extrakcia zvuku · zmena
rýchlosti · odpočítavanie · hardvérové kodéry s automatickým záložným
riešením · nahrávanie iba zvuku · nahrávanie na vlastný WebDAV alebo vlastný
koncový bod HTTP · ovládanie z iného procesu (`pelicula stop|pause|resume|toggle|cancel`,
priraditeľné k systémovým skratkám) · medzisúbor Matroska odolný voči pádom ·
prenosný režim (priečinok `Data/` vedľa spustiteľného súboru).

Novinky v alpha.2: 16 kombinovateľných **efektov kamery** · ako kamera slúži
ľubovoľný **videosúbor, obrázok alebo sieťový stream** · okrúhla bublina
kamery · **fotky z kamery** · **sieťová kamera** (živé MJPEG cez HTTP pre
prehliadače a VLC) · **virtuálna kamera** na Linuxe cez v4l2loopback ·
vysielanie na **viacero cieľov RTMP** naraz · **obnova po páde**
(`pelicula recover`) · orezanie presné na snímku.

Novinky v alpha.3: **globálne skratky** (Ctrl+Alt+F8/F9/F10) · potlačenie šumu
mikrofónu, **samostatné zvukové stopy**, súbory ako zdroje zvuku · rozostrenie
oblasti, vodoznak, **pevne vložené titulky**, čistenie zvuku, rámik na pozadí,
spájanie klipov, APNG/WebP · nepriehľadné **zakrytie** a nástroje reflektora ·
**kódy QR**, odkazy s limitom zobrazení, rýchlosť prehrávania a lokalizovaná
stránka prehrávača · súkromné výstupné súbory (0600), ochrana pred plným
diskom, plánovaný štart, kamera so zeleným plátnom.

Novinky v alpha.4: vstavané **HTTPS** pre zdieľanie (`serve --tls`) ·
**scény** (obrazovka, viacero kamier, obrázky a text na plátne) · **zvýraznenie
kliknutí a skratiek** · snímanie posúvaním · **OCR** cez tesseract · vizuálny
**editor orezania** · **vlastný engine**, ktorý na Linuxe nepotrebuje FFmpeg
(iba video) · skripty na balenie AppImage / vo formáte PortableApps / DMG ·
neotestovaná cesta cez portál Wayland a snímanie systémového zvuku cez
Windows WASAPI. Celý workspace teraz prejde kontrolou typov pre Windows a
macOS, no stále tam nikdy nebol spustený.

### Novinka v alpha.6: sprievodcovia a dôkazy

Nahrajte postup raz. PELICULA z neho urobí sprievodcu krok za krokom, kvíz, interaktívnu ukážku alebo balík SCORM a udrží ho aktuálny — všetko na vašom počítači.

- **Sprievodcovia, kvízy a interaktívne ukážky.** Kroky z vašich kliknutí a klávesov, popísané textom na obrazovke; HTML sprievodca, kvíz, ukážka „kliknite na správne miesto“, balík SCORM, história verzií, kontroly prístupnosti a zvukový popis.
- **Dôkaz, že nahrávka je vaša.** Podpísaný pôvod, zapečatený reťazec blokov, časová kotva, viac podpisov rôznych ľudí, percepčný odtlačok, ktorý spozná prekódovanú kópiu, a manifest C2PA pre c2patool. PELICULA sama C2PA nepodpisuje.
- **Živý sprievodca a miestny prístup pre AI.** Tréner číta vašu skutočnú obrazovku a hovorí, v ktorom kroku ste; miestny MCP server len na čítanie umožní asistentovi AI čítať vašich sprievodcov bez toho, aby opustili váš počítač.

📖 Dokumentácia: [GUIDES.sk.md](docs/GUIDES.sk.md)

🔒 Verzia 0.1.0-alpha.8 nasleduje po adverzárnom bezpečnostnom audite: prísna kontrola podpisov pri spolupodpisoch, nová soľ kľúča pri každom prenose cez tiket, limity na relé, ochrana proti hádaniu hesla pre zdieľané odkazy a úplnejšie zakrytie čísel IBAN a hesiel.

⬇️ [Stiahnuť PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nová verzia:** `pelicula check-update` alebo tlačidlo „Skontrolovať novú verziu“ v časti Nastavenia. `api.github.com` (ktorý vidí vašu IP adresu) sa kontaktuje len na vašu žiadosť, nikdy pri spustení; nič sa nesťahuje ani neinštaluje. V telefóne tlačidlo iba otvorí stránku vydaní v prehliadači.

### Jazyky (alpha.5)

Rozhranie, toto README a prezentačná stránka existujú v 27 jazykoch:
ro, en, fr, it, es, pt, de, hu a, pridané v alpha.5, jazyky národnostných
menšín v Rumunsku — uk, rmy, tr, crh, ru, sr (cyrilika), sk, bg, hr, el,
yi (sprava doľava), cs, pl, hy, rue, sq, mk — plus esperanto (eo) a latinčina
(la). Grafické rozhranie obsahuje písmo DejaVu Sans, aby sa arménčina a jidiš
zobrazovali na každom systéme.

## Inštalácia

[FFmpeg](https://ffmpeg.org) musí byť v `PATH`, vedľa spustiteľného súboru alebo nastavený v Nastaveniach.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Rýchly štart

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Skratky v grafickom rozhraní: **F9** spustiť/zastaviť, **F10** pozastaviť, **F8** snímka obrazovky.

Odkazy poskytuje samotná PELICULA v lokálnej sieti (predvolene port 7878).
Pre prístup z internetu pred ňu postavte vlastný reverzný proxy s HTTPS alebo
tunel; heslá odkazov sa prenášajú ako Basic auth, preto **mimo vašej LAN
používajte HTTPS**.

## Známe obmedzenia

- **Windows a macOS neboli otestované na skutočnom hardvéri.** Ich príkazy na záznam sa generujú a majú jednotkové testy a CI zostavuje všetky tri systémy, no prvé skutočné spustenie bude vaše; hlásenia sú vítané.
- **Wayland**: bežný záznam používa X11. Cesta cez systémový portál existuje (`pelicula record --wayland`, iba v zostaveniach s `--features wayland`, vyžaduje GStreamer), no **nikdy nebola spustená**; kým sa to nepotvrdí, použite reláciu Xorg.
- **Zvuk počítača** funguje na Linuxe hneď po inštalácii; Windows potrebuje „Stereo Mix“ alebo virtuálny zvukový kábel, macOS zariadenie typu loopback, napríklad BlackHole.
- **Skutočné webkamery, mikrofón, systémový zvuk, virtuálnu kameru a prepis** sa v zostavovacom prostredí nepodarilo vyskúšať (bez zariadení). Efekty a obraz v obraze boli overené so súborom použitým ako kamera, RTMP s lokálnym serverom.
- Globálne skratky grafického rozhrania sú registrované v systéme, no ich spustenie sa v zostavovacom prostredí nepodarilo overiť; ako záložné riešenie priraďte `pelicula toggle` a `pelicula stop` v nastaveniach pracovného prostredia.
- Úplný zoznam známych problémov je v [AUDIT.md](AUDIT.md) (po rumunsky).
- Preklady (rozhranie, README, prezentačná stránka) do všetkých jazykov okrem rumunčiny a angličtiny vznikli s pomocou AI a **nekontrolovali ich rodení hovoriaci**; najmenej isté: rmy, crh, yi, rue, eo, la. Opravy sú vítané.

## Licencia a pôvod

[Apache-2.0](LICENSE). Pravidlá pôvodu nájdete v [CLEANROOM.md](CLEANROOM.md)
a komponenty tretích strán v [NOTICE](NOTICE). Názvy produktov iných firiem sú
ochranné známky ich vlastníkov a uvádzajú sa iba na porovnanie.
