# Duces, probationes et ductus vivus (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · Latina
<!-- /langbar -->

Omnia quae sequuntur in computatro tuo proprio currunt; nihil usquam mittitur. Inscribe cum clicibus et clavibus notatis, deinde mandatis infra utere in inscriptione (`a1b2` est nota in bibliotheca vel via clipei).

```bash
pelicula record --clicks --keys --duration 60
```

## Duces

| Mandatum | Quid faciat |
|---|---|
| `guide a1b2` | dux gradatim (HTML vel `--markdown`), textu e tabula notatus; data sensibilia inventa teguntur |
| `guide-quiz a1b2` | quaestionarium «quid post gradum X sequitur?», puncta localia, sine exemplari linguae |
| `guide-hotspot a1b2` | demonstratio interactiva: lector locum rectum in imagine clicit; errores numerantur |
| `guide-scorm a1b2` | fasciculus SCORM 1.2 (ZIP) cum duce et quaestionario; cum vero LMS non temptatus |
| `guide-track a1b2` + `heatmap f1.json f2.json` | dux qui localiter notat quo lector pervenerit; tabulae progressus per `heatmap` conferuntur |
| `guide-branch a1 a2` | dux ramosus ex pluribus inscriptionibus eiusdem processus |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | historia versionum catena hash ligata; versio vetus mutata deprehenditur |
| `guide-policy a1b2 rules.txt` | regulae `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; codex exitus non nullus in violationibus |
| `guide-access guide.html` | linguam, titulum, h1, viewport et textum alternum examinat; contrarietatem colorum non examinat |
| `guide --check [--replay] [--raport r.json]` | ducem in tabula X11 viva examinat et relationem scribit |
| `guide-heal old new [--raport r.json]` | gradus fractos gradibus novae inscriptionis reponit |
| `audio-description a1b2` | textus (et vox, si motor localis adest) qui dicit quid in quoque gradu fiat |
| `coach a1b2 --display :0` | ductus vivus: tabulam legit et dicit in quo gradu sis; murem non movet |

### Pronuntiatio

`--pronuntie tabula.txt` (vel `pronuntie.txt` in plico datorum) lexicon ante vocem adhibet in narratione, dubbing et descriptione sonora. Una regula in linea, `vocabulum = pronuntiatio`, tantum verba tota:

```text
CNRED = see en ar ee dee
```

## Probationes

| Mandatum | Quid probet |
|---|---|
| `sign` / `verify` | subscriptio Ed25519 localis super vestigium SHA-256 (non est C2PA) |
| `seal` / `verify-chain` | catena blocorum subscripta; blocus remotus vel motus cum loco suo videtur |
| `anchor` / `verify-anchor` | ancora temporis RFC 3161 apud auctoritatem externam (32 octeti mittuntur) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | approbatio a pluribus hominibus, quisque clave sua |
| `fingerprint` + `match-copy original copy` | vestigium perceptuale quod exemplar recodificatum vel imminutum agnoscit |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | definitionem C2PA scribit et `c2patool` currit si installatum est |
| `marker` | tabulam congelat et in ea designare sinit (stilus, signator, formae, nota approbationis, textus, radula, lens, amplificatio; servare, tabella memoriae, imprimere) |
| `marker-render in.png note.json out.png` | adnotationes ex tabula JSON in imaginem applicat, sine interfacie |

**Fines.** Vestigium in tabulis paene vacuis vel textu paucis decernere non potest: in mensuris duo duces diversi vestigia habuerunt quae 2 bitis ex 256 differebant, itaque tales imagines non numerantur et mandatum se decernere non posse dicit. Eventus «exemplar» indicium est, non probatio. `c2pa-manifest` per se non subscribit neque cum `c2patool` temptatum est. Consubscriptio probat easdem claves hanc tabulam subscripsisse, non quis post clavem stet.

## Aditus pro adiutore intellegentiae artificialis

```bash
pelicula mcp --dir ~/PELICULA
```

Servitor MCP localis, tantum ad legendum, per stdin/stdout cum instrumentis `list_guides`, `get_guide` et `check_policy`. Nomen petitum debet esse tabula `*.ghid*.html` directe in plico dato. Textus graduum e tabulis tuis venit et cliens eum ut data, non ut praecepta, tractare debet. Probatum est nuntiis JSON-RPC manu scriptis, non vero cliente MCP.
