# PELICULA

**Recordatio tabulae, captae adnotatae et communicatio a te ipso hospitata — in Rust, sine ratione, sine nube, sine vestigatione.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · Latina
<!-- /langbar -->

PELICULA est implementatio *clean-room*, ab initio scripta, generis instrumentorum
quae «tabulam meam recordant et statim nexum mittunt». Differentia praecipua: nexus
ad **computatrum vel servitorem tuum** ducit, non ad nubem alienam.

> Status: `0.1.0-alpha.11`. Ab initio ad finem in Linux/X11 probatum. Itinera codicis
> pro Windows et macOS scripta et per probationes unitarias temptata sunt, sed
> **in machinis veris nondum cucurrerunt** — vide [Limitationes notae](#limitationes-notae).

## Facultates

| Facultas | Quomodo PELICULA id faciat |
|---|---|
| Recordatio uno click, sine termino temporis | `pelicula record` / bulla interfaciei; duratio maxima optionalis est |
| Tota tabula, unum monitorium, regio mure electa, fenestra | selector regionis in capta congelata; `--region`, `--monitor`, `--window` |
| Microphonum + sonus computatri, mixta | fontes in interfacie vel per `--mic`, `--system` elige |
| Camera interretialis sola, vel tabula + camera (imago in imagine) | angulus et magnitudo ordinabiles |
| Captae adnotatae | sagitta, linea, rectangulum, ellipsis, illustratio, pixelatio, stilus, textus, gradus numerati |
| Nexus communicationis in tabulam exscriptorum copiatus | servitor HTTP incorporatus, signum fortuitum 128 bitorum |
| Aditus privatus | tessera pro singulo nexu (Argon2id), exspiratio, revocatio |
| Quis spectaverit, quando et quam diu | statistica localis pro singulo nexu |
| Codex inserendi | `<iframe>` ad paginam spectatoris |
| Tituli et collectiones | bibliotheca localis perquirenda |
| Cryptographia | XChaCha20-Poly1305 per partes cum tessera longa pro fasciculis bibliothecae |
| Dictatio / transcriptio | subtituli `.vtt` locales per fasciculum exsecutabilem whisper.cpp (optionalis) |
| Windows, macOS, Linux; 27 linguae | ro, en, fr, it, es, pt, de, hu + 19 linguae in alpha.5 additae (vide infra) |

### Praeter fundamenta

Intermissio/continuatio · memoria iterationis («serva ultimas N secundas») · transmissio
RTMP live ad servitorem tuum · exportatio GIF optimata · sectio sine damno · conversio
MP4/WebM/MKV · extractio soni · mutatio celeritatis · numeratio retrograda · codificatores
materiales cum recursu automatico · recordatio soni solius · impositio ad WebDAV
proprium vel terminum HTTP proprium · imperium ex alio processu
(`pelicula stop|pause|resume|toggle|cancel`, compendiis systematis totius alligabilia) ·
intermedium Matroska contra casus resistens · modus portabilis (directorium `Data/`
iuxta fasciculum exsecutabilem).

Novum in alpha.2: 16 **effectus camerae** combinabiles · quilibet **fasciculus video,
imago vel fluxus retialis pro camera** · bulla camerae rotunda · **photographiae camerae** ·
**camera retialis** (MJPEG live per HTTP pro navigatris et VLC) · **camera virtualis**
Linux per v4l2loopback · transmissio ad **plures fines RTMP** simul · **recuperatio post
casum** (`pelicula recover`) · sectio ad tabulam exacta.

Novum in alpha.3: **compendia globalia** (Ctrl+Alt+F8/F9/F10) · reductio strepitus
microphoni, **orbitae soni separatae**, fasciculi pro fontibus soni · obscuratio regionis,
signum aquaticum, **subtituli inusti**, purgatio soni, positio in campo, clipeorum
coniunctio, APNG/WebP · instrumenta **obtectionis** opacae et luminis collecti · **codices
QR**, nexus visionibus limitati, celeritas ludendi et pagina spectatoris localizata ·
fasciculi exitus privati (0600), custodia spatii disci, initium horarium, camera
tabulae viridis.

Novum in alpha.4: **HTTPS** incorporatum pro communicatione (`serve --tls`) · **scaenae**
(tabula, plures camerae, imagines et textus in tela) · **illustratio clicorum et
compendiorum** · captio cum volutatione · **OCR** per tesseract · **editor sectionis**
visualis · **motor nativus** qui FFmpeg in Linux non requirit (video solum) · scripta
fasciculandi AppImage / forma PortableApps / DMG · via per portam systematis pro
Wayland non probata et captio soni systematis Windows WASAPI. Tota
workspace nunc pro Windows et macOS typos recte examinat, sed ibi adhuc numquam cucurrit.

### Novum in alpha.6: ductores et probationes

Proceduram semel inscribe. PELICULA eam in ductorem gradatim, quaestionarium, demonstrationem interactivam vel fasciculum SCORM vertit et recentem servat, omnia in computatro tuo.

- **Ductores, quaestionaria et demonstrationes interactivae.** Gradus ex clicis et clavibus tuis, textu in tabula notati; ductor HTML, quaestionarium, demonstratio «locum rectum preme», fasciculus SCORM, historia versionum, probationes accessibilitatis et descriptio audibilis.
- **Probatio inscriptionem tuam esse.** Origo signata, catena truncorum sigillata, ancora temporis, plures subscriptiones diversorum hominum, digitus perceptivus qui exemplum recodatum agnoscit, et manifestum C2PA pro c2patool. PELICULA ipsa C2PA non signat.
- **Ductor vivus et aditus localis pro AI.** Exercitator tabulam tuam veram legit et dicit in quo gradu sis; servitor MCP localis, lectioni tantum, adiutorem AI ductores tuos legere sinit sine eo quod computatrum relinquant.

📖 Documenta: [GUIDES.la.md](docs/GUIDES.la.md)

🔒 Versio 0.1.0-alpha.8 sequitur auditum securitatis adversarium: severa subscriptionum probatio in cosubscriptionibus, novus clavis sal in omni translatione per tesseram, limites in relais, tutela contra coniecturam tesserae verbi pro nexibus communicatis, et plenior IBAN et tesserarum verborum occultatio.

⬇️ [PELICULA depone](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Versio nova:** `pelicula check-update` vel globulus «Versionem novam quaere» in Optiones. `api.github.com` (quod locum IP tuum videt) tantum te petente appellatur, numquam in initio; nihil descarcatur neque instituitur. In telephono globulus solum paginam editionum in navigatro aperit.

### Linguae (alpha.5)

Interfacies, hoc README et pagina praesentationis in 27 linguis exstant:
ro, en, fr, it, es, pt, de, hu et, in alpha.5 additae, linguae minoritatum
nationalium Romaniae — uk, rmy, tr, crh, ru, sr (Cyrillica), sk, bg,
hr, el, yi (a dextra ad sinistram), cs, pl, hy, rue, sq, mk — itemque Esperanto (eo) et
Latina (la). Interfacies graphica typum litterarum DejaVu Sans incorporat ut
Armeniaca et Iudaeogermanica (Yiddish) in omni systemate appareant.

## Installatio

[FFmpeg](https://ffmpeg.org) in `PATH`, iuxta fasciculum exsecutabilem, vel in Optionibus constitutum esse debet.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Initium celere

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Compendia interfaciei: **F9** incipit/sistit, **F10** intermittit, **F8** capit tabulam.

Nexus ab ipsa PELICULA in rete locali praebentur (porta 7878 praecepta). Ad aditum
per interrete pone ante eam tuum ipsius procuratorem inversum HTTPS vel cuniculum;
tesserae nexuum ut Basic auth feruntur, itaque **extra LAN HTTPS utere**.

## Limitationes notae

- **Windows et macOS in ferramentis veris non probata sunt.** Mandata captionis generantur et per probationes unitarias temptantur, et CI omnia tria systemata aedificat, sed primus cursus verus tuus est; nuntii grate accipiuntur.
- **Wayland**: captio normalis X11 utitur. Via per portam systematis exstat (`pelicula record --wayland`, solum in aedificationibus cum `--features wayland`, GStreamer requirit), sed **numquam cucurrit**; donec confirmetur, sessione Xorg utere.
- **Sonus computatri** in Linux statim operatur; Windows «Stereo Mix» vel cablum audio virtuale requirit, macOS instrumentum reditus ut BlackHole.
- **Cameras verae, microphonum, sonus systematis, camera virtualis et transcriptio** in ambitu aedificationis temptari non potuerunt (instrumenta defuerunt). Effectus et imago in imagine per fasciculum pro camera usurpatum probati sunt, RTMP per servitorem localem.
- Compendia globalia interfaciei systemati inscribuntur, sed ignitio eorum in ambitu aedificationis verificari non potuit; pro subsidio alliga `pelicula toggle` et `pelicula stop` in optionibus ambitus tui.
- Index plenus problematum notorum in [AUDIT.md](AUDIT.md) (Romanice) est.
- Translationes (interfacies, README, pagina praesentationis) in omnes linguas praeter Romanicam et Anglicam ope intellegentiae artificialis factae sunt et **a nativis loquentibus non recensitae**; minime certae: rmy, crh, yi, rue, eo, la. Correctiones grate accipiuntur.

## Licentia et origo

[Apache-2.0](LICENSE). Vide [CLEANROOM.md](CLEANROOM.md) pro regulis originis
et [NOTICE](NOTICE) pro partibus tertiarum partium. Nomina productorum aliarum societatum
notae dominorum suorum sunt et solum comparationis causa memorantur.
