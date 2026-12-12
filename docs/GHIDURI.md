# Ghiduri, dovezi și ghidare în direct (alpha.6)

<!-- langbar -->
Română · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Tot ce urmează rulează pe calculatorul dumneavoastră; nimic nu se trimite nicăieri. Înregistrați cu clicurile și tastele notate, apoi folosiți comenzile de mai jos pe înregistrare (`a1b2` e identificatorul din bibliotecă sau calea clipului).

```bash
pelicula record --clicks --keys --duration 60
```

## Ghiduri

| Comandă | Ce face |
|---|---|
| `guide a1b2` | ghid pas cu pas (HTML sau `--markdown`), cu textul de pe ecran drept etichetă; datele sensibile găsite sunt acoperite |
| `guide-quiz a1b2` | quiz „după pasul X, ce urmează?”, scor local, fără model de limbă |
| `guide-hotspot a1b2` | demo interactiv: cititorul apasă pe imagine locul clicului; greșelile se numără |
| `guide-scorm a1b2` | pachet SCORM 1.2 (ZIP) cu ghidul și quiz-ul; nu a fost încercat cu un LMS real |
| `guide-track a1b2` + `heatmap f1.json f2.json` | ghid care își notează local până unde a citit cititorul; fișierele de progres se adună în `heatmap` |
| `guide-branch a1 a2` | ghid cu ramuri din mai multe înregistrări ale aceluiași proces |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | istoric de versiuni legat prin hash; o versiune veche modificată se vede |
| `guide-policy a1b2 reguli.txt` | reguli `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; cod de ieșire ≠ 0 la încălcări |
| `guide-access ghid.html` | verifică limba, titlul, h1, viewport-ul și textul alternativ; nu verifică contrastul |
| `guide --check [--replay] [--raport r.json]` | verifică ghidul pe un ecran viu (X11) și scrie un raport |
| `guide-heal vechi nou [--raport r.json]` | înlocuiește pașii stricați cu cei din înregistrarea nouă |
| `audio-description a1b2` | text (și voce, dacă există motor local) care spune ce se face la fiecare pas |
| `coach a1b2 --display :0` | ghid în direct: citește ecranul și spune la ce pas ați ajuns; nu mișcă mouse-ul |

### Pronunție

`--pronuntie fisier.txt` (sau `pronuntie.txt` în dosarul de date) aplică un dicționar înainte de voce, la narare, dublaj și audiodescriere. Un rând pe regulă, `termen = pronunție`, doar cuvinte întregi:

```text
CNRED = ce en er e de
IMI = i em i
```

## Dovezi

| Comandă | Ce dovedește |
|---|---|
| `sign` / `verify` | semnătură Ed25519 locală pe amprenta SHA-256 (nu este C2PA) |
| `seal` / `verify-chain` | lanț de blocuri semnat; un bloc scos sau mutat se vede, cu poziția |
| `anchor` / `verify-anchor` | ancoră de timp RFC 3161 la o autoritate externă (se trimit 32 de octeți) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | aprobare de mai multe persoane; fiecare cu cheia ei |
| `fingerprint` + `match-copy original copie` | amprentă perceptuală care recunoaște o copie recodată sau redusă |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | scrie definiția C2PA și, dacă `c2patool` e instalat, îl rulează |
| `marker` | îngheață ecranul și te lasă să desenezi pe el (creion, evidențiator, forme, bifă, text, radieră, lupă, zoom; salvare, clipboard, tipărire) |
| `marker-render in.png note.json out.png` | aplică adnotările dintr-un JSON peste o imagine, fără interfață |

**Limite.** Amprenta nu poate decide pe ecrane aproape goale sau cu puțin text: în măsurători, două ghiduri diferite aveau amprente care diferă prin 2 biți din 256, de aceea astfel de cadre nu se numără și comanda spune „nu pot decide”. Un rezultat „copie” este un indiciu, nu o dovadă. `c2pa-manifest` nu semnează singură și nu a fost încercată cu `c2patool`. Cosemnarea dovedește că aceleași chei au semnat acest fișier, nu cine este persoana din spatele cheii.

## Acces pentru un asistent AI

```bash
pelicula mcp --dir ~/PELICULA
```

Server MCP local, doar pentru citire, pe stdin/stdout, cu uneltele `list_guides`, `get_guide` și `check_policy`. Numele cerut trebuie să fie un fișier `*.ghid*.html` aflat direct în dosarul dat. Textul pașilor vine din fișierele dumneavoastră și trebuie tratat de client ca date, nu ca instrucțiuni. A fost verificat cu mesaje JSON-RPC proprii, nu cu un client MCP real.
