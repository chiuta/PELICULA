# PELICULA

**Zapisaripe e ekranosqo, fotografie ranglardi thaj del avri anda peski mašina — ando Rust, bi kontosko, bi nor thaj bi dikhipe.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · Romani čhib · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA si jekh program kerdo katar o nulla (clean-room) vaš o lilvari
„zapisar o ekrano thaj bićhal sigo jekh link”. I bari diferencia: o link
dikhel ki **tiri korkori mašina vaj servero**, na ando nor e avrenqo.

> Stato: `0.1.0-alpha.11`. Ladžardo dži ko agor pe Linux/X11. O kodo vaš Windows
> thaj macOS si ramome thaj ladžardo pe tikne kotora, ali **ni jekhvar na si
> ladžardo pe čačipaskere mašini** — dikh [Džande limiti](#džande-limiti).

## Šajipena

| Šajipe | Sar kerel les PELICULA |
|---|---|
| Zapisaripe jekhe klikosa, bi limiti vaxtosqi | `pelicula record` / o buton ando GUI; o maksimalno vaxt si alosardo |
| Sa o ekrano, jekh monitoro, jekh zona alosardi e mausosa, jekh kheroro | alosaripe e zonaqo pe jekh ačhardi fotografia; `--region`, `--monitor`, `--window` |
| Mikrofono + glaso e kompjuterosqo, mešime | alos e izvora ando GUI vaj e `--mic`, `--system` |
| Numaj webkamera, vaj ekrano + webkamera (picture in picture) | čoxa thaj baripe so šaj ruminas |
| Fotografie ranglardi | strela, linija, dreptunghi, elipsa, ripiripe, pikselizipe, penkalo, teksto, numerisarde pašo |
| O link vaš del avri si kopiimo ando clipboard | HTTP servero andro program, random token katar 128 bitura |
| Privatno drom | parola pe sako link (Argon2id), našelpe, lelpe palpale |
| Kon dikhlas, kana thaj sa dukh | lokalo statistiki pe sako link |
| Kodo vaš te thos | `<iframe>` ki pagina e playerosqi |
| Etiketi thaj kolekcie | lokalo biblioteka kaj šaj rodes |
| Šifrimos | XChaCha20-Poly1305 pe kotora, e frazasa-parola, vaš e file e bibliotekaqe |
| Diktiripe / transkribaripe | lokalo `.vtt` subtitle prekal jekh executabilo whisper.cpp (opcionalo) |
| Windows, macOS, Linux; 27 čhiba | ro, en, fr, it, es, pt, de, hu + 19 čhiba thode ando alpha.5 (dikh tele) |

### Maj but sar o bazno

Pauza/continuimos · buferi pale dikhipesqo („zapisar e paluno N sekundi”) · RTMP
live ko peskro servero · GIF optimizardo · čhinipe bi našaviba · konverzia
MP4/WebM/MKV · ankalipe e glasosqo · bari/tikni sigipe · xinavipe palpale ·
hardveroske kodekuri e automatikane palpalipasqe · zapisaripe numaj e glasosqo ·
del opre ko peskro WebDAV vaj ko HTTP endpoint · kontrola katar avri procesi
(`pelicula stop|pause|resume|toggle|cancel`, šaj te phanres le ki skurtaturi
e sistemosqi) · Matroska maškarutno so na našavel pe crash · portabilo mod
(o fascikulo `Data/` paš o executabilo).

Neo ando alpha.2: 16 **efekturi vaš e kamera** so šaj jekhipe · **video file,
fotografia vaj stream e rrjetaqo sar kamera** · kruglo kamera · **fotografie e
kamerasa** · **kamera ando rrjeta** (live MJPEG pe HTTP vaš browseri thaj VLC) ·
Linux **virtualno kamera** prekal v4l2loopback · del avri pe **but RTMP
destinaciji** jekhe vaxtoste · **lelpe palpale pala crash** (`pelicula recover`)
· čhinipe kadro pe kadro.

Neo ando alpha.3: **globalo skurtaturi** (Ctrl+Alt+F8/F9/F10) · tikniaripe e
zgomotosqo e mikrofonosqo, **alag audio pistes**, file sar izvora e glasosqo ·
zamutimos e zonaqo, watermark, **subtitle phabarde ando video**, čistipe e
glasosqo, fono pašo o video, jekhipe e clipenqo, APNG/WebP · **ćhandimos** thaj
spotlight bi te dikhel tala · **QR kodi**, linkuri e limitosa e dikhimatenqo,
sigipe e dikhipesqo thaj pagina e playerosqi ando čhib e manušesqi · privatno
file (0600), garda kana o disko si pherdo, startuipe planuimo, kamera e
zelenone ekranosa.

Neo ando alpha.4: **HTTPS** andro program vaš del avri (`serve --tls`) ·
**scene** (ekrano, but kamere, fotografie thaj teksto pe jekh canvas) ·
**ripiripe e klikonenqo thaj e skurtatenqo** · captura e ekranosqi so džal tele ·
**OCR** prekal tesseract · vizualo **editori vaš čhinipe** · **nativo motori**
so na mangel FFmpeg pe Linux (numaj video) · skripti vaš AppImage /
PortableApps / DMG · jekh drom prekal Wayland portal so na si ladžardo thaj
Windows WASAPI vaš glaso e sistemosqo. Sa o workspace si akana kontrolimo vaš
Windows thaj macOS, ali ni jekhvar na ćidlas kotche.

### Nevo ando alpha.6: ghiduria thaj dovade

Zapisin jekh procedura dojekh data. PELICULA kerel la ghid pașo-pașo, quiz, interaktivno demo vaj paketo SCORM thaj mukhel la aktualno — sa pe tuke jekhesko kompjuteri.

- **Ghiduria, quizuria thaj interaktivne demouria.** Pașa katar le kliki thaj le tastele, markime le tekstosa katar o ekrano; HTML ghid, quiz, demo „klikin ando drom o than”, SCORM paketo, istoriya le versiengiri, kontrolurya le accesibilitateske thaj audio-dikhipen.
- **Dovada kaj o zapisimos si tuko.** Semnime proveniența, sigilime lanțo le blokengo, timpo-ancora, but semnaturi katar aver manușa, perceptivno anglo so prindjarel jekh kopiya kodime palpale thaj manifesto C2PA le c2patool-esko. PELICULA korkori na semnil C2PA.
- **Dzivo ghid thaj lokalno drom le AI-eske.** O coach citil o chacho ekrano thaj phenel pe savo pașo sal; jekh lokalno MCP server numa le citimaske mukhel jekhe AI-ajutoritoreske te citil le ghiduria bi te džan avri katar o kompjuteri.

📖 Dokumentacija: [GUIDES.rmy.md](docs/GUIDES.rmy.md)

🔒 O verzia 0.1.0-alpha.8 avel palal jekh audit e surakhatuneskoro: strikto dikhipen e semnaturenqo ko kosemnaturi, neve sal e ćhavesko kaj sakone bileteski bićhalďi, limiti ko relé, arakhipen kaj o zoralo pobućharipen e paroliako kaj e ćhidne linkuri thaj maj but garuvipen e IBAN-enqo thaj e parolenqo.

⬇️ [Pherav PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nevi versie:** `pelicula check-update` vaj o butono «Rod nevi versie» ande Alosaripe. `api.github.com` (savo dikhel tiri IP adresa) phuchel pes numaj kana mangles, na kana phagel pes; khanči či ladel thaj či instalil. Po telefono o butono numaj phagel i pagina le versiengi ando browseri.

### Čhiba (alpha.5)

O interfejso, kadava README thaj i pagina e sikaviposqi si ande 27 čhiba:
ro, en, fr, it, es, pt, de, hu thaj, thode ando alpha.5, e čhiba e nacionalone
minoritetenqe katar i Romania — uk, rmy, tr, crh, ru, sr (kirilica), sk, bg,
hr, el, yi (katar o šuko ando bango), cs, pl, hy, rue, sq, mk — thaj
Esperanto (eo) thaj Latinica (la). O GUI ledol e fonto DejaVu Sans so te
dikhen armeniko thaj yiddish pe sako sistemo.

## Instalimos

[FFmpeg](https://ffmpeg.org) si te avel ando `PATH`, paš o executabilo, vaj
thodo ando Alosaripe.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Sigo starto

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Skurtaturi ando GUI: **F9** starto/ačhar, **F10** pauza, **F8** fotografia e
ekranosqi.

E linkuri si del avri e PELICULA korkori ando lokalo rrjeta (porto 7878 sar
si). Vaš o internet thov angla peskro HTTPS reverse proxy vaj jekh tunelo;
e paroli e linkenqe džan sar Basic auth, de **xasnisar HTTPS avri katar i LAN**.

## Džande limiti

- **Windows thaj macOS na si ladžarde pe čačipaskere mašini.** E komandi vaš captura si kerde thaj ladžarde pe kotora, thaj CI kerel build vaš e trin sistemi, ali o ango čačo starto si teró; mangas te ašunas.
- **Wayland**: e normalo captura xasnisarel X11. Si jekh drom prekal o portal e sistemosqo (`pelicula record --wayland`, numaj ande builds e `--features wayland`, mangel GStreamer) ali **ni jekhvar na si ladžardo**; dži kaj na si pačivalo, xasnisar jekh sesia Xorg.
- **O glaso e kompjuterosqo** kerel buti pe Linux bi ništa; pe Windows mangel „Stereo Mix” vaj jekh virtualno audio kablo, pe macOS jekh loopback mašina sar BlackHole.
- **Čačipaskere webkamere, mikrofono, glaso e sistemosqo, virtualno kamera thaj transkribaripe** na šaj ladžaren pe ando build (na sas mašini). E efekturi thaj picture-in-picture sas ladžarde jekh file sar kamera, RTMP jekhe lokalo serveros.
- E globalo skurtaturi ando GUI si registrimi ando sistemo, ali na šaj ladžaras te kerel buti; sar alternativa, phan `pelicula toggle` thaj `pelicula stop` ando alosaripe e desktoposqe.
- I sasti lista e džande problemenqi si ando [AUDIT.md](AUDIT.md) (ando rumunikani čhib).
- E prevedimata (interfejso, README, pagina e sikaviposqi) ande sa e čhiba avrenca katar rumunikani thaj anglikani si kerde e AI-sa thaj **na si dikhle katar manuša so vakeren e čhiba**; maj bi pačivale: rmy, crh, yi, rue, eo, la. Mangas te del tumen e sares.

## Licenca thaj katar avel

[Apache-2.0](LICENSE). Dikh [CLEANROOM.md](CLEANROOM.md) vaš e regule katar avel o kodo
thaj [NOTICE](NOTICE) vaš e kotora e avre manušenqe. E anava e produktonqe e
avre kompaniengere si marki e patronenqe lengere thaj si phende numaj vaš
te sikaves diferencia.
