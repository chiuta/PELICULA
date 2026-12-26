# PELICULA

**Képernyőfelvétel, megjegyzésekkel ellátott képernyőképek és saját üzemeltetésű megosztás – Rustban, fiók, felhő és követés nélkül.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · Magyar · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

A PELICULA a „rögzítsd a képernyőm, és azonnal küldj egy linket” típusú eszközök tiszta szobás (clean-room), nulláról írt megvalósítása. A lényeges különbség: a link **a saját számítógépedre vagy szerveredre** mutat, nem valaki más felhőjébe.

> Állapot: `0.1.0-alpha.11`. Linux/X11 alatt végponttól végpontig ellenőrizve. A Windows és macOS kódútvonalak megvannak és egységtesztekkel ellenőrzöttek, de **valódi gépen még nem futtattuk őket** – lásd az [Ismert korlátozások](#ismert-korlátozások) részt.

## Funkciók

| Funkció | Hogyan oldja meg a PELICULA |
|---|---|
| Egykattintásos felvétel, időkorlát nélkül | `pelicula record` / a grafikus felület gombja; a maximális időtartam megadása nem kötelező |
| Teljes képernyő, egy monitor, egérrel kijelölt terület, egy ablak | területválasztó a befagyasztott képen; `--region`, `--monitor`, `--window` |
| Mikrofon + számítógép hangja, keverve | források kiválasztása a grafikus felületen vagy a `--mic`, `--system` kapcsolókkal |
| Csak webkamera, vagy képernyő + webkamera (kép a képben) | állítható sarok és méret |
| Megjegyzésekkel ellátott képernyőképek | nyíl, vonal, téglalap, ellipszis, kiemelés, pixelesítés, toll, szöveg, számozott lépések |
| A megosztási link a vágólapra kerül | beépített HTTP-szerver, véletlen 128 bites token |
| Privát hozzáférés | linkenkénti jelszó (Argon2id), lejárat, visszavonás |
| Ki, mikor és mennyi ideig nézte | helyi, linkenkénti statisztika |
| Beágyazási kód | `<iframe>` a lejátszóoldalra |
| Címkék és gyűjtemények | helyi, kereshető könyvtár |
| Titkosítás | blokkonkénti XChaCha20-Poly1305 jelmondattal a könyvtárfájlokhoz |
| Diktálás / átírás | helyi `.vtt` feliratok egy whisper.cpp futtatható fájllal (opcionális) |
| Windows, macOS, Linux; 27 nyelv | ro, en, fr, it, es, pt, de, hu + 19 nyelv, amely az alpha.5-ben került be (lásd alább) |

### Az alapokon túl

Szünet/folytatás · visszajátszási puffer („az utolsó N másodperc mentése”) · RTMP élő közvetítés a saját szerveredre · optimalizált GIF-export · veszteségmentes vágás · MP4/WebM/MKV konvertálás · hang kinyerése · sebességváltoztatás · visszaszámlálás · hardveres kódolók automatikus visszalépéssel · csak hangfelvétel · feltöltés a saját WebDAV- vagy egyéni HTTP-végpontodra · vezérlés másik folyamatból (`pelicula stop|pause|resume|toggle|cancel`, rendszerszintű billentyűparancsokhoz köthető) · összeomlásálló Matroska köztes formátum · hordozható mód (`Data/` mappa a futtatható fájl mellett).

Újdonság az alpha.2-ben: 16 egymással kombinálható **kameraeffektus** · bármilyen **videófájl, kép vagy hálózati adatfolyam kameraként** · kerek kamerabuborék · **kamerás fényképek** · **hálózati kamera** (élő MJPEG HTTP-n böngészőknek és VLC-nek) · Linuxon **virtuális kamera** a v4l2loopbacken keresztül · közvetítés **több RTMP-célra** egyszerre · **összeomlás utáni helyreállítás** (`pelicula recover`) · képkockapontos vágás.

Újdonság az alpha.3-ban: **globális billentyűparancsok** (Ctrl+Alt+F8/F9/F10) · mikrofon zajcsökkentés, **külön hangsávok**, fájlok hangforrásként · területelmosás, vízjel, **beégetett feliratok**, hangtisztítás, háttérkeretezés, klipek összefűzése, APNG/WebP · átlátszatlan **kitakarás** és reflektorfény eszközök · **QR-kódok**, megtekintésszámra korlátozott linkek, lejátszási sebesség és honosított megtekintőoldal · privát kimeneti fájlok (0600), lemezhely-védelem, ütemezett indítás, zöld hátteres kamera.

Újdonság az alpha.4-ben: beépített **HTTPS** a megosztáshoz (`serve --tls`) · **jelenetek** (képernyő, több kamera, képek és szöveg egy vásznon) · **kattintások és billentyűparancsok kiemelése** · görgetéses felvétel · **OCR** a tesseracton keresztül · vizuális **vágószerkesztő** · **natív motor**, amelynek Linuxon nincs szüksége FFmpegre (csak videó) · AppImage / PortableApps-formátumú / DMG csomagolási szkriptek · egy kipróbálatlan Wayland-portálútvonal és a Windows WASAPI rendszerhang-rögzítés. A teljes munkaterület típusellenőrzése már lefut Windowsra és macOS-re, de ott még soha nem futott.

### Újdonság az alpha.6-ban: útmutatók és bizonyítékok

Vegyen fel egy eljárást egyszer. A PELICULA lépésről lépésre útmutatóvá, kvízzé, interaktív demóvá vagy SCORM-csomaggá alakítja, és naprakészen tartja, mindezt a saját gépén.

- **Útmutatók, kvízek és interaktív demók.** Lépések a kattintásaiból és billentyűleütéseiből, a képernyőn látható szöveggel címkézve; HTML-útmutató, kvíz, „kattintson a megfelelő helyre” demó, SCORM-csomag, verziótörténet, akadálymentességi ellenőrzés és hangleírás.
- **Bizonyíték, hogy a felvétel az öné.** Aláírt eredet, lepecsételt blokklánc, időhorgony, több különböző személytől származó aláírás, egy érzékelési ujjlenyomat, amely felismeri az újrakódolt másolatot, és egy C2PA-jegyzék a c2patoolhoz. A PELICULA maga nem ír alá C2PA-t.
- **Élő útmutató és helyi AI-hozzáférés.** A coach a valódi képernyőjét olvassa, és megmondja, melyik lépésnél tart; egy helyi, csak olvasható MCP-kiszolgáló lehetővé teszi, hogy egy AI-asszisztens elolvassa az útmutatóit anélkül, hogy azok elhagynák a gépét.

📖 Dokumentáció: [GUIDES.hu.md](docs/GUIDES.hu.md)

🔒 A 0.1.0-alpha.8 verzió egy ellenséges szemléletű biztonsági audit nyomán készült: szigorú aláírás-ellenőrzés az együttes aláírásoknál, új kulcssó minden jegyes átvitelnél, korlátok a közvetítőn, nyers erő elleni védelem a megosztott hivatkozásoknál, valamint az IBAN-ok és jelszavak teljesebb kitakarása.

⬇️ [PELICULA letöltése](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Új verzió:** `pelicula check-update` vagy a(z) „Új verzió keresése” gomb itt: Beállítások. Az `api.github.com` címhez (amely látja az IP-címét) csak kérésre kapcsolódik, indításkor soha; semmit nem tölt le és nem telepít. Telefonon a gomb csak a kiadási oldalt nyitja meg a böngészőben.

### Nyelvek (alpha.5)

A felület, ez a README és a bemutatóoldal 27 nyelven érhető el: ro, en, fr, it, es, pt, de, hu, valamint az alpha.5-ben hozzáadott, Románia nemzeti kisebbségeinek nyelvei – uk, rmy, tr, crh, ru, sr (cirill), sk, bg, hr, el, yi (jobbról balra), cs, pl, hy, rue, sq, mk –, továbbá az eszperantó (eo) és a latin (la). A grafikus felület beágyazza a DejaVu Sans betűtípust, hogy az örmény és a jiddis minden rendszeren megjelenjen.

## Telepítés

Az [FFmpeg](https://ffmpeg.org)nek elérhetőnek kell lennie a `PATH`-ban, a futtatható fájl mellett, vagy be kell állítani a Beállításokban.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Gyors kezdés

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Grafikus felület billentyűparancsai: **F9** indítás/leállítás, **F10** szünet, **F8** képernyőkép.

A linkeket maga a PELICULA szolgálja ki a helyi hálózaton (alapértelmezés szerint a 7878-as porton). Internetes eléréshez tegyél elé saját HTTPS fordított proxyt vagy alagutat; a linkek jelszavai Basic hitelesítéssel utaznak, ezért **a LAN-on kívül használj HTTPS-t**.

## Ismert korlátozások

- **A Windows és a macOS valódi hardveren nem tesztelt.** A rögzítési parancsok előállnak és egységtesztekkel ellenőrzöttek, a CI mindhárom rendszerre fordít, de az első valódi futtatás a tiéd; a visszajelzéseket szívesen fogadjuk.
- **Wayland**: a normál rögzítés X11-et használ. Létezik útvonal a rendszerportálon keresztül (`pelicula record --wayland`, csak a `--features wayland` kapcsolóval készült buildekben, GStreamert igényel), de **még soha nem futott**; megerősítésig használj Xorg-munkamenetet.
- **A számítógép hangja** Linuxon külön beállítás nélkül működik; Windowson „Sztereó keverés” vagy virtuális audiokábel kell, macOS-en loopback eszköz, például BlackHole.
- **A valódi webkamerákat, a mikrofont, a rendszerhangot, a virtuális kamerát és az átírást** nem lehetett kipróbálni a fordítási környezetben (nincsenek eszközök). Az effektusokat és a kép a képben módot kameraként használt fájllal ellenőriztük, az RTMP-t helyi szerverrel.
- A grafikus felület globális billentyűparancsait regisztrálja a rendszernél, de a kiváltásukat nem lehetett ellenőrizni a fordítási környezetben; tartalékként kösd a `pelicula toggle` és a `pelicula stop` parancsot az asztali környezet beállításaiban.
- Az ismert problémák teljes listája az [AUDIT.md](AUDIT.md) fájlban található (románul).
- A fordítások (felület, README, bemutatóoldal) a románon és az angolon kívül minden nyelvre MI-támogatásúak, és **anyanyelvi beszélők nem ellenőrizték őket**; a legbizonytalanabbak: rmy, crh, yi, rue, eo, la. A javításokat szívesen fogadjuk.

## Licenc és eredet

[Apache-2.0](LICENSE). Az eredetre vonatkozó szabályokat a [CLEANROOM.md](CLEANROOM.md), a harmadik felek összetevőit a [NOTICE](NOTICE) tartalmazza. Más cégek terméknevei tulajdonosaik védjegyei, és csak összehasonlítás céljából szerepelnek.
