// SPDX-License-Identifier: Apache-2.0
//! Compoziție liberă: o scenă alcătuită din mai multe surse (ecran, camere,
//! imagini, text) așezate pe o pânză și înregistrată sau transmisă ca orice
//! altă sesiune.
//!
//! Reguli de siguranță: în graficul de filtre ajung numai numere validate,
//! culori validate și filtre din catalogul de efecte. Textul nu trece niciodată
//! prin FFmpeg: este desenat de rasterizorul propriu într-un PNG temporar și
//! tratat apoi ca o imagine. Căile de fișiere apar doar ca argumente `-i`.

use crate::annotate::{self, Shape};
use crate::ffmpeg::{self, CamSource, GrabOpts, Rect, Target};
use crate::tr;
use crate::Os;
use anyhow::{bail, Context, Result};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Numărul maxim de straturi dintr-o scenă.
pub const MAX_LAYERS: usize = 12;
/// Eticheta ieșirii video a scenei în graficul de filtre.
pub const OUT_LABEL: &str = "[scn]";
/// Prefixul fișierelor PNG temporare în care se desenează textul.
const TMP_PREFIX: &str = "scena-";
const MAX_DIM: u32 = 8192;
const MAX_POS: i32 = 16384;

fn one() -> f32 {
    1.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

fn default_text_size() -> f32 {
    32.0
}

fn white() -> String {
    "ffffff".into()
}

fn black() -> String {
    "000000".into()
}

/// Pânza pe care se așază straturile.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// Culoarea fundalului, „RRGGBB”.
    #[serde(default = "black")]
    pub background: String,
}

/// Felul unui strat.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LayerKind {
    /// Tot desktopul sau o zonă a lui.
    Screen {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<Rect>,
    },
    /// O cameră: dispozitiv, fișier video/imagine sau adresă de flux.
    Camera {
        #[serde(default)]
        source: String,
        /// Rezoluția cerută dispozitivului, de forma 1280x720 (gol = implicită).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        cam_size: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        cam_fps: u32,
        /// Chei din catalogul de efecte (`pelicula effects`).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        effects: Vec<String>,
        /// Decupată ca un cerc („bulă”) cu diametrul `w`.
        #[serde(default, skip_serializing_if = "is_false")]
        circle: bool,
    },
    /// O imagine (png, jpg, jpeg, webp, bmp).
    Image {
        path: PathBuf,
        /// Fișier temporar creat de `resolve` (text desenat); se șterge la final.
        #[serde(skip)]
        temp: bool,
    },
    /// Text desenat de rasterizorul propriu, cu fontul sistemului.
    Text {
        text: String,
        #[serde(default = "default_text_size")]
        size: f32,
        #[serde(default = "white")]
        color: String,
        /// Culoarea casetei din spatele textului; fără ea, fundalul este transparent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        background: Option<String>,
        #[serde(default, skip_serializing_if = "is_zero")]
        padding: u32,
    },
}

/// Un strat: poziția colțului stânga-sus pe pânză, dimensiunea și felul.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Layer {
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    /// Lățimea pe pânză. Obligatorie pentru ecran și cameră; la imagine și
    /// text poate lipsi (se păstrează dimensiunea naturală).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<u32>,
    /// Înălțimea; când lipsește se păstrează proporțiile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<u32>,
    /// Opacitatea, între 0 și 1.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f32,
    #[serde(flatten)]
    pub kind: LayerKind,
}

/// O scenă: pânza și straturile în ordinea suprapunerii (primul = cel mai de jos).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Scene {
    pub canvas: Canvas,
    pub layers: Vec<Layer>,
}

/// Partea de comandă FFmpeg produsă de o scenă.
#[derive(Debug, Clone, PartialEq)]
pub struct Graph {
    /// Argumentele de intrare, în ordinea straturilor.
    pub inputs: Vec<String>,
    /// Câte intrări (`-i`) ocupă scena.
    pub input_count: usize,
    /// Filtrele; ultimul scrie în [`OUT_LABEL`].
    pub filters: Vec<String>,
}

/// Validează o culoare „RRGGBB” (acceptă și un „#” în față).
pub fn parse_color(text: &str) -> Result<[u8; 3]> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("{}", tr!("culoare invalidă „{}”; forma este RRGGBB, de exemplu 1e293b", text));
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
    Ok([byte(0), byte(2), byte(4)])
}

fn abs_string(path: &Path) -> String {
    crate::config::absolute(path).to_string_lossy().into_owned()
}

