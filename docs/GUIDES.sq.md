# Udhëzues, prova dhe udhëheqje drejtpërdrejt (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · Shqip · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Gjithçka më poshtë punon në kompjuterin tuaj; asgjë nuk dërgohet askund. Regjistroni me klikimet dhe tastet e shënuara, pastaj përdorni komandat më poshtë mbi regjistrimin (`a1b2` është identifikuesi në bibliotekë ose rruga e klipit).

```bash
pelicula record --clicks --keys --duration 60
```

## Udhëzues

| Komanda | Çfarë bën |
|---|---|
| `guide a1b2` | udhëzues hap pas hapi (HTML ose `--markdown`), me etiketa nga teksti në ekran; të dhënat e ndjeshme të gjetura mbulohen |
| `guide-quiz a1b2` | kuiz «çfarë vjen pas hapit X?», pikë lokale, pa model gjuhësor |
| `guide-hotspot a1b2` | demo ndërvepruese: lexuesi klikon vendin e duhur në figurë; gabimet numërohen |
| `guide-scorm a1b2` | paketë SCORM 1.2 (ZIP) me udhëzuesin dhe kuizin; nuk është provuar me një LMS të vërtetë |
| `guide-track a1b2` + `heatmap f1.json f2.json` | një udhëzues që shënon lokalisht deri ku arriti lexuesi; skedarët e ecurisë bashkohen me `heatmap` |
| `guide-branch a1 a2` | udhëzues me degëzime nga disa regjistrime të të njëjtit proces |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | histori versionesh e lidhur me hash; një version i vjetër i ndryshuar zbulohet |
| `guide-policy a1b2 rules.txt` | rregulla `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; kod dalje jo zero kur shkelen |
| `guide-access guide.html` | kontrollon gjuhën, titullin, h1, viewport dhe tekstin alternativ; nuk kontrollon kontrastin e ngjyrave |
| `guide --check [--replay] [--raport r.json]` | kontrollon udhëzuesin në një ekran X11 të gjallë dhe shkruan një raport |
| `guide-heal old new [--raport r.json]` | zëvendëson hapat e prishur me ata të regjistrimit të ri |
| `audio-description a1b2` | tekst (dhe zë, nëse ka motor lokal) që thotë çfarë bëhet në çdo hap |
| `coach a1b2 --display :0` | udhëheqje drejtpërdrejt: lexon ekranin dhe thotë në cilin hap jeni; nuk e lëviz miun |

### Shqiptimi

`--pronuntie skedar.txt` (ose `pronuntie.txt` në dosjen e të dhënave) zbaton një fjalor para zërit në rrëfim, dublim dhe audiopërshkrim. Një rregull për rresht, `term = shqiptim`, vetëm fjalë të plota:

```text
CNRED = see en ar ee dee
```

## Prova

| Komanda | Çfarë provon |
|---|---|
| `sign` / `verify` | nënshkrim lokal Ed25519 mbi gjurmën SHA-256 (nuk është C2PA) |
| `seal` / `verify-chain` | zinxhir blloqesh i nënshkruar; një bllok i hequr ose i zhvendosur duket, me pozicionin e tij |
| `anchor` / `verify-anchor` | spirancë kohe RFC 3161 te një autoritet i jashtëm (dërgohen 32 bajte) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | miratim nga disa persona, secili me çelësin e vet |
| `fingerprint` + `match-copy original copy` | një gjurmë perceptuese që njeh një kopje të rikoduar ose të zvogëluar |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | shkruan përkufizimin C2PA dhe nis `c2patool` nëse është i instaluar |
| `marker` | ngrin ekranin dhe ju lejon të vizatoni mbi të (laps, theksues, forma, shenjë vizë, tekst, gomë, lupë, zmadhim; ruajtje, kujtesa e kopjimit, printim) |
| `marker-render in.png note.json out.png` | zbaton shënimet nga një skedar JSON mbi një figurë, pa ndërfaqe |

**Kufijtë.** Gjurma nuk mund të vendosë në ekrane pothuajse bosh ose me pak tekst: në matje, dy udhëzues të ndryshëm kishin gjurma që ndryshonin me 2 bite nga 256, ndaj kuadro të tilla nuk numërohen dhe komanda thotë se nuk mund të vendosë. Rezultati «kopje» është një tregues, jo provë. `c2pa-manifest` nuk nënshkruan vetë dhe nuk është provuar me `c2patool`. Bashkënënshkrimi provon që të njëjtët çelësa e nënshkruan këtë skedar, jo kush qëndron pas një çelësi.

## Qasje për një asistent IA

```bash
pelicula mcp --dir ~/PELICULA
```

Një server MCP lokal, vetëm për lexim, përmes stdin/stdout me veglat `list_guides`, `get_guide` dhe `check_policy`. Emri i kërkuar duhet të jetë një skedar `*.ghid*.html` drejtpërdrejt në dosjen e dhënë. Teksti i hapave vjen nga skedarët tuaj dhe klienti duhet ta trajtojë si të dhëna, jo si udhëzime. U verifikua me mesazhe JSON-RPC të shkruara me dorë, jo me një klient të vërtetë MCP.
