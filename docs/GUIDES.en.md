# Guides, proof and live guidance (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · English · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Everything below runs on your own computer; nothing is sent anywhere. Record with clicks and keys noted, then use the commands on the recording (`a1b2` is the library id or the clip path).

```bash
pelicula record --clicks --keys --duration 60
```

## Guides

| Command | What it does |
|---|---|
| `guide a1b2` | step-by-step guide (HTML or `--markdown`), labelled with the text on screen; sensitive data found is covered |
| `guide-quiz a1b2` | "what comes after step X?" quiz, local score, no language model |
| `guide-hotspot a1b2` | interactive demo: the reader clicks the right spot on the image; mistakes are counted |
| `guide-scorm a1b2` | SCORM 1.2 package (ZIP) with the guide and quiz; not tried with a real LMS |
| `guide-track a1b2` + `heatmap f1.json f2.json` | a guide that notes locally how far the reader got; progress files are combined by `heatmap` |
| `guide-branch a1 a2` | a branching guide from several recordings of the same process |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | hash-chained version history; a modified old version is detected |
| `guide-policy a1b2 rules.txt` | rules `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; non-zero exit on violations |
| `guide-access guide.html` | checks language, title, h1, viewport and alt text; does not check colour contrast |
| `guide --check [--replay] [--raport r.json]` | checks the guide on a live X11 screen and writes a report |
| `guide-heal old new [--raport r.json]` | replaces the broken steps with those of the new recording |
| `audio-description a1b2` | text (and voice, if a local engine exists) saying what is done at each step |
| `coach a1b2 --display :0` | live guide: reads the screen and says which step you are on; does not move the mouse |

### Pronunciation

`--pronuntie file.txt` (or `pronuntie.txt` in the data folder) applies a dictionary before the voice in narration, dubbing and audio description. One rule per line, `term = pronunciation`, whole words only:

```text
CNRED = see en ar ee dee
```

## Proof

| Command | What it shows |
|---|---|
| `sign` / `verify` | local Ed25519 signature over the SHA-256 fingerprint (not C2PA) |
| `seal` / `verify-chain` | signed block chain; a removed or moved block is seen, with its position |
| `anchor` / `verify-anchor` | RFC 3161 time anchor at an external authority (32 bytes are sent) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | approval by several people, each with their own key |
| `fingerprint` + `match-copy original copy` | a perceptual fingerprint that recognises a re-encoded or downscaled copy |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | writes the C2PA definition and runs `c2patool` if installed |
| `marker` | freezes the screen and lets you draw on it (pen, highlighter, shapes, check mark, text, eraser, magnifier, zoom; save, clipboard, print) |
| `marker-render in.png note.json out.png` | applies annotations from a JSON file onto an image, without the interface |

**Limits.** The fingerprint cannot decide on near-empty or low-text screens: in measurements, two different guides had fingerprints differing by 2 bits of 256, so such frames are not counted and the command says it cannot decide. A "copy" result is a hint, not proof. `c2pa-manifest` does not sign by itself and was not tried with `c2patool`. Co-signing proves that the same keys signed this file, not who stands behind a key.

## Access for an AI assistant

```bash
pelicula mcp --dir ~/PELICULA
```

A local, read-only MCP server on stdin/stdout with the tools `list_guides`, `get_guide` and `check_policy`. The requested name must be a `*.ghid*.html` file directly inside the given folder. The step text comes from your files and the client must treat it as data, not instructions. It was verified with hand-written JSON-RPC messages, not a real MCP client.