/// Desenează un text într-o imagine strânsă pe conturul lui, plus marginea cerută.
/// Cu `background` caseta este opacă; fără, fundalul rămâne transparent.
pub fn render_text(text: &str, size: f32, color: [u8; 3], background: Option<[u8; 3]>, padding: u32) -> Result<RgbaImage> {
    let size = size.max(6.0);
    let lines = text.lines().count().max(1) as f32;
    let widest = text.lines().map(|l| annotate::text_width(l, size)).fold(0.0f32, f32::max);
    if widest <= 0.0 {
        bail!("{}", tr!("textul nu poate fi desenat: nu am găsit niciun font de sistem"));
    }
    let (cw, ch) = ((widest + size).ceil() as u32, (lines * size * 1.8 + size).ceil() as u32);
    if cw > MAX_DIM || ch > MAX_DIM {
        bail!("{}", tr!("textul este prea mare pentru a fi desenat (cel mult {} pixeli)", MAX_DIM));
    }
    // Pânză transparentă având deja culoarea textului: după desenare, canalul
    // alfa este exact acoperirea fiecărui pixel, fără margini întunecate.
    let base = RgbaImage::from_pixel(cw, ch, Rgba([color[0], color[1], color[2], 0]));
    let shape = Shape::Text { at: [size * 0.5, size * 0.25], text: text.to_string(), size, color: [color[0], color[1], color[2], 255] };
    let drawn = annotate::render(&base, &[shape]);
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for (x, y, p) in drawn.enumerate_pixels() {
        if p.0[3] > 0 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x0 > x1 || y0 > y1 {
        bail!("{}", tr!("textul nu conține nimic de desenat"));
    }
    let pad = padding.min(400);
    let fill = match background {
        Some(b) => Rgba([b[0], b[1], b[2], 255]),
        None => Rgba([color[0], color[1], color[2], 0]),
    };
    let mut out = RgbaImage::from_pixel(x1 - x0 + 1 + 2 * pad, y1 - y0 + 1 + 2 * pad, fill);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let a = drawn.get_pixel(x, y).0[3];
            if a == 0 {
                continue;
            }
            let px = match background {
                Some(b) => {
                    let k = a as f32 / 255.0;
                    let mix = |bg: u8, fg: u8| (bg as f32 * (1.0 - k) + fg as f32 * k).round() as u8;
                    Rgba([mix(b[0], color[0]), mix(b[1], color[1]), mix(b[2], color[2]), 255])
                }
                None => Rgba([color[0], color[1], color[2], a]),
            };
            out.put_pixel(x - x0 + pad, y - y0 + pad, px);
        }
    }
    Ok(out)
}

impl Layer {
    fn new(x: i32, y: i32, w: Option<u32>, kind: LayerKind) -> Layer {
        Layer { x, y, w, h: None, opacity: 1.0, kind }
    }
}

impl Scene {
    /// Citește o scenă dintr-un text JSON.
    pub fn from_json(text: &str) -> Result<Scene> {
        serde_json::from_str(text).context(tr!("fișierul scenei nu este un JSON valid pentru o scenă"))
    }

    /// O scenă de pornire, bună de editat (vezi `pelicula scene-example`).
    pub fn example() -> Scene {
        Scene {
            canvas: Canvas { width: 1280, height: 720, background: "101820".into() },
            layers: vec![
                Layer::new(0, 0, Some(1280), LayerKind::Screen { region: None }),
                Layer::new(
                    1016,
                    456,
                    Some(240),
                    LayerKind::Camera { source: String::new(), cam_size: String::new(), cam_fps: 0, effects: vec!["mirror".into()], circle: true },
                ),
                Layer { opacity: 0.8, ..Layer::new(24, 24, Some(160), LayerKind::Image { path: PathBuf::from("sigla.png"), temp: false }) },
                Layer::new(
                    24,
                    640,
                    None,
                    LayerKind::Text {
                        text: "Lecția 1 — Înregistrarea".into(),
                        size: 36.0,
                        color: "ffffff".into(),
                        background: Some("1e293b".into()),
                        padding: 12,
                    },
                ),
            ],
        }
    }

    /// Adevărat dacă scena capturează ecranul.
    pub fn has_screen(&self) -> bool {
        self.layers.iter().any(|l| matches!(l.kind, LayerKind::Screen { .. }))
    }

