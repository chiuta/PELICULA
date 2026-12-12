# Guías, pruebas y guiado en directo (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · Español · [Português](GUIDES.pt.md) · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Todo lo que sigue se ejecuta en tu propio ordenador; no se envía nada a ninguna parte. Graba anotando clics y teclas y luego usa los comandos de abajo sobre la grabación (`a1b2` es el identificador de la biblioteca o la ruta del clip).

```bash
pelicula record --clicks --keys --duration 60
```

## Guías

| Comando | Qué hace |
|---|---|
| `guide a1b2` | guía paso a paso (HTML o `--markdown`), etiquetada con el texto de la pantalla; los datos sensibles encontrados se tapan |
| `guide-quiz a1b2` | cuestionario «después del paso X, ¿qué sigue?», puntuación local, sin modelo de lenguaje |
| `guide-hotspot a1b2` | demo interactiva: el lector hace clic en el lugar correcto de la imagen; se cuentan los errores |
| `guide-scorm a1b2` | paquete SCORM 1.2 (ZIP) con la guía y el cuestionario; no probado con un LMS real |
| `guide-track a1b2` + `heatmap f1.json f2.json` | una guía que anota en local hasta dónde llegó el lector; los archivos de progreso se reúnen con `heatmap` |
| `guide-branch a1 a2` | guía con ramas a partir de varias grabaciones del mismo proceso |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | historial de versiones encadenado por hash; una versión antigua modificada se detecta |
| `guide-policy a1b2 rules.txt` | reglas `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; código de salida distinto de cero si se incumplen |
| `guide-access guide.html` | comprueba idioma, título, h1, viewport y texto alternativo; no comprueba el contraste de color |
| `guide --check [--replay] [--raport r.json]` | comprueba la guía en una pantalla X11 activa y escribe un informe |
| `guide-heal old new [--raport r.json]` | sustituye los pasos rotos por los de la nueva grabación |
| `audio-description a1b2` | texto (y voz, si hay un motor local) que dice qué se hace en cada paso |
| `coach a1b2 --display :0` | guía en directo: lee la pantalla y dice en qué paso estás; no mueve el ratón |

### Pronunciación

`--pronuntie archivo.txt` (o `pronuntie.txt` en la carpeta de datos) aplica un diccionario antes de la voz en la narración, el doblaje y la audiodescripción. Una regla por línea, `término = pronunciación`, solo palabras completas:

```text
CNRED = see en ar ee dee
```

## Pruebas

| Comando | Qué demuestra |
|---|---|
| `sign` / `verify` | firma Ed25519 local sobre la huella SHA-256 (no es C2PA) |
| `seal` / `verify-chain` | cadena de bloques firmada; un bloque quitado o movido se ve, con su posición |
| `anchor` / `verify-anchor` | ancla de tiempo RFC 3161 en una autoridad externa (se envían 32 bytes) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | aprobación de varias personas, cada una con su propia clave |
| `fingerprint` + `match-copy original copy` | una huella perceptual que reconoce una copia recodificada o reducida |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | escribe la definición C2PA y ejecuta `c2patool` si está instalado |
| `marker` | congela la pantalla y permite dibujar sobre ella (lápiz, resaltador, formas, marca de verificación, texto, borrador, lupa, zoom; guardar, portapapeles, imprimir) |
| `marker-render in.png note.json out.png` | aplica sobre una imagen las anotaciones de un archivo JSON, sin la interfaz |

**Límites.** La huella no puede decidir en pantallas casi vacías o con poco texto: en las mediciones, dos guías distintas tenían huellas que diferían en 2 bits de 256, por eso esos fotogramas no se cuentan y el comando dice que no puede decidir. Un resultado «copia» es un indicio, no una prueba. `c2pa-manifest` no firma por sí sola y no se ha probado con `c2patool`. La cofirma prueba que las mismas claves firmaron este archivo, no quién está detrás de una clave.

## Acceso para un asistente de IA

```bash
pelicula mcp --dir ~/PELICULA
```

Un servidor MCP local, de solo lectura, por stdin/stdout, con las herramientas `list_guides`, `get_guide` y `check_policy`. El nombre pedido debe ser un archivo `*.ghid*.html` directamente en la carpeta indicada. El texto de los pasos viene de tus archivos y el cliente debe tratarlo como datos, no como instrucciones. Se ha verificado con mensajes JSON-RPC escritos a mano, no con un cliente MCP real.
