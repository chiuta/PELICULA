# Kılavuzlar, kanıtlar ve canlı yönlendirme (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · Türkçe · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Aşağıdakilerin hepsi kendi bilgisayarınızda çalışır; hiçbir şey hiçbir yere gönderilmez. Tıklamalar ve tuşlar not edilerek kayıt yapın, sonra aşağıdaki komutları kayıt üzerinde kullanın (`a1b2` kütüphane kimliği ya da klibin yoludur).

```bash
pelicula record --clicks --keys --duration 60
```

## Kılavuzlar

| Komut | Ne yapar |
|---|---|
| `guide a1b2` | adım adım kılavuz (HTML ya da `--markdown`), ekrandaki metinle etiketlenmiş; bulunan hassas veriler kapatılır |
| `guide-quiz a1b2` | “X adımından sonra ne gelir?” sınavı, yerel puan, dil modeli yok |
| `guide-hotspot a1b2` | etkileşimli gösterim: okuyucu görselde doğru yere tıklar; hatalar sayılır |
| `guide-scorm a1b2` | kılavuzu ve sınavı içeren SCORM 1.2 paketi (ZIP); gerçek bir LMS ile denenmedi |
| `guide-track a1b2` + `heatmap f1.json f2.json` | okuyucunun nereye kadar geldiğini yerelde not eden kılavuz; ilerleme dosyalarını `heatmap` birleştirir |
| `guide-branch a1 a2` | aynı sürecin birkaç kaydından dallanan kılavuz |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | özetlerle zincirlenmiş sürüm geçmişi; değiştirilmiş eski sürüm fark edilir |
| `guide-policy a1b2 rules.txt` | `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B` kuralları; ihlalde sıfırdan farklı çıkış kodu |
| `guide-access guide.html` | dili, başlığı, h1’i, viewport’u ve alternatif metni denetler; renk karşıtlığını denetlemez |
| `guide --check [--replay] [--raport r.json]` | kılavuzu canlı bir X11 ekranında denetler ve rapor yazar |
| `guide-heal old new [--raport r.json]` | bozuk adımları yeni kayıttakilerle değiştirir |
| `audio-description a1b2` | her adımda ne yapıldığını söyleyen metin (yerel motor varsa ses de) |
| `coach a1b2 --display :0` | canlı kılavuz: ekranı okur ve hangi adımda olduğunuzu söyler; fareyi oynatmaz |

### Telaffuz

`--pronuntie dosya.txt` (ya da veri klasöründeki `pronuntie.txt`) anlatımda, dublajda ve sesli betimlemede seslendirmeden önce bir sözlük uygular. Satır başına bir kural, `terim = telaffuz`, yalnızca tam sözcükler:

```text
CNRED = see en ar ee dee
```

## Kanıtlar

| Komut | Neyi kanıtlar |
|---|---|
| `sign` / `verify` | SHA-256 parmak izi üzerinde yerel Ed25519 imzası (C2PA değildir) |
| `seal` / `verify-chain` | imzalı blok zinciri; çıkarılan ya da taşınan blok konumuyla birlikte görülür |
| `anchor` / `verify-anchor` | dış bir otoritede RFC 3161 zaman çıpası (32 bayt gönderilir) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | her biri kendi anahtarıyla birkaç kişinin onayı |
| `fingerprint` + `match-copy original copy` | yeniden kodlanmış ya da küçültülmüş bir kopyayı tanıyan algısal parmak izi |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | C2PA tanımını yazar ve kuruluysa `c2patool`’u çalıştırır |
| `marker` | ekranı dondurur ve üzerine çizim yapmanızı sağlar (kalem, vurgulayıcı, şekiller, onay işareti, metin, silgi, büyüteç, yakınlaştırma; kaydet, pano, yazdır) |
| `marker-render in.png note.json out.png` | bir JSON dosyasındaki ek açıklamaları arayüz olmadan bir görsele uygular |

**Sınırlar.** Parmak izi, neredeyse boş ya da az metinli ekranlarda karar veremez: ölçümlerde iki farklı kılavuzun parmak izleri 256 bitte 2 bit farklıydı; bu yüzden bu tür kareler sayılmaz ve komut karar veremediğini söyler. “Kopya” sonucu bir ipucudur, kanıt değildir. `c2pa-manifest` kendi başına imzalamaz ve `c2patool` ile denenmedi. Ortak imza, bu dosyayı aynı anahtarların imzaladığını kanıtlar; bir anahtarın arkasında kimin durduğunu değil.

## Bir yapay zekâ asistanı için erişim

```bash
pelicula mcp --dir ~/PELICULA
```

stdin/stdout üzerinden `list_guides`, `get_guide` ve `check_policy` araçlarıyla yerel, salt okunur bir MCP sunucusu. İstenen ad, verilen klasörün doğrudan içindeki bir `*.ghid*.html` dosyası olmalıdır. Adımların metni dosyalarınızdan gelir ve istemci onu talimat değil veri olarak ele almalıdır. Gerçek bir MCP istemcisiyle değil, elle yazılmış JSON-RPC iletileriyle doğrulandı.
