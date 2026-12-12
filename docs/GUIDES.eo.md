# Gvidiloj, pruvoj kaj viva gvidado (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · Esperanto · [Latina](GUIDES.la.md)
<!-- /langbar -->

Ĉio sube funkcias en via propra komputilo; nenio estas sendata ien ajn. Registru kun notitaj klakoj kaj klavoj, poste uzu la subajn komandojn sur la registraĵo (`a1b2` estas la identigilo en la biblioteko aŭ la vojo de la klipo).

```bash
pelicula record --clicks --keys --duration 60
```

## Gvidiloj

| Komando | Kion ĝi faras |
|---|---|
| `guide a1b2` | gvidilo paŝo post paŝo (HTML aŭ `--markdown`), etikedita per la teksto sur la ekrano; trovitaj sentemaj datenoj estas kovrataj |
| `guide-quiz a1b2` | kvizo «kio venas post la paŝo X?», loka poentaro, sen lingva modelo |
| `guide-hotspot a1b2` | interaktiva demonstraĵo: la leganto klakas la ĝustan lokon sur la bildo; eraroj estas kalkulataj |
| `guide-scorm a1b2` | SCORM 1.2 pako (ZIP) kun la gvidilo kaj la kvizo; ne provita per vera LMS |
| `guide-track a1b2` + `heatmap f1.json f2.json` | gvidilo kiu loke notas ĝis kie la leganto atingis; la progres-dosierojn kunigas `heatmap` |
| `guide-branch a1 a2` | disbranĉiĝanta gvidilo el pluraj registraĵoj de la sama procezo |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | versi-historio ĉenita per haketoj; ŝanĝita malnova versio estas rimarkata |
| `guide-policy a1b2 rules.txt` | reguloj `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; nenula elira kodo ĉe malobservoj |
| `guide-access guide.html` | kontrolas lingvon, titolon, h1, viewport kaj alternativan tekston; ne kontrolas kolorkontraston |
| `guide --check [--replay] [--raport r.json]` | kontrolas la gvidilon sur viva X11-ekrano kaj skribas raporton |
| `guide-heal old new [--raport r.json]` | anstataŭigas la rompitajn paŝojn per tiuj de la nova registraĵo |
| `audio-description a1b2` | teksto (kaj voĉo, se ekzistas loka motoro) dirante kio estas farata en ĉiu paŝo |
| `coach a1b2 --display :0` | viva gvidado: legas la ekranon kaj diras en kiu paŝo vi estas; ne movas la muson |

### Prononco

`--pronuntie dosiero.txt` (aŭ `pronuntie.txt` en la datuma dosierujo) aplikas vortaron antaŭ la voĉo en rakontado, dublado kaj aŭdperila priskribo. Unu regulo po linio, `termino = prononco`, nur tutaj vortoj:

```text
CNRED = see en ar ee dee
```

## Pruvoj

| Komando | Kion ĝi pruvas |
|---|---|
| `sign` / `verify` | loka Ed25519-subskribo sur la SHA-256-fingrospuro (ne estas C2PA) |
| `seal` / `verify-chain` | subskribita blokĉeno; forigita aŭ movita bloko estas vidata kun sia pozicio |
| `anchor` / `verify-anchor` | RFC 3161 tempa ankro ĉe ekstera aŭtoritato (estas sendataj 32 bajtoj) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | aprobo de pluraj homoj, ĉiu per sia propra ŝlosilo |
| `fingerprint` + `match-copy original copy` | perceptebla fingrospuro kiu rekonas rekodigitan aŭ malgrandigitan kopion |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | skribas la C2PA-difinon kaj lanĉas `c2patool` se ĝi estas instalita |
| `marker` | frostigas la ekranon kaj lasas desegni sur ĝi (plumo, markilo, formoj, kontrolmarko, teksto, skrapgumo, lenso, zomo; konservo, tondejo, presado) |
| `marker-render in.png note.json out.png` | aplikas notojn el JSON-dosiero sur bildon, sen interfaco |

**Limoj.** La fingrospuro ne povas decidi sur preskaŭ malplenaj aŭ malmulte tekstaj ekranoj: en mezuroj du malsamaj gvidiloj havis fingrospurojn diferencantajn je 2 bitoj el 256, tial tiaj kadroj ne estas kalkulataj kaj la komando diras ke ĝi ne povas decidi. Rezulto «kopio» estas indiko, ne pruvo. `c2pa-manifest` ne subskribas mem kaj ne estis provita per `c2patool`. Kunsubskribo pruvas ke samaj ŝlosiloj subskribis ĉi tiun dosieron, ne kiu staras malantaŭ ŝlosilo.

## Aliro por artefarita inteligenta asistanto

```bash
pelicula mcp --dir ~/PELICULA
```

Loka, nurlegebla MCP-servilo per stdin/stdout kun la iloj `list_guides`, `get_guide` kaj `check_policy`. La petata nomo devas esti dosiero `*.ghid*.html` rekte en la donita dosierujo. La teksto de la paŝoj venas el viaj dosieroj kaj la kliento devas trakti ĝin kiel datenojn, ne kiel instrukciojn. Ĝi estis kontrolita per mane skribitaj JSON-RPC-mesaĝoj, ne per vera MCP-kliento.
