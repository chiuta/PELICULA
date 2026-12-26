# PELICULA

**Registrazione dello schermo, screenshot annotati e condivisione self-hosted — in Rust, senza account, senza cloud e senza tracciamento.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · Italiano · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA è un'implementazione clean-room, scritta da zero, della categoria di
strumenti del tipo «registro lo schermo e invio subito un link». La differenza
fondamentale: il link punta al **tuo computer o al tuo server**, non al cloud di
qualcun altro.

> Stato: `0.1.0-alpha.11`. Verificato end to end su Linux/X11. I percorsi di
> codice per Windows e macOS sono scritti e testati con unit test, ma **non sono
> ancora stati eseguiti su macchine reali** — vedi
> [Limitazioni note](#limitazioni-note).

## Funzionalità

| Funzionalità | Come la realizza PELICULA |
|---|---|
| Registrazione con un clic, senza limite di tempo | `pelicula record` / il pulsante dell'interfaccia grafica; la durata massima è facoltativa |
| Schermo intero, un monitor, una regione selezionata col mouse, una finestra | selettore di regione su un'acquisizione bloccata; `--region`, `--monitor`, `--window` |
| Microfono + audio del computer, mixati | scelta delle sorgenti nell'interfaccia o con `--mic`, `--system` |
| Solo webcam, oppure schermo + webcam (picture in picture) | angolo e dimensione regolabili |
| Screenshot annotati | freccia, linea, rettangolo, ellisse, evidenziatore, pixelatura, penna, testo, passaggi numerati |
| Link di condivisione copiato negli appunti | server HTTP integrato, token casuale a 128 bit |
| Accesso privato | password per singolo link (Argon2id), scadenza, revoca |
| Chi ha guardato, quando e per quanto tempo | statistiche locali per link |
| Codice di incorporamento | `<iframe>` verso la pagina del lettore |
| Tag e raccolte | libreria locale con ricerca |
| Cifratura | XChaCha20-Poly1305 a blocchi con passphrase per i file della libreria |
| Dettatura / trascrizione | sottotitoli `.vtt` locali tramite un eseguibile whisper.cpp (facoltativo) |
| Windows, macOS, Linux; 27 lingue | ro, en, fr, it, es, pt, de, hu + 19 lingue aggiunte in alpha.5 (vedi sotto) |

### Oltre le funzioni di base

Pausa/ripresa · buffer di replay («salva gli ultimi N secondi») · streaming live
RTMP verso il tuo server · esportazione GIF ottimizzata · taglio senza perdite ·
conversione MP4/WebM/MKV · estrazione dell'audio · modifica della velocità ·
conto alla rovescia · encoder hardware con ripiego automatico · registrazione
solo audio · caricamento sul tuo WebDAV o su un endpoint HTTP personalizzato ·
controllo da un altro processo (`pelicula stop|pause|resume|toggle|cancel`,
associabile a scorciatoie di sistema) · file intermedio Matroska resistente ai
crash · modalità portatile (cartella `Data/` accanto all'eseguibile).

Novità di alpha.2: 16 **effetti per la fotocamera** combinabili · qualsiasi
**file video, immagine o flusso di rete come fotocamera** · bolla fotocamera
rotonda · **foto dalla fotocamera** · **fotocamera di rete** (MJPEG dal vivo su
HTTP per browser e VLC) · **fotocamera virtuale** su Linux tramite v4l2loopback ·
streaming verso **più destinazioni RTMP** contemporaneamente · **ripristino dopo
un crash** (`pelicula recover`) · taglio preciso al fotogramma.

Novità di alpha.3: **scorciatoie globali** (Ctrl+Alt+F8/F9/F10) · riduzione del
rumore del microfono, **tracce audio separate**, file come sorgenti audio ·
sfocatura di una regione, filigrana, **sottotitoli incorporati nel video**, pulizia
dell'audio, inquadratura dello sfondo, unione di clip, APNG/WebP · strumenti di
**oscuramento** opaco e riflettore · **codici QR**, link con numero di
visualizzazioni limitato, velocità di riproduzione e pagina del lettore
localizzata · file di output privati (0600), protezione da disco quasi pieno,
avvio programmato, fotocamera con chroma key verde.

Novità di alpha.4: **HTTPS** integrato per la condivisione (`serve --tls`) ·
**scene** (schermo, più fotocamere, immagini e testo su una tela) · **evidenziazione
di clic e scorciatoie** · acquisizione a scorrimento · **OCR** tramite tesseract ·
un **editor di taglio** visuale · un **motore nativo** che su Linux non richiede
FFmpeg (solo video) · script di creazione pacchetti AppImage / formato PortableApps /
DMG · un percorso Wayland tramite portale, non testato, e l'acquisizione dell'audio
di sistema WASAPI su Windows. L'intero workspace ora supera il controllo dei tipi
per Windows e macOS, ma non vi è ancora mai stato eseguito.

### Novità in alpha.6: guide e prove

Registrate una procedura una sola volta. PELICULA la trasforma in guida passo passo, quiz, demo interattiva o pacchetto SCORM e la tiene aggiornata, tutto sul vostro computer.

- **Guide, quiz e demo interattive.** Passaggi ricavati dai vostri clic e tasti, con il testo sullo schermo come etichetta; guida HTML, quiz, demo «fate clic nel punto giusto», pacchetto SCORM, cronologia delle versioni, controlli di accessibilità e audiodescrizione.
- **La prova che una registrazione è vostra.** Provenienza firmata, catena di blocchi sigillata, ancora temporale, più firme di persone diverse, un’impronta percettiva che riconosce una copia ricodificata e un manifesto C2PA per c2patool. PELICULA non firma C2PA da sola.
- **Guida dal vivo e accesso locale per l’IA.** Il coach legge lo schermo reale e dice a che passaggio siete; un server MCP locale, di sola lettura, permette a un assistente IA di leggere le vostre guide senza che lascino il computer.

📖 Documentazione: [GUIDES.it.md](docs/GUIDES.it.md)

🔒 La versione 0.1.0-alpha.8 segue un audit di sicurezza avversariale: verifica rigorosa delle firme per le cofirme, un nuovo salt della chiave a ogni trasferimento con ticket, limiti sul relay, protezione dagli attacchi a forza bruta per i link condivisi e oscuramento più completo di IBAN e password.

⬇️ [Scarica PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nuova versione:** `pelicula check-update` oppure il pulsante «Cerca una nuova versione» in Impostazioni. Contatta `api.github.com` (che vede il tuo indirizzo IP) solo quando lo chiedi, mai all'avvio; non scarica né installa nulla. Sul telefono il pulsante apre soltanto la pagina delle versioni nel browser.

### Lingue (alpha.5)

L'interfaccia, questo README e la pagina di presentazione esistono in 27 lingue:
ro, en, fr, it, es, pt, de, hu e, aggiunte in alpha.5, le lingue delle minoranze
nazionali della Romania — uk, rmy, tr, crh, ru, sr (cirillico), sk, bg, hr, el,
yi (da destra a sinistra), cs, pl, hy, rue, sq, mk — più l'esperanto (eo) e il
latino (la). L'interfaccia grafica incorpora il font DejaVu Sans, così che
armeno e yiddish vengano visualizzati su qualsiasi sistema.

## Installazione

[FFmpeg](https://ffmpeg.org) deve trovarsi nel `PATH`, accanto all'eseguibile, oppure essere indicato nelle Impostazioni.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Avvio rapido

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Scorciatoie dell'interfaccia grafica: **F9** avvia/ferma, **F10** pausa, **F8** screenshot.

I link sono serviti da PELICULA stesso sulla rete locale (porta 7878 per
impostazione predefinita). Per l'accesso da Internet, metti davanti il tuo reverse
proxy HTTPS o un tunnel; le password dei link viaggiano come autenticazione Basic,
quindi **usa HTTPS al di fuori della tua LAN**.

## Limitazioni note

- **Windows e macOS non sono stati testati su hardware reale.** I loro comandi di acquisizione sono generati e testati con unit test, e la CI compila tutti e tre i sistemi, ma la prima esecuzione reale sarà la tua; le segnalazioni sono benvenute.
- **Wayland**: l'acquisizione normale usa X11. Esiste un percorso tramite il portale di sistema (`pelicula record --wayland`, solo nelle build con `--features wayland`, richiede GStreamer) ma **non è mai stato eseguito**; finché non sarà confermato, usa una sessione Xorg.
- **L'audio del computer** funziona subito su Linux; Windows richiede «Stereo Mix» o un cavo audio virtuale, macOS un dispositivo di loopback come BlackHole.
- **Webcam reali, microfono, audio di sistema, fotocamera virtuale e trascrizione** non hanno potuto essere provati nell'ambiente di compilazione (nessun dispositivo). Gli effetti e il picture in picture sono stati verificati usando un file come fotocamera, RTMP con un server locale.
- Le scorciatoie globali dell'interfaccia grafica sono registrate presso il sistema, ma non è stato possibile verificarne l'attivazione nell'ambiente di compilazione; come ripiego, associa `pelicula toggle` e `pelicula stop` nelle impostazioni del tuo desktop.
- L'elenco completo dei problemi noti si trova in [AUDIT.md](AUDIT.md) (in rumeno).
- Le traduzioni (interfaccia, README, pagina di presentazione) in tutte le lingue diverse dal rumeno e dall'inglese sono assistite dall'IA e **non sono state riviste da madrelingua**; le meno sicure: rmy, crh, yi, rue, eo, la. Le correzioni sono benvenute.

## Licenza e provenienza

[Apache-2.0](LICENSE). Vedi [CLEANROOM.md](CLEANROOM.md) per le regole di provenienza
e [NOTICE](NOTICE) per i componenti di terze parti. I nomi dei prodotti di altre
aziende sono marchi dei rispettivi proprietari e sono citati solo a scopo di confronto.
