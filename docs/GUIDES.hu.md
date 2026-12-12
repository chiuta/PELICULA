# Útmutatók, bizonyítékok és élő vezetés (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · Magyar · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Minden, ami következik, a saját számítógépeden fut; semmi sem megy el sehova. Rögzíts a kattintások és billentyűk jegyzésével, majd használd az alábbi parancsokat a felvételen (az `a1b2` a könyvtári azonosító vagy a klip elérési útja).

```bash
pelicula record --clicks --keys --duration 60
```

## Útmutatók

| Parancs | Mit csinál |
|---|---|
| `guide a1b2` | lépésről lépésre útmutató (HTML vagy `--markdown`), a képernyőn látható szöveggel feliratozva; a talált érzékeny adatokat eltakarja |
| `guide-quiz a1b2` | „az X. lépés után mi jön?” kvíz, helyi pontszámmal, nyelvi modell nélkül |
| `guide-hotspot a1b2` | interaktív demó: az olvasó a kép megfelelő helyére kattint; a hibákat megszámolja |
| `guide-scorm a1b2` | SCORM 1.2 csomag (ZIP) az útmutatóval és a kvízzel; valódi LMS-sel nem próbáltuk ki |
| `guide-track a1b2` + `heatmap f1.json f2.json` | olyan útmutató, amely helyben jegyzi, meddig jutott az olvasó; a haladási fájlokat a `heatmap` összesíti |
| `guide-branch a1 a2` | elágazó útmutató ugyanannak a folyamatnak több felvételéből |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | hash-láncolt verziótörténet; a módosított régi verzió kiderül |
| `guide-policy a1b2 rules.txt` | szabályok: `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; szabálysértésnél nem nulla kilépési kód |
| `guide-access guide.html` | ellenőrzi a nyelvet, a címet, az h1-et, a viewportot és az alternatív szöveget; a színkontrasztot nem ellenőrzi |
| `guide --check [--replay] [--raport r.json]` | élő X11 képernyőn ellenőrzi az útmutatót és jelentést ír |
| `guide-heal old new [--raport r.json]` | a hibás lépéseket az új felvétel lépéseire cseréli |
| `audio-description a1b2` | szöveg (és hang, ha van helyi motor), amely elmondja, mi történik az egyes lépéseknél |
| `coach a1b2 --display :0` | élő vezetés: olvassa a képernyőt és megmondja, hányadik lépésnél tartasz; nem mozdítja az egeret |

### Kiejtés

A `--pronuntie fajl.txt` (vagy az adatmappa `pronuntie.txt` fájlja) szótárat alkalmaz a hang előtt a narrációnál, a szinkronnál és a hangleírásnál. Soronként egy szabály, `kifejezés = kiejtés`, csak teljes szavak:

```text
CNRED = see en ar ee dee
```

## Bizonyítékok

| Parancs | Mit bizonyít |
|---|---|
| `sign` / `verify` | helyi Ed25519 aláírás az SHA-256 ujjlenyomaton (nem C2PA) |
| `seal` / `verify-chain` | aláírt blokklánc; az eltávolított vagy áthelyezett blokk látszik, a helyével együtt |
| `anchor` / `verify-anchor` | RFC 3161 időkötés külső hatóságnál (32 bájt kerül elküldésre) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | több ember jóváhagyása, mindegyiké a saját kulcsával |
| `fingerprint` + `match-copy original copy` | észlelési ujjlenyomat, amely felismeri az újrakódolt vagy lekicsinyített másolatot |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | megírja a C2PA-meghatározást, és ha telepítve van, futtatja a `c2patool`-t |
| `marker` | befagyasztja a képernyőt, és lehetővé teszi a rajzolást rajta (toll, szövegkiemelő, alakzatok, pipa, szöveg, radír, nagyító, nagyítás; mentés, vágólap, nyomtatás) |
| `marker-render in.png note.json out.png` | egy JSON-fájl jegyzeteit ráhelyezi egy képre, felület nélkül |

**Korlátok.** Az ujjlenyomat szinte üres vagy kevés szöveget tartalmazó képernyőkön nem tud dönteni: a mérésekben két különböző útmutató ujjlenyomata 256 bitből 2 bitben tért el, ezért az ilyen képkockákat nem számítja be, és a parancs kimondja, hogy nem tud dönteni. A „másolat” eredmény jelzés, nem bizonyíték. A `c2pa-manifest` önmagában nem ír alá, és `c2patool`-lal nem próbáltuk ki. A társaláírás azt bizonyítja, hogy ugyanazok a kulcsok írták alá ezt a fájlt, nem azt, hogy ki áll egy kulcs mögött.

## Hozzáférés MI-asszisztensnek

```bash
pelicula mcp --dir ~/PELICULA
```

Helyi, csak olvasható MCP-szerver stdin/stdout-on, a `list_guides`, `get_guide` és `check_policy` eszközökkel. A kért névnek közvetlenül a megadott mappában lévő `*.ghid*.html` fájlnak kell lennie. A lépések szövege a te fájljaidból származik, és az ügyfélnek adatként kell kezelnie, nem utasításként. Kézzel írt JSON-RPC üzenetekkel ellenőriztük, valódi MCP-klienssel nem.
