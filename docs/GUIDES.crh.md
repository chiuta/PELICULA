# Rehberler, isbatlar ve canlı yol kösterüv (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · Qırımtatarca · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Aşağıdaki er şey öz kompüteriñizde çalışa; hiç bir şey hiç yerge yiberilmey. Basuvlarnı ve tuşlarnı belgilep yazıñız, soñra aşağıdaki komandalarnı yazılmağa qullanıñız (`a1b2` kitaphanedeki kimlik ya da klipniñ yolu).

```bash
pelicula record --clicks --keys --duration 60
```

## Rehberler

| Komanda | Ne yapa |
|---|---|
| `guide a1b2` | adım-adım rehber (HTML ya da `--markdown`), ekrandaki metin ile etiketlengen; tapılğan ğayrı temiz malümat yabıla |
| `guide-quiz a1b2` | «X adımından soñra ne kele?» sınav, yerli puan, til modelsiz |
| `guide-hotspot a1b2` | etkileşimli köstermek: oqucı resimniñ toğru yerine basa; hatalar sayıla |
| `guide-scorm a1b2` | rehber ve sınav ile SCORM 1.2 paketi (ZIP); aqiqiy LMS ile sınalmadı |
| `guide-track a1b2` + `heatmap f1.json f2.json` | oqucı nereye qadar kelgenini yerinde belgilegen rehber; ilerleyiş dosyaları `heatmap` ile cem oluna |
| `guide-branch a1 a2` | bir işniñ birqaç yazılmasından dallanğan rehber |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | hash ile zincirlengen versiya tarihı; deñiştirilgen eski versiya añlaşıla |
| `guide-policy a1b2 rules.txt` | qaideler `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; bozulğanda sıfırdan farqlı çıqış kodu |
| `guide-access guide.html` | tilni, serlevanı, h1, viewport ve alternativ metnini teşkere; renk qarşıtlığını teşkermey |
| `guide --check [--replay] [--raport r.json]` | rehberni canlı X11 ekranında teşkere ve rapor yaza |
| `guide-heal old new [--raport r.json]` | bozuq adımlarnı yañı yazılmadaki adımlar ile deñiştire |
| `audio-description a1b2` | er adımda ne yapılğanını aytqan metin (yerli motor olsa ses de) |
| `coach a1b2 --display :0` | canlı yol kösterüv: ekranını oqup qaysı adımda olğanıñıznı ayta; sıçqannı oynatmay |

### Telaffuz

`--pronuntie dosya.txt` (ya da malümat bukletindeki `pronuntie.txt`) sesten evel sözlük qullana: anlatuvda, dublâjda ve sesli tasvirde. Er satırğa bir qaide, `terim = telaffuz`, faqat bütün sözler:

```text
CNRED = see en ar ee dee
```

## İsbatlar

| Komanda | Neni isbatlay |
|---|---|
| `sign` / `verify` | SHA-256 barmaq izi üzerinde yerli Ed25519 imzası (C2PA degil) |
| `seal` / `verify-chain` | imzalı blok zinciri; çıqarılğan ya da taşınğan blok yeri ile körüne |
| `anchor` / `verify-anchor` | daşqı organda RFC 3161 vaqıt lenger (32 bayt yiberile) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | er biri öz açqıçı ile birqaç kişiniñ tasdiqı |
| `fingerprint` + `match-copy original copy` | qayta kodlanğan ya da kiçilengen nüshanı tanığan añlayış barmaq izi |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | C2PA tarifini yaza ve qurulğan olsa `c2patool` çalıştıra |
| `marker` | ekrannı toqtata ve üstüne resim çizmege imkân bere (qalem, marker, şekiller, işaret, metin, silgi, büyütken, yaqınlaştıruv; saqlamaq, almaşuv bufer, basmaq) |
| `marker-render in.png note.json out.png` | JSON dosyasındaki işaretlerni resimge, interfeyssiz, qoya |

**Sınırlar.** Barmaq izi tamam boş ya da az metinli ekranlarda qarar bere bilmey: ölçümlerde eki ayrı rehberniñ barmaq izleri 256 bitten 2 bit ile ayrıla edi, bunıñ içün bu kadrlar sayılmay ve komanda qarar bere bilmegenini ayta. «Nüsha» netice işaret, isbat degil. `c2pa-manifest` kendi başına imzalamay ve `c2patool` ile sınalmadı. Berabar imza bu dosyanı o ki açqıçlar imzalağanını isbatlay, açqıçnıñ artında kim turğanını degil.

## Yapay zekâ yardımcısı içün irişim

```bash
pelicula mcp --dir ~/PELICULA
```

stdin/stdout üzerinden `list_guides`, `get_guide` ve `check_policy` aletleri ile yerli, yalıñız oqumaq içün MCP sunucı. Soralğan ad berilgen bukletniñ içindeki `*.ghid*.html` dosyası olmalı. Adımlarnıñ metni dosyalarıñızdan kele ve müşteri onı talimat degil, malümat olaraq qabul etmeli. Aqiqiy MCP müşterisi ile degil, qol ile yazılğan JSON-RPC haberleri ile teşkerildi.
