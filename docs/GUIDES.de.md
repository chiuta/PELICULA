# Anleitungen, Nachweise und Live-Führung (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · Deutsch · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Alles Folgende läuft auf Ihrem eigenen Rechner; nichts wird irgendwohin gesendet. Nehmen Sie mit notierten Klicks und Tasten auf und nutzen Sie dann die Befehle unten auf der Aufnahme (`a1b2` ist die Kennung in der Bibliothek oder der Pfad des Clips).

```bash
pelicula record --clicks --keys --duration 60
```

## Anleitungen

| Befehl | Was er tut |
|---|---|
| `guide a1b2` | Schritt-für-Schritt-Anleitung (HTML oder `--markdown`), beschriftet mit dem Text auf dem Bildschirm; gefundene sensible Daten werden abgedeckt |
| `guide-quiz a1b2` | Quiz „Was kommt nach Schritt X?“, lokale Punktzahl, ohne Sprachmodell |
| `guide-hotspot a1b2` | interaktive Demo: Der Leser klickt auf die richtige Stelle im Bild; Fehler werden gezählt |
| `guide-scorm a1b2` | SCORM-1.2-Paket (ZIP) mit Anleitung und Quiz; nicht mit einem echten LMS ausprobiert |
| `guide-track a1b2` + `heatmap f1.json f2.json` | eine Anleitung, die lokal festhält, wie weit der Leser gekommen ist; Fortschrittsdateien werden mit `heatmap` zusammengeführt |
| `guide-branch a1 a2` | verzweigte Anleitung aus mehreren Aufnahmen desselben Vorgangs |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | per Hash verkettete Versionshistorie; eine veränderte alte Version wird erkannt |
| `guide-policy a1b2 rules.txt` | Regeln `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; Exit-Code ungleich null bei Verstößen |
| `guide-access guide.html` | prüft Sprache, Titel, h1, Viewport und Alternativtext; prüft nicht den Farbkontrast |
| `guide --check [--replay] [--raport r.json]` | prüft die Anleitung auf einem laufenden X11-Bildschirm und schreibt einen Bericht |
| `guide-heal old new [--raport r.json]` | ersetzt die kaputten Schritte durch die der neuen Aufnahme |
| `audio-description a1b2` | Text (und Stimme, falls eine lokale Engine vorhanden ist), der sagt, was in jedem Schritt getan wird |
| `coach a1b2 --display :0` | Live-Anleitung: liest den Bildschirm und sagt, bei welchem Schritt Sie sind; bewegt die Maus nicht |

### Aussprache

`--pronuntie datei.txt` (oder `pronuntie.txt` im Datenordner) wendet ein Wörterbuch vor der Stimme an, bei Erzählung, Synchronisation und Audiodeskription. Eine Regel pro Zeile, `Begriff = Aussprache`, nur ganze Wörter:

```text
CNRED = see en ar ee dee
```

## Nachweise

| Befehl | Was er belegt |
|---|---|
| `sign` / `verify` | lokale Ed25519-Signatur über den SHA-256-Fingerabdruck (nicht C2PA) |
| `seal` / `verify-chain` | signierte Blockkette; ein entfernter oder verschobener Block fällt mit seiner Position auf |
| `anchor` / `verify-anchor` | RFC-3161-Zeitanker bei einer externen Stelle (es werden 32 Bytes gesendet) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | Freigabe durch mehrere Personen, jede mit ihrem eigenen Schlüssel |
| `fingerprint` + `match-copy original copy` | ein Wahrnehmungs-Fingerabdruck, der eine neu kodierte oder verkleinerte Kopie erkennt |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | schreibt die C2PA-Definition und startet `c2patool`, falls installiert |
| `marker` | friert den Bildschirm ein und lässt darauf zeichnen (Stift, Textmarker, Formen, Häkchen, Text, Radierer, Lupe, Zoom; Speichern, Zwischenablage, Drucken) |
| `marker-render in.png note.json out.png` | überträgt Anmerkungen aus einer JSON-Datei auf ein Bild, ohne die Oberfläche |

**Grenzen.** Der Fingerabdruck kann bei fast leeren oder textarmen Bildschirmen nicht entscheiden: In Messungen unterschieden sich die Fingerabdrücke zweier verschiedener Anleitungen um 2 von 256 Bits, deshalb zählen solche Bilder nicht und der Befehl sagt, dass er nicht entscheiden kann. Ein Ergebnis „Kopie“ ist ein Hinweis, kein Beweis. `c2pa-manifest` signiert nicht selbst und wurde nicht mit `c2patool` ausprobiert. Die Mitsignatur belegt, dass dieselben Schlüssel diese Datei signiert haben, nicht wer hinter einem Schlüssel steht.

## Zugriff für einen KI-Assistenten

```bash
pelicula mcp --dir ~/PELICULA
```

Ein lokaler, schreibgeschützter MCP-Server über stdin/stdout mit den Werkzeugen `list_guides`, `get_guide` und `check_policy`. Der angeforderte Name muss eine Datei `*.ghid*.html` direkt im angegebenen Ordner sein. Der Schritttext stammt aus Ihren Dateien und muss vom Client als Daten behandelt werden, nicht als Anweisungen. Geprüft wurde mit selbst geschriebenen JSON-RPC-Nachrichten, nicht mit einem echten MCP-Client.
