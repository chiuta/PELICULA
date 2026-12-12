# Ghidurya, dokazurya thaj bi-kerdi vodzhutarpen (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · Romani čhib · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Sa so avel tele kerel buti ande tiro korkoro kompjuteri; ništo naj bičhado khanikaj. Zapisin le klikurenca thaj le tasturenca ginavde, pale zharin e komandy tele pe zapiso (`a1b2` si o identifikatoro ando bibliotheka vaj o drom la klipaki).

```bash
pelicula record --clicks --keys --duration 60
```

## Ghidurya

| Komanda | So kerel |
|---|---|
| `guide a1b2` | ghido pas pas (HTML vaj `--markdown`), markime le tekstosa katar o ekrano; le zhanglje dzhene datura si pokrime |
| `guide-quiz a1b2` | kvizo „so avel pala o pas X?“, lokalno rezultato, bi chhibakero model |
| `guide-hotspot a1b2` | interaktivno demo: o genutno klikinel pe righ andar o chitro; le greshki si genime |
| `guide-scorm a1b2` | SCORM 1.2 paketo (ZIP) le ghidosa thaj le kvizosa; nashti probime le chachuno LMS-esa |
| `guide-track a1b2` + `heatmap f1.json f2.json` | ghido so zapisinel lokalno dži kaj gelo o genutno; le fajlia le zhutimaske si khetane le `heatmap`-esa |
| `guide-branch a1 a2` | ghido le brancha katar buteder zapisi le jekhe procesosko |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | istorija le verzijengi phandli le hashenca; paluni phandli verzija so ushtili dikhel pe |
| `guide-policy a1b2 rules.txt` | pravila `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; ikalimasko kodo naj nula kana si pharruvdo |
| `guide-access guide.html` | dikhel e chhib, o anav, o h1, o viewport thaj o alternativno tekst; na dikhel o kolor kontrasto |
| `guide --check [--replay] [--raport r.json]` | dikhel o ghido pe dzhivdo X11 ekrano thaj ramol raporto |
| `guide-heal old new [--raport r.json]` | badalel le phagle pasa le pasenca andar o neva zapiso |
| `audio-description a1b2` | tekst (thaj glaso, te si lokalno motoro) so phenel so kerel pe ande sako pas |
| `coach a1b2 --display :0` | dzhivdo vodzhutarpen: genel o ekrano thaj phenel ande savo pas yan; na pheril e mushi |

### Vorbimos

`--pronuntie fajli.txt` (vaj `pronuntie.txt` ando dosiye le datengo) kerel jekh rechnik angla o glaso ande vakeripen, dublazho thaj audio-opis. Jekh pravilo pe sako righo, `termin = vorbimos`, numai sasti lava:

```text
CNRED = see en ar ee dee
```

## Dokazurya

| Komanda | So dokazinel |
|---|---|
| `sign` / `verify` | lokalno Ed25519 potpiso pe SHA-256 vodo (naj C2PA) |
| `seal` / `verify-chain` | potpisime verigha le blokoski; ikalado vaj mutato bloko dikhel pe, e pozicijasa |
| `anchor` / `verify-anchor` | RFC 3161 vaxtesko sidro ko avrutno organo (bichhal pe 32 bajti) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | pasandipe katar buteder manusha, sako peska chavesa |
| `fingerprint` + `match-copy original copy` | percepcijaki vodo so pindzharel jekh nevo-kodimo vaj zhutimo kopijo |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | ramol e C2PA definicija thaj putrel `c2patool` te si instalirime |
| `marker` | tharavel o ekrano thaj mukhel te chitines pe leste (kalamo, markero, formi, semno, tekst, gumi, lupa, zoom; zapisin, clipboard, printin) |
| `marker-render in.png note.json out.png` | thovel pe jekh chitro le anotaciji andar jekh JSON fajli, bi interfejso |

**Limiti.** E vodo na dzhanel te phagel pe ande ekrane kotar chuchi vaj kotar cini tekst: ande merenge duj alag ghidurya sas le vodi so differinas pe 2 bita katar 256, vi kodolesa kadre na si genime thaj e komanda phenel kaj na dzhanel. Jekh rezultato „kopija“ si semno, na dokazo. `c2pa-manifest` korkori na potpisinel thaj na si probime le `c2patool`-esa. O ko-potpiso dokazinel kaj o isto kheji potpisisardine kado fajli, na ko si pala o chavo.

## Pristupo vash jekh AI zhutitorno

```bash
pelicula mcp --dir ~/PELICULA
```

Jekh lokalno MCP servero numai vash genipe pe stdin/stdout le instrumentenca `list_guides`, `get_guide` thaj `check_policy`. O mangimo anav trebuil te avel fajli `*.ghid*.html` direkto ando dino dosiye. O tekst le pasengo avel katar tire fajlia thaj o klijento trebuil te lel les sar datura, na sar instrukciji. Verificime le vas-ramome JSON-RPC mesajenca, na le chachuno MCP klijentosa.
