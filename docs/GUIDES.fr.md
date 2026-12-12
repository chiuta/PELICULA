# Guides, preuves et guidage en direct (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · Français · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Tout ce qui suit s’exécute sur votre propre ordinateur ; rien n’est envoyé ailleurs. Enregistrez avec les clics et les touches notés, puis utilisez les commandes ci-dessous sur l’enregistrement (`a1b2` est l’identifiant de la bibliothèque ou le chemin du clip).

```bash
pelicula record --clicks --keys --duration 60
```

## Guides

| Commande | Ce qu’elle fait |
|---|---|
| `guide a1b2` | guide pas à pas (HTML ou `--markdown`), légendé avec le texte à l’écran ; les données sensibles détectées sont masquées |
| `guide-quiz a1b2` | quiz « quelle étape suit l’étape X ? », score local, sans modèle de langage |
| `guide-hotspot a1b2` | démo interactive : le lecteur clique sur l’image à l’endroit juste ; les erreurs sont comptées |
| `guide-scorm a1b2` | paquet SCORM 1.2 (ZIP) avec le guide et le quiz ; non essayé avec un vrai LMS |
| `guide-track a1b2` + `heatmap f1.json f2.json` | un guide qui note localement jusqu’où le lecteur est allé ; les fichiers de progression sont réunis par `heatmap` |
| `guide-branch a1 a2` | guide à branches issu de plusieurs enregistrements du même processus |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | historique de versions chaîné par hachage ; une ancienne version modifiée est détectée |
| `guide-policy a1b2 rules.txt` | règles `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B` ; code de sortie non nul en cas de violation |
| `guide-access guide.html` | vérifie la langue, le titre, h1, le viewport et le texte alternatif ; ne vérifie pas le contraste des couleurs |
| `guide --check [--replay] [--raport r.json]` | vérifie le guide sur un écran X11 vivant et écrit un rapport |
| `guide-heal old new [--raport r.json]` | remplace les étapes cassées par celles du nouvel enregistrement |
| `audio-description a1b2` | texte (et voix, si un moteur local existe) disant ce qui se fait à chaque étape |
| `coach a1b2 --display :0` | guide en direct : lit l’écran et dit à quelle étape vous êtes ; ne bouge pas la souris |

### Prononciation

`--pronuntie fichier.txt` (ou `pronuntie.txt` dans le dossier de données) applique un dictionnaire avant la voix, dans la narration, le doublage et l’audiodescription. Une règle par ligne, `terme = prononciation`, mots entiers uniquement :

```text
CNRED = see en ar ee dee
```

## Preuves

| Commande | Ce qu’elle montre |
|---|---|
| `sign` / `verify` | signature Ed25519 locale sur l’empreinte SHA-256 (pas C2PA) |
| `seal` / `verify-chain` | chaîne de blocs signée ; un bloc retiré ou déplacé se voit, avec sa position |
| `anchor` / `verify-anchor` | ancrage temporel RFC 3161 auprès d’une autorité externe (32 octets sont envoyés) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | approbation par plusieurs personnes, chacune avec sa propre clé |
| `fingerprint` + `match-copy original copy` | une empreinte perceptuelle qui reconnaît une copie ré-encodée ou réduite |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | écrit la définition C2PA et lance `c2patool` s’il est installé |
| `marker` | fige l’écran et permet de dessiner dessus (stylo, surligneur, formes, coche, texte, gomme, loupe, zoom ; enregistrer, presse-papiers, imprimer) |
| `marker-render in.png note.json out.png` | applique sur une image les annotations d’un fichier JSON, sans l’interface |

**Limites.** L’empreinte ne peut pas trancher sur des écrans presque vides ou à peu de texte : lors des mesures, deux guides différents avaient des empreintes qui différaient de 2 bits sur 256 ; ces images ne sont donc pas comptées et la commande indique qu’elle ne peut pas décider. Un résultat « copie » est un indice, pas une preuve. `c2pa-manifest` ne signe pas par elle-même et n’a pas été essayée avec `c2patool`. La cosignature prouve que les mêmes clés ont signé ce fichier, pas qui se tient derrière une clé.

## Accès pour un assistant IA

```bash
pelicula mcp --dir ~/PELICULA
```

Un serveur MCP local, en lecture seule, sur stdin/stdout, avec les outils `list_guides`, `get_guide` et `check_policy`. Le nom demandé doit être un fichier `*.ghid*.html` situé directement dans le dossier indiqué. Le texte des étapes vient de vos fichiers et le client doit le traiter comme des données, pas comme des instructions. Il a été vérifié avec des messages JSON-RPC écrits à la main, pas avec un vrai client MCP.
