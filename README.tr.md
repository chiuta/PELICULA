# PELICULA

**Ekran kaydı, açıklamalı ekran görüntüleri ve kendi sunucunuzdan paylaşım — Rust ile, hesap, bulut ve izleme olmadan.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · Türkçe · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA, "ekranımı kaydet ve hemen bir bağlantı gönder" türündeki araçların
temiz oda (clean-room) yöntemiyle, sıfırdan yazılmış bir uygulamasıdır. Temel
fark: bağlantı, başkasının bulutuna değil **sizin kendi bilgisayarınıza veya
sunucunuza** işaret eder.

> Durum: `0.1.0-alpha.11`. Linux/X11 üzerinde uçtan uca doğrulandı. Windows ve
> macOS kod yolları yazıldı ve birim testlerinden geçti ancak **henüz gerçek
> makinelerde çalıştırılmadı** — bkz. [Bilinen sınırlamalar](#bilinen-sınırlamalar).

## Özellikler

| Özellik | PELICULA bunu nasıl yapar |
|---|---|
| Tek tıkla kayıt, süre sınırı yok | `pelicula record` / arayüzdeki düğme; en uzun süre isteğe bağlıdır |
| Tam ekran, tek monitör, fareyle seçilen bölge, pencere | dondurulmuş yakalama üzerinde bölge seçici; `--region`, `--monitor`, `--window` |
| Mikrofon + bilgisayar sesi, karıştırılmış | kaynakları arayüzden ya da `--mic`, `--system` ile seçin |
| Yalnızca web kamerası veya ekran + web kamerası (resim içinde resim) | ayarlanabilir köşe ve boyut |
| Açıklamalı ekran görüntüleri | ok, çizgi, dikdörtgen, elips, vurgulama, pikselleme, kalem, metin, numaralı adımlar |
| Paylaşım bağlantısı panoya kopyalanır | yerleşik HTTP sunucusu, rastgele 128 bitlik belirteç |
| Özel erişim | bağlantı başına parola (Argon2id), son kullanma tarihi, iptal |
| Kimin, ne zaman ve ne kadar izlediği | bağlantı başına yerel istatistikler |
| Gömme kodu | oynatıcı sayfasına `<iframe>` |
| Etiketler ve koleksiyonlar | yerel, aranabilir kitaplık |
| Şifreleme | kitaplık dosyaları için parola ile parçalı XChaCha20-Poly1305 |
| Dikte / yazıya dökme | whisper.cpp çalıştırılabilir dosyası üzerinden yerel `.vtt` altyazıları (isteğe bağlı) |
| Windows, macOS, Linux; 27 dil | ro, en, fr, it, es, pt, de, hu + alpha.5'te eklenen 19 dil (aşağıya bakın) |

### Temel işlevlerin ötesinde

Duraklat/sürdür · yeniden oynatma arabelleği ("son N saniyeyi kaydet") · kendi
sunucunuza RTMP ile canlı yayın · optimize edilmiş GIF dışa aktarma · kayıpsız
kırpma · MP4/WebM/MKV dönüştürme · ses çıkarma · hız değiştirme · geri sayım ·
otomatik geri dönüşlü donanım kodlayıcıları · yalnızca ses kaydı · kendi
WebDAV veya özel HTTP uç noktanıza yükleme · başka bir süreçten denetim
(`pelicula stop|pause|resume|toggle|cancel`, sistem genelindeki kısayollara
bağlanabilir) · çökmeye dayanıklı Matroska ara dosyası · taşınabilir mod
(çalıştırılabilir dosyanın yanında `Data/` klasörü).

alpha.2 ile gelenler: birbiriyle birleştirilebilen 16 **kamera efekti** · kamera
olarak herhangi bir **video dosyası, görüntü veya ağ akışı** · yuvarlak kamera
balonu · **kamera fotoğrafları** · **ağ kamerası** (tarayıcılar ve VLC için HTTP
üzerinden canlı MJPEG) · v4l2loopback ile Linux **sanal kamerası** · aynı anda
**birden çok RTMP hedefine** yayın · **çökme sonrası kurtarma**
(`pelicula recover`) · kare doğruluğunda kırpma.

alpha.3 ile gelenler: **genel kısayollar** (Ctrl+Alt+F8/F9/F10) · mikrofon
gürültü azaltma, **ayrı ses kanalları**, ses kaynağı olarak dosyalar · bölge
bulanıklaştırma, filigran, **videoya gömülü altyazı**, ses temizleme, arka plana
çerçeveleme, klip birleştirme, APNG/WebP · opak **karartma** ve spot ışığı
araçları · **QR kodları**, görüntülenme sınırlı bağlantılar, oynatma hızı ve
yerelleştirilmiş izleyici sayfası · özel çıktı dosyaları (0600), düşük disk
koruması, zamanlanmış başlatma, yeşil perdeli kamera.

alpha.4 ile gelenler: paylaşım için yerleşik **HTTPS** (`serve --tls`) ·
**sahneler** (bir tuval üzerinde ekran, birkaç kamera, görüntü ve metin) ·
**tıklama ve kısayol vurgulama** · kaydırmalı yakalama · tesseract ile **OCR** ·
görsel **kırpma düzenleyicisi** · Linux'ta FFmpeg gerektirmeyen **yerel motor**
(yalnızca video) · AppImage / PortableApps biçimi / DMG paketleme betikleri ·
denenmemiş bir Wayland portal yolu ve Windows WASAPI ile sistem sesi yakalama.
Çalışma alanının tamamı artık Windows ve macOS için tür denetiminden geçiyor,
ancak orada hâlâ hiç çalıştırılmadı.

### alpha.6’da yeni: rehberler ve kanıtlar

Bir işlemi bir kez kaydedin. PELICULA onu adım adım rehbere, sınava, etkileşimli demoya veya SCORM paketine dönüştürür ve güncel tutar; hepsi kendi bilgisayarınızda.

- **Rehberler, sınavlar ve etkileşimli demolar.** Tıklamalarınızdan ve tuşlarınızdan çıkan, ekrandaki metinle etiketlenmiş adımlar; HTML rehber, sınav, “doğru yere tıklayın” demosu, SCORM paketi, sürüm geçmişi, erişilebilirlik denetimleri ve sesli betimleme.
- **Kaydın size ait olduğunun kanıtı.** İmzalı köken, mühürlü blok zinciri, zaman çıpası, farklı kişilerden birden çok imza, yeniden kodlanmış bir kopyayı tanıyan algısal parmak izi ve c2patool için bir C2PA bildirimi. PELICULA C2PA’yı kendisi imzalamaz.
- **Canlı rehber ve yapay zekâ için yerel erişim.** Koç gerçek ekranınızı okur ve hangi adımda olduğunuzu söyler; yalnızca okuma yapan yerel bir MCP sunucusu, bir yapay zekâ asistanının rehberlerinizi bilgisayarınızdan çıkmadan okumasını sağlar.

📖 Belgeler: [GUIDES.tr.md](docs/GUIDES.tr.md)

🔒 Sürüm 0.1.0-alpha.8, hasımsal bir güvenlik denetiminin ardından geliyor: ortak imzalarda sıkı imza doğrulaması, her bilet aktarımında yeni bir anahtar tuzu, aktarıcıda sınırlar, paylaşılan bağlantılar için kaba kuvvet koruması ve IBAN numaralarının ile parolaların daha eksiksiz maskelenmesi.

⬇️ [PELICULA'yı indir](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Yeni sürüm:** `pelicula check-update` veya Ayarlar içindeki “Yeni sürümü denetle” düğmesi. `api.github.com` adresine (IP adresinizi görür) yalnızca siz istediğinizde bağlanılır, açılışta asla; hiçbir şey indirilmez veya kurulmaz. Telefonda düğme yalnızca sürümler sayfasını tarayıcıda açar.

### Diller (alpha.5)

Arayüz, bu README ve tanıtım sayfası 27 dilde mevcuttur: ro, en, fr, it, es,
pt, de, hu ve alpha.5'te eklenen, Romanya'daki ulusal azınlıkların dilleri —
uk, rmy, tr, crh, ru, sr (Kiril), sk, bg, hr, el, yi (sağdan sola), cs, pl,
hy, rue, sq, mk — ile Esperanto (eo) ve Latince (la). Arayüz, Ermenice ve
Yidiş'in her sistemde görüntülenebilmesi için DejaVu Sans yazı tipini gömer.

## Kurulum

[FFmpeg](https://ffmpeg.org), `PATH` içinde, çalıştırılabilir dosyanın yanında olmalı ya da Ayarlar'da belirtilmelidir.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Hızlı başlangıç

```bash
pelicula record                                   # Ctrl+C'ye kadar tüm ekran
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Arayüz kısayolları: **F9** başlat/durdur, **F10** duraklat, **F8** ekran görüntüsü.

Bağlantıları PELICULA'nın kendisi yerel ağda sunar (varsayılan bağlantı noktası
7878). İnternetten erişim için önüne kendi HTTPS ters vekil sunucunuzu ya da bir
tünel koyun; bağlantı parolaları Basic kimlik doğrulamasıyla iletilir, bu
yüzden **yerel ağınızın dışında HTTPS kullanın**.

## Bilinen sınırlamalar

- **Windows ve macOS gerçek donanımda denenmedi.** Yakalama komutları üretilir ve birim testlerinden geçer, CI üç sistemi de derler, ancak ilk gerçek çalıştırma sizindir; geri bildirimler memnuniyetle karşılanır.
- **Wayland**: normal yakalama X11 kullanır. Sistem portalı üzerinden bir yol vardır (`pelicula record --wayland`, yalnızca `--features wayland` ile derlenen sürümlerde, GStreamer gerekir) ancak **hiç çalıştırılmadı**; doğrulanana kadar bir Xorg oturumu kullanın.
- **Bilgisayar sesi** Linux'ta kutudan çıktığı gibi çalışır; Windows'ta "Stereo Mix" veya sanal bir ses kablosu, macOS'ta BlackHole gibi bir geri döngü aygıtı gerekir.
- **Gerçek web kameraları, mikrofon, sistem sesi, sanal kamera ve yazıya dökme** derleme ortamında denenemedi (aygıt yok). Efektler ve resim içinde resim, kamera olarak kullanılan bir dosyayla; RTMP ise yerel bir sunucuyla doğrulandı.
- Arayüzün genel kısayolları sisteme kaydedilir, ancak tetiklenmeleri derleme ortamında doğrulanamadı; yedek olarak masaüstü ayarlarınızda `pelicula toggle` ve `pelicula stop` komutlarını atayın.
- Bilinen sorunların tam listesi [AUDIT.md](AUDIT.md) dosyasındadır (Romence).
- Romence ve İngilizce dışındaki tüm dillere yapılan çeviriler (arayüz, README, tanıtım sayfası) yapay zekâ destekli olup **ana dili konuşanlarca gözden geçirilmemiştir**; en az emin olunanlar: rmy, crh, yi, rue, eo, la. Düzeltmeler memnuniyetle karşılanır.

## Lisans ve köken

[Apache-2.0](LICENSE). Köken kuralları için [CLEANROOM.md](CLEANROOM.md),
üçüncü taraf bileşenler için [NOTICE](NOTICE) dosyasına bakın. Diğer şirketlerin
ürün adları sahiplerinin ticari markalarıdır ve yalnızca karşılaştırma amacıyla
anılmaktadır.
