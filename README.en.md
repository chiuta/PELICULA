# PELICULA

**Screen recording, annotated screenshots and self-hosted sharing — in Rust, with no account, no cloud and no tracking.**

<!-- langbar -->
[Română](README.md) · English · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA is a clean-room, from-scratch implementation of the "record my screen
and send a link straight away" category of tools. The key difference: the link
points to **your own computer or server**, not to someone else's cloud.

> Status: `0.1.0-alpha.11`. Verified end to end on Linux/X11. Windows and macOS
> code paths are written and unit-tested but **have not yet been run on real
> machines** — see [Known limitations](#known-limitations).

## Features

| Feature | How PELICULA does it |
|---|---|
| One-click recording, no time limit | `pelicula record` / the GUI button; a maximum duration is optional |
| Full screen, one monitor, a mouse-selected region, a window | region picker on a frozen capture; `--region`, `--monitor`, `--window` |
| Microphone + computer audio, mixed | pick sources in the GUI or with `--mic`, `--system` |
| Webcam only, or screen + webcam (picture in picture) | adjustable corner and size |
| Annotated screenshots | arrow, line, rectangle, ellipse, highlight, pixelate, pen, text, numbered steps |
| Share link copied to the clipboard | built-in HTTP server, random 128-bit token |
| Private access | per-link password (Argon2id), expiry, revocation |
| Who watched, when and for how long | local per-link statistics |
| Embed code | `<iframe>` to the player page |
| Tags and collections | local searchable library |
| Encryption | chunked XChaCha20-Poly1305 with a passphrase for library files |
| Dictation / transcription | local `.vtt` subtitles through a whisper.cpp executable (optional) |
| Windows, macOS, Linux; 27 languages | ro, en, fr, it, es, pt, de, hu + 19 languages added in alpha.5 (see below) |

### Beyond the basics

Pause/resume · replay buffer ("save the last N seconds") · RTMP live streaming
to your own server · optimised GIF export · lossless trim · MP4/WebM/MKV
conversion · audio extraction · speed change · countdown · hardware encoders
with automatic fallback · audio-only recording · upload to your own WebDAV or
custom HTTP endpoint · control from another process (`pelicula stop|pause|resume|toggle|cancel`,
bindable to system-wide shortcuts) · crash-resistant Matroska intermediate ·
portable mode (`Data/` folder next to the executable).

New in alpha.2: 16 combinable **camera effects** · any **video file, image or
network stream as the camera** · round camera bubble · **camera photos** ·
**network camera** (live MJPEG over HTTP for browsers and VLC) · Linux
**virtual camera** through v4l2loopback · streaming to **several RTMP
destinations** at once · **crash recovery** (`pelicula recover`) ·
frame-accurate trim.

New in alpha.3: **global shortcuts** (Ctrl+Alt+F8/F9/F10) · microphone noise
reduction, **separate audio tracks**, files as audio sources · region blur,
watermark, **burned-in subtitles**, audio clean-up, background framing, clip
joining, APNG/WebP · opaque **redaction** and spotlight tools · **QR codes**,
view-limited links, playback speed and a localised viewer page · private
output files (0600), low-disk guard, scheduled start, green-screen camera.

New in alpha.4: built-in **HTTPS** for sharing (`serve --tls`) · **scenes**
(screen, several cameras, images and text on a canvas) · **click and shortcut
highlighting** · scrolling capture · **OCR** through tesseract · a visual
**trim editor** · a **native engine** that needs no FFmpeg on Linux (video
only) · AppImage / PortableApps-format / DMG packaging scripts · an untested
Wayland portal path and Windows WASAPI system-audio capture. The whole
workspace now type-checks for Windows and macOS, but has still never run there.

### New in alpha.6: guides and proof

Record a procedure once. PELICULA turns it into a step-by-step guide, a quiz, an interactive demo or a SCORM package, and keeps it up to date, all on your own computer.

- **Guides, quizzes and interactive demos.** Steps from your clicks and keys, labelled with the text on screen; an HTML guide, a quiz, a click-the-right-spot demo, a SCORM package, version history, accessibility checks and audio description.
- **Proof that a recording is yours.** Signed provenance, a sealed block chain, a time anchor, several signatures from different people, a perceptual fingerprint that recognises a re-encoded copy, and a C2PA manifest for c2patool. PELICULA does not sign C2PA by itself.
- **Live guide and local AI access.** The coach reads your real screen and says which step you are on; a local, read-only MCP server lets an AI assistant read your guides without them leaving your computer.

📖 Documentation: [GUIDES.en.md](docs/GUIDES.en.md)

🔒 Version 0.1.0-alpha.8 follows an adversarial security audit: strict signature checking for co-signatures, a fresh key salt for every ticket transfer, limits on the relay, brute-force protection for shared links, and more complete redaction of IBANs and passwords.

⬇️ [Download PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **New version:** `pelicula check-update` or the “Check for a new version” button in Settings. It contacts `api.github.com` (which sees your IP address) only when you ask, never at startup; nothing is downloaded or installed. On phones the button only opens the releases page in your browser.

### Languages (alpha.5)

The interface, this README and the presentation page exist in 27 languages:
ro, en, fr, it, es, pt, de, hu and, added in alpha.5, the languages of
Romania's national minorities — uk, rmy, tr, crh, ru, sr (Cyrillic), sk, bg,
hr, el, yi (right to left), cs, pl, hy, rue, sq, mk — plus Esperanto (eo) and
Latin (la). The GUI embeds the DejaVu Sans font so that Armenian and Yiddish
display on every system.

## Install

[FFmpeg](https://ffmpeg.org) must be on `PATH`, next to the executable, or set in Settings.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Quick start

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

GUI shortcuts: **F9** start/stop, **F10** pause, **F8** screenshot.

Links are served by PELICULA itself on the local network (port 7878 by
default). For internet access put your own HTTPS reverse proxy or a tunnel in
front; link passwords travel as Basic auth, so **use HTTPS outside your LAN**.

## Known limitations

- **Windows and macOS are untested on real hardware.** Their capture commands are generated and unit-tested, and CI builds all three systems, but the first real run is yours; reports are welcome.
- **Wayland**: normal capture uses X11. A path through the system portal exists (`pelicula record --wayland`, only in builds with `--features wayland`, needs GStreamer) but has **never been run**; until confirmed, use an Xorg session.
- **Computer audio** works out of the box on Linux; Windows needs "Stereo Mix" or a virtual audio cable, macOS a loopback device such as BlackHole.
- **Real webcams, microphone, system audio, the virtual camera and transcription** could not be exercised in the build environment (no devices). Effects and picture-in-picture were verified with a file used as the camera, RTMP with a local server.
- The GUI's global shortcuts are registered with the system, but their firing could not be verified in the build environment; as a fallback, bind `pelicula toggle` and `pelicula stop` in your desktop settings.
- The full list of known problems is in [AUDIT.md](AUDIT.md) (Romanian).
- Translations (interface, README, presentation page) into every language other than Romanian and English are AI-assisted and **not reviewed by native speakers**; least certain: rmy, crh, yi, rue, eo, la. Corrections are welcome.

## Licence and provenance

[Apache-2.0](LICENSE). See [CLEANROOM.md](CLEANROOM.md) for the provenance rules
and [NOTICE](NOTICE) for third-party components. Other companies' product names
are trademarks of their owners and are mentioned only for comparison.
