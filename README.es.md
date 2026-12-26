# PELICULA

**Grabación de pantalla, capturas anotadas y compartición autoalojada, en Rust, sin cuenta, sin nube y sin rastreo.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · Español · [Português](README.pt.md) · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

PELICULA es una implementación «clean-room», escrita desde cero, de la categoría
de herramientas del tipo «graba mi pantalla y envía un enlace al instante». La
diferencia clave: el enlace apunta a **tu propio ordenador o servidor**, no a la
nube de otra persona.

> Estado: `0.1.0-alpha.11`. Verificado de principio a fin en Linux/X11. El código
> de Windows y macOS está escrito y probado con pruebas unitarias, pero **aún no
> se ha ejecutado en máquinas reales**; consulta [Limitaciones conocidas](#limitaciones-conocidas).

## Funciones

| Función | Cómo lo hace PELICULA |
|---|---|
| Grabación con un clic, sin límite de tiempo | `pelicula record` / el botón de la interfaz gráfica; la duración máxima es opcional |
| Pantalla completa, un monitor, una región seleccionada con el ratón, una ventana | selector de región sobre una captura congelada; `--region`, `--monitor`, `--window` |
| Micrófono + audio del ordenador, mezclados | elige las fuentes en la interfaz gráfica o con `--mic`, `--system` |
| Solo webcam, o pantalla + webcam (imagen en imagen) | esquina y tamaño ajustables |
| Capturas de pantalla anotadas | flecha, línea, rectángulo, elipse, resaltado, pixelado, lápiz, texto, pasos numerados |
| Enlace para compartir copiado al portapapeles | servidor HTTP integrado, token aleatorio de 128 bits |
| Acceso privado | contraseña por enlace (Argon2id), caducidad, revocación |
| Quién vio el contenido, cuándo y durante cuánto tiempo | estadísticas locales por enlace |
| Código para incrustar | `<iframe>` hacia la página del reproductor |
| Etiquetas y colecciones | biblioteca local con búsqueda |
| Cifrado | XChaCha20-Poly1305 por bloques, con frase de contraseña, para los archivos de la biblioteca |
| Dictado / transcripción | subtítulos `.vtt` locales mediante un ejecutable de whisper.cpp (opcional) |
| Windows, macOS, Linux; 27 idiomas | ro, en, fr, it, es, pt, de, hu + 19 idiomas añadidos en alpha.5 (véase más abajo) |

### Más allá de lo básico

Pausa/reanudación · búfer de repetición («guardar los últimos N segundos») ·
emisión en directo por RTMP a tu propio servidor · exportación de GIF
optimizada · recorte sin pérdidas · conversión a MP4/WebM/MKV · extracción de
audio · cambio de velocidad · cuenta atrás · codificadores por hardware con
reserva automática · grabación solo de audio · subida a tu propio WebDAV o a un
punto final HTTP personalizado · control desde otro proceso
(`pelicula stop|pause|resume|toggle|cancel`, asignable a atajos de todo el
sistema) · archivo intermedio Matroska resistente a fallos · modo portátil
(carpeta `Data/` junto al ejecutable).

Novedades de alpha.2: 16 **efectos de cámara** combinables · cualquier
**archivo de vídeo, imagen o flujo de red como cámara** · burbuja de cámara
redonda · **fotos con la cámara** · **cámara de red** (MJPEG en directo sobre
HTTP para navegadores y VLC) · **cámara virtual** en Linux mediante
v4l2loopback · emisión a **varios destinos RTMP** a la vez · **recuperación
tras fallos** (`pelicula recover`) · recorte con precisión de fotograma.

Novedades de alpha.3: **atajos globales** (Ctrl+Alt+F8/F9/F10) · reducción de
ruido del micrófono, **pistas de audio separadas**, archivos como fuentes de
audio · desenfoque de región, marca de agua, **subtítulos incrustados en el
vídeo**, limpieza de audio, encuadre del fondo, unión de clips, APNG/WebP ·
herramientas de **ocultación** opaca y de foco · **códigos QR**, enlaces con
límite de visualizaciones, velocidad de reproducción y una página de
visualización localizada · archivos de salida privados (0600), protección
contra disco lleno, inicio programado, cámara con croma verde.

Novedades de alpha.4: **HTTPS** integrado para compartir (`serve --tls`) ·
**escenas** (pantalla, varias cámaras, imágenes y texto sobre un lienzo) ·
**resaltado de clics y atajos** · captura con desplazamiento · **OCR** mediante
tesseract · un **editor de recorte** visual · un **motor nativo** que no
necesita FFmpeg en Linux (solo vídeo) · scripts de empaquetado AppImage / en
formato PortableApps / DMG · una vía por el portal de Wayland sin probar y
captura de audio del sistema con WASAPI en Windows. Todo el espacio de trabajo
ya supera la comprobación de tipos para Windows y macOS, pero aún no se ha
ejecutado allí.

### Novedad en alpha.6: guías y pruebas

Grabe un procedimiento una sola vez. PELICULA lo convierte en guía paso a paso, cuestionario, demostración interactiva o paquete SCORM y lo mantiene al día, todo en su propio ordenador.

- **Guías, cuestionarios y demostraciones interactivas.** Pasos sacados de sus clics y teclas, etiquetados con el texto de la pantalla; guía HTML, cuestionario, demostración «pulse el lugar correcto», paquete SCORM, historial de versiones, comprobaciones de accesibilidad y audiodescripción.
- **La prueba de que una grabación es suya.** Procedencia firmada, cadena de bloques sellada, ancla de tiempo, varias firmas de personas distintas, una huella perceptual que reconoce una copia recodificada y un manifiesto C2PA para c2patool. PELICULA no firma C2PA por sí sola.
- **Guía en directo y acceso local para la IA.** El coach lee su pantalla real y dice en qué paso está; un servidor MCP local, de solo lectura, permite que un asistente de IA lea sus guías sin que salgan de su ordenador.

📖 Documentación: [GUIDES.es.md](docs/GUIDES.es.md)

🔒 La versión 0.1.0-alpha.8 sigue a una auditoría de seguridad adversarial: verificación estricta de firmas en las cofirmas, una sal de clave nueva en cada transferencia con ticket, límites en el relé, protección contra fuerza bruta en los enlaces compartidos y un ocultamiento más completo de los IBAN y las contraseñas.

⬇️ [Descargar PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nueva versión:** `pelicula check-update` o el botón «Buscar una nueva versión» en Ajustes. Contacta con `api.github.com` (que ve tu dirección IP) solo cuando tú lo pides, nunca al arrancar; no descarga ni instala nada. En el teléfono, el botón solo abre la página de versiones en el navegador.

### Idiomas (alpha.5)

La interfaz, este README y la página de presentación existen en 27 idiomas:
ro, en, fr, it, es, pt, de, hu y, añadidos en alpha.5, los idiomas de las
minorías nacionales de Rumanía: uk, rmy, tr, crh, ru, sr (cirílico), sk, bg,
hr, el, yi (de derecha a izquierda), cs, pl, hy, rue, sq, mk, además de
esperanto (eo) y latín (la). La interfaz gráfica incorpora la fuente DejaVu
Sans para que el armenio y el yidis se muestren correctamente en cualquier
sistema.

## Instalación

[FFmpeg](https://ffmpeg.org) debe estar en el `PATH`, junto al ejecutable, o indicarse en Ajustes.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Inicio rápido

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Atajos de la interfaz gráfica: **F9** iniciar/detener, **F10** pausar, **F8** captura de pantalla.

Los enlaces los sirve la propia PELICULA en la red local (puerto 7878 por
defecto). Para el acceso desde internet, coloca delante tu propio proxy inverso
HTTPS o un túnel; las contraseñas de los enlaces viajan como autenticación
Basic, por lo que **usa HTTPS fuera de tu red local**.

## Limitaciones conocidas

- **Windows y macOS no se han probado en hardware real.** Sus comandos de captura se generan y se prueban con pruebas unitarias, y la integración continua compila los tres sistemas, pero la primera ejecución real corre de tu cuenta; los informes son bienvenidos.
- **Wayland**: la captura normal usa X11. Existe una vía a través del portal del sistema (`pelicula record --wayland`, solo en compilaciones con `--features wayland`, requiere GStreamer), pero **nunca se ha ejecutado**; hasta que se confirme, usa una sesión de Xorg.
- El **audio del ordenador** funciona de serie en Linux; Windows necesita «Mezcla estéreo» o un cable de audio virtual, y macOS un dispositivo de bucle como BlackHole.
- **Las webcams reales, el micrófono, el audio del sistema, la cámara virtual y la transcripción** no se pudieron probar en el entorno de compilación (sin dispositivos). Los efectos y la imagen en imagen se verificaron usando un archivo como cámara, y RTMP con un servidor local.
- Los atajos globales de la interfaz gráfica se registran en el sistema, pero no se pudo verificar que se activen en el entorno de compilación; como alternativa, asigna `pelicula toggle` y `pelicula stop` en los ajustes de tu escritorio.
- La lista completa de problemas conocidos está en [AUDIT.md](AUDIT.md) (en rumano).
- Las traducciones (interfaz, README, página de presentación) a todos los idiomas distintos del rumano y del inglés se han hecho con ayuda de IA y **no han sido revisadas por hablantes nativos**; las menos seguras: rmy, crh, yi, rue, eo, la. Se agradecen las correcciones.

## Licencia y procedencia

[Apache-2.0](LICENSE). Consulta [CLEANROOM.md](CLEANROOM.md) para conocer las
reglas de procedencia y [NOTICE](NOTICE) para los componentes de terceros. Los
nombres de productos de otras empresas son marcas comerciales de sus
propietarios y se mencionan únicamente a efectos de comparación.
