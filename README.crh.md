# PELICULA

**Ekran kaydı, işaretlengen ekran körüntileri ve öz kompyuterden paylaşuv — Rust'ta, hesapsız, bulutsız ve közetüvsiz.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · Qırımtatarca · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA — "ekranımnı kayd et ve derhal link yolla" türündeki programlarnıñ clean-room usulında, bütünley noldan yapılğan bir amelge keçirilüvidir. Baş farq: link **öz kompyuteriñizge yaki serveriñizge** bara, başqasınıñ bulutına degil.

> Alı: `0.1.0-alpha.11`. Linux/X11'de başından soñuna qadar tekşerilgen. Windows ve macOS
> kod yolları yazılğan ve birim-sınavdan keçirilgen, amma **aqiqiy kompyuterlerde daa
> çalıştırılmağan** — [Bilinğen kısıtlamalar](#bilinğen-kısıtlamalar) bölümine baqıñız.

## İmkânlar

| İmkân | PELICULA bunı nasıl yapa |
|---|---|
| Bir basuv ile kayd, vaqıt çeklemesiz | `pelicula record` / GUI tuğmesi; eñ uzun müddet ihtiyariy |
| Bütün ekran, bir monitor, sıçqan ile saylanğan saha, pencere | toqtatılğan körüntide saha saylavı; `--region`, `--monitor`, `--window` |
| Mikrofon + kompyuter sesi, qarışıq | menbalarnı GUI'de yaki `--mic`, `--system` ile saylañız |
| Yalñız veb-kamera yaki ekran + veb-kamera (resim içinde resim) | köşe ve ölçü ayarlana |
| İşaretlengen ekran körüntileri | oq, çizgi, tüz törtkün, elips, ayırıp köstermek, pikselleştirüv, kalem, metin, nomeralı adımlar |
| Paylaşuv linki panoğa kopiyalana | içine qurulğan HTTP server, tesadüfiy 128-bitlik token |
| Hususiy kirüv | her link içün parol (Argon2id), muddet, keri alma |
| Kim, ne vaqıt ve ne qadar baqtı | her link içün yerli statistika |
| Kömüv kodu | oynatqıç saifesine `<iframe>` |
| Etiketler ve kolleksiyalar | yerli, qıdırılıp olğan kitaphane |
| Şifrelev | kitaphane dosyaları içün parol ile parçalanğan XChaCha20-Poly1305 |
| Diktovka / metinge çevirüv | whisper.cpp icra etilgen dosyası ile yerli `.vtt` altyazılar (ihtiyariy) |
| Windows, macOS, Linux; 27 til | ro, en, fr, it, es, pt, de, hu + alpha.5'te ilâve etilgen 19 til (aşağıda baqıñız) |

### Esaslardan da ziyade

Fasıla/devam · tekrarlav tamponı ("soñki N saniyeni saqla") · öz serveriñizge RTMP canlı yayını ·
eñ yahşılanğan GIF ihracı · zayiatsız kesüv · MP4/WebM/MKV çevirüvi · ses çıqarmaq ·
tezlikni deñiştirmek · keri sayuv · özü almaşqan apparat kodlayıcılar · yalñız ses kaydı ·
öz WebDAV'ığa yaki HTTP adresine yükleme · başqa cereyandan idare
(`pelicula stop|pause|resume|toggle|cancel`, sistema umumiy qısqa yollarğa bağlanıp ola) ·
çöküvge dayanıqlı Matroska ara dosyası · taşınır rejim (programnıñ yanında `Data/` papkası).

alpha.2'de yañılıqlar: 16 qoşulıp kelgen **kamera effekti** · **kamera olaraq er bir video dosyası, resim yaki şebeke aqımı** · yuvarlaq kamera ·
**kamera fotoları** · **şebeke kamerası** (brauzerler ve VLC içün HTTP üzerinden canlı MJPEG) ·
v4l2loopback ile Linux **sanal kamerası** · bir vaqıtta **bir neçe RTMP adresine** yayım ·
**çöküvden soñ kerilemek** (`pelicula recover`) · kadrğa aniq kesüv.

alpha.3'te yañılıqlar: **umumiy qısqa yollar** (Ctrl+Alt+F8/F9/F10) · mikrofon gürültisini azaltuv,
**ayrı ses yolları**, dosyalarnı ses menbası olaraq qullanuv · saha bulanıqlaştıruvı,
sürü damğası, **yazılğan altyazılar**, ses temizlemesi, arqa zeminge çerçeveleme, kliplerni birleştirüv,
APNG/WebP · kesif **qaplama** ve projektor aletleri · **QR kodları**, baqış çeklemeli linkler,
oynatuv tezligi ve yerlileştirilgen baqıcı saifesi · hususiy çıqış dosyaları (0600),
disk tolması közetüvi, rejalaştırılğan başlav, yeşil ekranlı kamera.

alpha.4'te yañılıqlar: paylaşuv içün içine qurulğan **HTTPS** (`serve --tls`) · **sahnalar**
(tuvalde ekran, bir neçe kamera, resimler ve metin) · **basmalarnı ve qısqa yollarnı ayırıp köstermek** ·
aylandırma körüntisi · tesseract ile **OCR** · körünür **kesüv redaktorı** · Linux'ta FFmpeg
talap etmegen **yerli motor** (yalñız video) · AppImage / PortableApps-format / DMG paketleme skriptleri ·
sınalmağan Wayland portal yolu ve Windows WASAPI ile kompyuter sesi kaydı. Bütün iş sahası endi Windows ve macOS içün
tür tekşerüvinden keçe, amma orada daa hiç çalıştırılmağan.

### alpha.6’da yañı: rehberler ve isbatlar

Bir işni bir kere yazıñız. PELICULA onı adım-adım rehberge, sınavğa, etkileşimli demoğa yaki SCORM paketine çevirir ve yañı tutar; episi öz kompyuterinizde.

- **Rehberler, sınavlar ve etkileşimli demolar.** Basuvlarıñızdan ve tuşlarıñızdan çıqqan, ekrandaki metin ile etiketlengen adımlar; HTML rehber, sınav, “doğru yerge basıñız” demosı, SCORM paketi, versiya tarihı, erişilebilirlik teşkerüvleri ve sesli tasvir.
- **Yazınıñ sizge ait olğanınıñ isbatı.** İmzalı menşe, mühürlengen blok zinciri, vaqıt çapası, başqa-başqa insanlardan bir qaç imza, qaytadan kodlanğan kopiyanı tanığan qavrayış parmaq izi ve c2patool içün C2PA manifesti. PELICULA C2PA’nı özü imzalamay.
- **Canlı rehber ve yapay zekâ içün yerli erişim.** Koç aqiqiy ekranıñıznı oqur ve qaysı adımda olğanıñıznı ayta; faqat oqumaq içün yerli MCP serveri yapay zekâ yardımcısına rehberlerinizni kompyuterinizden çıqarmadan oqumağa imkân bere.

📖 Vesiqa: [GUIDES.crh.md](docs/GUIDES.crh.md)

🔒 0.1.0-alpha.8 sürümi hasımcasına bir emniyet denetlevinden soñ çıqtı: ortaq imzalarda qatiy imza teşkerüvi, her bilet aktarımında yañı anahtar tuzu, aktarıcıda cheklemeler, paylaşılğan bağlantılar içün qaba küç qorçalavı ve IBAN'larnıñ ve parollarnıñ daha tam gizlenüvi.

⬇️ [PELICULA'nı yükle](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Yañı versiya:** `pelicula check-update` yaki Ayarlar içindeki “Yañı versiya qıdır” tuğmesi. `api.github.com` (IP adresiñizni köre) ile yalıñız siz istegende bağlanıla, açılışta asla; iç bir şey yüklenmey ve qurulmay. Telefonda tuğme yalıñız versiyalar saifesini brauzerde aça.

### Tiller (alpha.5)

Interfeys, bu README ve tanıştıruv saifesi 27 tilde bar:
ro, en, fr, it, es, pt, de, hu ve alpha.5'te ilâve etilgen, Romaniyanıñ milliy azlıqlarınıñ tilleri —
uk, rmy, tr, crh, ru, sr (kirill), sk, bg, hr, el, yi (oñdan solğa), cs, pl, hy, rue, sq, mk — ve
Esperanto (eo) ile Latin (la). GUI DejaVu Sans şriftini içine ala, ermeni ve yidiş er sistemada kösterilsin dep.

## Quruv

[FFmpeg](https://ffmpeg.org) `PATH`'ta, icra etilgen dosyanıñ yanında yaki Ayarlarda kösterilgen olmalı.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Tez başlav

```bash
pelicula record                                   # Ctrl+C'ge qadar bütün ekran
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

GUI qısqa yolları: **F9** başla/toqtat, **F10** fasıla, **F8** ekran körüntisi.

Linkler yerli şebekede PELICULA'nıñ özü tarafından berile (ög belgilengen port 7878).
İnternetten kirmek içün aldına öz HTTPS reverse proxy'ñizni yaki tunelni qoyıñız;
link parolleri Basic auth olaraq yollana, bunıñ içün **LAN'dan tışarıda HTTPS qullanıñız**.

## Bilinğen kısıtlamalar

- **Windows ve macOS aqiqiy kompyuterlerde sınalmağan.** Olarnıñ kayd komandaları yaratıla ve birim-sınavdan keçirilgen, CI üç sistemanı da yığa, amma birinci aqiqiy çalıştıruv sizniñ; maluzatlar qabul etilir.
- **Wayland**: adiy kayd X11 qullana. Sistema portalı üzerinden bir yol bar (`pelicula record --wayland`, yalñız `--features wayland` ile yığılğan nushalarda, GStreamer kerek), amma o **hiç çalıştırılmağan**; tasdıqlanğanğa qadar Xorg seansını qullanıñız.
- **Kompyuter sesi** Linux'ta ilâvesiz çalışa; Windows'ta "Stereo Mix" yaki sanal ses kabeli, macOS'ta BlackHole kibi loopback cihazı kerek.
- **Aqiqiy veb-kameralar, mikrofon, sistema sesi, sanal kamera ve metinge çevirüv** yapuv muhitinde sınalıp olmadı (cihaz yoqtı). Effektler ve resim içinde resim kamera yerine qullanılğan dosya ile, RTMP yerli server ile tekşerildi.
- GUI'niñ umumiy qısqa yolları sistemağa kayd etile, amma olarnıñ çalışuvı yapuv muhitinde tekşerilip olmadı; yedek yol olaraq, masaüstü ayarlarıñızda `pelicula toggle` ve `pelicula stop` komandalarını bağlañız.
- Bilinğen meselelerniñ tam cedveli [AUDIT.md](AUDIT.md) dosyasında (romence).
- Romen ve ingliz tillerinden başqa er til içün tercimeler (interfeys, README, tanıştıruv saifesi) AI yardımı ile yapıldı ve **ana til sahipleri tarafından tekşerilmedi**; eñ şübeli: rmy, crh, yi, rue, eo, la. Tüzetmeler qabul etilir.

## Ruhsat ve menşe

[Apache-2.0](LICENSE). Menşe qaideleri içün [CLEANROOM.md](CLEANROOM.md) dosyasına,
üçünci taraf bölekleri içün [NOTICE](NOTICE) dosyasına baqıñız. Başqa şirketlerniñ mahsulat adları
olarnıñ sahiplerinıñ markalarıdır ve ancaq qıyaslav içün zikir etile.
