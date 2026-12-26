# PELICULA

**Bildschirmaufnahme, kommentierte Screenshots und selbst gehostetes Teilen – in Rust, ohne Konto, ohne Cloud und ohne Tracking.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · Deutsch · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA ist eine Clean-Room-Neuimplementierung von Grund auf für die Werkzeugkategorie „Bildschirm aufnehmen und sofort einen Link senden“. Der entscheidende Unterschied: Der Link zeigt auf **Ihren eigenen Rechner oder Server**, nicht auf die Cloud eines Dritten.

> Status: `0.1.0-alpha.11`. Durchgängig unter Linux/X11 verifiziert. Die Codepfade für Windows und macOS sind geschrieben und per Unit-Test geprüft, **wurden aber noch nicht auf echten Rechnern ausgeführt** – siehe [Bekannte Einschränkungen](#bekannte-einschränkungen).

## Funktionen

| Funktion | Umsetzung in PELICULA |
|---|---|
| Aufnahme mit einem Klick, ohne Zeitlimit | `pelicula record` / die Schaltfläche der GUI; eine maximale Dauer ist optional |
| Gesamter Bildschirm, ein Monitor, ein mit der Maus gewählter Bereich, ein Fenster | Bereichsauswahl auf einem eingefrorenen Bild; `--region`, `--monitor`, `--window` |
| Mikrofon + Computer-Audio, gemischt | Quellen in der GUI oder mit `--mic`, `--system` wählen |
| Nur Webcam oder Bildschirm + Webcam (Bild im Bild) | einstellbare Ecke und Größe |
| Kommentierte Screenshots | Pfeil, Linie, Rechteck, Ellipse, Hervorhebung, Verpixelung, Stift, Text, nummerierte Schritte |
| Freigabelink wird in die Zwischenablage kopiert | integrierter HTTP-Server, zufälliges 128-Bit-Token |
| Privater Zugriff | Passwort pro Link (Argon2id), Ablaufdatum, Widerruf |
| Wer wann und wie lange zugesehen hat | lokale Statistik pro Link |
| Einbettungscode | `<iframe>` zur Player-Seite |
| Tags und Sammlungen | lokale, durchsuchbare Bibliothek |
| Verschlüsselung | blockweises XChaCha20-Poly1305 mit Passphrase für Bibliotheksdateien |
| Diktat / Transkription | lokale `.vtt`-Untertitel über eine whisper.cpp-Programmdatei (optional) |
| Windows, macOS, Linux; 27 Sprachen | ro, en, fr, it, es, pt, de, hu + 19 in alpha.5 hinzugekommene Sprachen (siehe unten) |

### Über die Grundlagen hinaus

Pause/Fortsetzen · Wiederholungspuffer („die letzten N Sekunden speichern“) · RTMP-Livestreaming an Ihren eigenen Server · optimierter GIF-Export · verlustfreies Schneiden · MP4/WebM/MKV-Konvertierung · Audioextraktion · Geschwindigkeitsänderung · Countdown · Hardware-Encoder mit automatischem Fallback · reine Audioaufnahme · Upload an Ihren eigenen WebDAV- oder benutzerdefinierten HTTP-Endpunkt · Steuerung aus einem anderen Prozess (`pelicula stop|pause|resume|toggle|cancel`, an systemweite Tastenkürzel bindbar) · absturzsicheres Matroska-Zwischenformat · portabler Modus (Ordner `Data/` neben der ausführbaren Datei).

Neu in alpha.2: 16 kombinierbare **Kameraeffekte** · beliebige **Videodatei, Bild oder Netzwerkstream als Kamera** · runde Kamerablase · **Kamerafotos** · **Netzwerkkamera** (Live-MJPEG über HTTP für Browser und VLC) · **virtuelle Kamera** unter Linux über v4l2loopback · Streaming an **mehrere RTMP-Ziele** gleichzeitig · **Absturzwiederherstellung** (`pelicula recover`) · bildgenaues Schneiden.

Neu in alpha.3: **globale Tastenkürzel** (Ctrl+Alt+F8/F9/F10) · Rauschunterdrückung für das Mikrofon, **getrennte Audiospuren**, Dateien als Audioquellen · Bereichsunschärfe, Wasserzeichen, **eingebrannte Untertitel**, Audiobereinigung, Hintergrundrahmen, Zusammenfügen von Clips, APNG/WebP · deckende **Schwärzung** und Spotlight-Werkzeuge · **QR-Codes**, Links mit begrenzter Aufrufzahl, Wiedergabegeschwindigkeit und eine lokalisierte Viewer-Seite · private Ausgabedateien (0600), Schutz vor vollem Datenträger, geplanter Start, Greenscreen-Kamera.

Neu in alpha.4: integriertes **HTTPS** für das Teilen (`serve --tls`) · **Szenen** (Bildschirm, mehrere Kameras, Bilder und Text auf einer Arbeitsfläche) · **Hervorhebung von Klicks und Tastenkürzeln** · Scroll-Aufnahme · **OCR** über tesseract · ein visueller **Schnitt-Editor** · eine **native Engine**, die unter Linux kein FFmpeg benötigt (nur Video) · Paketierungsskripte für AppImage / PortableApps-Format / DMG · ein ungetesteter Wayland-Portalpfad und die Systemaudio-Aufnahme über Windows WASAPI. Der gesamte Workspace besteht jetzt die Typprüfung für Windows und macOS, wurde dort aber noch nie ausgeführt.

### Neu in alpha.6: Anleitungen und Nachweise

Nehmen Sie ein Verfahren einmal auf. PELICULA macht daraus eine Schritt-für-Schritt-Anleitung, ein Quiz, eine interaktive Demo oder ein SCORM-Paket und hält sie aktuell – alles auf Ihrem eigenen Rechner.

- **Anleitungen, Quiz und interaktive Demos.** Schritte aus Ihren Klicks und Tasten, beschriftet mit dem Text auf dem Bildschirm; HTML-Anleitung, Quiz, Demo „an die richtige Stelle klicken“, SCORM-Paket, Versionsverlauf, Barrierefreiheitsprüfung und Audiodeskription.
- **Der Beweis, dass eine Aufnahme von Ihnen stammt.** Signierte Herkunft, versiegelte Blockkette, Zeitanker, mehrere Signaturen verschiedener Personen, ein Wahrnehmungs-Fingerabdruck, der eine neu kodierte Kopie erkennt, und ein C2PA-Manifest für c2patool. PELICULA signiert C2PA nicht selbst.
- **Live-Anleitung und lokaler KI-Zugriff.** Der Coach liest Ihren echten Bildschirm und sagt, bei welchem Schritt Sie sind; ein lokaler MCP-Server, nur lesend, lässt einen KI-Assistenten Ihre Anleitungen lesen, ohne dass sie Ihren Rechner verlassen.

📖 Dokumentation: [GUIDES.de.md](docs/GUIDES.de.md)

🔒 Version 0.1.0-alpha.8 folgt auf ein adversariales Sicherheitsaudit: strenge Signaturprüfung bei Mitsignaturen, ein neues Schlüssel-Salt bei jeder Ticket-Übertragung, Limits am Relay, Brute-Force-Schutz für geteilte Links und vollständigere Schwärzung von IBANs und Passwörtern.

⬇️ [PELICULA herunterladen](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Neue Version:** `pelicula check-update` oder die Schaltfläche „Nach neuer Version suchen“ unter Einstellungen. `api.github.com` (das Ihre IP-Adresse sieht) wird nur auf Ihren Wunsch kontaktiert, nie beim Start; es wird nichts heruntergeladen oder installiert. Auf dem Telefon öffnet die Schaltfläche nur die Versionsseite im Browser.

### Sprachen (alpha.5)

Die Oberfläche, diese README und die Präsentationsseite gibt es in 27 Sprachen: ro, en, fr, it, es, pt, de, hu und, neu in alpha.5, die Sprachen der nationalen Minderheiten Rumäniens – uk, rmy, tr, crh, ru, sr (kyrillisch), sk, bg, hr, el, yi (von rechts nach links), cs, pl, hy, rue, sq, mk – sowie Esperanto (eo) und Latein (la). Die GUI bettet die Schriftart DejaVu Sans ein, damit Armenisch und Jiddisch auf jedem System dargestellt werden.

## Installation

[FFmpeg](https://ffmpeg.org) muss sich im `PATH` oder neben der ausführbaren Datei befinden oder in den Einstellungen festgelegt sein.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Schnellstart

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

GUI-Tastenkürzel: **F9** Start/Stopp, **F10** Pause, **F8** Screenshot.

Die Links werden von PELICULA selbst im lokalen Netzwerk ausgeliefert (standardmäßig Port 7878). Für den Zugriff aus dem Internet stellen Sie Ihren eigenen HTTPS-Reverse-Proxy oder einen Tunnel davor; Linkpasswörter werden als Basic-Auth übertragen, daher **außerhalb Ihres LANs unbedingt HTTPS verwenden**.

## Bekannte Einschränkungen

- **Windows und macOS sind auf echter Hardware nicht getestet.** Die Aufnahmebefehle werden erzeugt und per Unit-Test geprüft, und die CI baut alle drei Systeme, aber der erste echte Lauf liegt bei Ihnen; Rückmeldungen sind willkommen.
- **Wayland**: Die normale Aufnahme nutzt X11. Ein Pfad über das System-Portal existiert (`pelicula record --wayland`, nur in Builds mit `--features wayland`, benötigt GStreamer), wurde aber **noch nie ausgeführt**; verwenden Sie bis zur Bestätigung eine Xorg-Sitzung.
- **Computer-Audio** funktioniert unter Linux sofort; Windows benötigt „Stereomix“ oder ein virtuelles Audiokabel, macOS ein Loopback-Gerät wie BlackHole.
- **Echte Webcams, Mikrofon, Systemaudio, die virtuelle Kamera und die Transkription** konnten in der Build-Umgebung nicht erprobt werden (keine Geräte). Effekte und Bild-im-Bild wurden mit einer als Kamera verwendeten Datei verifiziert, RTMP mit einem lokalen Server.
- Die globalen Tastenkürzel der GUI werden beim System registriert, ihr Auslösen konnte in der Build-Umgebung jedoch nicht verifiziert werden; als Ausweichlösung binden Sie `pelicula toggle` und `pelicula stop` in Ihren Desktop-Einstellungen.
- Die vollständige Liste der bekannten Probleme steht in [AUDIT.md](AUDIT.md) (auf Rumänisch).
- Übersetzungen (Oberfläche, README, Präsentationsseite) in alle Sprachen außer Rumänisch und Englisch sind KI-gestützt und **nicht von Muttersprachlern geprüft**; am unsichersten: rmy, crh, yi, rue, eo, la. Korrekturen sind willkommen.

## Lizenz und Herkunft

[Apache-2.0](LICENSE). Die Herkunftsregeln stehen in [CLEANROOM.md](CLEANROOM.md), die Komponenten Dritter in [NOTICE](NOTICE). Produktnamen anderer Unternehmen sind Marken ihrer Inhaber und werden nur zum Vergleich erwähnt.
