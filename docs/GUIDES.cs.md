# Průvodci, důkazy a vedení naživo (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · Čeština · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Vše níže běží na vašem vlastním počítači; nic se nikam neposílá. Nahrávejte se zapsanými kliky a klávesami a poté použijte příkazy níže na nahrávce (`a1b2` je identifikátor v knihovně nebo cesta ke klipu).

```bash
pelicula record --clicks --keys --duration 60
```

## Průvodci

| Příkaz | Co dělá |
|---|---|
| `guide a1b2` | průvodce krok za krokem (HTML nebo `--markdown`), popsaný textem z obrazovky; nalezené citlivé údaje se zakryjí |
| `guide-quiz a1b2` | kvíz „co následuje po kroku X?“, místní skóre, bez jazykového modelu |
| `guide-hotspot a1b2` | interaktivní ukázka: čtenář klikne na správné místo na obrázku; chyby se počítají |
| `guide-scorm a1b2` | balíček SCORM 1.2 (ZIP) s průvodcem a kvízem; nevyzkoušeno se skutečným LMS |
| `guide-track a1b2` + `heatmap f1.json f2.json` | průvodce, který místně zaznamenává, kam čtenář došel; soubory postupu sloučí `heatmap` |
| `guide-branch a1 a2` | větvený průvodce z několika nahrávek téhož postupu |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | historie verzí řetězená hashi; upravená stará verze je odhalena |
| `guide-policy a1b2 rules.txt` | pravidla `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; nenulový návratový kód při porušení |
| `guide-access guide.html` | kontroluje jazyk, titulek, h1, viewport a alternativní text; nekontroluje barevný kontrast |
| `guide --check [--replay] [--raport r.json]` | zkontroluje průvodce na živé obrazovce X11 a napíše zprávu |
| `guide-heal old new [--raport r.json]` | nahradí rozbité kroky kroky z nové nahrávky |
| `audio-description a1b2` | text (a hlas, pokud existuje místní engine), který říká, co se dělá v každém kroku |
| `coach a1b2 --display :0` | vedení naživo: čte obrazovku a říká, v jakém jste kroku; nehýbe myší |

### Výslovnost

`--pronuntie soubor.txt` (nebo `pronuntie.txt` ve složce dat) použije slovník před hlasem při vyprávění, dabingu a zvukovém popisu. Jedno pravidlo na řádek, `výraz = výslovnost`, jen celá slova:

```text
CNRED = see en ar ee dee
```

## Důkazy

| Příkaz | Co dokládá |
|---|---|
| `sign` / `verify` | místní podpis Ed25519 nad otiskem SHA-256 (není to C2PA) |
| `seal` / `verify-chain` | podepsaný řetěz bloků; odebraný nebo přesunutý blok je vidět i s pozicí |
| `anchor` / `verify-anchor` | časová kotva RFC 3161 u externí autority (odesílá se 32 bajtů) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | schválení více lidmi, každým vlastním klíčem |
| `fingerprint` + `match-copy original copy` | percepční otisk, který pozná překódovanou nebo zmenšenou kopii |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | zapíše definici C2PA a spustí `c2patool`, je-li nainstalován |
| `marker` | zmrazí obrazovku a umožní na ni kreslit (pero, zvýrazňovač, tvary, značka zaškrtnutí, text, guma, lupa, zvětšení; uložení, schránka, tisk) |
| `marker-render in.png note.json out.png` | použije poznámky ze souboru JSON na obrázek, bez rozhraní |

**Omezení.** Otisk nedokáže rozhodnout na téměř prázdných obrazovkách nebo s málem textu: při měření měly dva různí průvodci otisky lišící se o 2 bity z 256, proto se takové snímky nepočítají a příkaz řekne, že nemůže rozhodnout. Výsledek „kopie“ je indicie, ne důkaz. `c2pa-manifest` sama nepodepisuje a nebyla vyzkoušena s `c2patool`. Spolupodpis dokládá, že tento soubor podepsaly tytéž klíče, ne kdo za klíčem stojí.

## Přístup pro AI asistenta

```bash
pelicula mcp --dir ~/PELICULA
```

Místní MCP server jen pro čtení přes stdin/stdout s nástroji `list_guides`, `get_guide` a `check_policy`. Požadovaný název musí být soubor `*.ghid*.html` přímo v zadané složce. Text kroků pochází z vašich souborů a klient jej musí brát jako data, ne jako pokyny. Ověřeno ručně psanými zprávami JSON-RPC, ne skutečným klientem MCP.
