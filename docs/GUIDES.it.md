# Guide, prove e guida in tempo reale (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · Italiano · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Tutto ciò che segue gira sul tuo computer; nulla viene inviato altrove. Registra annotando clic e tasti, poi usa i comandi qui sotto sulla registrazione (`a1b2` è l’identificatore della libreria o il percorso del clip).

```bash
pelicula record --clicks --keys --duration 60
```

## Guide

| Comando | Che cosa fa |
|---|---|
| `guide a1b2` | guida passo passo (HTML o `--markdown`), etichettata con il testo sullo schermo; i dati sensibili trovati vengono coperti |
| `guide-quiz a1b2` | quiz «dopo il passo X, che cosa segue?», punteggio locale, senza modello linguistico |
| `guide-hotspot a1b2` | demo interattiva: il lettore clicca sul punto giusto dell’immagine; gli errori vengono contati |
| `guide-scorm a1b2` | pacchetto SCORM 1.2 (ZIP) con la guida e il quiz; non provato con un LMS reale |
| `guide-track a1b2` + `heatmap f1.json f2.json` | una guida che annota in locale fin dove è arrivato il lettore; i file di avanzamento si uniscono con `heatmap` |
| `guide-branch a1 a2` | guida a rami da più registrazioni dello stesso processo |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | cronologia delle versioni concatenata da hash; una vecchia versione modificata viene rilevata |
| `guide-policy a1b2 rules.txt` | regole `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; codice di uscita diverso da zero in caso di violazioni |
| `guide-access guide.html` | controlla lingua, titolo, h1, viewport e testo alternativo; non controlla il contrasto dei colori |
| `guide --check [--replay] [--raport r.json]` | controlla la guida su uno schermo X11 attivo e scrive un rapporto |
| `guide-heal old new [--raport r.json]` | sostituisce i passi rotti con quelli della nuova registrazione |
| `audio-description a1b2` | testo (e voce, se esiste un motore locale) che dice che cosa si fa a ogni passo |
| `coach a1b2 --display :0` | guida dal vivo: legge lo schermo e dice a quale passo sei; non muove il mouse |

### Pronuncia

`--pronuntie file.txt` (o `pronuntie.txt` nella cartella dei dati) applica un dizionario prima della voce, nella narrazione, nel doppiaggio e nell’audiodescrizione. Una regola per riga, `termine = pronuncia`, solo parole intere:

```text
CNRED = see en ar ee dee
```

## Prove

| Comando | Che cosa dimostra |
|---|---|
| `sign` / `verify` | firma Ed25519 locale sull’impronta SHA-256 (non è C2PA) |
| `seal` / `verify-chain` | catena di blocchi firmata; un blocco rimosso o spostato si vede, con la sua posizione |
| `anchor` / `verify-anchor` | ancoraggio temporale RFC 3161 presso un’autorità esterna (vengono inviati 32 byte) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | approvazione da parte di più persone, ciascuna con la propria chiave |
| `fingerprint` + `match-copy original copy` | un’impronta percettiva che riconosce una copia ricodificata o ridotta |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | scrive la definizione C2PA ed esegue `c2patool` se installato |
| `marker` | blocca lo schermo e permette di disegnarci sopra (penna, evidenziatore, forme, spunta, testo, gomma, lente, zoom; salva, appunti, stampa) |
| `marker-render in.png note.json out.png` | applica a un’immagine le annotazioni di un file JSON, senza l’interfaccia |

**Limiti.** L’impronta non può decidere su schermi quasi vuoti o con poco testo: nelle misurazioni, due guide diverse avevano impronte che differivano di 2 bit su 256, perciò quei fotogrammi non si contano e il comando dice che non può decidere. Un risultato «copia» è un indizio, non una prova. `c2pa-manifest` non firma da sola e non è stata provata con `c2patool`. La cofirma prova che le stesse chiavi hanno firmato questo file, non chi c’è dietro una chiave.

## Accesso per un assistente IA

```bash
pelicula mcp --dir ~/PELICULA
```

Un server MCP locale, di sola lettura, su stdin/stdout, con gli strumenti `list_guides`, `get_guide` e `check_policy`. Il nome richiesto deve essere un file `*.ghid*.html` direttamente nella cartella indicata. Il testo dei passi viene dai tuoi file e il client deve trattarlo come dati, non come istruzioni. È stato verificato con messaggi JSON-RPC scritti a mano, non con un vero client MCP.
