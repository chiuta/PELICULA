# PELICULA

**Snimanje zaslona, snimke zaslona s bilješkama i dijeljenje s vlastitog računala — u Rustu, bez računa, bez oblaka i bez praćenja.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · Hrvatski · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA je „clean-room” implementacija od nule za kategoriju alata „snimi zaslon
i odmah pošalji poveznicu”. Ključna razlika: poveznica vodi na **vaše vlastito
računalo ili poslužitelj**, a ne u tuđi oblak.

> Stanje: `0.1.0-alpha.11`. Provjereno od početka do kraja na Linux/X11. Putovi
> koda za Windows i macOS napisani su i testirani jediničnim testovima, ali
> **još nisu pokrenuti na stvarnim računalima** — vidi [Poznata ograničenja](#poznata-ograničenja).

## Mogućnosti

| Mogućnost | Kako to radi PELICULA |
|---|---|
| Snimanje jednim klikom, bez vremenskog ograničenja | `pelicula record` / gumb u grafičkom sučelju; najdulje trajanje je izborno |
| Cijeli zaslon, jedan monitor, područje odabrano mišem, prozor | odabir područja na zamrznutoj snimci; `--region`, `--monitor`, `--window` |
| Mikrofon + zvuk računala, pomiješani | izvore odaberite u grafičkom sučelju ili s `--mic`, `--system` |
| Samo web-kamera ili zaslon + web-kamera (slika u slici) | podesivi kut i veličina |
| Snimke zaslona s bilješkama | strelica, crta, pravokutnik, elipsa, isticanje, pikselizacija, olovka, tekst, numerirani koraci |
| Poveznica za dijeljenje kopirana u međuspremnik | ugrađeni HTTP poslužitelj, slučajni 128-bitni token |
| Privatni pristup | lozinka po poveznici (Argon2id), rok valjanosti, opoziv |
| Tko je gledao, kada i koliko dugo | lokalna statistika po poveznici |
| Kôd za ugradnju | `<iframe>` na stranicu s playerom |
| Oznake i zbirke | lokalna knjižnica s pretraživanjem |
| Šifriranje | XChaCha20-Poly1305 po blokovima, uz lozinku, za datoteke u knjižnici |
| Diktiranje / transkripcija | lokalni `.vtt` titlovi putem izvršne datoteke whisper.cpp (izborno) |
| Windows, macOS, Linux; 27 jezika | ro, en, fr, it, es, pt, de, hu + 19 jezika dodanih u alpha.5 (vidi niže) |

### Više od osnova

Pauziranje/nastavak · međuspremnik ponovnog prikaza („spremi zadnjih N sekundi”)
· RTMP emitiranje uživo na vlastiti poslužitelj · optimizirani izvoz GIF-a ·
obrezivanje bez gubitaka · pretvorba MP4/WebM/MKV · izdvajanje zvuka · promjena
brzine · odbrojavanje · sklopovski koderi s automatskim povratkom na
programske · snimanje samo zvuka · učitavanje na vlastiti WebDAV ili proizvoljnu
HTTP adresu · upravljanje iz drugog procesa (`pelicula stop|pause|resume|toggle|cancel`,
može se vezati na sistemske prečace) · Matroska međudatoteka otporna na rušenje ·
prijenosni način rada (mapa `Data/` uz izvršnu datoteku).

Novo u alpha.2: 16 **efekata kamere** koji se mogu kombinirati · **bilo koja
videodatoteka, slika ili mrežni stream kao kamera** · okrugli balon kamere ·
**fotografije kamerom** · **mrežna kamera** (MJPEG uživo preko HTTP-a za
preglednike i VLC) · **virtualna kamera** na Linuxu preko v4l2loopback ·
emitiranje na **više RTMP odredišta** istodobno · **oporavak nakon rušenja**
(`pelicula recover`) · obrezivanje točno do okvira.

Novo u alpha.3: **globalni prečaci** (Ctrl+Alt+F8/F9/F10) · smanjenje šuma
mikrofona, **odvojeni zvučni zapisi**, datoteke kao izvori zvuka · zamućivanje
područja, vodeni žig, **ugrađeni titlovi**, čišćenje zvuka, uokvirivanje na
pozadinu, spajanje isječaka, APNG/WebP · alati za neprozirno **zacrnjivanje** i
reflektor · **QR kodovi**, poveznice s ograničenim brojem pregleda, brzina
reprodukcije i lokalizirana stranica playera · privatne izlazne datoteke (0600),
zaštita od punog diska, zakazani početak, kamera sa zelenim zaslonom.

Novo u alpha.4: ugrađeni **HTTPS** za dijeljenje (`serve --tls`) · **scene**
(zaslon, više kamera, slike i tekst na platnu) · **isticanje klikova i
prečaca** · snimanje pomicanja · **OCR** preko tesseracta · vizualni **uređivač
obrezivanja** · **izvorni pogon** koji na Linuxu ne treba FFmpeg (samo video) ·
skripte za paketiranje AppImage / PortableApps format / DMG · neisprobani put
preko Wayland portala i snimanje sistemskog zvuka preko WASAPI-ja na Windowsima.
Cijeli radni prostor sada prolazi provjeru tipova za Windows i macOS, ali ondje
još nikada nije pokrenut.

### Novo u alpha.6: vodiči i dokazi

Snimite postupak jednom. PELICULA ga pretvara u vodič korak po korak, kviz, interaktivni demo ili SCORM paket i drži ga ažurnim, sve na vašem računalu.

- **Vodiči, kvizovi i interaktivni demoi.** Koraci iz vaših klikova i tipki, označeni tekstom na zaslonu; HTML vodič, kviz, demo „kliknite pravo mjesto“, SCORM paket, povijest verzija, provjere pristupačnosti i audiodeskripcija.
- **Dokaz da je snimka vaša.** Potpisano podrijetlo, zapečaćeni lanac blokova, vremensko sidro, više potpisa različitih osoba, perceptivni otisak koji prepoznaje ponovno kodiranu kopiju i C2PA manifest za c2patool. PELICULA sama ne potpisuje C2PA.
- **Vodič uživo i lokalni pristup za AI.** Coach čita vaš stvarni zaslon i kaže na kojem ste koraku; lokalni MCP poslužitelj samo za čitanje omogućuje AI asistentu da čita vaše vodiče bez da napuste računalo.

📖 Dokumentacija: [GUIDES.hr.md](docs/GUIDES.hr.md)

🔒 Verzija 0.1.0-alpha.8 slijedi nakon suparničke sigurnosne revizije: stroga provjera potpisa kod supotpisa, nova sol ključa pri svakom prijenosu putem karte, ograničenja na releju, zaštita od pogađanja lozinke za dijeljene poveznice i potpunije skrivanje IBAN-ova i lozinki.

⬇️ [Preuzmi PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nova verzija:** `pelicula check-update` ili gumb „Provjeri novu verziju” u odjeljku Postavke. `api.github.com` (koji vidi vašu IP adresu) kontaktira se samo na vaš zahtjev, nikada pri pokretanju; ništa se ne preuzima niti instalira. Na telefonu gumb samo otvara stranicu izdanja u pregledniku.

### Jezici (alpha.5)

Sučelje, ovaj README i stranica za predstavljanje postoje na 27 jezika:
ro, en, fr, it, es, pt, de, hu te, dodani u alpha.5, jezici nacionalnih
manjina u Rumunjskoj — uk, rmy, tr, crh, ru, sr (ćirilica), sk, bg, hr, el,
yi (zdesna nalijevo), cs, pl, hy, rue, sq, mk — uz esperanto (eo) i latinski
(la). Grafičko sučelje ugrađuje font DejaVu Sans kako bi se armenski i jidiš
prikazivali na svakom sustavu.

## Instalacija

[FFmpeg](https://ffmpeg.org) mora biti u `PATH`-u, uz izvršnu datoteku ili naveden u Postavkama.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Brzi početak

```bash
pelicula record                                   # cijeli zaslon do Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Prečaci u grafičkom sučelju: **F9** pokretanje/zaustavljanje, **F10** pauza, **F8** snimka zaslona.

Poveznice poslužuje sama PELICULA u lokalnoj mreži (zadani port je 7878). Za
pristup s interneta ispred postavite vlastiti HTTPS obrnuti proxy ili tunel;
lozinke poveznica putuju kao Basic autentifikacija, pa **izvan lokalne mreže
koristite HTTPS**.

## Poznata ograničenja

- **Windows i macOS nisu testirani na stvarnom sklopovlju.** Njihove naredbe za snimanje se generiraju i testiraju jediničnim testovima, a CI gradi sva tri sustava, ali prvo stvarno pokretanje je vaše; izvješća su dobrodošla.
- **Wayland**: uobičajeno snimanje koristi X11. Put preko sistemskog portala postoji (`pelicula record --wayland`, samo u izdanjima s `--features wayland`, treba GStreamer), ali **nikada nije pokrenut**; dok se ne potvrdi, koristite Xorg sesiju.
- **Zvuk računala** na Linuxu radi odmah; Windows traži „Stereo Mix” ili virtualni audio kabel, a macOS uređaj za povratnu petlju poput BlackHolea.
- **Prave web-kamere, mikrofon, sistemski zvuk, virtualna kamera i transkripcija** nisu se mogli isprobati u razvojnom okruženju (bez uređaja). Efekti i slika u slici provjereni su s datotekom kao kamerom, RTMP s lokalnim poslužiteljem.
- Globalni prečaci grafičkog sučelja registriraju se u sustavu, ali njihovo aktiviranje nije se moglo provjeriti u razvojnom okruženju; kao zamjenu povežite `pelicula toggle` i `pelicula stop` u postavkama radne površine.
- Cijeli popis poznatih problema nalazi se u [AUDIT.md](AUDIT.md) (na rumunjskom).
- Prijevodi (sučelje, README, stranica za predstavljanje) na sve jezike osim rumunjskog i engleskog izrađeni su uz pomoć umjetne inteligencije i **nisu ih pregledali izvorni govornici**; najmanje sigurni: rmy, crh, yi, rue, eo, la. Ispravci su dobrodošli.

## Licencija i podrijetlo

[Apache-2.0](LICENSE). Pravila o podrijetlu pogledajte u [CLEANROOM.md](CLEANROOM.md),
a komponente trećih strana u [NOTICE](NOTICE). Nazivi proizvoda drugih tvrtki
zaštitni su znakovi njihovih vlasnika i spominju se samo radi usporedbe.
