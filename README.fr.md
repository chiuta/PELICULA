# PELICULA

**Enregistrement d'écran, captures d'écran annotées et partage auto-hébergé — en Rust, sans compte, sans cloud et sans suivi.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · Français · [Italiano](README.it.md) · [Español](README.es.md) · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA est une implémentation « clean-room », écrite entièrement de zéro, de la
catégorie d'outils du type « j'enregistre mon écran et j'envoie un lien aussitôt ».
La différence essentielle : le lien pointe vers **votre propre ordinateur ou
serveur**, et non vers le cloud de quelqu'un d'autre.

> Statut : `0.1.0-alpha.11`. Vérifié de bout en bout sous Linux/X11. Les chemins
> de code pour Windows et macOS sont écrits et couverts par des tests unitaires,
> mais **n'ont pas encore été exécutés sur de vraies machines** — voir
> [Limites connues](#limites-connues).

## Fonctionnalités

| Fonctionnalité | Comment PELICULA la réalise |
|---|---|
| Enregistrement en un clic, sans limite de durée | `pelicula record` / le bouton de l'interface graphique ; une durée maximale est facultative |
| Plein écran, un moniteur, une région sélectionnée à la souris, une fenêtre | sélecteur de région sur une capture figée ; `--region`, `--monitor`, `--window` |
| Microphone + audio de l'ordinateur, mixés | choix des sources dans l'interface ou avec `--mic`, `--system` |
| Webcam seule, ou écran + webcam (incrustation) | coin et taille réglables |
| Captures d'écran annotées | flèche, ligne, rectangle, ellipse, surlignage, pixellisation, crayon, texte, étapes numérotées |
| Lien de partage copié dans le presse-papiers | serveur HTTP intégré, jeton aléatoire de 128 bits |
| Accès privé | mot de passe par lien (Argon2id), expiration, révocation |
| Qui a regardé, quand et combien de temps | statistiques locales par lien |
| Code d'intégration | `<iframe>` vers la page du lecteur |
| Étiquettes et collections | bibliothèque locale avec recherche |
| Chiffrement | XChaCha20-Poly1305 par blocs, avec phrase secrète, pour les fichiers de la bibliothèque |
| Dictée / transcription | sous-titres `.vtt` locaux via un exécutable whisper.cpp (facultatif) |
| Windows, macOS, Linux ; 27 langues | ro, en, fr, it, es, pt, de, hu + 19 langues ajoutées dans alpha.5 (voir ci-dessous) |

### Au-delà des fonctions de base

Pause/reprise · tampon de relecture (« enregistrer les N dernières secondes ») ·
diffusion en direct RTMP vers votre propre serveur · export GIF optimisé ·
découpage sans perte · conversion MP4/WebM/MKV · extraction audio · changement
de vitesse · compte à rebours · encodeurs matériels avec repli automatique ·
enregistrement audio seul · envoi vers votre propre WebDAV ou point de terminaison
HTTP personnalisé · contrôle depuis un autre processus (`pelicula stop|pause|resume|toggle|cancel`,
associable à des raccourcis à l'échelle du système) · fichier intermédiaire Matroska
résistant aux plantages · mode portable (dossier `Data/` à côté de l'exécutable).

Nouveautés d'alpha.2 : 16 **effets de caméra** combinables · tout **fichier vidéo,
image ou flux réseau comme caméra** · bulle de caméra ronde · **photos de la
caméra** · **caméra réseau** (MJPEG en direct sur HTTP pour navigateurs et VLC) ·
**caméra virtuelle** Linux via v4l2loopback · diffusion vers **plusieurs
destinations RTMP** à la fois · **récupération après plantage** (`pelicula recover`) ·
découpage à l'image près.

Nouveautés d'alpha.3 : **raccourcis globaux** (Ctrl+Alt+F8/F9/F10) · réduction du
bruit du microphone, **pistes audio séparées**, fichiers comme sources audio ·
floutage de région, filigrane, **sous-titres incrustés**, nettoyage audio, recadrage
d'arrière-plan, assemblage de clips, APNG/WebP · outils de **masquage** opaque et de
projecteur · **codes QR**, liens à nombre de vues limité, vitesse de lecture et page
de lecture localisée · fichiers de sortie privés (0600), garde-fou d'espace disque,
démarrage programmé, caméra sur fond vert.

Nouveautés d'alpha.4 : **HTTPS** intégré pour le partage (`serve --tls`) · **scènes**
(écran, plusieurs caméras, images et texte sur un canevas) · **mise en évidence des
clics et des raccourcis** · capture défilante · **OCR** via tesseract · un **éditeur
de découpage** visuel · un **moteur natif** qui n'a pas besoin de FFmpeg sous Linux
(vidéo seulement) · scripts de packaging AppImage / format PortableApps / DMG · un
chemin Wayland par le portail, non testé, et la capture audio système WASAPI sous
Windows. Tout l'espace de travail passe désormais la vérification de types pour
Windows et macOS, mais n'y a toujours jamais été exécuté.

### Nouveau dans alpha.6 : guides et preuves

Enregistrez une procédure une seule fois. PELICULA en fait un guide pas à pas, un quiz, une démo interactive ou un paquet SCORM, et le tient à jour, le tout sur votre ordinateur.

- **Guides, quiz et démos interactives.** Des étapes tirées de vos clics et touches, étiquetées par le texte à l’écran ; guide HTML, quiz, démo « cliquez au bon endroit », paquet SCORM, historique des versions, contrôles d’accessibilité et audiodescription.
- **La preuve qu’un enregistrement est le vôtre.** Provenance signée, chaîne de blocs scellée, ancre de temps, plusieurs signatures de personnes différentes, une empreinte perceptuelle qui reconnaît une copie réencodée et un manifeste C2PA pour c2patool. PELICULA ne signe pas C2PA elle-même.
- **Guide en direct et accès local pour l’IA.** Le coach lit votre écran réel et indique l’étape où vous en êtes ; un serveur MCP local, en lecture seule, laisse un assistant IA lire vos guides sans qu’ils quittent votre ordinateur.

📖 Documentation: [GUIDES.fr.md](docs/GUIDES.fr.md)

🔒 La version 0.1.0-alpha.8 fait suite à un audit de sécurité adversarial : vérification stricte des signatures pour les cosignatures, nouveau sel de clé à chaque transfert par ticket, limites sur le relais, protection contre la force brute pour les liens partagés, et masquage plus complet des IBAN et des mots de passe.

⬇️ [Télécharger PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nouvelle version :** `pelicula check-update` ou le bouton « Rechercher une nouvelle version » dans Réglages. `api.github.com` (qui voit votre adresse IP) n'est contacté qu'à votre demande, jamais au démarrage ; rien n'est téléchargé ni installé. Sur téléphone, le bouton ouvre seulement la page des versions dans le navigateur.

### Langues (alpha.5)

L'interface, ce README et la page de présentation existent en 27 langues :
ro, en, fr, it, es, pt, de, hu et, ajoutées dans alpha.5, les langues des
minorités nationales de Roumanie — uk, rmy, tr, crh, ru, sr (cyrillique), sk, bg,
hr, el, yi (de droite à gauche), cs, pl, hy, rue, sq, mk — ainsi que l'espéranto (eo)
et le latin (la). L'interface graphique intègre la police DejaVu Sans afin que
l'arménien et le yiddish s'affichent sur tous les systèmes.

## Installation

[FFmpeg](https://ffmpeg.org) doit se trouver dans le `PATH`, à côté de l'exécutable, ou être indiqué dans les Paramètres.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Démarrage rapide

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Raccourcis de l'interface graphique : **F9** démarrer/arrêter, **F10** pause, **F8** capture d'écran.

Les liens sont servis par PELICULA lui-même sur le réseau local (port 7878 par
défaut). Pour un accès depuis Internet, placez devant votre propre proxy inverse
HTTPS ou un tunnel ; les mots de passe des liens transitent en authentification
Basic, donc **utilisez HTTPS en dehors de votre réseau local**.

## Limites connues

- **Windows et macOS n'ont pas été testés sur du vrai matériel.** Leurs commandes de capture sont générées et couvertes par des tests unitaires, et l'intégration continue compile les trois systèmes, mais la première exécution réelle sera la vôtre ; les retours sont les bienvenus.
- **Wayland** : la capture normale utilise X11. Un chemin par le portail système existe (`pelicula record --wayland`, uniquement dans les versions compilées avec `--features wayland`, nécessite GStreamer) mais **n'a jamais été exécuté** ; tant qu'il n'est pas confirmé, utilisez une session Xorg.
- **L'audio de l'ordinateur** fonctionne immédiatement sous Linux ; Windows nécessite « Stereo Mix » ou un câble audio virtuel, macOS un périphérique de bouclage tel que BlackHole.
- **Les vraies webcams, le microphone, l'audio système, la caméra virtuelle et la transcription** n'ont pas pu être éprouvés dans l'environnement de compilation (aucun périphérique). Les effets et l'incrustation ont été vérifiés avec un fichier utilisé comme caméra, RTMP avec un serveur local.
- Les raccourcis globaux de l'interface graphique sont enregistrés auprès du système, mais leur déclenchement n'a pas pu être vérifié dans l'environnement de compilation ; en solution de repli, associez `pelicula toggle` et `pelicula stop` dans les paramètres de votre bureau.
- La liste complète des problèmes connus se trouve dans [AUDIT.md](AUDIT.md) (en roumain).
- Les traductions (interface, README, page de présentation) dans toutes les langues autres que le roumain et l'anglais sont assistées par IA et **n'ont pas été relues par des locuteurs natifs** ; les moins sûres : rmy, crh, yi, rue, eo, la. Les corrections sont les bienvenues.

## Licence et provenance

[Apache-2.0](LICENSE). Voir [CLEANROOM.md](CLEANROOM.md) pour les règles de provenance
et [NOTICE](NOTICE) pour les composants tiers. Les noms de produits d'autres
entreprises sont des marques de leurs propriétaires et ne sont mentionnés qu'à titre de comparaison.
