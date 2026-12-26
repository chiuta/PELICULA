# PELICULA

**Regjistrim ekrani, pamje ekrani me shënime dhe ndarje e vetëstrehuar — në Rust, pa llogari, pa re kompjuterike dhe pa gjurmim.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · Shqip · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA është një zbatim "clean-room", i shkruar nga e para, i kategorisë së
mjeteve "regjistro ekranin tim dhe dërgo menjëherë një lidhje". Dallimi kryesor:
lidhja çon te **kompjuteri ose serveri juaj**, jo te reja kompjuterike e dikujt tjetër.

> Gjendja: `0.1.0-alpha.11`. E verifikuar nga fillimi në fund në Linux/X11. Rrugët e
> kodit për Windows dhe macOS janë shkruar dhe testuar njësi për njësi, por **nuk
> janë ekzekutuar ende në makina reale** — shihni [Kufizime të njohura](#kufizime-të-njohura).

## Funksionet

| Funksioni | Si e realizon PELICULA |
|---|---|
| Regjistrim me një klikim, pa kufi kohe | `pelicula record` / butoni i ndërfaqes grafike; kohëzgjatja maksimale është opsionale |
| Ekran i plotë, një monitor, një zonë e zgjedhur me maus, një dritare | zgjedhës zone mbi një kapje të ngrirë; `--region`, `--monitor`, `--window` |
| Mikrofon + zë kompjuteri, të përzier | zgjidhni burimet në ndërfaqen grafike ose me `--mic`, `--system` |
| Vetëm kamera web, ose ekran + kamerë web (figurë në figurë) | cep dhe madhësi të rregullueshme |
| Pamje ekrani me shënime | shigjetë, vijë, drejtkëndësh, elipsë, theksim, pikselim, laps, tekst, hapa të numëruar |
| Lidhja e ndarjes kopjohet në clipboard | server HTTP i integruar, token i rastësishëm 128-bit |
| Qasje private | fjalëkalim për çdo lidhje (Argon2id), skadim, shfuqizim |
| Kush ka shikuar, kur dhe sa kohë | statistika lokale për çdo lidhje |
| Kod ngulitjeje | `<iframe>` drejt faqes së luajtësit |
| Etiketa dhe koleksione | bibliotekë lokale me kërkim |
| Enkriptim | XChaCha20-Poly1305 me copëza dhe frazëkalim për skedarët e bibliotekës |
| Diktim / transkriptim | titra `.vtt` lokale përmes një ekzekutuesi whisper.cpp (opsionale) |
| Windows, macOS, Linux; 27 gjuhë | ro, en, fr, it, es, pt, de, hu + 19 gjuhë të shtuara në alpha.5 (shihni më poshtë) |

### Përtej bazës

Pauzë/vazhdim · bufer riluajtjeje ("ruaj N sekondat e fundit") · transmetim
drejtpërdrejt RTMP drejt serverit tuaj · eksport GIF i optimizuar · prerje pa
humbje · konvertim MP4/WebM/MKV · nxjerrje zëri · ndryshim shpejtësie ·
numërim mbrapsht · koduesa harduerikë me kalim automatik në zgjidhje rezervë ·
regjistrim vetëm me zë · ngarkim në WebDAV-in tuaj ose në një pikë HTTP të
personalizuar · kontroll nga një proces tjetër (`pelicula stop|pause|resume|toggle|cancel`,
që mund të lidhen me shkurtore në nivel sistemi) · ndërmjetës Matroska i
qëndrueshëm ndaj ndërprerjeve · mënyrë portative (dosja `Data/` pranë ekzekutuesit).

Të reja në alpha.2: 16 **efekte kamere** që kombinohen · çdo **skedar video, imazh
ose transmetim rrjeti si kamerë** · flluskë kamere e rrumbullakët · **foto me kamerë** ·
**kamerë rrjeti** (MJPEG drejtpërdrejt mbi HTTP për shfletuesa dhe VLC) · **kamerë
virtuale** në Linux përmes v4l2loopback · transmetim në **disa destinacione RTMP**
njëkohësisht · **rikuperim pas ndërprerjesh** (`pelicula recover`) ·
prerje e saktë në nivel kuadri.

Të reja në alpha.3: **shkurtore globale** (Ctrl+Alt+F8/F9/F10) · reduktim zhurme
të mikrofonit, **pista zëri të ndara**, skedarë si burime zëri · turbullim zone,
filigranë, **titra të ngulitur**, pastrim zëri, vendosje në sfond, bashkim klipesh,
APNG/WebP · mjete për **fshehje** të errët dhe reflektor · **kode QR**, lidhje
me kufi shikimesh, shpejtësi luajtjeje dhe faqe shikuesi e lokalizuar · skedarë
dalës privatë (0600), mbrojtje nga disku i plotë, nisje e planifikuar, kamerë me ekran të gjelbër.

Të reja në alpha.4: **HTTPS** i integruar për ndarjen (`serve --tls`) · **skena**
(ekran, disa kamera, imazhe dhe tekst mbi një kanavacë) · **theksim klikimesh dhe
shkurtoresh** · kapje me lëvizje · **OCR** përmes tesseract · një **redaktor
prerjeje** vizual · një **motor vendas** që në Linux nuk kërkon FFmpeg (vetëm
video) · skripte paketimi AppImage / format PortableApps / DMG · një rrugë e
paprovuar përmes portalit Wayland dhe kapje e zërit të sistemit me WASAPI në
Windows. I gjithë hapësira e punës tani kalon kontrollin e tipave për Windows dhe
macOS, por ende nuk është ekzekutuar kurrë atje.

### E reja në alpha.6: udhëzues dhe prova

Regjistroni një procedurë vetëm një herë. PELICULA e kthen në udhëzues hap pas hapi, kuiz, demo interaktive ose paketë SCORM dhe e mban të përditësuar, gjithçka në kompjuterin tuaj.

- **Udhëzues, kuize dhe demo interaktive.** Hapa nga klikimet dhe tastet tuaja, të etiketuar me tekstin në ekran; udhëzues HTML, kuiz, demo «klikoni vendin e duhur», paketë SCORM, historik versionesh, kontrolle qasshmërie dhe audiopërshkrim.
- **Prova që një regjistrim është i juaji.** Prejardhje e nënshkruar, zinxhir bllokqesh i vulosur, spirancë kohe, disa nënshkrime nga njerëz të ndryshëm, një gjurmë perceptuale që njeh një kopje të rikoduar dhe një manifest C2PA për c2patool. PELICULA nuk nënshkruan vetë C2PA.
- **Udhëzues i drejtpërdrejtë dhe qasje lokale për IA-në.** Trajneri lexon ekranin tuaj real dhe thotë në cilin hap jeni; një server lokal MCP vetëm për lexim e lë një asistent IA të lexojë udhëzuesit tuaj pa dalë nga kompjuteri.

📖 Dokumentacioni: [GUIDES.sq.md](docs/GUIDES.sq.md)

🔒 Versioni 0.1.0-alpha.8 vjen pas një auditimi sigurie kundërshtar: verifikim i rreptë i nënshkrimeve te bashkënënshkrimet, kripë e re çelësi për çdo transferim me biletë, kufizime në rele, mbrojtje nga hamendësimi i fjalëkalimit për lidhjet e ndara dhe fshehje më e plotë e IBAN-eve dhe fjalëkalimeve.

⬇️ [Shkarko PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Version i ri:** `pelicula check-update` ose butoni «Kontrollo për version të ri» te Cilësime. `api.github.com` (që sheh adresën tuaj IP) kontaktohet vetëm kur e kërkoni ju, kurrë në nisje; asgjë nuk shkarkohet dhe nuk instalohet. Në telefon butoni vetëm hap faqen e versioneve në shfletues.

### Gjuhët (alpha.5)

Ndërfaqja, ky README dhe faqja e prezantimit ekzistojnë në 27 gjuhë:
ro, en, fr, it, es, pt, de, hu dhe, të shtuara në alpha.5, gjuhët e minoriteteve
kombëtare të Rumanisë — uk, rmy, tr, crh, ru, sr (cirilik), sk, bg,
hr, el, yi (nga e djathta në të majtë), cs, pl, hy, rue, sq, mk — plus esperanto (eo) dhe
latinisht (la). Ndërfaqja grafike përfshin shkronjën DejaVu Sans, që armenishtja
dhe jidishja të shfaqen në çdo sistem.

## Instalimi

[FFmpeg](https://ffmpeg.org) duhet të jetë në `PATH`, pranë ekzekutuesit, ose i caktuar te Cilësimet.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Fillim i shpejtë

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Shkurtoret e ndërfaqes grafike: **F9** nis/ndal, **F10** pauzë, **F8** pamje ekrani.

Lidhjet shërbehen nga vetë PELICULA në rrjetin lokal (porta 7878 si parazgjedhje).
Për qasje nga interneti vendosni përpara tij një proxy të kundërt HTTPS ose një
tunel tuajin; fjalëkalimet e lidhjeve udhëtojnë si Basic auth, ndaj **përdorni HTTPS jashtë LAN-it tuaj**.

## Kufizime të njohura

- **Windows dhe macOS nuk janë testuar në harduer real.** Komandat e tyre të kapjes gjenerohen dhe testohen njësi për njësi, dhe CI ndërton të tre sistemet, por ekzekutimi i parë real është i juaji; raportimet mirëpriten.
- **Wayland**: kapja normale përdor X11. Ekziston një rrugë përmes portalit të sistemit (`pelicula record --wayland`, vetëm në ndërtime me `--features wayland`, kërkon GStreamer), por **nuk është ekzekutuar kurrë**; deri në konfirmim, përdorni një seancë Xorg.
- **Zëri i kompjuterit** funksionon menjëherë në Linux; Windows kërkon "Stereo Mix" ose një kabllo audio virtuale, macOS një pajisje loopback si BlackHole.
- **Kamerat web reale, mikrofoni, zëri i sistemit, kamera virtuale dhe transkriptimi** nuk u provuan dot në mjedisin e ndërtimit (pa pajisje). Efektet dhe figura-në-figurë u verifikuan me një skedar të përdorur si kamerë, RTMP me një server lokal.
- Shkurtoret globale të ndërfaqes grafike regjistrohen te sistemi, por nisja e tyre nuk u verifikua dot në mjedisin e ndërtimit; si zgjidhje rezervë, lidhni `pelicula toggle` dhe `pelicula stop` te cilësimet e desktopit tuaj.
- Lista e plotë e problemeve të njohura është te [AUDIT.md](AUDIT.md) (në rumanisht).
- Përkthimet (ndërfaqja, README, faqja e prezantimit) në çdo gjuhë tjetër përveç rumanishtes dhe anglishtes janë të ndihmuara nga IA dhe **nuk janë shqyrtuar nga folës amtarë**; më pak të sigurtat: rmy, crh, yi, rue, eo, la. Korrigjimet mirëpriten.

## Licenca dhe prejardhja

[Apache-2.0](LICENSE). Shihni [CLEANROOM.md](CLEANROOM.md) për rregullat e prejardhjes
dhe [NOTICE](NOTICE) për përbërësit e palëve të treta. Emrat e produkteve të
kompanive të tjera janë marka tregtare të pronarëve të tyre dhe përmenden vetëm për krahasim.
