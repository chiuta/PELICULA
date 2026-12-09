// SPDX-License-Identifier: Apache-2.0
//! Textele interfeței în cele 8 limbi ale aplicațiilor de pe chiuta.ro.

pub const LANGS: [(&str, &str); 8] =
    [("ro", "Română"), ("en", "English"), ("fr", "Français"), ("it", "Italiano"), ("es", "Español"), ("pt", "Português"), ("de", "Deutsch"), ("hu", "Magyar")];

/// Traduce cheia în limba cerută; cade pe română, apoi pe cheia însăși.
pub fn t(lang: &str, key: &'static str) -> &'static str {
    let col = LANGS.iter().position(|(c, _)| *c == lang).unwrap_or(0);
    match TABLE.iter().find(|(k, _)| *k == key) {
        Some((_, row)) => {
            if row[col].is_empty() {
                row[0]
            } else {
                row[col]
            }
        }
        None => key,
    }
}

// Ordinea coloanelor: ro, en, fr, it, es, pt, de, hu.
#[rustfmt::skip]
pub static TABLE: &[(&str, [&str; 8])] = &[
    ("tab_record", ["Înregistrare", "Record", "Enregistrer", "Registra", "Grabar", "Gravar", "Aufnahme", "Felvétel"]),
    ("tab_capture", ["Captură", "Screenshot", "Capture", "Cattura", "Captura", "Captura", "Screenshot", "Képernyőkép"]),
    ("tab_library", ["Bibliotecă", "Library", "Bibliothèque", "Libreria", "Biblioteca", "Biblioteca", "Bibliothek", "Könyvtár"]),
    ("tab_share", ["Partajare", "Sharing", "Partage", "Condivisione", "Compartir", "Partilha", "Teilen", "Megosztás"]),
    ("tab_settings", ["Setări", "Settings", "Réglages", "Impostazioni", "Ajustes", "Definições", "Einstellungen", "Beállítások"]),
    ("tab_about", ["Despre", "About", "À propos", "Informazioni", "Acerca de", "Acerca", "Über", "Névjegy"]),
    ("mode", ["Ce se înregistrează", "What to record", "Quoi enregistrer", "Cosa registrare", "Qué grabar", "O que gravar", "Was aufnehmen", "Mit rögzítsen"]),
    ("mode_screen", ["Ecran", "Screen", "Écran", "Schermo", "Pantalla", "Ecrã", "Bildschirm", "Képernyő"]),
    ("mode_screen_cam", ["Ecran + cameră", "Screen + camera", "Écran + caméra", "Schermo + webcam", "Pantalla + cámara", "Ecrã + câmara", "Bildschirm + Kamera", "Képernyő + kamera"]),
    ("mode_cam", ["Doar camera", "Camera only", "Caméra seule", "Solo webcam", "Solo cámara", "Só câmara", "Nur Kamera", "Csak kamera"]),
    ("mode_audio", ["Doar sunet", "Audio only", "Audio seul", "Solo audio", "Solo audio", "Só áudio", "Nur Ton", "Csak hang"]),
    ("target", ["Zona capturată", "Capture area", "Zone capturée", "Area di cattura", "Área de captura", "Área de captura", "Aufnahmebereich", "Rögzített terület"]),
    ("full_screen", ["Tot ecranul", "Full screen", "Plein écran", "Schermo intero", "Pantalla completa", "Ecrã inteiro", "Ganzer Bildschirm", "Teljes képernyő"]),
    ("monitor", ["Monitor", "Monitor", "Moniteur", "Monitor", "Monitor", "Monitor", "Monitor", "Monitor"]),
    ("region", ["Zonă aleasă", "Selected region", "Zone choisie", "Area scelta", "Región elegida", "Região escolhida", "Gewählter Bereich", "Kijelölt terület"]),
    ("window", ["Fereastră", "Window", "Fenêtre", "Finestra", "Ventana", "Janela", "Fenster", "Ablak"]),
    ("window_title", ["Titlul ferestrei", "Window title", "Titre de la fenêtre", "Titolo della finestra", "Título de la ventana", "Título da janela", "Fenstertitel", "Ablak címe"]),
    ("pick_region", ["Alege zona…", "Pick region…", "Choisir la zone…", "Scegli l'area…", "Elegir región…", "Escolher região…", "Bereich wählen…", "Terület kijelölése…"]),
    ("drag_hint", ["Trageți cu mouse-ul pentru a alege zona. Esc anulează.", "Drag with the mouse to select the region. Esc cancels.", "Faites glisser pour choisir la zone. Échap annule.", "Trascina per scegliere l'area. Esc annulla.", "Arrastre para elegir la región. Esc cancela.", "Arraste para escolher a região. Esc cancela.", "Ziehen Sie mit der Maus, um den Bereich zu wählen. Esc bricht ab.", "Húzza az egeret a terület kijelöléséhez. Esc: mégse."]),
    ("mic", ["Microfon", "Microphone", "Microphone", "Microfono", "Micrófono", "Microfone", "Mikrofon", "Mikrofon"]),
    ("system_audio", ["Sunetul calculatorului", "Computer audio", "Son de l'ordinateur", "Audio del computer", "Audio del equipo", "Áudio do computador", "Computerton", "A számítógép hangja"]),
    ("off", ["Oprit", "Off", "Désactivé", "Spento", "Apagado", "Desligado", "Aus", "Ki"]),
    ("default_dev", ["Implicit", "Default", "Par défaut", "Predefinito", "Predeterminado", "Predefinido", "Standard", "Alapértelmezett"]),
    ("device", ["Dispozitiv…", "Device…", "Périphérique…", "Dispositivo…", "Dispositivo…", "Dispositivo…", "Gerät…", "Eszköz…"]),
    ("start", ["Pornește înregistrarea", "Start recording", "Démarrer l'enregistrement", "Avvia registrazione", "Iniciar grabación", "Iniciar gravação", "Aufnahme starten", "Felvétel indítása"]),
    ("stop", ["Oprește", "Stop", "Arrêter", "Ferma", "Detener", "Parar", "Stopp", "Leállítás"]),
    ("pause", ["Pauză", "Pause", "Pause", "Pausa", "Pausa", "Pausa", "Pause", "Szünet"]),
    ("resume", ["Continuă", "Resume", "Reprendre", "Riprendi", "Reanudar", "Retomar", "Fortsetzen", "Folytatás"]),
    ("cancel", ["Renunță", "Cancel", "Annuler", "Annulla", "Cancelar", "Cancelar", "Abbrechen", "Mégse"]),
    ("replay_start", ["Pornește tamponul de reluare", "Start replay buffer", "Démarrer le tampon de relecture", "Avvia buffer di replay", "Iniciar búfer de repetición", "Iniciar buffer de repetição", "Wiederholungspuffer starten", "Visszajátszási puffer indítása"]),
    ("replay_save", ["Salvează ultimele secunde", "Save the last seconds", "Enregistrer les dernières secondes", "Salva gli ultimi secondi", "Guardar los últimos segundos", "Guardar os últimos segundos", "Letzte Sekunden speichern", "Utolsó másodpercek mentése"]),
    ("stream", ["Transmite live (RTMP)", "Go live (RTMP)", "Diffuser en direct (RTMP)", "Trasmetti in diretta (RTMP)", "Emitir en directo (RTMP)", "Transmitir em direto (RTMP)", "Live senden (RTMP)", "Élő adás (RTMP)"]),
    ("stream_url", ["Adresa fluxului", "Stream URL", "Adresse du flux", "Indirizzo del flusso", "Dirección del flujo", "Endereço do fluxo", "Stream-Adresse", "Adatfolyam címe"]),
    ("recording", ["Se înregistrează", "Recording", "Enregistrement en cours", "Registrazione in corso", "Grabando", "A gravar", "Aufnahme läuft", "Felvétel folyamatban"]),
    ("paused", ["În pauză", "Paused", "En pause", "In pausa", "En pausa", "Em pausa", "Pausiert", "Szüneteltetve"]),
    ("ready", ["Gata de înregistrare", "Ready to record", "Prêt à enregistrer", "Pronto a registrare", "Listo para grabar", "Pronto para gravar", "Aufnahmebereit", "Felvételre kész"]),
    ("saved", ["Salvat", "Saved", "Enregistré", "Salvato", "Guardado", "Guardado", "Gespeichert", "Mentve"]),
    ("shot_now", ["Capturează acum", "Capture now", "Capturer maintenant", "Cattura ora", "Capturar ahora", "Capturar agora", "Jetzt aufnehmen", "Rögzítés most"]),
    ("shot_delay", ["Capturează peste 3 s", "Capture in 3 s", "Capturer dans 3 s", "Cattura tra 3 s", "Capturar en 3 s", "Capturar em 3 s", "In 3 s aufnehmen", "Rögzítés 3 mp múlva"]),
    ("shot_region", ["Capturează o zonă…", "Capture a region…", "Capturer une zone…", "Cattura un'area…", "Capturar una región…", "Capturar uma região…", "Bereich aufnehmen…", "Terület rögzítése…"]),
    ("t_arrow", ["Săgeată", "Arrow", "Flèche", "Freccia", "Flecha", "Seta", "Pfeil", "Nyíl"]),
    ("t_line", ["Linie", "Line", "Ligne", "Linea", "Línea", "Linha", "Linie", "Vonal"]),
    ("t_rect", ["Dreptunghi", "Rectangle", "Rectangle", "Rettangolo", "Rectángulo", "Retângulo", "Rechteck", "Téglalap"]),
    ("t_ellipse", ["Elipsă", "Ellipse", "Ellipse", "Ellisse", "Elipse", "Elipse", "Ellipse", "Ellipszis"]),
    ("t_highlight", ["Evidențiere", "Highlight", "Surlignage", "Evidenzia", "Resaltar", "Realce", "Markieren", "Kiemelés"]),
    ("t_blur", ["Pixelare", "Pixelate", "Pixeliser", "Pixela", "Pixelar", "Pixelizar", "Verpixeln", "Pixelesítés"]),
    ("t_pen", ["Creion", "Pen", "Crayon", "Matita", "Lápiz", "Lápis", "Stift", "Toll"]),
    ("t_text", ["Text", "Text", "Texte", "Testo", "Texto", "Texto", "Text", "Szöveg"]),
    ("t_step", ["Pas numerotat", "Numbered step", "Étape numérotée", "Passo numerato", "Paso numerado", "Passo numerado", "Nummerierter Schritt", "Számozott lépés"]),
    ("undo", ["Anulează ultima", "Undo", "Annuler la dernière", "Annulla ultima", "Deshacer", "Desfazer", "Rückgängig", "Visszavonás"]),
    ("clear", ["Șterge tot", "Clear all", "Tout effacer", "Cancella tutto", "Borrar todo", "Limpar tudo", "Alles löschen", "Összes törlése"]),
    ("save", ["Salvează", "Save", "Enregistrer", "Salva", "Guardar", "Guardar", "Speichern", "Mentés"]),
    ("copy", ["Copiază", "Copy", "Copier", "Copia", "Copiar", "Copiar", "Kopieren", "Másolás"]),
    ("thickness", ["Grosime", "Thickness", "Épaisseur", "Spessore", "Grosor", "Espessura", "Stärke", "Vastagság"]),
    ("color", ["Culoare", "Colour", "Couleur", "Colore", "Color", "Cor", "Farbe", "Szín"]),
    ("no_image", ["Nicio captură încă. Faceți una cu butoanele de mai sus.", "No screenshot yet. Take one with the buttons above.", "Aucune capture pour l'instant. Utilisez les boutons ci-dessus.", "Ancora nessuna cattura. Usa i pulsanti qui sopra.", "Aún no hay capturas. Use los botones de arriba.", "Ainda sem capturas. Use os botões acima.", "Noch kein Screenshot. Nutzen Sie die Schaltflächen oben.", "Még nincs képernyőkép. Használja a fenti gombokat."]),
    ("search", ["Caută (cuvinte sau #etichetă)", "Search (words or #tag)", "Rechercher (mots ou #étiquette)", "Cerca (parole o #etichetta)", "Buscar (palabras o #etiqueta)", "Procurar (palavras ou #etiqueta)", "Suchen (Wörter oder #Tag)", "Keresés (szavak vagy #címke)"]),
    ("tags", ["Etichete", "Tags", "Étiquettes", "Etichette", "Etiquetas", "Etiquetas", "Tags", "Címkék"]),
    ("collections", ["Colecții", "Collections", "Collections", "Raccolte", "Colecciones", "Coleções", "Sammlungen", "Gyűjtemények"]),
    ("add", ["Adaugă", "Add", "Ajouter", "Aggiungi", "Añadir", "Adicionar", "Hinzufügen", "Hozzáadás"]),
    ("open", ["Deschide", "Open", "Ouvrir", "Apri", "Abrir", "Abrir", "Öffnen", "Megnyitás"]),
    ("folder", ["Arată în dosar", "Show in folder", "Afficher dans le dossier", "Mostra nella cartella", "Mostrar en carpeta", "Mostrar na pasta", "Im Ordner zeigen", "Megjelenítés mappában"]),
    ("share", ["Partajează", "Share", "Partager", "Condividi", "Compartir", "Partilhar", "Teilen", "Megosztás"]),
    ("trim", ["Taie", "Trim", "Couper", "Taglia", "Recortar", "Cortar", "Schneiden", "Vágás"]),
    ("gif", ["Fă GIF", "Make GIF", "Créer un GIF", "Crea GIF", "Crear GIF", "Criar GIF", "GIF erstellen", "GIF készítése"]),
    ("encrypt", ["Criptează", "Encrypt", "Chiffrer", "Cifra", "Cifrar", "Cifrar", "Verschlüsseln", "Titkosítás"]),
    ("decrypt", ["Decriptează", "Decrypt", "Déchiffrer", "Decifra", "Descifrar", "Decifrar", "Entschlüsseln", "Visszafejtés"]),
    ("delete", ["Șterge", "Delete", "Supprimer", "Elimina", "Eliminar", "Eliminar", "Löschen", "Törlés"]),
    ("transcribe", ["Transcrie", "Transcribe", "Transcrire", "Trascrivi", "Transcribir", "Transcrever", "Transkribieren", "Átírás"]),
    ("password", ["Parolă", "Password", "Mot de passe", "Password", "Contraseña", "Palavra-passe", "Passwort", "Jelszó"]),
    ("from_s", ["De la (s)", "From (s)", "De (s)", "Da (s)", "Desde (s)", "De (s)", "Von (s)", "Ettől (mp)"]),
    ("to_s", ["Până la (s)", "To (s)", "À (s)", "A (s)", "Hasta (s)", "Até (s)", "Bis (s)", "Eddig (mp)"]),
    ("empty_library", ["Biblioteca este goală.", "The library is empty.", "La bibliothèque est vide.", "La libreria è vuota.", "La biblioteca está vacía.", "A biblioteca está vazia.", "Die Bibliothek ist leer.", "A könyvtár üres."]),
    ("server_start", ["Pornește serverul de partajare", "Start the sharing server", "Démarrer le serveur de partage", "Avvia il server di condivisione", "Iniciar el servidor de compartición", "Iniciar o servidor de partilha", "Freigabeserver starten", "Megosztószerver indítása"]),
    ("server_stop", ["Oprește serverul", "Stop the server", "Arrêter le serveur", "Ferma il server", "Detener el servidor", "Parar o servidor", "Server stoppen", "Szerver leállítása"]),
    ("server_running", ["Serverul rulează la", "Server running at", "Serveur actif sur", "Server attivo su", "Servidor activo en", "Servidor ativo em", "Server läuft unter", "A szerver itt fut:"]),
    ("server_off", ["Serverul este oprit; linkurile nu sunt accesibile.", "The server is stopped; links are not reachable.", "Le serveur est arrêté ; les liens sont inaccessibles.", "Il server è fermo; i link non sono raggiungibili.", "El servidor está detenido; los enlaces no son accesibles.", "O servidor está parado; as ligações não estão acessíveis.", "Der Server ist gestoppt; Links sind nicht erreichbar.", "A szerver leállt; a hivatkozások nem érhetők el."]),
    ("link_copied", ["Link copiat în clipboard", "Link copied to clipboard", "Lien copié dans le presse-papiers", "Link copiato negli appunti", "Enlace copiado al portapapeles", "Ligação copiada", "Link in die Zwischenablage kopiert", "Hivatkozás a vágólapra másolva"]),
    ("copy_link", ["Copiază linkul", "Copy link", "Copier le lien", "Copia link", "Copiar enlace", "Copiar ligação", "Link kopieren", "Hivatkozás másolása"]),
    ("copy_embed", ["Copiază codul de încorporare", "Copy embed code", "Copier le code d'intégration", "Copia codice di incorporamento", "Copiar código de inserción", "Copiar código de incorporação", "Einbettungscode kopieren", "Beágyazókód másolása"]),
    ("views", ["Vizionări", "Views", "Vues", "Visualizzazioni", "Vistas", "Visualizações", "Aufrufe", "Megtekintések"]),
    ("visitors", ["Vizitatori", "Visitors", "Visiteurs", "Visitatori", "Visitantes", "Visitantes", "Besucher", "Látogatók"]),
    ("watch_time", ["Timp vizionat", "Watch time", "Temps de visionnage", "Tempo di visione", "Tiempo visto", "Tempo visto", "Wiedergabezeit", "Megtekintési idő"]),
    ("revoke", ["Retrage linkul", "Revoke link", "Révoquer le lien", "Revoca link", "Revocar enlace", "Revogar ligação", "Link widerrufen", "Hivatkozás visszavonása"]),
    ("revoked", ["retras/expirat", "revoked/expired", "révoqué/expiré", "revocato/scaduto", "revocado/caducado", "revogado/expirado", "widerrufen/abgelaufen", "visszavonva/lejárt"]),
    ("expires_hours", ["Expiră după (ore, 0 = niciodată)", "Expires after (hours, 0 = never)", "Expire après (heures, 0 = jamais)", "Scade dopo (ore, 0 = mai)", "Caduca tras (horas, 0 = nunca)", "Expira após (horas, 0 = nunca)", "Läuft ab nach (Stunden, 0 = nie)", "Lejár (óra, 0 = soha)"]),
    ("upload_webdav", ["Încarcă pe WebDAV", "Upload to WebDAV", "Envoyer vers WebDAV", "Carica su WebDAV", "Subir a WebDAV", "Enviar para WebDAV", "Auf WebDAV hochladen", "Feltöltés WebDAV-ra"]),
    ("upload_custom", ["Încarcă la adresa proprie", "Upload to custom endpoint", "Envoyer vers l'adresse personnalisée", "Carica su endpoint personalizzato", "Subir a destino propio", "Enviar para destino próprio", "Auf eigenen Endpunkt hochladen", "Feltöltés saját végpontra"]),
    ("no_links", ["Niciun link încă. Partajați un element din Bibliotecă.", "No links yet. Share an item from the Library.", "Aucun lien. Partagez un élément de la bibliothèque.", "Nessun link. Condividi un elemento dalla libreria.", "Sin enlaces. Comparta un elemento de la biblioteca.", "Sem ligações. Partilhe um elemento da biblioteca.", "Noch keine Links. Teilen Sie ein Element aus der Bibliothek.", "Még nincs hivatkozás. Osszon meg egy elemet a könyvtárból."]),
    ("language", ["Limbă", "Language", "Langue", "Lingua", "Idioma", "Idioma", "Sprache", "Nyelv"]),
    ("output_dir", ["Dosar de ieșire", "Output folder", "Dossier de sortie", "Cartella di uscita", "Carpeta de salida", "Pasta de saída", "Ausgabeordner", "Kimeneti mappa"]),
    ("fps", ["Cadre pe secundă", "Frames per second", "Images par seconde", "Fotogrammi al secondo", "Fotogramas por segundo", "Fotogramas por segundo", "Bilder pro Sekunde", "Képkocka/mp"]),
    ("quality", ["Calitate", "Quality", "Qualité", "Qualità", "Calidad", "Qualidade", "Qualität", "Minőség"]),
    ("q_low", ["Mică", "Low", "Basse", "Bassa", "Baja", "Baixa", "Niedrig", "Alacsony"]),
    ("q_medium", ["Medie", "Medium", "Moyenne", "Media", "Media", "Média", "Mittel", "Közepes"]),
    ("q_high", ["Mare", "High", "Haute", "Alta", "Alta", "Alta", "Hoch", "Magas"]),
    ("q_lossless", ["Fără pierderi", "Lossless", "Sans perte", "Senza perdita", "Sin pérdida", "Sem perdas", "Verlustfrei", "Veszteségmentes"]),
    ("container", ["Format", "Format", "Format", "Formato", "Formato", "Formato", "Format", "Formátum"]),
    ("encoder", ["Codificator", "Encoder", "Encodeur", "Codificatore", "Codificador", "Codificador", "Encoder", "Kódoló"]),
    ("cursor", ["Arată cursorul", "Show cursor", "Afficher le curseur", "Mostra il cursore", "Mostrar el cursor", "Mostrar o cursor", "Mauszeiger anzeigen", "Kurzor megjelenítése"]),
    ("countdown", ["Numărătoare inversă (s)", "Countdown (s)", "Compte à rebours (s)", "Conto alla rovescia (s)", "Cuenta atrás (s)", "Contagem decrescente (s)", "Countdown (s)", "Visszaszámlálás (mp)"]),
    ("max_duration", ["Durată maximă (s, 0 = nelimitat)", "Maximum duration (s, 0 = unlimited)", "Durée maximale (s, 0 = illimitée)", "Durata massima (s, 0 = illimitata)", "Duración máxima (s, 0 = ilimitada)", "Duração máxima (s, 0 = ilimitada)", "Maximale Dauer (s, 0 = unbegrenzt)", "Maximális időtartam (mp, 0 = korlátlan)"]),
    ("webcam", ["Cameră web", "Webcam", "Webcam", "Webcam", "Cámara web", "Câmara web", "Webcam", "Webkamera"]),
    ("pip_size", ["Mărimea camerei (%)", "Camera size (%)", "Taille de la caméra (%)", "Dimensione webcam (%)", "Tamaño de cámara (%)", "Tamanho da câmara (%)", "Kameragröße (%)", "Kamera mérete (%)"]),
    ("pip_corner", ["Colțul camerei", "Camera corner", "Coin de la caméra", "Angolo della webcam", "Esquina de la cámara", "Canto da câmara", "Kameraecke", "Kamera sarka"]),
    ("minimize", ["Minimizează fereastra la înregistrare", "Minimise the window while recording", "Réduire la fenêtre pendant l'enregistrement", "Riduci la finestra durante la registrazione", "Minimizar la ventana al grabar", "Minimizar a janela ao gravar", "Fenster bei Aufnahme minimieren", "Ablak kis méretre felvétel közben"]),
    ("auto_copy", ["Copiază automat linkul după partajare", "Copy the link automatically after sharing", "Copier le lien automatiquement après le partage", "Copia automaticamente il link dopo la condivisione", "Copiar el enlace automáticamente al compartir", "Copiar a ligação automaticamente ao partilhar", "Link nach dem Teilen automatisch kopieren", "Hivatkozás automatikus másolása megosztás után"]),
    ("port", ["Port", "Port", "Port", "Porta", "Puerto", "Porta", "Port", "Port"]),
    ("lan", ["Accesibil din rețeaua locală", "Reachable from the local network", "Accessible depuis le réseau local", "Raggiungibile dalla rete locale", "Accesible desde la red local", "Acessível a partir da rede local", "Im lokalen Netz erreichbar", "Elérhető a helyi hálózatról"]),
    ("ffmpeg_path", ["Calea către FFmpeg (gol = automat)", "Path to FFmpeg (empty = automatic)", "Chemin de FFmpeg (vide = automatique)", "Percorso di FFmpeg (vuoto = automatico)", "Ruta de FFmpeg (vacío = automático)", "Caminho do FFmpeg (vazio = automático)", "Pfad zu FFmpeg (leer = automatisch)", "FFmpeg elérési útja (üres = automatikus)"]),
    ("replay_secs", ["Tampon de reluare (s)", "Replay buffer (s)", "Tampon de relecture (s)", "Buffer di replay (s)", "Búfer de repetición (s)", "Buffer de repetição (s)", "Wiederholungspuffer (s)", "Visszajátszási puffer (mp)"]),
    ("save_settings", ["Salvează setările", "Save settings", "Enregistrer les réglages", "Salva impostazioni", "Guardar ajustes", "Guardar definições", "Einstellungen speichern", "Beállítások mentése"]),
    ("no_ffmpeg", ["FFmpeg nu a fost găsit. Instalați-l sau indicați calea în Setări.", "FFmpeg was not found. Install it or set its path in Settings.", "FFmpeg est introuvable. Installez-le ou indiquez son chemin dans les réglages.", "FFmpeg non trovato. Installalo o indica il percorso nelle impostazioni.", "No se encontró FFmpeg. Instálelo o indique su ruta en Ajustes.", "FFmpeg não encontrado. Instale-o ou indique o caminho nas Definições.", "FFmpeg wurde nicht gefunden. Installieren Sie es oder geben Sie den Pfad in den Einstellungen an.", "Az FFmpeg nem található. Telepítse, vagy adja meg az útvonalát a Beállításokban."]),
    ("about_text", ["Înregistrare de ecran, capturi adnotate și partajare auto-găzduită. Liber, fără cont, fără nor, fără urmărire.", "Screen recording, annotated screenshots and self-hosted sharing. Free, no account, no cloud, no tracking.", "Enregistrement d'écran, captures annotées et partage auto-hébergé. Libre, sans compte, sans nuage, sans pistage.", "Registrazione dello schermo, catture annotate e condivisione self-hosted. Libero, senza account, senza cloud, senza tracciamento.", "Grabación de pantalla, capturas anotadas y compartición autoalojada. Libre, sin cuenta, sin nube, sin rastreo.", "Gravação de ecrã, capturas anotadas e partilha auto-alojada. Livre, sem conta, sem nuvem, sem rastreio.", "Bildschirmaufnahme, kommentierte Screenshots und selbst gehostetes Teilen. Frei, ohne Konto, ohne Cloud, ohne Tracking.", "Képernyőfelvétel, jegyzetelt képernyőképek és saját üzemeltetésű megosztás. Szabad, fiók, felhő és követés nélkül."]),
    ("fx_mirror", ["Oglindă", "Mirror", "Miroir", "Specchio", "Espejo", "Espelho", "Spiegeln", "Tükör"]),
    ("fx_flip", ["Răsturnat", "Flip", "Retourné", "Capovolto", "Volteado", "Invertido", "Kopfüber", "Fejjel lefelé"]),
    ("fx_gray", ["Alb-negru", "Greyscale", "Noir et blanc", "Bianco e nero", "Blanco y negro", "Preto e branco", "Schwarzweiß", "Fekete-fehér"]),
    ("fx_sepia", ["Sepia", "Sepia", "Sépia", "Seppia", "Sepia", "Sépia", "Sepia", "Szépia"]),
    ("fx_negative", ["Negativ", "Negative", "Négatif", "Negativo", "Negativo", "Negativo", "Negativ", "Negatív"]),
    ("fx_blur", ["Estompat", "Blur", "Flou", "Sfocato", "Desenfoque", "Desfoque", "Weichzeichnen", "Elmosás"]),
    ("fx_pixel", ["Pixelat", "Pixelated", "Pixelisé", "Pixelato", "Pixelado", "Pixelizado", "Verpixelt", "Pixeles"]),
    ("fx_edges", ["Contururi", "Edges", "Contours", "Contorni", "Contornos", "Contornos", "Kanten", "Élek"]),
    ("fx_vignette", ["Vinietă", "Vignette", "Vignette", "Vignetta", "Viñeta", "Vinheta", "Vignette", "Vignetta"]),
    ("fx_sharpen", ["Accentuat", "Sharpen", "Accentué", "Nitido", "Enfocado", "Nitidez", "Schärfen", "Élesítés"]),
    ("fx_warm", ["Cald", "Warm", "Chaud", "Caldo", "Cálido", "Quente", "Warm", "Meleg"]),
    ("fx_cool", ["Rece", "Cool", "Froid", "Freddo", "Frío", "Frio", "Kühl", "Hideg"]),
    ("fx_vivid", ["Viu", "Vivid", "Vif", "Vivido", "Vivo", "Vivo", "Kräftig", "Élénk"]),
    ("fx_poster", ["Afiș", "Poster", "Affiche", "Poster", "Póster", "Póster", "Poster", "Plakát"]),
    ("fx_oldfilm", ["Film vechi", "Old film", "Vieux film", "Vecchia pellicola", "Película antigua", "Filme antigo", "Alter Film", "Régi film"]),
    ("fx_glitch", ["Defect digital", "Glitch", "Glitch", "Glitch", "Glitch", "Glitch", "Glitch", "Képhiba"]),
    ("fx_greenscreen", ["Ecran verde", "Green screen", "Fond vert", "Schermo verde", "Pantalla verde", "Ecrã verde", "Greenscreen", "Zöld háttér"]),
    ("effects", ["Efecte pentru cameră", "Camera effects", "Effets de caméra", "Effetti webcam", "Efectos de cámara", "Efeitos da câmara", "Kameraeffekte", "Kameraeffektek"]),
    ("cam_photo", ["Fotografie cu camera", "Camera photo", "Photo avec la caméra", "Foto dalla webcam", "Foto con la cámara", "Foto com a câmara", "Kamerafoto", "Fénykép a kamerával"]),
    ("cam_source_hint", ["dispozitiv, fișier video/imagine sau adresă de flux", "device, video/image file or stream URL", "périphérique, fichier vidéo/image ou adresse de flux", "dispositivo, file video/immagine o indirizzo di flusso", "dispositivo, archivo de vídeo/imagen o dirección de flujo", "dispositivo, ficheiro de vídeo/imagem ou endereço de fluxo", "Gerät, Video-/Bilddatei oder Stream-Adresse", "eszköz, videó-/képfájl vagy adatfolyam címe"]),
    ("cam_size", ["Rezoluția camerei (ex. 1280x720)", "Camera resolution (e.g. 1280x720)", "Résolution de la caméra (ex. 1280x720)", "Risoluzione webcam (es. 1280x720)", "Resolución de cámara (p. ej. 1280x720)", "Resolução da câmara (ex. 1280x720)", "Kameraauflösung (z. B. 1280x720)", "Kamera felbontása (pl. 1280x720)"]),
    ("pip_circle", ["Cameră rotundă", "Round camera", "Caméra ronde", "Webcam rotonda", "Cámara redonda", "Câmara redonda", "Runde Kamera", "Kerek kamera"]),
    ("virtual_cam", ["Cameră virtuală", "Virtual camera", "Caméra virtuelle", "Webcam virtuale", "Cámara virtual", "Câmara virtual", "Virtuelle Kamera", "Virtuális kamera"]),
    ("net_cam", ["Cameră de rețea", "Network camera", "Caméra réseau", "Webcam di rete", "Cámara de red", "Câmara de rede", "Netzwerkkamera", "Hálózati kamera"]),
    ("live", ["În direct", "Live", "En direct", "In diretta", "En directo", "Em direto", "Live", "Élő"]),
    ("log_ips", ["Păstrează adresele IP ale vizitatorilor (altfel doar un pseudonim)", "Keep visitors' IP addresses (otherwise only a pseudonym)", "Conserver les adresses IP des visiteurs (sinon un pseudonyme)", "Conserva gli indirizzi IP dei visitatori (altrimenti solo uno pseudonimo)", "Guardar las direcciones IP de los visitantes (si no, solo un seudónimo)", "Guardar os endereços IP dos visitantes (senão, só um pseudónimo)", "IP-Adressen der Besucher speichern (sonst nur ein Pseudonym)", "A látogatók IP-címének megőrzése (különben csak álnév)"]),
    ("confirm_delete", ["Sigur ștergeți fișierul? Apăsați din nou.", "Really delete the file? Press again.", "Supprimer vraiment le fichier ? Appuyez de nouveau.", "Eliminare davvero il file? Premi di nuovo.", "¿Eliminar el archivo? Pulse de nuevo.", "Eliminar mesmo o ficheiro? Prima novamente.", "Datei wirklich löschen? Erneut drücken.", "Biztosan törli a fájlt? Nyomja meg újra."]),
    ("password_again", ["Parola, din nou", "Password again", "Mot de passe à nouveau", "Password di nuovo", "Contraseña otra vez", "Palavra-passe novamente", "Passwort wiederholen", "Jelszó újra"]),
    ("password_mismatch", ["Parolele nu coincid.", "The passwords do not match.", "Les mots de passe ne correspondent pas.", "Le password non coincidono.", "Las contraseñas no coinciden.", "As palavras-passe não coincidem.", "Die Passwörter stimmen nicht überein.", "A jelszavak nem egyeznek."]),
    ("precise", ["exact (recodifică)", "exact (re-encodes)", "exact (réencode)", "esatto (ricodifica)", "exacto (recodifica)", "exato (recodifica)", "genau (kodiert neu)", "pontos (újrakódol)"]),
    ("recover", ["Recuperează înregistrări întrerupte", "Recover interrupted recordings", "Récupérer les enregistrements interrompus", "Recupera registrazioni interrotte", "Recuperar grabaciones interrumpidas", "Recuperar gravações interrompidas", "Unterbrochene Aufnahmen wiederherstellen", "Megszakadt felvételek helyreállítása"]),
    ("download", ["Descarcă", "Download", "Télécharger", "Scarica", "Descargar", "Descarregar", "Herunterladen", "Letöltés"]),
    ("speed", ["Viteză", "Speed", "Vitesse", "Velocità", "Velocidad", "Velocidade", "Tempo", "Sebesség"]),
    ("shared_with", ["partajat cu", "shared with", "partagé avec", "condiviso con", "compartido con", "partilhado com", "geteilt mit", "megosztva ezzel:"]),
    ("t_redact", ["Acoperire", "Redact", "Caviarder", "Oscura", "Tachar", "Ocultar", "Schwärzen", "Kitakarás"]),
    ("t_spotlight", ["Reflector", "Spotlight", "Projecteur", "Riflettore", "Foco", "Foco", "Spotlight", "Reflektor"]),
    ("redo", ["Refă", "Redo", "Rétablir", "Ripeti", "Rehacer", "Refazer", "Wiederholen", "Újra"]),
    ("beautify", ["Încadrează", "Frame", "Encadrer", "Incornicia", "Enmarcar", "Emoldurar", "Rahmen", "Keretezés"]),
    ("qr", ["Cod QR", "QR code", "Code QR", "Codice QR", "Código QR", "Código QR", "QR-Code", "QR-kód"]),
    ("auto_share", ["Partajează automat după înregistrare", "Share automatically after recording", "Partager automatiquement après l'enregistrement", "Condividi automaticamente dopo la registrazione", "Compartir automáticamente tras grabar", "Partilhar automaticamente após gravar", "Nach der Aufnahme automatisch teilen", "Automatikus megosztás felvétel után"]),
    ("mic_denoise", ["Reduce zgomotul microfonului", "Reduce microphone noise", "Réduire le bruit du micro", "Riduci il rumore del microfono", "Reducir el ruido del micrófono", "Reduzir o ruído do microfone", "Mikrofonrauschen mindern", "Mikrofonzaj csökkentése"]),
    ("separate_audio", ["Microfon și sunet pe piste separate", "Microphone and audio on separate tracks", "Micro et son sur des pistes séparées", "Microfono e audio su tracce separate", "Micrófono y audio en pistas separadas", "Microfone e áudio em faixas separadas", "Mikrofon und Ton auf getrennten Spuren", "Mikrofon és hang külön sávon"]),
    ("follow_mouse", ["Zona urmărește cursorul", "Region follows the cursor", "La zone suit le curseur", "L'area segue il cursore", "La región sigue al cursor", "A região segue o cursor", "Bereich folgt dem Mauszeiger", "A terület követi a kurzort"]),
    ("show_region", ["Arată chenarul zonei", "Show the region border", "Afficher le cadre de la zone", "Mostra il bordo dell'area", "Mostrar el borde de la región", "Mostrar a moldura da região", "Bereichsrahmen anzeigen", "Terület keretének megjelenítése"]),
    ("max_size", ["Mărime maximă (MiB, 0 = nelimitat)", "Maximum size (MiB, 0 = unlimited)", "Taille maximale (Mio, 0 = illimitée)", "Dimensione massima (MiB, 0 = illimitata)", "Tamaño máximo (MiB, 0 = ilimitado)", "Tamanho máximo (MiB, 0 = ilimitado)", "Maximale Größe (MiB, 0 = unbegrenzt)", "Maximális méret (MiB, 0 = korlátlan)"]),
    ("hotkeys_global", ["Scurtături globale (Ctrl+Alt+F8/F9/F10)", "Global shortcuts (Ctrl+Alt+F8/F9/F10)", "Raccourcis globaux (Ctrl+Alt+F8/F9/F10)", "Scorciatoie globali (Ctrl+Alt+F8/F9/F10)", "Atajos globales (Ctrl+Alt+F8/F9/F10)", "Atalhos globais (Ctrl+Alt+F8/F9/F10)", "Globale Tastenkürzel (Strg+Alt+F8/F9/F10)", "Globális gyorsbillentyűk (Ctrl+Alt+F8/F9/F10)"]),
    ("blur_region", ["Estompează zona (X,Y,LxH)", "Blur region (X,Y,WxH)", "Flouter la zone (X,Y,LxH)", "Sfoca area (X,Y,LxA)", "Desenfocar región (X,Y,AnxAl)", "Desfocar região (X,Y,LxA)", "Bereich weichzeichnen (X,Y,BxH)", "Terület elmosása (X,Y,SzxM)"]),
    ("audio_fix", ["Curăță sunetul", "Clean up audio", "Nettoyer le son", "Pulisci l'audio", "Limpiar el audio", "Limpar o áudio", "Ton bereinigen", "Hang tisztítása"]),
    ("burn_subs", ["Arde subtitrările", "Burn in subtitles", "Incruster les sous-titres", "Imprimi i sottotitoli", "Incrustar subtítulos", "Embutir legendas", "Untertitel einbrennen", "Felirat beégetése"]),
    ("frame_video", ["Încadrează pe fundal", "Frame on a background", "Encadrer sur un fond", "Incornicia su sfondo", "Enmarcar sobre fondo", "Emoldurar sobre fundo", "Auf Hintergrund rahmen", "Keretezés háttérre"]),
    ("max_views", ["Vizionări maxime (0 = nelimitat)", "Maximum views (0 = unlimited)", "Vues maximales (0 = illimité)", "Visualizzazioni massime (0 = illimitate)", "Vistas máximas (0 = ilimitadas)", "Visualizações máximas (0 = ilimitadas)", "Maximale Aufrufe (0 = unbegrenzt)", "Maximális megtekintés (0 = korlátlan)"]),
    ("no_download", ["Fără buton de descărcare", "No download button", "Sans bouton de téléchargement", "Senza pulsante di download", "Sin botón de descarga", "Sem botão de descarga", "Ohne Download-Schaltfläche", "Letöltés gomb nélkül"]),
    ("low_disk", ["Disc aproape plin: înregistrarea a fost oprită și salvată.", "Disk almost full: the recording was stopped and saved.", "Disque presque plein : l'enregistrement a été arrêté et sauvegardé.", "Disco quasi pieno: la registrazione è stata fermata e salvata.", "Disco casi lleno: la grabación se detuvo y se guardó.", "Disco quase cheio: a gravação foi parada e guardada.", "Datenträger fast voll: Aufnahme gestoppt und gespeichert.", "A lemez majdnem megtelt: a felvétel leállt és mentésre került."]),
    ("https", ["HTTPS cu certificat propriu (browserul cere o confirmare)", "HTTPS with a self-signed certificate (the browser asks for confirmation)", "HTTPS avec certificat auto-signé (le navigateur demande confirmation)", "HTTPS con certificato autofirmato (il browser chiede conferma)", "HTTPS con certificado autofirmado (el navegador pide confirmación)", "HTTPS com certificado autoassinado (o navegador pede confirmação)", "HTTPS mit selbstsigniertem Zertifikat (der Browser fragt nach)", "HTTPS saját aláírású tanúsítvánnyal (a böngésző megerősítést kér)"]),
    ("fingerprint", ["Amprenta certificatului", "Certificate fingerprint", "Empreinte du certificat", "Impronta del certificato", "Huella del certificado", "Impressão digital do certificado", "Zertifikat-Fingerabdruck", "Tanúsítvány ujjlenyomata"]),
    ("ocr", ["Citește textul (OCR)", "Read text (OCR)", "Lire le texte (OCR)", "Leggi il testo (OCR)", "Leer el texto (OCR)", "Ler o texto (OCR)", "Text lesen (OCR)", "Szöveg felismerése (OCR)"]),
    ("ocr_copied", ["Text copiat în clipboard", "Text copied to the clipboard", "Texte copié dans le presse-papiers", "Testo copiato negli appunti", "Texto copiado al portapapeles", "Texto copiado", "Text in die Zwischenablage kopiert", "Szöveg a vágólapra másolva"]),
    ("highlight_clicks", ["Evidențiază clicurile", "Highlight clicks", "Mettre en évidence les clics", "Evidenzia i clic", "Resaltar los clics", "Realçar os cliques", "Klicks hervorheben", "Kattintások kiemelése"]),
    ("highlight_keys", ["Arată scurtăturile apăsate", "Show pressed shortcuts", "Afficher les raccourcis pressés", "Mostra le scorciatoie premute", "Mostrar los atajos pulsados", "Mostrar os atalhos premidos", "Gedrückte Tastenkürzel anzeigen", "Lenyomott gyorsbillentyűk megjelenítése"]),
    ("shortcuts", ["Scurtături: F9 pornește/oprește · F10 pauză · F8 captură", "Shortcuts: F9 start/stop · F10 pause · F8 screenshot", "Raccourcis : F9 démarrer/arrêter · F10 pause · F8 capture", "Scorciatoie: F9 avvia/ferma · F10 pausa · F8 cattura", "Atajos: F9 iniciar/detener · F10 pausa · F8 captura", "Atalhos: F9 iniciar/parar · F10 pausa · F8 captura", "Tastenkürzel: F9 Start/Stopp · F10 Pause · F8 Screenshot", "Gyorsbillentyűk: F9 indítás/leállítás · F10 szünet · F8 képernyőkép"]),
    ("trim_visual", ["Tăiere vizuală", "Visual trim", "Découpe visuelle", "Taglio visivo", "Recorte visual", "Corte visual", "Visueller Schnitt", "Vizuális vágás"]),
    ("trim_selected", ["Durată selectată", "Selected duration", "Durée sélectionnée", "Durata selezionata", "Duración seleccionada", "Duração selecionada", "Gewählte Dauer", "Kijelölt időtartam"]),
    ("trim_exact", ["Taie exact (recodifică)", "Cut exactly (re-encodes)", "Couper exactement (réencode)", "Taglia esattamente (ricodifica)", "Cortar con exactitud (recodifica)", "Cortar com exatidão (recodifica)", "Genau schneiden (kodiert neu)", "Pontos vágás (újrakódol)"]),
    ("trim_quick", ["Taie rapid (fără recodificare)", "Cut fast (no re-encoding)", "Couper vite (sans réencodage)", "Taglia veloce (senza ricodifica)", "Cortar rápido (sin recodificar)", "Cortar rápido (sem recodificar)", "Schnell schneiden (ohne Neukodierung)", "Gyors vágás (újrakódolás nélkül)"]),
    ("trim_close", ["Închide", "Close", "Fermer", "Chiudi", "Cerrar", "Fechar", "Schließen", "Bezárás"]),
    ("trim_loading", ["se încarcă cadrele…", "loading frames…", "chargement des images…", "caricamento dei fotogrammi…", "cargando fotogramas…", "a carregar fotogramas…", "Bilder werden geladen…", "képkockák betöltése…"]),
    ("trim_no_duration", ["Nu pot afla durata clipului.", "Cannot determine the clip duration.", "Impossible de déterminer la durée du clip.", "Impossibile determinare la durata della clip.", "No se puede determinar la duración del clip.", "Não é possível determinar a duração do clipe.", "Die Dauer des Clips lässt sich nicht ermitteln.", "A klip hossza nem állapítható meg."]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_translated_in_all_languages_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for (key, row) in TABLE {
            assert!(seen.insert(*key), "cheie dublată: {key}");
            for (i, s) in row.iter().enumerate() {
                assert!(!s.trim().is_empty(), "{key} lipsește în {}", LANGS[i].0);
            }
        }
    }

    #[test]
    fn lookup_and_fallbacks() {
        assert_eq!(t("hu", "pause"), "Szünet");
        assert_eq!(t("xx", "pause"), "Pauză");
        assert_eq!(t("en", "cheie_inexistenta"), "cheie_inexistenta");
    }
}
