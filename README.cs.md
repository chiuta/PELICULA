# PELICULA

**Nahrávání obrazovky, anotované snímky a sdílení na vlastním serveru — v jazyce Rust, bez účtu, bez cloudu a bez sledování.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · Čeština · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA je zcela nová implementace metodou „clean-room“ pro kategorii nástrojů
typu „nahraj obrazovku a hned pošli odkaz“. Zásadní rozdíl: odkaz vede
na **váš vlastní počítač nebo server**, ne do cizího cloudu.

> Stav: `0.1.0-alpha.11`. Ověřeno od začátku do konce na Linux/X11. Kód pro
> Windows a macOS je napsaný a otestovaný jednotkovými testy, ale **zatím nebyl
> spuštěn na skutečných počítačích** — viz [Známá omezení](#známá-omezení).

## Funkce

| Funkce | Jak ji PELICULA řeší |
|---|---|
| Nahrávání jedním kliknutím, bez časového omezení | `pelicula record` / tlačítko v grafickém rozhraní; maximální délka je volitelná |
| Celá obrazovka, jeden monitor, oblast vybraná myší, okno | výběr oblasti na zmrazeném snímku; `--region`, `--monitor`, `--window` |
| Mikrofon + zvuk počítače, smíchané | zdroje vyberete v grafickém rozhraní nebo pomocí `--mic`, `--system` |
| Pouze webkamera, nebo obrazovka + webkamera (obraz v obraze) | nastavitelný roh a velikost |
| Anotované snímky | šipka, čára, obdélník, elipsa, zvýraznění, pixelace, tužka, text, číslované kroky |
| Odkaz ke sdílení zkopírovaný do schránky | vestavěný HTTP server, náhodný 128bitový token |
| Soukromý přístup | heslo pro každý odkaz (Argon2id), vypršení platnosti, zrušení |
| Kdo se díval, kdy a jak dlouho | místní statistiky pro každý odkaz |
| Vkládací kód | `<iframe>` na stránku přehrávače |
| Štítky a kolekce | místní knihovna s vyhledáváním |
| Šifrování | blokové XChaCha20-Poly1305 s heslovou frází pro soubory knihovny |
| Diktování / přepis do textu | místní titulky `.vtt` pomocí spustitelného souboru whisper.cpp (volitelné) |
| Windows, macOS, Linux; 27 jazyků | ro, en, fr, it, es, pt, de, hu + 19 jazyků přidaných ve verzi alpha.5 (viz níže) |

### Nad rámec základů

Pozastavení/pokračování · vyrovnávací paměť pro zpětné přehrání („uložit
posledních N sekund“) · živé vysílání RTMP na váš vlastní server · optimalizovaný
export do GIF · bezztrátový ořez · převod MP4/WebM/MKV · extrakce zvuku · změna
rychlosti · odpočítávání · hardwarové kodéry s automatickým návratem k
softwarovým · nahrávání pouze zvuku · nahrávání na váš vlastní WebDAV nebo
vlastní HTTP koncový bod · ovládání z jiného procesu (`pelicula stop|pause|resume|toggle|cancel`,
lze přiřadit k systémovým zkratkám) · mezisoubor Matroska odolný proti pádu ·
přenosný režim (složka `Data/` vedle spustitelného souboru).

Novinky ve verzi alpha.2: 16 kombinovatelných **efektů kamery** · jako kamera
lze použít **libovolný videosoubor, obrázek nebo síťový stream** · kulatá bublina
kamery · **fotografie z kamery** · **síťová kamera** (živé MJPEG přes HTTP pro
prohlížeče a VLC) · **virtuální kamera** v Linuxu přes v4l2loopback · vysílání
na **několik cílů RTMP** najednou · **obnova po pádu** (`pelicula recover`) ·
snímkově přesný ořez.

Novinky ve verzi alpha.3: **globální zkratky** (Ctrl+Alt+F8/F9/F10) · potlačení
šumu mikrofonu, **samostatné zvukové stopy**, soubory jako zdroje zvuku ·
rozostření oblasti, vodoznak, **vypálené titulky**, čištění zvuku, umístění na
pozadí, spojování klipů, APNG/WebP · nástroje pro neprůhledné **zakrytí** a
reflektor · **QR kódy**, odkazy s omezeným počtem zhlédnutí, rychlost přehrávání
a lokalizovaná stránka přehrávače · soukromé výstupní soubory (0600), ochrana
před plným diskem, plánované spuštění, kamera se zeleným plátnem.

Novinky ve verzi alpha.4: vestavěné **HTTPS** pro sdílení (`serve --tls`) ·
**scény** (obrazovka, několik kamer, obrázky a text na plátně) · **zvýrazňování
kliknutí a zkratek** · snímání s posouváním · **OCR** přes tesseract · vizuální
**editor ořezu** · **nativní jádro**, které na Linuxu nepotřebuje FFmpeg (pouze
video) · skripty pro balíčky AppImage / ve formátu PortableApps / DMG · nevyzkoušená
cesta přes portál Waylandu a zachytávání zvuku systému přes WASAPI ve Windows.
Celý projekt se nyní úspěšně typově kontroluje pro Windows a macOS, ale stále tam
nikdy nebyl spuštěn.

### Novinka v alpha.6: průvodci a důkazy

Nahrajte postup jednou. PELICULA z něj udělá průvodce krok za krokem, kvíz, interaktivní ukázku nebo balíček SCORM a udrží ho aktuální — vše na vašem počítači.

- **Průvodci, kvízy a interaktivní ukázky.** Kroky z vašich kliknutí a kláves, popsané textem na obrazovce; HTML průvodce, kvíz, ukázka „klikněte na správné místo“, balíček SCORM, historie verzí, kontroly přístupnosti a zvukový popis.
- **Důkaz, že nahrávka je vaše.** Podepsaný původ, zapečetěný řetězec bloků, časová kotva, více podpisů různých lidí, percepční otisk, který pozná překódovanou kopii, a manifest C2PA pro c2patool. PELICULA sama C2PA nepodepisuje.
- **Živý průvodce a místní přístup pro AI.** Kouč čte vaši skutečnou obrazovku a říká, v jakém kroku jste; místní MCP server jen pro čtení umožní asistentovi AI číst vaše průvodce, aniž by opustili váš počítač.

📖 Dokumentace: [GUIDES.cs.md](docs/GUIDES.cs.md)

🔒 Verze 0.1.0-alpha.8 následuje po adverzním bezpečnostním auditu: přísná kontrola podpisů u spolupodpisů, nová sůl klíče při každém přenosu pomocí lístku, limity na relé, ochrana proti hádání hesla u sdílených odkazů a úplnější zakrývání čísel IBAN a hesel.

⬇️ [Stáhnout PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nová verze:** `pelicula check-update` nebo tlačítko „Zkontrolovat novou verzi“ v části Nastavení. `api.github.com` (který vidí vaši IP adresu) se kontaktuje jen na vaši žádost, nikdy při spuštění; nic se nestahuje ani neinstaluje. V telefonu tlačítko pouze otevře stránku vydání v prohlížeči.

### Jazyky (alpha.5)

Rozhraní, toto README i prezentační stránka existují ve 27 jazycích:
ro, en, fr, it, es, pt, de, hu a, přidané ve verzi alpha.5, jazyky
národnostních menšin v Rumunsku — uk, rmy, tr, crh, ru, sr (cyrilice), sk, bg,
hr, el, yi (zprava doleva), cs, pl, hy, rue, sq, mk — a dále esperanto (eo) a
latina (la). Grafické rozhraní obsahuje písmo DejaVu Sans, aby se arménština
a jidiš zobrazovaly na každém systému.

## Instalace

[FFmpeg](https://ffmpeg.org) musí být v `PATH`, vedle spustitelného souboru, nebo nastavený v Nastavení.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Rychlý start

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Zkratky v grafickém rozhraní: **F9** spustit/zastavit, **F10** pozastavit, **F8** snímek.

Odkazy obsluhuje přímo PELICULA v místní síti (ve výchozím nastavení port 7878).
Pro přístup z internetu postavte před ni vlastní reverzní proxy s HTTPS nebo
tunel; hesla k odkazům putují jako Basic auth, proto **mimo svou místní síť
používejte HTTPS**.

## Známá omezení

- **Windows a macOS nebyly otestovány na skutečném hardwaru.** Jejich příkazy pro záznam se generují a jsou otestovány jednotkovými testy a CI sestavuje všechny tři systémy, ale první skutečné spuštění je na vás; hlášení uvítáme.
- **Wayland**: běžný záznam používá X11. Cesta přes systémový portál existuje (`pelicula record --wayland`, pouze v sestaveních s `--features wayland`, vyžaduje GStreamer), ale **nikdy nebyla spuštěna**; dokud nebude potvrzena, používejte relaci Xorg.
- **Zvuk počítače** funguje v Linuxu hned po instalaci; Windows vyžaduje „Stereo Mix“ nebo virtuální audiokabel, macOS zařízení typu loopback, například BlackHole.
- **Skutečné webkamery, mikrofon, zvuk systému, virtuální kameru a přepis do textu** se v sestavovacím prostředí nepodařilo vyzkoušet (chyběla zařízení). Efekty a obraz v obraze byly ověřeny se souborem použitým jako kamera, RTMP s místním serverem.
- Globální zkratky grafického rozhraní jsou u systému registrovány, ale jejich spuštění se v sestavovacím prostředí nepodařilo ověřit; jako záložní řešení přiřaďte v nastavení svého desktopu `pelicula toggle` a `pelicula stop`.
- Úplný seznam známých problémů je v [AUDIT.md](AUDIT.md) (v rumunštině).
- Překlady (rozhraní, README, prezentační stránka) do všech jazyků kromě rumunštiny a angličtiny jsou vytvořeny s pomocí umělé inteligence a **nezkontrolovali je rodilí mluvčí**; nejméně jisté: rmy, crh, yi, rue, eo, la. Opravy uvítáme.

## Licence a původ

[Apache-2.0](LICENSE). Pravidla původu najdete v [CLEANROOM.md](CLEANROOM.md)
a komponenty třetích stran v [NOTICE](NOTICE). Názvy produktů jiných firem
jsou ochranné známky svých vlastníků a uvádějí se pouze pro srovnání.
