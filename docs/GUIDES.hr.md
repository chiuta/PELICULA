# Vodiči, dokazi i vođenje uživo (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · Hrvatski · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Sve u nastavku radi na vašem vlastitom računalu; ništa se nikamo ne šalje. Snimajte uz zabilježene klikove i tipke, a zatim primijenite naredbe u nastavku na snimku (`a1b2` je identifikator u knjižnici ili putanja klipa).

```bash
pelicula record --clicks --keys --duration 60
```

## Vodiči

| Naredba | Što radi |
|---|---|
| `guide a1b2` | vodič korak po korak (HTML ili `--markdown`), označen tekstom sa zaslona; pronađeni osjetljivi podaci se prekrivaju |
| `guide-quiz a1b2` | kviz „što slijedi nakon koraka X?“, lokalni rezultat, bez jezičnog modela |
| `guide-hotspot a1b2` | interaktivna demonstracija: čitatelj klikne na pravo mjesto na slici; pogreške se broje |
| `guide-scorm a1b2` | SCORM 1.2 paket (ZIP) s vodičem i kvizom; nije isprobano sa stvarnim LMS-om |
| `guide-track a1b2` + `heatmap f1.json f2.json` | vodič koji lokalno bilježi dokle je čitatelj stigao; datoteke napretka spaja `heatmap` |
| `guide-branch a1 a2` | razgranati vodič iz više snimaka istog postupka |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | povijest verzija povezana sažecima; izmijenjena stara verzija se otkriva |
| `guide-policy a1b2 rules.txt` | pravila `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; izlazni kod različit od nule pri kršenju |
| `guide-access guide.html` | provjerava jezik, naslov, h1, viewport i alternativni tekst; ne provjerava kontrast boja |
| `guide --check [--replay] [--raport r.json]` | provjerava vodič na živom X11 zaslonu i piše izvješće |
| `guide-heal old new [--raport r.json]` | zamjenjuje pokvarene korake koracima iz nove snimke |
| `audio-description a1b2` | tekst (i glas, ako postoji lokalni mehanizam) koji govori što se radi u svakom koraku |
| `coach a1b2 --display :0` | vođenje uživo: čita zaslon i kaže na kojem ste koraku; ne miče miša |

### Izgovor

`--pronuntie datoteka.txt` (ili `pronuntie.txt` u mapi podataka) primjenjuje rječnik prije glasa pri pripovijedanju, sinkronizaciji i audioopisu. Jedno pravilo po retku, `pojam = izgovor`, samo cijele riječi:

```text
CNRED = see en ar ee dee
```

## Dokazi

| Naredba | Što dokazuje |
|---|---|
| `sign` / `verify` | lokalni potpis Ed25519 nad otiskom SHA-256 (nije C2PA) |
| `seal` / `verify-chain` | potpisani lanac blokova; uklonjen ili premješten blok vidi se s njegovim položajem |
| `anchor` / `verify-anchor` | vremensko sidro RFC 3161 kod vanjskog tijela (šalje se 32 bajta) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | odobrenje više osoba, svaka svojim ključem |
| `fingerprint` + `match-copy original copy` | perceptivni otisak koji prepoznaje ponovno kodiranu ili smanjenu kopiju |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | piše definiciju C2PA i pokreće `c2patool` ako je instaliran |
| `marker` | zamrzava zaslon i omogućuje crtanje po njemu (olovka, marker, oblici, kvačica, tekst, gumica, povećalo, zumiranje; spremanje, međuspremnik, ispis) |
| `marker-render in.png note.json out.png` | primjenjuje bilješke iz datoteke JSON na sliku, bez sučelja |

**Ograničenja.** Otisak ne može odlučiti na gotovo praznim zaslonima ili s malo teksta: u mjerenjima su dva različita vodiča imala otiske koji se razlikuju za 2 bita od 256, pa se takvi kadrovi ne broje i naredba kaže da ne može odlučiti. Rezultat „kopija“ je naznaka, a ne dokaz. `c2pa-manifest` sama ne potpisuje i nije isprobana s `c2patool`. Supotpis dokazuje da su isti ključevi potpisali ovu datoteku, a ne tko stoji iza ključa.

## Pristup za AI asistenta

```bash
pelicula mcp --dir ~/PELICULA
```

Lokalni MCP poslužitelj samo za čitanje preko stdin/stdout s alatima `list_guides`, `get_guide` i `check_policy`. Traženo ime mora biti datoteka `*.ghid*.html` izravno u zadanoj mapi. Tekst koraka dolazi iz vaših datoteka i klijent ga mora tretirati kao podatke, a ne kao upute. Provjereno je ručno napisanim porukama JSON-RPC, a ne pravim MCP klijentom.
