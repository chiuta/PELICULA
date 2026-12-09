# Proveniență și reguli clean-room

PELICULA este o implementare independentă. Scopul acestui document este ca
oricine — utilizator, contribuitor, jurist — să poată verifica de unde vine
fiecare idee din cod.

## Ce s-a consultat

1. **Lista publică de funcții** a categoriei de produse: pagina de prezentare
   publică screenrec.com (citită o singură dată, la 9 decembrie 2026, doar
   pentru enumerarea funcțiilor) și rezumate ale unor articole comparative
   publice despre programe de înregistrat ecranul; pagina de prezentare publică
   webcamoid.github.io (citită o singură dată, la aceeași dată, tot numai pentru
   enumerarea funcțiilor: efecte pentru cameră, fișiere și fluxuri ca surse,
   cameră virtuală, cameră de rețea, transmisie către mai multe destinații,
   fotografii). Codul sursă al Webcamoid, deși public, **nu a fost deschis**.
   În runda a treia s-au consultat, tot numai pentru enumerarea funcțiilor,
   rezumate și pagini publice despre: ShareX, OBS Studio, Cap, Screen Studio,
   Loom, Zight, Snagit, vokoscreenNG, SimpleScreenRecorder, Kooha, Screenity,
   Bandicam, Flameshot, Greenshot, ksnip, CleanShot X și Monosnap. Niciunul
   dintre aceste programe nu a fost instalat sau rulat, iar codul celor cu
   sursă publică nu a fost deschis.
   În runda a patra s-au mai consultat rezumate publice despre Gyazo, Jumpshare,
   Droplr, ScreenPal, Vidyard, Kap, Kazam, Peek, GPU Screen Recorder și Spectacle.
   Modulele noi au fost scrise de agenți cu aceeași regulă: doar standarde și
   documentații publice, niciun cod sau executabil al altui program.
   Din aceste pagini s-a reținut exclusiv *ce* face un astfel de program, la nivel de
   enumerare: înregistrare ecran/cameră/sunet, capturi adnotate, link de
   partajare, acces privat, statistici de vizionare, etichete și colecții,
   dictare; plus, de la alte programe din categorie: pauză, tampon de reluare,
   GIF, tăiere, transmisie live, încărcare pe server propriu.
2. **Standarde și documentații publice**:
   - documentația liniei de comandă FFmpeg (dispozitivele x11grab, gdigrab, dshow, avfoundation, pulse, v4l2; filtrele overlay, amix, palettegen; multiplexoarele segment și concat);
   - RFC 9110 (HTTP, cereri pe intervale de octeți), RFC 7617 (autentificare Basic), RFC 4918 (WebDAV), RFC 7578 (multipart/form-data);
   - RFC 9106 (Argon2), RFC 8439 și construcția STREAM pentru criptare autentificată pe blocuri;
   - specificația WebVTT;
   - specificația portalului xdg-desktop-portal ScreenCast și documentația elementului GStreamer `pipewiresrc`;
   - documentația WASAPI (captură în buclă) prin biblioteca `cpal`; documentația GDI pentru captură;
   - protocolul X11 (GetImage, XFixes, XInput2, XTEST) prin biblioteca `x11rb`;
   - formatele RIFF/AVI și JPEG; formatul de subtitrări ASS; TLS prin biblioteca `rustls`;
   - specificația publică PortableApps.com Format, specificația AppImage și structura unui pachet `.app`;
   - standardul codului QR (ISO/IEC 18004), prin biblioteca `qrcode`;
   - documentația filtrelor FFmpeg folosite la prelucrări (chromakey, afftdn, loudnorm, subtitles, pad, concat, overlay);
   - formatul JPEG (marcajele SOI/EOI) și convenția `multipart/x-mixed-replace` pentru MJPEG prin HTTP;
   - interfața Video4Linux2 de ieșire, așa cum o expune FFmpeg (`-f v4l2`), pentru camera virtuală;
   - convențiile PortableApps pentru dosarul `Data/`.

## Ce NU s-a consultat și nu se va consulta

- niciun executabil, instalator sau pachet al vreunui produs existent (nici rulat, nici dezasamblat, nici inspectat);
- niciun cod sursă al unui produs comercial din categorie;
- niciun trafic de rețea, format de fișier privat sau API nepublic al unui astfel de produs;
- nicio captură de interfață folosită ca model de desen; interfața PELICULA este construită din componentele standard egui, cu propria organizare;
- niciun text, pictogramă, nume sau element de marcă al altui produs.

## Reguli pentru contribuitori

- Nu contribuiți cod dacă ați văzut codul sursă neliber sau ați făcut inginerie inversă pe un produs concurent pentru funcția respectivă.
- Descrieți în cererea de integrare sursa publică (standard, documentație) pe care se sprijină funcția.
- Funcțiile noi se specifică prin comportament observabil de utilizator și prin standarde, nu prin „fă ca programul X”.
- Codul preluat din proiecte libere trebuie să aibă licență compatibilă cu Apache-2.0 și să fie menționat în `NOTICE`.

## Nume

„PELICULA” este un substantiv comun românesc. Numele este de lucru: înainte de
versiunea 1.0 se va face o verificare de disponibilitate (mărci, depozite,
domenii) și, la nevoie, va fi înlocuit.

## Componente terțe

FFmpeg este folosit ca proces separat, nelegat și neredistribuit aici.
Bibliotecile Rust din `Cargo.lock` sunt folosite prin interfețele lor publice,
sub licențele lor (majoritar MIT/Apache-2.0).
