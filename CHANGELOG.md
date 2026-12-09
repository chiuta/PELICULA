# Jurnal de modificări

## 0.1.0-alpha.2 — 2026-12-09

Audit adversarial (vezi AUDIT.md): 25 de corecturi și 7 funcții noi.

- Corecturi de pierdere de date: scriere continuă pe disc și `pelicula recover`, confirmare la ștergere, parolă repetată la criptare, identificatori de cel puțin 3 caractere.
- Securitate: semnale de vizionare doar pentru sesiuni emise de server, frână la ghicirea parolei, plafon de cereri simultane, fișiere de date 0600, dosar temporar privat, refuzul parolei WebDAV prin http, căi absolute către FFmpeg, parolă ascunsă la tastare.
- Confidențialitate: pseudonim în locul adresei IP a vizitatorilor (adresa reală doar la cerere).
- Tăiere exactă la cadru (implicit), tampon de reluare tăiat la durata cerută, sesiuni rămase curățate, a doua înregistrare simultană refuzată.
- Nou: efecte pentru cameră, fișier/imagine/flux drept cameră, cameră rotundă, fotografie cu camera, cameră de rețea MJPEG, cameră virtuală Linux, RTMP către mai multe destinații, rezoluție și cadență pentru cameră.

## 0.1.0-alpha.1 — 2026-12-09

Prima versiune.

- Înregistrare ecran / ecran + cameră / doar cameră / doar audio; tot ecranul, monitor, zonă, fereastră.
- Pauză și reluare, tampon de reluare, transmisie RTMP, durată maximă, numărătoare inversă.
- Capturi de ecran și editor de adnotări (9 unelte).
- Bibliotecă locală cu etichete, colecții, note și căutare.
- Tăiere, GIF, conversie, extragere audio, viteză, transcriere locală opțională.
- Criptare cu parolă (Argon2id + XChaCha20-Poly1305 STREAM).
- Server de partajare cu parolă, expirare, retragere, statistici de vizionare și cod de încorporare.
- Încărcare WebDAV și HTTP personalizat.
- Interfață grafică și linie de comandă în 8 limbi; mod portabil.
- Verificat cap-coadă pe Linux/X11; Windows și macOS netestate pe mașini reale.
