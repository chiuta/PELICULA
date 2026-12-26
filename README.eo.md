# PELICULA

**Ekranregistrado, komentariitaj ekrankopioj kaj memgastigata kunhavigo — en Rust, sen konto, sen nubo kaj sen spurado.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · Esperanto · [Latina](README.la.md)
<!-- /langbar -->

PELICULA estas "clean-room" realigo de nulo de la kategorio da iloj "registru
mian ekranon kaj tuj sendu ligilon". La ŝlosila diferenco: la ligilo montras
al **via propra komputilo aŭ servilo**, ne al nubo de iu alia.

> Stato: `0.1.0-alpha.11`. Kontrolita de komenco ĝis fino en Linux/X11. La
> kodvojoj por Windows kaj macOS estas skribitaj kaj unuotestitaj, sed **ankoraŭ
> ne funkciis en realaj maŝinoj** — vidu [Konataj limigoj](#konataj-limigoj).

## Funkcioj

| Funkcio | Kiel PELICULA realigas ĝin |
|---|---|
| Registrado per unu klako, sen templimo | `pelicula record` / la butono de la GUI; maksimuma daŭro estas laŭvola |
| Tuta ekrano, unu monitoro, per muso elektita areo, fenestro | areoelektilo sur frostigita kapto; `--region`, `--monitor`, `--window` |
| Mikrofono + sono de la komputilo, miksitaj | elektu fontojn en la GUI aŭ per `--mic`, `--system` |
| Nur retkamerao, aŭ ekrano + retkamerao (bildo en bildo) | alĝustigebla angulo kaj grandeco |
| Komentariitaj ekrankopioj | sago, linio, rektangulo, elipso, emfazo, pikselado, skribilo, teksto, numeritaj paŝoj |
| Kunhava ligilo kopiita al la tondujo | enkonstruita HTTP-servilo, hazarda 128-bita ĵetono |
| Privata aliro | pasvorto por ĉiu ligilo (Argon2id), eksvalidiĝo, revoko |
| Kiu spektis, kiam kaj kiom longe | lokaj statistikoj por ĉiu ligilo |
| Enkorpiga kodo | `<iframe>` al la spektila paĝo |
| Etikedoj kaj kolektoj | loka serĉebla biblioteko |
| Ĉifrado | pecoj ĉifritaj per XChaCha20-Poly1305 kun pasfrazo por dosieroj de la biblioteko |
| Diktado / transskribo | lokaj `.vtt`-subtitoloj per plenumebla dosiero de whisper.cpp (laŭvola) |
| Windows, macOS, Linux; 27 lingvoj | ro, en, fr, it, es, pt, de, hu + 19 lingvoj aldonitaj en alpha.5 (vidu sube) |

### Preter la bazaĵoj

Paŭzo/daŭrigo · reluda bufro ("konservi la lastajn N sekundojn") · viva
elsendo per RTMP al via propra servilo · optimumigita GIF-eksporto · senperda
tondado · konvertado al MP4/WebM/MKV · eltiro de sono · ŝanĝo de rapideco ·
retronombrado · aparataj kodiloj kun aŭtomata retropaŝo · registrado de nur
sono · alŝuto al via propra WebDAV aŭ propra HTTP-finpunkto · regado el alia
procezo (`pelicula stop|pause|resume|toggle|cancel`, ligeblaj al
sistemaj fulmklavoj) · kolaps-rezista meza formato Matroska · portebla reĝimo
(dosierujo `Data/` apud la plenumebla dosiero).

Nova en alpha.2: 16 kombineblaj **efektoj por la kamerao** · **ajna
videodosiero, bildo aŭ reta fluo kiel kamerao** · ronda kameraa veziko ·
**fotoj per la kamerao** · **reta kamerao** (viva MJPEG per HTTP por retumiloj
kaj VLC) · **virtuala kamerao** en Linux per v4l2loopback · elsendo al
**pluraj RTMP-celoj** samtempe · **rekupero post paneo** (`pelicula recover`)
· kadro-preciza tondado.

Nova en alpha.3: **ĝeneralaj fulmklavoj** (Ctrl+Alt+F8/F9/F10) · redukto de
mikrofona bruo, **apartaj sonspuroj**, dosieroj kiel sonfontoj · malklarigo de
areo, akvomarko, **brandataj subtitoloj**, sonpurigo, enkadrigo sur fono,
kunigo de klipoj, APNG/WebP · maldiafanaj iloj por **kovrado** kaj spotlumo ·
**QR-kodoj**, ligiloj kun limigo de spektoj, reprodukta rapideco kaj
lokalizita spektila paĝo · privataj eligaj dosieroj (0600), gardilo kontraŭ
plena disko, planita starto, kamerao kun verda ekrano.

Nova en alpha.4: enkonstruita **HTTPS** por kunhavigo (`serve --tls`) ·
**scenoj** (ekrano, pluraj kameraoj, bildoj kaj teksto sur kanvaso) ·
**emfazo de klakoj kaj fulmklavoj** · rulumada kapto · **OCR** per tesseract ·
vida **tondredaktilo** · **denaska motoro**, kiu ne bezonas FFmpeg en Linux
(nur video) · pakadaj skriptoj por AppImage / PortableApps-formato / DMG ·
neprovita vojo per Wayland-portalo kaj kapto de sistemsono per Windows WASAPI.
La tuta laborspaco nun trapasas la tipkontrolon por Windows kaj macOS, sed
ankoraŭ neniam funkciis tie.

### Nova en alpha.6: gvidiloj kaj pruvoj

Registru proceduron nur unufoje. PELICULA igas ĝin paŝ-post-paŝa gvidilo, kvizo, interaga demonstraĵo aŭ SCORM-pako kaj tenas ĝin aktuala, ĉio en via propra komputilo.

- **Gvidiloj, kvizoj kaj interagaj demonstraĵoj.** Paŝoj el viaj klakoj kaj klavoj, etikeditaj per la teksto sur la ekrano; HTML-gvidilo, kvizo, demonstraĵo „alklaku la ĝustan lokon“, SCORM-pako, versia historio, alireblecaj kontroloj kaj aŭdperskribo.
- **Pruvo ke registrado estas via.** Subskribita origino, sigelita blokĉeno, tempa ankro, pluraj subskriboj de malsamaj homoj, perceptebla fingrospuro kiu rekonas rekodigitan kopion, kaj C2PA-manifesto por c2patool. PELICULA mem ne subskribas C2PA.
- **Viva gvidilo kaj loka aliro por AI.** La trejnisto legas vian veran ekranon kaj diras ĉe kiu paŝo vi estas; loka nurlega MCP-servilo lasas AI-asistanton legi viajn gvidilojn sen ke ili forlasu vian komputilon.

📖 Dokumentaro: [GUIDES.eo.md](docs/GUIDES.eo.md)

🔒 Versio 0.1.0-alpha.8 sekvas post kontraŭula sekureca revizio: severa kontrolo de subskriboj ĉe kunsubskriboj, nova ŝlosila salo ĉe ĉiu transdono per bileto, limigoj ĉe la relajso, protekto kontraŭ diveno de pasvorto por komunigitaj ligiloj kaj pli plena kaŝado de IBAN-oj kaj pasvortoj.

⬇️ [Elŝuti PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nova versio:** `pelicula check-update` aŭ la butono „Serĉi novan version“ en Agordoj. `api.github.com` (kiu vidas vian IP-adreson) estas kontaktata nur laŭ via peto, neniam dum la lanĉo; nenio estas elŝutata nek instalata. Sur telefono la butono nur malfermas la paĝon de eldonoj en la retumilo.

### Lingvoj (alpha.5)

La interfaco, ĉi tiu README kaj la prezenta paĝo ekzistas en 27 lingvoj:
ro, en, fr, it, es, pt, de, hu kaj, aldonitaj en alpha.5, la lingvoj de la
naciaj minoritatoj de Rumanio — uk, rmy, tr, crh, ru, sr (cirila), sk, bg,
hr, el, yi (de dekstre maldekstren), cs, pl, hy, rue, sq, mk — plus
Esperanto (eo) kaj la latina (la). La GUI enkorpigas la tiparon DejaVu Sans,
por ke la armena kaj la jida aperu en ĉiu sistemo.

## Instalado

[FFmpeg](https://ffmpeg.org) devas troviĝi en `PATH`, apud la plenumebla dosiero, aŭ esti indikita en la Agordoj.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Rapida komenco

```bash
pelicula record                                   # tuta ekrano ĝis Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Fulmklavoj de la GUI: **F9** starto/halto, **F10** paŭzo, **F8** ekrankopio.

La ligilojn servas PELICULA mem en la loka reto (defaŭlte pordo 7878). Por
aliro el la interreto metu antaŭ ĝin vian propran HTTPS-inversan prokurilon
aŭ tunelon; la pasvortoj de la ligiloj vojaĝas kiel Basic-aŭtentigo, do
**uzu HTTPS ekster via loka reto**.

## Konataj limigoj

- **Windows kaj macOS ne estas provitaj en realaj aparatoj.** Iliaj kaptaj komandoj estas generitaj kaj unuotestitaj, kaj CI konstruas ĉiujn tri sistemojn, sed la unua reala funkciigo estas via; raportoj estas bonvenaj.
- **Wayland**: la normala kapto uzas X11. Vojo tra la sistema portalo ekzistas (`pelicula record --wayland`, nur en konstruaĵoj kun `--features wayland`, bezonas GStreamer), sed ĝi **neniam funkciis**; ĝis konfirmo, uzu Xorg-seancon.
- **Sono de la komputilo** funkcias el la skatolo en Linux; Windows bezonas "Stereo Mix" aŭ virtualan sonkablon, macOS buklan aparaton kiel BlackHole.
- **Realaj retkameraoj, mikrofono, sistemsono, la virtuala kamerao kaj la transskribo** ne povis esti provitaj en la konstrumedio (sen aparatoj). Efektoj kaj bildo en bildo estis kontrolitaj per dosiero uzata kiel kamerao, RTMP per loka servilo.
- La ĝeneralaj fulmklavoj de la GUI estas registritaj ĉe la sistemo, sed ilia ekfunkciiĝo ne povis esti kontrolita en la konstrumedio; kiel rezerva solvo, ligu `pelicula toggle` kaj `pelicula stop` en la agordoj de via labortablo.
- La plena listo de konataj problemoj estas en [AUDIT.md](AUDIT.md) (en la rumana).
- Tradukoj (interfaco, README, prezenta paĝo) en ĉiujn lingvojn krom la rumana kaj la angla estas verkitaj kun helpo de artefarita intelekto kaj **ne reviziitaj de denaskaj parolantoj**; plej necertaj: rmy, crh, yi, rue, eo, la. Korektoj estas bonvenaj.

## Licenco kaj origino

[Apache-2.0](LICENSE). Vidu [CLEANROOM.md](CLEANROOM.md) por la reguloj de
origino kaj [NOTICE](NOTICE) por eksteraj komponantoj. La nomoj de produktoj
de aliaj firmaoj estas varmarkoj de iliaj posedantoj kaj menciiĝas nur por
komparo.
