# Politica de securitate

Versiunile `0.1.0-alpha.*` sunt versiuni de test; nu le expuneți direct în internet.

## Raportarea unei vulnerabilități

Scrieți la **alexio@trom.tf** cu subiectul „PELICULA securitate”. Vă rugăm să
nu deschideți o problemă publică înainte de a primi un răspuns. Descrieți pașii
de reproducere și versiunea.

## Ce trebuie știut

- Serverul de partajare și camera de rețea vorbesc HTTP simplu. Pentru acces din afara rețelei locale puneți în față un proxy invers cu HTTPS.
- Parola unui link călătorește ca autentificare Basic: fără HTTPS poate fi interceptată.
- Camera de rețea nu are autentificare.
- Problemele cunoscute și starea lor sunt în [AUDIT.md](AUDIT.md).