    /// Verifică tot ce nu depinde de platformă: dimensiuni, culori, efecte,
    /// numărul de straturi și existența fișierelor.
    pub fn validate(&self) -> Result<()> {
        let c = &self.canvas;
        if !(16..=MAX_DIM).contains(&c.width) || !(16..=MAX_DIM).contains(&c.height) {
            bail!("{}", tr!("dimensiunile pânzei trebuie să fie între 16 și {} pixeli", MAX_DIM));
        }
        if c.width % 2 == 1 || c.height % 2 == 1 {
            bail!("{}", tr!("dimensiunile pânzei trebuie să fie numere pare"));
        }
        parse_color(&c.background)?;
        if self.layers.is_empty() {
            bail!("{}", tr!("scena nu are niciun strat"));
        }
        if self.layers.len() > MAX_LAYERS {
            bail!("{}", tr!("scena are prea multe straturi ({}; cel mult {})", self.layers.len(), MAX_LAYERS));
        }
        for (i, l) in self.layers.iter().enumerate() {
            let n = i + 1;
            if l.w == Some(0) || l.h == Some(0) {
                bail!("{}", tr!("stratul {}: lățimea și înălțimea trebuie să fie mai mari decât zero", n));
            }
            if l.w.unwrap_or(1) > MAX_DIM || l.h.unwrap_or(1) > MAX_DIM {
                bail!("{}", tr!("stratul {}: dimensiunea depășește {} pixeli", n, MAX_DIM));
            }
            if l.h.is_some() && l.w.is_none() {
                bail!("{}", tr!("stratul {}: înălțimea se poate da doar împreună cu lățimea", n));
            }
            if l.x.abs() > MAX_POS || l.y.abs() > MAX_POS {
                bail!("{}", tr!("stratul {}: poziția este în afara limitelor (±{})", n, MAX_POS));
            }
            if !(l.opacity.is_finite() && (0.0..=1.0).contains(&l.opacity)) {
                bail!("{}", tr!("stratul {}: opacitatea trebuie să fie între 0 și 1", n));
            }
            match &l.kind {
                LayerKind::Screen { region } => {
                    if l.w.is_none() {
                        bail!("{}", tr!("stratul {}: un strat de ecran are nevoie de lățime (w)", n));
                    }
                    if let Some(r) = region {
                        if r.w < 2 || r.h < 2 {
                            bail!("{}", tr!("stratul {}: zona de ecran este prea mică", n));
                        }
                    }
                }
                LayerKind::Camera { source, cam_size, effects, .. } => {
                    if l.w.is_none() {
                        bail!("{}", tr!("stratul {}: un strat de cameră are nevoie de lățime (w)", n));
                    }
                    crate::effects::chain(effects).with_context(|| tr!("stratul {}", n))?;
                    if !cam_size.is_empty() && !ffmpeg::valid_size(cam_size) {
                        bail!("{}", tr!("stratul {}: rezoluția camerei trebuie să fie de forma 1280x720", n));
                    }
                    if matches!(ffmpeg::cam_source_kind(source), CamSource::Image | CamSource::Video) && !crate::config::absolute(Path::new(source)).is_file() {
                        bail!("{}", tr!("stratul {}: fișierul „{}” nu există", n, source));
                    }
                }
                LayerKind::Image { path, .. } => {
                    if ffmpeg::cam_source_kind(&path.to_string_lossy()) != CamSource::Image {
                        bail!("{}", tr!("stratul {}: imaginea trebuie să fie png, jpg, jpeg, webp sau bmp", n));
                    }
                    if !crate::config::absolute(path).is_file() {
                        bail!("{}", tr!("stratul {}: fișierul „{}” nu există", n, path.display()));
                    }
                }
                LayerKind::Text { text, size, color, background, padding } => {
                    if text.trim().is_empty() {
                        bail!("{}", tr!("stratul {}: textul este gol", n));
                    }
                    if text.chars().count() > 2000 {
                        bail!("{}", tr!("stratul {}: textul este prea lung (cel mult 2000 de caractere)", n));
                    }
                    if !(size.is_finite() && (6.0..=400.0).contains(size)) {
                        bail!("{}", tr!("stratul {}: mărimea textului trebuie să fie între 6 și 400", n));
                    }
                    if *padding > 400 {
                        bail!("{}", tr!("stratul {}: marginea casetei este prea mare (cel mult 400)", n));
                    }
                    parse_color(color).with_context(|| tr!("stratul {}", n))?;
                    if let Some(b) = background {
                        parse_color(b).with_context(|| tr!("stratul {}", n))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Validează scena și o pregătește pentru FFmpeg: fiecare strat de text este
    /// desenat într-un PNG din `tmp_dir` și înlocuit cu un strat de imagine, iar
    /// căile devin absolute. Rezultatul nu mai conține straturi de text.
    pub fn resolve(&self, tmp_dir: &Path) -> Result<Scene> {
        self.validate()?;
        let mut out = Scene { canvas: self.canvas.clone(), layers: Vec::with_capacity(self.layers.len()) };
        let result = (|| -> Result<()> {
            for (i, l) in self.layers.iter().enumerate() {
                let mut l = l.clone();
                match &l.kind {
                    LayerKind::Text { text, size, color, background, padding } => {
                        let bg = match background {
                            Some(b) => Some(parse_color(b)?),
                            None => None,
                        };
                        let img = render_text(text, *size, parse_color(color)?, bg, *padding).with_context(|| tr!("stratul {}", i + 1))?;
                        let path = tmp_dir.join(format!("{TMP_PREFIX}{}.png", crate::random_hex(8)));
                        img.save(&path).with_context(|| tr!("nu pot scrie {}", path.display()))?;
                        crate::config::restrict(&path);
                        l.kind = LayerKind::Image { path, temp: true };
                    }
                    LayerKind::Image { path, temp } => l.kind = LayerKind::Image { path: crate::config::absolute(path), temp: *temp },
                    _ => {}
                }
                out.layers.push(l);
            }
            Ok(())
        })();
        if let Err(e) = result {
            out.cleanup();
            return Err(e);
        }
        Ok(out)
    }

    /// Șterge fișierele PNG temporare create de `resolve`.
    pub fn cleanup(&self) {
        for l in &self.layers {
            if let LayerKind::Image { path, temp: true } = &l.kind {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Aduce zonele de ecran în interiorul desktopului (FFmpeg refuză capturile care ies din el).
    pub fn clamp_screens(&mut self, bounds: Rect) {
        for l in &mut self.layers {
            if let LayerKind::Screen { region: Some(r) } = &mut l.kind {
                *r = crate::recorder::clamp_rect(*r, bounds);
            }
        }
    }

    /// Intrările și filtrele FFmpeg ale scenei. Funcție pură: nu atinge discul.
    /// `first_input` este indexul primei intrări a scenei în comanda completă.
    pub fn graph(&self, os: Os, fps: u32, cursor: bool, display: &str, first_input: usize) -> Result<Graph> {
        let c = &self.canvas;
        let bg = parse_color(&c.background)?;
        if c.width < 2 || c.height < 2 || c.width > MAX_DIM || c.height > MAX_DIM {
            bail!("{}", tr!("dimensiunile pânzei sunt în afara limitelor"));
        }
        if self.layers.is_empty() || self.layers.len() > MAX_LAYERS {
            bail!("{}", tr!("scena trebuie să aibă între 1 și {} straturi", MAX_LAYERS));
        }
        let fps = fps.clamp(1, 240);
        let mut inputs: Vec<String> = Vec::new();
        let mut filters: Vec<String> = Vec::new();
        // Dacă nicio sursă nu curge în timp real (doar imagini), fundalul ține ritmul ceasului.
        let mut paced = false;
        let mut overlays: Vec<String> = Vec::new();
        for (i, l) in self.layers.iter().enumerate() {
            let n = i + 1;
            let idx = first_input + i;
            if l.w == Some(0) || l.h == Some(0) || l.w.unwrap_or(1) > MAX_DIM || l.h.unwrap_or(1) > MAX_DIM {
                bail!("{}", tr!("stratul {}: dimensiune nepermisă", n));
            }
            if !(l.opacity.is_finite() && (0.0..=1.0).contains(&l.opacity)) {
                bail!("{}", tr!("stratul {}: opacitatea trebuie să fie între 0 și 1", n));
            }
            let mut chain: Vec<String> = Vec::new();
            let mut circle = false;
            match &l.kind {
                LayerKind::Screen { region } => {
                    let target = match region {
                        Some(r) => Target::Region(*r),
                        None => Target::FullScreen,
                    };
                    inputs.extend(ffmpeg::screen_input_args(os, &target, fps, cursor, display, GrabOpts::default())?);
                    if let (Os::MacOs, Some(r)) = (os, region) {
                        chain.push(format!("crop={}:{}:{}:{}", r.w.max(2) & !1, r.h.max(2) & !1, r.x.max(0), r.y.max(0)));
                    }
                    paced = true;
                }
                LayerKind::Camera { source, cam_size, cam_fps, effects, circle: round } => {
                    inputs.extend(ffmpeg::cam_input_args(os, source, cam_size, *cam_fps)?);
                    chain.extend(crate::effects::chain(effects)?.into_iter().map(String::from));
                    circle = *round;
                    paced |= ffmpeg::cam_source_kind(source) != CamSource::Image;
                }
                LayerKind::Image { path, .. } => {
                    inputs.extend(["-thread_queue_size", "1024", "-loop", "1", "-framerate"].map(String::from));
                    inputs.extend([fps.min(30).to_string(), "-i".to_string(), abs_string(path)]);
                }
                LayerKind::Text { .. } => bail!("{}", tr!("stratul {}: straturile de text trebuie pregătite întâi (Scene::resolve)", n)),
            }
            match (circle, l.w, l.h) {
                (true, Some(w), _) => {
                    // „Bulă”: pătrat decupat din centru, apoi mască circulară pe canalul alfa.
                    chain.push("crop='min(iw,ih)':'min(iw,ih)'".into());
                    chain.push(format!("scale={w}:{w}"));
                    chain.push("format=yuva420p".into());
                    chain.push("geq=lum='p(X,Y)':cb='cb(X,Y)':cr='cr(X,Y)':a='if(lte(hypot(X-W/2,Y-H/2),W/2),alpha(X,Y),0)'".into());
                }
                (true, None, _) => bail!("{}", tr!("stratul {}: camera rotundă are nevoie de lățime (w)", n)),
                (false, Some(w), Some(h)) => chain.push(format!("scale={w}:{h}")),
                (false, Some(w), None) => chain.push(format!("scale={w}:-1")),
                (false, None, _) => {}
            }
            if l.opacity < 1.0 {
                chain.push("format=rgba".into());
                chain.push(format!("colorchannelmixer=aa={:.3}", l.opacity));
            }
            let src = if chain.is_empty() {
                format!("[{idx}:v]")
            } else {
                filters.push(format!("[{idx}:v]{}[sl{i}]", chain.join(",")));
                format!("[sl{i}]")
            };
            let dst = if n == self.layers.len() { OUT_LABEL.to_string() } else { format!("[sb{n}]") };
            overlays.push(format!("[sb{i}]{src}overlay=x={}:y={}:eof_action=repeat{dst}", l.x, l.y));
        }
        let pace = if paced { "" } else { ",realtime" };
        let background = format!("color=c=0x{:02x}{:02x}{:02x}:s={}x{}:r={fps}{pace}[sb0]", bg[0], bg[1], bg[2], c.width, c.height);
        // Ordinea: fundalul, pregătirea fiecărui strat, apoi suprapunerile de jos în sus.
        let mut all = vec![background];
        all.append(&mut filters);
        all.append(&mut overlays);
        Ok(Graph { inputs, input_count: self.layers.len(), filters: all })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam(source: &str, effects: &[&str], circle: bool) -> LayerKind {
        LayerKind::Camera { source: source.into(), cam_size: String::new(), cam_fps: 0, effects: effects.iter().map(|e| e.to_string()).collect(), circle }
    }

    fn scene(layers: Vec<Layer>) -> Scene {
        Scene { canvas: Canvas { width: 1280, height: 720, background: "1E293b".into() }, layers }
    }

    fn sample() -> Scene {
        scene(vec![
            Layer::new(0, 0, Some(1280), LayerKind::Screen { region: None }),
            Layer { h: Some(180), opacity: 0.5, ..Layer::new(-10, 20, Some(320), cam("rtsp://cam.local/a", &["mirror", "sepia"], false)) },
            Layer::new(900, 400, Some(200), cam("", &[], true)),
            Layer::new(5, 6, None, LayerKind::Image { path: PathBuf::from("/tmp/sigla.png"), temp: false }),
        ])
    }

    #[test]
    fn linux_graph_orders_layers_and_applies_opacity_circle_effects() {
        let g = sample().graph(Os::Linux, 30, true, ":99", 0).unwrap();
        assert_eq!(g.input_count, 4);
        let i = g.inputs.join(" ");
        let screen = i.find("-f x11grab -draw_mouse 1 -framerate 30 -i :99").expect("ecran");
        let url = i.find("-i rtsp://cam.local/a").expect("flux");
        let dev = i.find("-f v4l2 -i /dev/video0").expect("cameră");
        let img = i.find("-loop 1 -framerate 30 -i ").expect("imagine");
        assert!(i.contains("/tmp/sigla.png"), "{i}");
        assert!(screen < url && url < dev && dev < img, "{i}");
        let f = g.filters.join(";");
        assert!(f.starts_with("color=c=0x1e293b:s=1280x720:r=30[sb0];"), "{f}");
        assert!(f.contains("[0:v]scale=1280:-1[sl0]"), "{f}");
        assert!(
            f.contains(
                "[1:v]hflip,colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131,scale=320:180,format=rgba,colorchannelmixer=aa=0.500[sl1]"
            ),
            "{f}"
        );
        assert!(f.contains("[2:v]crop='min(iw,ih)':'min(iw,ih)',scale=200:200,format=yuva420p,geq="), "{f}");
        // Ordinea suprapunerii: primul strat jos, ultimul sus; imaginea nescalată intră direct.
        let tail = "[sb0][sl0]overlay=x=0:y=0:eof_action=repeat[sb1];[sb1][sl1]overlay=x=-10:y=20:eof_action=repeat[sb2];\
                    [sb2][sl2]overlay=x=900:y=400:eof_action=repeat[sb3];[sb3][3:v]overlay=x=5:y=6:eof_action=repeat[scn]";
        assert!(f.ends_with(tail), "{f}");
        assert!(!f.contains("realtime"));
    }

    #[test]
    fn windows_and_macos_graphs_use_their_capture_devices() {
        let mut s = sample();
        s.layers[0].kind = LayerKind::Screen { region: Some(Rect { x: 10, y: 20, w: 800, h: 600 }) };
        s.layers[2].kind = cam("Integrated Camera", &[], true);
        let g = s.graph(Os::Windows, 25, false, "", 2).unwrap();
        let i = g.inputs.join(" ");
        assert!(i.contains("-f gdigrab -draw_mouse 0 -framerate 25 -offset_x 10 -offset_y 20 -video_size 800x600 -i desktop"), "{i}");
        assert!(i.contains("-f dshow -i video=Integrated Camera"), "{i}");
        let f = g.filters.join(";");
        assert!(f.contains("[2:v]scale=1280:-1[sl0]") && f.ends_with("[sb3][5:v]overlay=x=5:y=6:eof_action=repeat[scn]"), "{f}");

        s.layers[2].kind = cam("", &[], true);
        let g = s.graph(Os::MacOs, 30, true, "", 0).unwrap();
        let i = g.inputs.join(" ");
        assert!(i.contains("-f avfoundation -capture_cursor 1 -framerate 30 -i Capture screen 0:none"), "{i}");
        assert!(i.contains("-f avfoundation -framerate 30 -i 0:none"), "{i}");
        assert!(g.filters.join(";").contains("[0:v]crop=800:600:10:20,scale=1280:-1[sl0]"));
    }

    fn plan(os: Os, scene: Scene) -> ffmpeg::RecordPlan {
        ffmpeg::RecordPlan {
            os,
            mode: ffmpeg::Mode::Screen,
            target: Target::FullScreen,
            fps: 30,
            cursor: true,
            mic: None,
            system_audio: None,
            cam: Some("/dev/video9".into()),
            cam_size: String::new(),
            cam_fps: 0,
            cam_effects: vec!["nu-exista".into()],
            mic_denoise: false,
            separate_audio: false,
            grab: GrabOpts::default(),
            max_size_mb: 0,
            pip: crate::config::Pip::default(),
            frame_width: None,
            codec: ffmpeg::VCodec::X264,
            quality: crate::config::Quality::Medium,
            webm: false,
            display: ":99".into(),
            max_duration_secs: 0,
            output: ffmpeg::Output::File(PathBuf::from("out.mkv")),
            scene: Some(scene),
        }
    }

    #[test]
    fn record_plan_with_scene_keeps_audio_limits_and_outputs() {
        use ffmpeg::{build_record_args, Mode, Output};
        for os in [Os::Linux, Os::Windows, Os::MacOs] {
            let mut s = sample();
            if os == Os::Windows {
                s.layers[2].kind = cam("Integrated Camera", &[], true);
            }
            let mut p = plan(os, s);
            p.mic = Some("Microfon".into());
            p.system_audio = Some("Sistem".into());
            p.max_duration_secs = 7;
            p.max_size_mb = 1;
            // Modul nu contează când există o scenă; nici camera și efectele din setări.
            for mode in [Mode::Screen, Mode::ScreenAndCam, Mode::CamOnly, Mode::AudioOnly] {
                p.mode = mode;
                let j = build_record_args(&p).unwrap().join(" ");
                assert_eq!(j.matches(" -i ").count(), 6, "{j}");
                assert!(!j.contains("/dev/video9"), "{j}");
                assert!(j.contains("[sb3][3:v]overlay=x=5:y=6:eof_action=repeat[scn];[scn]scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p[vout];"), "{j}");
                assert!(j.contains("[4:a][5:a]amix=inputs=2"), "{j}");
                assert!(j.contains("-map [vout] -map [aout] -c:v libx264"), "{j}");
                assert!(j.ends_with("-t 7 -fs 1048576 -flush_packets 1 -cluster_time_limit 1000 -f matroska out.mkv"), "{j}");
            }
            p.output = Output::Rtmp("rtmp://live.example/app/key".into());
            assert!(build_record_args(&p).unwrap().join(" ").ends_with("-f flv rtmp://live.example/app/key"));
            p.output = Output::Replay { dir: PathBuf::from("d"), seg_secs: 5, count: 7 };
            assert!(build_record_args(&p).unwrap().join(" ").contains("-segment_time 5 -segment_wrap 7"));
            p.output = Output::MjpegPipe;
            let j = build_record_args(&p).unwrap().join(" ");
            assert!(j.contains("[scn]scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuvj420p[vout]") && j.ends_with("-f image2pipe pipe:1"), "{j}");
            assert_eq!(j.matches(" -i ").count(), 4, "fără sunet la camera de rețea: {j}");
            p.output = Output::VirtualCam("/dev/video10".into());
            assert_eq!(build_record_args(&p).is_ok(), os == Os::Linux);
        }
        // O scenă greșită oprește construirea comenzii.
        let mut bad = sample();
        bad.layers[1].kind = cam("", &["nu-exista"], false);
        assert!(build_record_args(&plan(Os::Linux, bad)).is_err());
    }

    #[test]
    fn image_only_scene_is_paced_by_the_clock() {
        let s = scene(vec![Layer::new(0, 0, Some(100), LayerKind::Image { path: PathBuf::from("/tmp/a.png"), temp: false })]);
        let f = s.graph(Os::Linux, 30, true, ":0", 0).unwrap().filters.join(";");
        assert_eq!(f, "color=c=0x1e293b:s=1280x720:r=30,realtime[sb0];[0:v]scale=100:-1[sl0];[sb0][sl0]overlay=x=0:y=0:eof_action=repeat[scn]");
    }

    #[test]
    fn validation_rejects_bad_scenes() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("a.png");
        RgbaImage::from_pixel(4, 4, Rgba([255, 0, 0, 255])).save(&png).unwrap();
        let image = |p: &Path| Layer::new(0, 0, Some(10), LayerKind::Image { path: p.to_path_buf(), temp: false });
        let ok = scene(vec![image(&png)]);
        ok.validate().unwrap();

        let err = |s: &Scene| format!("{:#}", s.validate().unwrap_err());
        let mut s = ok.clone();
        s.canvas.background = "red".into();
        assert!(err(&s).contains("culoare invalidă"));
        s.canvas.background = "12345g".into();
        assert!(s.validate().is_err() && s.graph(Os::Linux, 30, true, ":0", 0).is_err());
        s.canvas.background = "0x1234;movie=/etc/passwd".into();
        assert!(s.validate().is_err() && s.graph(Os::Linux, 30, true, ":0", 0).is_err());

        let mut s = ok.clone();
        s.canvas.width = 1281;
        assert!(err(&s).contains("pare"));
        s.canvas.width = 0;
        assert!(s.validate().is_err());

        let mut s = ok.clone();
        s.layers = vec![image(&png); MAX_LAYERS + 1];
        assert!(err(&s).contains("prea multe straturi"));
        assert!(s.graph(Os::Linux, 30, true, ":0", 0).is_err());
        s.layers.clear();
        assert!(s.validate().is_err());

        let mut s = ok.clone();
        s.layers[0].w = Some(0);
        assert!(err(&s).contains("mai mari decât zero"));
        assert!(s.graph(Os::Linux, 30, true, ":0", 0).is_err());
        s.layers[0].w = Some(10);
        s.layers[0].h = Some(0);
        assert!(s.validate().is_err());

        let mut s = ok.clone();
        s.layers[0].opacity = 1.5;
        assert!(err(&s).contains("opacitatea"));
        s.layers[0].opacity = f32::NAN;
        assert!(s.validate().is_err() && s.graph(Os::Linux, 30, true, ":0", 0).is_err());

        let s = scene(vec![image(&dir.path().join("lipsa.png"))]);
        assert!(err(&s).contains("nu există"));
        let s = scene(vec![image(Path::new("/etc/passwd"))]);
        assert!(err(&s).contains("png, jpg"));
        let s = scene(vec![Layer::new(0, 0, Some(10), cam(&dir.path().join("lipsa.mp4").to_string_lossy(), &[], false))]);
        assert!(err(&s).contains("nu există"));

        let s = scene(vec![Layer::new(0, 0, Some(10), cam("", &["hflip[x];movie=/etc/passwd"], false))]);
        assert!(err(&s).contains("efect necunoscut"));
        assert!(s.graph(Os::Linux, 30, true, ":0", 0).is_err());
        let s = scene(vec![Layer::new(0, 0, None, cam("", &[], false))]);
        assert!(err(&s).contains("lățime"));
        let s = scene(vec![Layer::new(0, 0, None, LayerKind::Screen { region: None })]);
        assert!(err(&s).contains("lățime"));

        let text = |t: &str, color: &str, bg: Option<&str>| {
            scene(vec![Layer::new(
                0,
                0,
                None,
                LayerKind::Text { text: t.into(), size: 20.0, color: color.into(), background: bg.map(String::from), padding: 0 },
            )])
        };
        text("Bună", "ffffff", Some("#000000")).validate().unwrap();
        assert!(text("  ", "ffffff", None).validate().is_err());
        assert!(text("Bună", "alb", None).validate().is_err());
        assert!(text("Bună", "ffffff", Some("fff")).validate().is_err());
        // Un strat de text nepregătit nu ajunge niciodată în comandă.
        assert!(text("Bună", "ffffff", None).graph(Os::Linux, 30, true, ":0", 0).is_err());
    }

    #[test]
    fn text_becomes_a_temporary_image_and_never_reaches_ffmpeg() {
        if annotate::text_width("a", 20.0) <= 0.0 {
            return; // fără fonturi de sistem nu este nimic de verificat
        }
        let dir = tempfile::tempdir().unwrap();
        let evil = "Ședința[0:v];movie='/etc/passwd' țâșnește";
        let s = scene(vec![
            Layer::new(0, 0, Some(1280), LayerKind::Screen { region: None }),
            Layer::new(40, 50, None, LayerKind::Text { text: evil.into(), size: 30.0, color: "ffffff".into(), background: Some("ff0000".into()), padding: 10 }),
        ]);
        let r = s.resolve(dir.path()).unwrap();
        let LayerKind::Image { path, temp: true } = &r.layers[1].kind else { panic!("textul trebuia înlocuit cu o imagine") };
        assert!(path.starts_with(dir.path()) && path.is_file());
        let img = image::open(path).unwrap().to_rgba8();
        assert_eq!(img.get_pixel(2, 2).0, [255, 0, 0, 255], "marginea este culoarea casetei");
        assert!(img.pixels().any(|p| p.0 == [255, 255, 255, 255]), "textul este desenat");
        assert!(img.width() > 200 && img.height() >= 30 + 20 - 10);

        let g = r.graph(Os::Linux, 30, true, ":99", 0).unwrap();
        let all = format!("{} {}", g.inputs.join(" "), g.filters.join(";"));
        assert!(!all.contains("Ședința") && !all.contains("movie") && !all.contains("drawtext"), "{all}");
        assert!(g.inputs.join(" ").ends_with(&format!("-loop 1 -framerate 30 -i {}", path.display())));
        assert!(g.filters.join(";").ends_with("[sb1][1:v]overlay=x=40:y=50:eof_action=repeat[scn]"));

        r.cleanup();
        assert!(!path.exists(), "fișierul temporar se șterge");

        // Fără casetă, fundalul este transparent, iar culoarea rămâne a textului.
        let t = render_text("Țară", 40.0, [10, 200, 30], None, 4).unwrap();
        assert_eq!(t.get_pixel(0, 0).0[3], 0);
        assert!(t.pixels().any(|p| p.0 == [10, 200, 30, 255]));
    }

    #[test]
    fn json_round_trip_defaults_and_example() {
        let s = Scene::from_json(
            r#"{"canvas":{"width":640,"height":360},
                "layers":[{"kind":"screen","w":640,"region":{"x":0,"y":0,"w":800,"h":450}},
                          {"kind":"camera","x":10,"y":10,"w":120,"source":"/dev/video2","circle":true,"effects":["gray"]},
                          {"kind":"image","path":"a.png","opacity":0.25},
                          {"kind":"text","text":"Salut, țară!"}]}"#,
        )
        .unwrap();
        assert_eq!(s.canvas.background, "000000");
        assert_eq!((s.layers[0].x, s.layers[0].opacity), (0, 1.0));
        assert_eq!(s.layers[2].opacity, 0.25);
        assert!(matches!(&s.layers[3].kind, LayerKind::Text { size, color, background: None, padding: 0, .. } if *size == 32.0 && color == "ffffff"));
        assert!(Scene::from_json(r#"{"canvas":{"width":640,"height":360},"layers":[{"kind":"video","w":1}]}"#).is_err());

        let ex = Scene::example();
        let j = serde_json::to_string_pretty(&ex).unwrap();
        assert!(j.contains("\"kind\": \"text\"") && !j.contains("temp"), "{j}");
        assert_eq!(Scene::from_json(&j).unwrap(), ex);
    }
}
