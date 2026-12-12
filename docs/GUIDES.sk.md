# Sprievodcovia, dôkazy a vedenie naživo (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · Slovenčina · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Všetko nižšie beží na vašom vlastnom počítači; nič sa nikam neposiela. Nahrávajte so zaznamenanými klikmi a klávesmi a potom použite príkazy nižšie na nahrávke (`a1b2` je identifikátor v knižnici alebo cesta ku klipu).

```bash
pelicula record --clicks --keys --duration 60
```

## Sprievodcovia

| Príkaz | Čo robí |
|---|---|
| `guide a1b2` | sprievodca krok za krokom (HTML alebo `--markdown`), označený textom z obrazovky; nájdené citlivé údaje sa zakryjú |
| `guide-quiz a1b2` | kvíz „čo nasleduje po kroku X?“, lokálne skóre, bez jazykového modelu |
| `guide-hotspot a1b2` | interaktívna ukážka: čitateľ klikne na správne miesto na obrázku; chyby sa počítajú |
| `guide-scorm a1b2` | balík SCORM 1.2 (ZIP) so sprievodcom a kvízom; neskúšané so skutočným LMS |
| `guide-track a1b2` + `heatmap f1.json f2.json` | sprievodca, ktorý lokálne zaznamenáva, kam čitateľ došiel; súbory postupu zlúči `heatmap` |
| `guide-branch a1 a2` | vetvený sprievodca z viacerých nahrávok toho istého postupu |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | história verzií reťazená hašmi; upravená stará verzia sa odhalí |
| `guide-policy a1b2 rules.txt` | pravidlá `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; nenulový návratový kód pri porušení |
| `guide-access guide.html` | kontroluje jazyk, názov, h1, viewport a alternatívny text; nekontroluje farebný kontrast |
| `guide --check [--replay] [--raport r.json]` | skontroluje sprievodcu na živej obrazovke X11 a napíše správu |
| `guide-heal old new [--raport r.json]` | nahradí pokazené kroky krokmi z novej nahrávky |
| `audio-description a1b2` | text (a hlas, ak existuje lokálny engine), ktorý hovorí, čo sa robí v každom kroku |
| `coach a1b2 --display :0` | vedenie naživo: číta obrazovku a hovorí, v akom ste kroku; nehýbe myšou |

### Výslovnosť

`--pronuntie subor.txt` (alebo `pronuntie.txt` v priečinku s dátami) použije slovník pred hlasom pri rozprávaní, dabingu a zvukovom opise. Jedno pravidlo na riadok, `výraz = výslovnosť`, len celé slová:

```text
CNRED = see en ar ee dee
```

## Dôkazy

| Príkaz | Čo dokazuje |
|---|---|
| `sign` / `verify` | lokálny podpis Ed25519 nad odtlačkom SHA-256 (nie je to C2PA) |
| `seal` / `verify-chain` | podpísaný reťazec blokov; odstránený alebo presunutý blok je vidno aj s pozíciou |
| `anchor` / `verify-anchor` | časová kotva RFC 3161 u externej autority (odosiela sa 32 bajtov) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | schválenie viacerými ľuďmi, každým vlastným kľúčom |
| `fingerprint` + `match-copy original copy` | percepčný odtlačok, ktorý spozná prekódovanú alebo zmenšenú kópiu |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | zapíše definíciu C2PA a spustí `c2patool`, ak je nainštalovaný |
| `marker` | zmrazí obrazovku a umožní na ňu kresliť (pero, zvýrazňovač, tvary, značka zaškrtnutia, text, guma, lupa, priblíženie; uloženie, schránka, tlač) |
| `marker-render in.png note.json out.png` | použije poznámky zo súboru JSON na obrázok, bez rozhrania |

**Obmedzenia.** Odtlačok nevie rozhodnúť na takmer prázdnych obrazovkách alebo s malým množstvom textu: pri meraniach mali dvaja rôzni sprievodcovia odtlačky líšiace sa o 2 bity z 256, preto sa takéto snímky nepočítajú a príkaz povie, že nevie rozhodnúť. Výsledok „kópia“ je náznak, nie dôkaz. `c2pa-manifest` sama nepodpisuje a nebola vyskúšaná s `c2patool`. Spolupodpis dokazuje, že tento súbor podpísali tie isté kľúče, nie to, kto stojí za kľúčom.

## Prístup pre asistenta AI

```bash
pelicula mcp --dir ~/PELICULA
```

Lokálny MCP server len na čítanie cez stdin/stdout s nástrojmi `list_guides`, `get_guide` a `check_policy`. Požadovaný názov musí byť súbor `*.ghid*.html` priamo v zadanom priečinku. Text krokov pochádza z vašich súborov a klient ho musí brať ako dáta, nie ako pokyny. Overené ručne napísanými správami JSON-RPC, nie skutočným klientom MCP.
