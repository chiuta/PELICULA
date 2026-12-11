// SPDX-License-Identifier: Apache-2.0
//! Localizarea FFmpeg și construirea comenzilor de captură pentru fiecare
//! platformă. FFmpeg este folosit ca proces extern, prin interfața sa publică
//! documentată; PELICULA nu se leagă de bibliotecile lui.

use crate::config::{Container, Corner, Encoder, Pip, Quality, Settings};
use crate::tr;
use crate::{quiet_command, Os};
use anyhow::{anyhow, bail, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Găsește executabilul FFmpeg: setare, `PELICULA_FFMPEG`, lângă executabil, PATH.
pub fn locate(settings: &Settings) -> Result<PathBuf> {
    let exe_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = &settings.ffmpeg_path {
        candidates.push(p.clone());
    }
    if let Some(p) = std::env::var_os("PELICULA_FFMPEG") {
        candidates.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(exe_name));
            candidates.push(dir.join("ffmpeg").join(exe_name));
            candidates.push(dir.join("App").join("ffmpeg").join(exe_name));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join(exe_name));
        }
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| anyhow!("{}", tr!("FFmpeg nu a fost găsit. Instalați-l (ffmpeg.org) sau indicați calea în Setări.")))
}

/// Codificatoarele disponibile în instalarea FFmpeg găsită.
pub fn probe_encoders(ffmpeg: &Path) -> HashSet<String> {
    let out = quiet_command(ffmpeg).args(["-hide_banner", "-encoders"]).output();
    let mut set = HashSet::new();
    if let Ok(out) = out {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let mut it = line.split_whitespace();
            if let (Some(flags), Some(name)) = (it.next(), it.next()) {
                if flags.len() == 6 && (flags.starts_with('V') || flags.starts_with('A')) {
                    set.insert(name.to_string());
                }
            }
        }
    }
    set
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VCodec {
    X264,
    Vp9,
    Nvenc,
    Qsv,
    VideoToolbox,
    OpenH264,
    Mpeg4,
    /// H.264 RGB fără pierderi reale (fără subeșantionarea culorii).
    X264Rgb,
}

impl VCodec {
    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            VCodec::X264 => "libx264",
            VCodec::X264Rgb => "libx264rgb",
            VCodec::Vp9 => "libvpx-vp9",
            VCodec::Nvenc => "h264_nvenc",
            VCodec::Qsv => "h264_qsv",
            VCodec::VideoToolbox => "h264_videotoolbox",
            VCodec::OpenH264 => "libopenh264",
            VCodec::Mpeg4 => "mpeg4",
        }
    }
}

/// Alege codecul video efectiv, cu degradare elegantă dacă lipsește cel cerut.
pub fn resolve_codec(want: Encoder, container: Container, available: &HashSet<String>) -> VCodec {
    let has = |c: VCodec| available.is_empty() || available.contains(c.ffmpeg_name());
    if container == Container::Webm {
        return VCodec::Vp9;
    }
    let wanted = match want {
        Encoder::Auto => None,
        Encoder::X264 => Some(VCodec::X264),
        Encoder::Vp9 => Some(VCodec::X264), // VP9 nu se pune în MP4 aici; se folosește H.264
        Encoder::Nvenc => Some(VCodec::Nvenc),
        Encoder::Qsv => Some(VCodec::Qsv),
        Encoder::VideoToolbox => Some(VCodec::VideoToolbox),
        Encoder::Mpeg4 => Some(VCodec::Mpeg4),
    };
    if let Some(c) = wanted {
        if has(c) {
            return c;
        }
    }
    for c in [VCodec::X264, VCodec::VideoToolbox, VCodec::OpenH264, VCodec::Mpeg4] {
        if has(c) {
            return c;
        }
    }
    VCodec::Mpeg4
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Ce porțiune de ecran se capturează.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// Tot desktopul (toate monitoarele pe Linux/Windows; ecranul 0 pe macOS).
    FullScreen,
    /// Un monitor: geometria lui (Linux/Windows) și indexul (macOS).
    Monitor {
        index: usize,
        rect: Option<Rect>,
    },
    Region(Rect),
    /// Fereastră după titlu (doar Windows; pe Linux se rezolvă în `Region`).
    Window(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Screen,
    ScreenAndCam,
    CamOnly,
    AudioOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    /// Fișier intermediar Matroska (rezistă la întreruperi).
    File(PathBuf),
    /// Flux live RTMP către una sau mai multe adrese (separate prin spațiu sau virgulă).
    Rtmp(String),
    /// Tampon circular: segmente de `seg_secs` secunde, `count` păstrate.
    Replay { dir: PathBuf, seg_secs: u32, count: u32 },
    /// Cameră virtuală Linux: cadre brute către un dispozitiv v4l2loopback.
    VirtualCam(String),
    /// Cadre JPEG pe ieșirea standard, pentru camera de rețea.
    MjpegPipe,
}

#[derive(Debug, Clone)]
pub struct RecordPlan {
    pub os: Os,
    pub mode: Mode,
    pub target: Target,
    pub fps: u32,
    pub cursor: bool,
    /// Numele sursei, deja rezolvat pentru platformă.
    pub mic: Option<String>,
    pub system_audio: Option<String>,
    pub cam: Option<String>,
    pub cam_size: String,
    pub cam_fps: u32,
    pub cam_effects: Vec<String>,
    pub mic_denoise: bool,
    pub separate_audio: bool,
    pub grab: GrabOpts,
    pub max_size_mb: u32,
    pub pip: Pip,
    /// Lățimea imaginii capturate, dacă se cunoaște (pentru dimensiunea PiP).
    pub frame_width: Option<u32>,
    pub codec: VCodec,
    pub quality: Quality,
    pub webm: bool,
    pub display: String,
    pub max_duration_secs: u32,
    pub output: Output,
    /// Compoziție liberă: când este prezentă, imaginea vine din scenă, nu din `mode`/`target`.
    /// Trebuie să fie deja pregătită cu `Scene::resolve` (fără straturi de text).
    pub scene: Option<crate::scene::Scene>,
}

fn s(v: impl ToString) -> String {
    v.to_string()
}

fn even(v: u32) -> u32 {
    v.max(2) & !1
}

/// Argumentele de intrare pentru captura ecranului.
/// Opțiuni suplimentare de captură a ecranului (doar Linux/X11).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GrabOpts {
    pub follow_mouse: bool,
    pub show_region: bool,
}

pub fn screen_input_args(os: Os, target: &Target, fps: u32, cursor: bool, display: &str, opts: GrabOpts) -> Result<Vec<String>> {
    let cur = if cursor { "1" } else { "0" };
    let mut a = vec![s("-thread_queue_size"), s("1024")];
    match os {
        Os::Linux => {
            let disp = if display.is_empty() { ":0.0" } else { display };
            a.extend([s("-f"), s("x11grab"), s("-draw_mouse"), s(cur), s("-framerate"), s(fps)]);
            let rect = match target {
                Target::FullScreen => None,
                Target::Monitor { rect, .. } => *rect,
                Target::Region(r) => Some(*r),
                Target::Window(_) => bail!("{}", tr!("pe Linux fereastra trebuie rezolvată întâi într-o zonă")),
            };
            match rect {
                Some(r) => {
                    if opts.follow_mouse {
                        a.extend([s("-follow_mouse"), s("centered")]);
                    }
                    if opts.show_region {
                        a.extend([s("-show_region"), s("1")]);
                    }
                    a.extend([s("-video_size"), format!("{}x{}", even(r.w), even(r.h))]);
                    a.extend([s("-i"), format!("{disp}+{},{}", r.x.max(0), r.y.max(0))]);
                }
                None => a.extend([s("-i"), s(disp)]),
            }
        }
        Os::Windows => {
            a.extend([s("-f"), s("gdigrab"), s("-draw_mouse"), s(cur), s("-framerate"), s(fps)]);
            match target {
                Target::Window(title) => a.extend([s("-i"), format!("title={title}")]),
                Target::FullScreen | Target::Monitor { rect: None, .. } => a.extend([s("-i"), s("desktop")]),
                Target::Monitor { rect: Some(r), .. } | Target::Region(r) => {
                    a.extend([s("-offset_x"), s(r.x), s("-offset_y"), s(r.y)]);
                    a.extend([s("-video_size"), format!("{}x{}", even(r.w), even(r.h))]);
                    a.extend([s("-i"), s("desktop")]);
                }
            }
        }
        Os::MacOs => {
            let idx = match target {
                Target::Monitor { index, .. } => *index,
                Target::Window(_) => bail!("{}", tr!("capturarea după titlul ferestrei nu este disponibilă pe macOS; alegeți o zonă")),
                _ => 0,
            };
            a.extend([s("-f"), s("avfoundation"), s("-capture_cursor"), s(cur), s("-framerate"), s(fps)]);
            a.extend([s("-i"), format!("Capture screen {idx}:none")]);
        }
    }
    Ok(a)
}

/// Ce fel de sursă este „camera”: un dispozitiv, sau un fișier ori flux folosit în locul lui.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CamSource {
    Device,
    Image,
    Video,
    Url,
}

pub fn cam_source_kind(cam: &str) -> CamSource {
    let lower = cam.to_ascii_lowercase();
    if ["rtsp://", "rtmp://", "http://", "https://", "udp://", "srt://"].iter().any(|p| lower.starts_with(p)) {
        return CamSource::Url;
    }
    if lower.starts_with("/dev/") {
        return CamSource::Device;
    }
    match lower.rsplit_once('.').map(|(_, e)| e) {
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp") => CamSource::Image,
        Some("mp4" | "mkv" | "webm" | "mov" | "avi" | "gif" | "m4v") => CamSource::Video,
        _ => CamSource::Device,
    }
}

pub(crate) fn valid_size(size: &str) -> bool {
    size.split_once('x').map(|(w, h)| !w.is_empty() && !h.is_empty() && w.bytes().chain(h.bytes()).all(|b| b.is_ascii_digit())).unwrap_or(false)
}

pub(crate) fn cam_input_args(os: Os, cam: &str, size: &str, fps: u32) -> Result<Vec<String>> {
    let mut a = vec![s("-thread_queue_size"), s("1024")];
    match cam_source_kind(cam) {
        // Un fișier sau un flux folosit drept cameră: redat în timp real, fișierele în buclă.
        CamSource::Url => a.extend([s("-i"), s(cam)]),
        CamSource::Image => {
            a.extend([s("-loop"), s("1"), s("-framerate"), s("30"), s("-i"), crate::config::absolute(Path::new(cam)).to_string_lossy().into_owned()])
        }
        CamSource::Video => a.extend([s("-re"), s("-stream_loop"), s("-1"), s("-i"), crate::config::absolute(Path::new(cam)).to_string_lossy().into_owned()]),
        CamSource::Device => {
            if !size.is_empty() && !valid_size(size) {
                bail!("{}", tr!("rezoluția camerei trebuie să fie de forma 1280x720"));
            }
            let mut fmt: Vec<String> = Vec::new();
            if !size.is_empty() {
                fmt.extend([s("-video_size"), s(size)]);
            }
            if fps > 0 {
                fmt.extend([s("-framerate"), s(fps.min(240))]);
            }
            match os {
                Os::Linux => {
                    let dev = if cam.is_empty() { "/dev/video0" } else { cam };
                    a.extend([s("-f"), s("v4l2")]);
                    a.extend(fmt);
                    a.extend([s("-i"), s(dev)]);
                }
                Os::Windows => {
                    if cam.is_empty() {
                        bail!("{}", tr!("alegeți o cameră web în Setări"));
                    }
                    a.extend([s("-f"), s("dshow")]);
                    a.extend(fmt);
                    a.extend([s("-i"), format!("video={cam}")]);
                }
                Os::MacOs => {
                    let dev = if cam.is_empty() { "0" } else { cam };
                    a.extend([s("-f"), s("avfoundation")]);
                    if fps == 0 {
                        fmt.extend([s("-framerate"), s("30")]);
                    }
                    a.extend(fmt);
                    a.extend([s("-i"), format!("{dev}:none")]);
                }
            }
        }
    }
    Ok(a)
}

/// O sursă audio poate fi și un fișier sau un flux (muzică de fundal, o narațiune înregistrată).
pub fn audio_is_file_or_url(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if ["rtsp://", "rtmp://", "http://", "https://", "udp://", "srt://"].iter().any(|p| lower.starts_with(p)) {
        return true;
    }
    matches!(lower.rsplit_once('.').map(|(_, e)| e), Some("mp3" | "wav" | "flac" | "ogg" | "opus" | "m4a" | "aac" | "mp4" | "mkv" | "webm"))
}

/// Marcaj pentru o sursă audio livrată de PELICULA însăși printr-un soclu local:
/// „pcm:PORT:FRECVENȚĂ:CANALE” (vezi `pelicula-audio`).
pub fn pcm_marker(port: u16, rate: u32, channels: u16) -> String {
    format!("pcm:{port}:{rate}:{channels}")
}

fn pcm_args(name: &str) -> Option<Vec<String>> {
    let mut it = name.strip_prefix("pcm:")?.split(':');
    let (port, rate, ch): (u16, u32, u16) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    Some(vec![s("-thread_queue_size"), s("1024"), s("-f"), s("s16le"), s("-ar"), s(rate), s("-ac"), s(ch), s("-i"), format!("tcp://127.0.0.1:{port}")])
}

fn audio_input_args(os: Os, name: &str) -> Vec<String> {
    if let Some(args) = pcm_args(name) {
        return args;
    }
    let mut a = vec![s("-thread_queue_size"), s("1024")];
    if audio_is_file_or_url(name) {
        let src = if name.contains("://") { s(name) } else { crate::config::absolute(Path::new(name)).to_string_lossy().into_owned() };
        a.extend([s("-re"), s("-stream_loop"), s("-1"), s("-i"), src]);
        return a;
    }
    match os {
        Os::Linux => a.extend([s("-f"), s("pulse"), s("-i"), s(name)]),
        Os::Windows => a.extend([s("-f"), s("dshow"), s("-i"), format!("audio={name}")]),
        Os::MacOs => a.extend([s("-f"), s("avfoundation"), s("-i"), format!(":{name}")]),
    }
    a
}

fn overlay_expr(pip: &Pip) -> String {
    let m = pip.margin;
    match pip.corner {
        Corner::TopLeft => format!("overlay={m}:{m}"),
        Corner::TopRight => format!("overlay=W-w-{m}:{m}"),
        Corner::BottomLeft => format!("overlay={m}:H-h-{m}"),
        Corner::BottomRight => format!("overlay=W-w-{m}:H-h-{m}"),
    }
}

fn codec_args(codec: VCodec, q: Quality, fps: u32) -> Vec<String> {
    let pick = |l: &str, m: &str, h: &str, x: &str| -> String {
        s(match q {
            Quality::Low => l,
            Quality::Medium => m,
            Quality::High => h,
            Quality::Lossless => x,
        })
    };
    let mut a = vec![s("-c:v"), s(codec.ffmpeg_name())];
    match codec {
        VCodec::X264 => a.extend([s("-preset"), s("veryfast"), s("-crf"), pick("30", "23", "18", "0")]),
        VCodec::X264Rgb => a.extend([s("-preset"), s("ultrafast"), s("-qp"), s("0")]),
        VCodec::Vp9 => {
            a.extend([s("-deadline"), s("realtime"), s("-cpu-used"), s("8"), s("-row-mt"), s("1")]);
            if q == Quality::Lossless {
                a.extend([s("-lossless"), s("1")]);
            } else {
                a.extend([s("-crf"), pick("42", "34", "26", "0"), s("-b:v"), s("0")]);
            }
        }
        VCodec::Nvenc => a.extend([s("-preset"), s("p4"), s("-rc"), s("vbr"), s("-cq"), pick("32", "25", "19", "1")]),
        VCodec::Qsv => a.extend([s("-global_quality"), pick("32", "25", "19", "1")]),
        VCodec::VideoToolbox => a.extend([s("-q:v"), pick("40", "58", "75", "95")]),
        VCodec::OpenH264 => a.extend([s("-b:v"), pick("1500k", "4000k", "9000k", "20000k")]),
        VCodec::Mpeg4 => a.extend([s("-q:v"), pick("9", "5", "3", "1")]),
    }
    a.extend([s("-g"), s(fps.max(1) * 2)]);
    a
}

/// Construiește lista completă de argumente FFmpeg pentru o înregistrare.
pub fn build_record_args(p: &RecordPlan) -> Result<Vec<String>> {
    // Fără „-nostdin”: oprirea se face trimițând „q” pe intrarea standard.
    let mut a: Vec<String> = vec![s("-hide_banner"), s("-loglevel"), s("warning"), s("-y")];
    let mut next = 0usize;
    let mut video_idx: Option<usize> = None;
    let mut cam_idx: Option<usize> = None;
    let mut audio_idx: Vec<usize> = Vec::new();

    // O scenă înlocuiește cu totul partea video: ecranul și camera din `mode` nu se mai folosesc.
    let scene = match &p.scene {
        Some(sc) => Some(sc.graph(p.os, p.fps, p.cursor, &p.display, 0)?),
        None => None,
    };
    let has_screen = scene.is_none() && matches!(p.mode, Mode::Screen | Mode::ScreenAndCam);
    let has_cam = scene.is_none() && matches!(p.mode, Mode::ScreenAndCam | Mode::CamOnly);
    let video_only_output = matches!(p.output, Output::VirtualCam(_) | Output::MjpegPipe);
    let effects = if has_cam { crate::effects::chain(&p.cam_effects)? } else { Vec::new() };

    if has_screen {
        a.extend(screen_input_args(p.os, &p.target, p.fps, p.cursor, &p.display, p.grab)?);
        video_idx = Some(next);
        next += 1;
    }
    if has_cam {
        a.extend(cam_input_args(p.os, p.cam.as_deref().unwrap_or(""), &p.cam_size, p.cam_fps)?);
        if has_screen {
            cam_idx = Some(next);
        } else {
            video_idx = Some(next);
        }
        next += 1;
    }
    if let Some(g) = &scene {
        a.extend(g.inputs.iter().cloned());
        video_idx = Some(next);
        next += g.input_count;
    }
    if !video_only_output {
        for name in [&p.mic, &p.system_audio].into_iter().flatten() {
            a.extend(audio_input_args(p.os, name));
            audio_idx.push(next);
            next += 1;
        }
    }
    if p.mode == Mode::AudioOnly && scene.is_none() {
        if video_only_output {
            bail!("{}", tr!("camera virtuală și camera de rețea au nevoie de imagine"));
        }
        if audio_idx.is_empty() {
            bail!("{}", tr!("pentru înregistrare doar audio activați microfonul sau sunetul sistemului"));
        }
    }

    let mut filters: Vec<String> = Vec::new();
    if let Some(v) = video_idx {
        let mut chain: Vec<String> = Vec::new();
        if p.os == Os::MacOs && has_screen {
            if let Target::Region(r) = &p.target {
                chain.push(format!("crop={}:{}:{}:{}", even(r.w), even(r.h), r.x.max(0), r.y.max(0)));
            }
        }
        let mut cur = format!("[{v}:v]");
        if let Some(g) = &scene {
            filters.extend(g.filters.iter().cloned());
            cur = s(crate::scene::OUT_LABEL);
        }
        if let Some(c) = cam_idx {
            let pct = p.pip.width_percent.clamp(5, 60);
            let w = even(p.frame_width.map(|fw| fw * pct / 100).unwrap_or(320).max(64));
            if !chain.is_empty() {
                filters.push(format!("{cur}{}[scr]", chain.join(",")));
                chain.clear();
                cur = s("[scr]");
            }
            let mut cam: Vec<String> = effects.iter().map(|f| f.to_string()).collect();
            if p.pip.circle {
                // „Bulă”: pătrat decupat din centru, apoi mască circulară pe canalul alfa.
                cam.push(s("crop='min(iw,ih)':'min(iw,ih)'"));
                cam.push(format!("scale={w}:{w}"));
                cam.push(s("format=yuva420p"));
                cam.push(s("geq=lum='p(X,Y)':cb='cb(X,Y)':cr='cr(X,Y)':a='if(lte(hypot(X-W/2,Y-H/2),W/2),alpha(X,Y),0)'"));
            } else {
                cam.push(format!("scale={w}:-2"));
            }
            filters.push(format!("[{c}:v]{}[cam]", cam.join(",")));
            filters.push(format!("{cur}[cam]{}[mix]", overlay_expr(&p.pip)));
            cur = s("[mix]");
        } else if !has_screen {
            chain.extend(effects.iter().map(|f| f.to_string()));
        }
        chain.push(s("scale=trunc(iw/2)*2:trunc(ih/2)*2"));
        chain.push(s(match (&p.output, p.codec) {
            (Output::MjpegPipe, _) => "format=yuvj420p",
            (Output::File(_) | Output::Replay { .. }, VCodec::X264Rgb) => "format=bgr0",
            _ => "format=yuv420p",
        }));
        filters.push(format!("{cur}{}[vout]", chain.join(",")));
    }
    // Etichetele pistelor audio: microfonul poate trece printr-un filtru de zgomot.
    let mut audio_labels: Vec<String> = audio_idx.iter().map(|i| format!("{i}:a")).collect();
    if p.mic_denoise && p.mic.is_some() && !audio_idx.is_empty() {
        filters.push(format!("[{}:a]highpass=f=80,afftdn=nf=-25[mic]", audio_idx[0]));
        audio_labels[0] = s("[mic]");
    }
    let separate = p.separate_audio && audio_idx.len() == 2 && matches!(p.output, Output::File(_));
    if audio_idx.len() == 2 && !separate {
        let l = |x: &String| if x.starts_with('[') { x.clone() } else { format!("[{x}]") };
        filters.push(format!("{}{}amix=inputs=2:duration=longest:dropout_transition=0[aout]", l(&audio_labels[0]), l(&audio_labels[1])));
        audio_labels = vec![s("[aout]")];
    }
    if !filters.is_empty() {
        a.extend([s("-filter_complex"), filters.join(";")]);
    }
    if video_idx.is_some() {
        a.extend([s("-map"), s("[vout]")]);
    }
    for label in &audio_labels {
        a.extend([s("-map"), label.clone()]);
    }
    if video_idx.is_some() {
        match &p.output {
            Output::VirtualCam(_) => a.extend([s("-c:v"), s("rawvideo")]),
            Output::MjpegPipe => a.extend([s("-c:v"), s("mjpeg"), s("-q:v"), s("6")]),
            _ => a.extend(codec_args(p.codec, p.quality, p.fps)),
        }
    }
    if !audio_idx.is_empty() {
        let rtmp = matches!(p.output, Output::Rtmp(_));
        if p.webm && !rtmp {
            a.extend([s("-c:a"), s("libopus"), s("-b:a"), s("128k")]);
        } else {
            a.extend([s("-c:a"), s("aac"), s("-b:a"), s("160k")]);
        }
    }
    if p.max_duration_secs > 0 {
        a.extend([s("-t"), s(p.max_duration_secs)]);
    }
    match &p.output {
        Output::File(path) => {
            if p.max_size_mb > 0 {
                a.extend([s("-fs"), s(p.max_size_mb as u64 * 1024 * 1024)]);
            }
            // Scriere pe disc după fiecare pachet și grupuri de o secundă: la o oprire
            // forțată se pierde cel mult ultima secundă, nu tot ce era în tampoane.
            a.extend([s("-flush_packets"), s("1"), s("-cluster_time_limit"), s("1000")]);
            a.extend([s("-f"), s("matroska"), path.to_string_lossy().into_owned()]);
        }
        Output::Rtmp(urls) => {
            let list: Vec<&str> = urls.split(|c: char| c.is_whitespace() || c == ',').filter(|u| !u.is_empty()).collect();
            if list.is_empty() {
                bail!("{}", tr!("lipsește adresa fluxului"));
            }
            for url in &list {
                if !(url.starts_with("rtmp://") || url.starts_with("rtmps://")) {
                    bail!("{}", tr!("adresa fluxului trebuie să înceapă cu rtmp:// sau rtmps://"));
                }
                if url.contains(['|', '[', ']']) {
                    bail!("{}", tr!("adresa fluxului conține caractere nepermise ( | [ ] )"));
                }
            }
            if p.webm || matches!(p.codec, VCodec::Vp9 | VCodec::Mpeg4 | VCodec::X264Rgb) {
                bail!("{}", tr!("fluxul RTMP cere H.264; alegeți containerul MP4/MKV"));
            }
            if list.len() == 1 {
                a.extend([s("-f"), s("flv"), s(list[0])]);
            } else {
                // Mai multe destinații deodată; căderea uneia nu le oprește pe celelalte.
                let tee: Vec<String> = list.iter().map(|u| format!("[f=flv:onfail=ignore]{u}")).collect();
                a.extend([s("-flags"), s("+global_header"), s("-f"), s("tee"), tee.join("|")]);
            }
        }
        Output::Replay { dir, seg_secs, count } => {
            a.extend([s("-force_key_frames"), format!("expr:gte(t,n_forced*{seg_secs})")]);
            a.extend([s("-f"), s("segment"), s("-segment_time"), s(seg_secs)]);
            a.extend([s("-segment_wrap"), s(count), s("-reset_timestamps"), s("1")]);
            a.extend([s("-segment_format"), s("matroska")]);
            a.push(dir.join("seg_%03d.mkv").to_string_lossy().into_owned());
        }
        Output::VirtualCam(dev) => {
            if p.os != Os::Linux {
                bail!("{}", tr!("camera virtuală este disponibilă doar pe Linux (modulul v4l2loopback)"));
            }
            if !dev.starts_with("/dev/video") {
                bail!("{}", tr!("dispozitivul camerei virtuale trebuie să fie de forma /dev/videoN"));
            }
            a.extend([s("-f"), s("v4l2"), dev.clone()]);
        }
        Output::MjpegPipe => a.extend([s("-f"), s("image2pipe"), s("pipe:1")]),
    }
    Ok(a)
}

/// Argumentele pentru o fotografie făcută cu camera (un cadru, cu efecte).
pub fn build_photo_args(os: Os, cam: &str, size: &str, fps: u32, effect_keys: &[String], out: &Path) -> Result<Vec<String>> {
    let mut a: Vec<String> = vec![s("-hide_banner"), s("-loglevel"), s("error"), s("-y")];
    a.extend(cam_input_args(os, cam, size, fps)?);
    let effects = crate::effects::chain(effect_keys)?;
    if !effects.is_empty() {
        a.extend([s("-vf"), effects.join(",")]);
    }
    // Primele cadre ale unei camere reale sunt adesea întunecate: se sare peste o jumătate de secundă.
    if cam_source_kind(cam) == CamSource::Device {
        a.extend([s("-ss"), s("0.5")]);
    }
    a.extend([s("-frames:v"), s("1"), s("-update"), s("1"), out.to_string_lossy().into_owned()]);
    Ok(a)
}

/// Extrage durata (secunde) din ieșirea de diagnostic a `ffmpeg -i`.
pub fn parse_duration(stderr: &str) -> Option<f64> {
    let i = stderr.find("Duration: ")?;
    let t = stderr[i + 10..].split(',').next()?.trim();
    let mut parts = t.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

pub fn probe_duration(ffmpeg: &Path, file: &Path) -> Option<f64> {
    let out = quiet_command(ffmpeg).arg("-hide_banner").arg("-i").arg(file).output().ok()?;
    parse_duration(&String::from_utf8_lossy(&out.stderr))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(os: Os) -> RecordPlan {
        RecordPlan {
            os,
            mode: Mode::Screen,
            target: Target::FullScreen,
            fps: 30,
            cursor: true,
            mic: None,
            system_audio: None,
            cam: None,
            cam_size: String::new(),
            cam_fps: 0,
            cam_effects: Vec::new(),
            mic_denoise: false,
            separate_audio: false,
            grab: GrabOpts::default(),
            max_size_mb: 0,
            pip: Pip::default(),
            frame_width: Some(1920),
            codec: VCodec::X264,
            quality: Quality::Medium,
            webm: false,
            display: ":99".into(),
            max_duration_secs: 0,
            output: Output::File(PathBuf::from("out.mkv")),
            scene: None,
        }
    }

    fn joined(p: &RecordPlan) -> String {
        build_record_args(p).unwrap().join(" ")
    }

    #[test]
    fn linux_fullscreen() {
        let j = joined(&plan(Os::Linux));
        assert!(j.contains("-f x11grab -draw_mouse 1 -framerate 30 -i :99"));
        assert!(j.contains("-map [vout] -c:v libx264"));
        assert!(j.ends_with("-f matroska out.mkv"));
        assert!(!j.contains("-nostdin"));
    }

    #[test]
    fn linux_region_is_even_and_offset() {
        let mut p = plan(Os::Linux);
        p.target = Target::Region(Rect { x: 10, y: 20, w: 641, h: 481 });
        let j = joined(&p);
        assert!(j.contains("-video_size 640x480 -i :99+10,20"), "{j}");
    }

    #[test]
    fn windows_region_and_mixed_audio() {
        let mut p = plan(Os::Windows);
        p.target = Target::Region(Rect { x: -1920, y: 0, w: 800, h: 600 });
        p.mic = Some("Microfon".into());
        p.system_audio = Some("Stereo Mix".into());
        let j = joined(&p);
        assert!(j.contains("-offset_x -1920 -offset_y 0 -video_size 800x600 -i desktop"));
        assert!(j.contains("-f dshow -i audio=Microfon"));
        assert!(j.contains("[1:a][2:a]amix=inputs=2"));
        assert!(j.contains("-map [aout] "));
    }

    #[test]
    fn macos_region_uses_crop_and_pip_overlay() {
        let mut p = plan(Os::MacOs);
        p.mode = Mode::ScreenAndCam;
        p.target = Target::Region(Rect { x: 5, y: 6, w: 100, h: 50 });
        let j = joined(&p);
        assert!(j.contains("-i Capture screen 0:none"));
        assert!(j.contains("[0:v]crop=100:50:5:6[scr]"));
        assert!(j.contains("[1:v]scale=422:-2[cam]"));
        assert!(j.contains("[scr][cam]overlay=W-w-24:H-h-24[mix]"));
    }

    #[test]
    fn audio_only_needs_a_source() {
        let mut p = plan(Os::Linux);
        p.mode = Mode::AudioOnly;
        assert!(build_record_args(&p).is_err());
        p.mic = Some("default".into());
        let j = joined(&p);
        assert!(!j.contains("x11grab") && j.contains("-map 0:a -c:a aac"));
    }

    #[test]
    fn rtmp_and_replay_outputs() {
        let mut p = plan(Os::Linux);
        p.output = Output::Rtmp("http://x".into());
        assert!(build_record_args(&p).is_err());
        p.output = Output::Rtmp("rtmp://live.example/app/key".into());
        assert!(joined(&p).ends_with("-f flv rtmp://live.example/app/key"));
        p.output = Output::Replay { dir: PathBuf::from("d"), seg_secs: 5, count: 7 };
        let j = joined(&p);
        assert!(j.contains("-segment_time 5 -segment_wrap 7"));
    }

    #[test]
    fn multi_rtmp_uses_tee_and_rejects_injection() {
        let mut p = plan(Os::Linux);
        p.output = Output::Rtmp("rtmp://a/live/1, rtmps://b/live/2".into());
        let j = joined(&p);
        assert!(j.ends_with("-flags +global_header -f tee [f=flv:onfail=ignore]rtmp://a/live/1|[f=flv:onfail=ignore]rtmps://b/live/2"), "{j}");
        p.output = Output::Rtmp("rtmp://a/x|[f=null]/etc/x".into());
        assert!(build_record_args(&p).is_err());
    }

    #[test]
    fn camera_effects_circle_sources_and_format() {
        let mut p = plan(Os::Linux);
        p.mode = Mode::ScreenAndCam;
        p.cam = Some("/dev/video2".into());
        p.cam_size = "1280x720".into();
        p.cam_fps = 30;
        p.cam_effects = vec!["mirror".into(), "sepia".into()];
        p.pip.circle = true;
        let j = joined(&p);
        assert!(j.contains("-f v4l2 -video_size 1280x720 -framerate 30 -i /dev/video2"), "{j}");
        assert!(j.contains("[1:v]hflip,colorchannelmixer=.393") && j.contains("scale=422:422,format=yuva420p,geq="), "{j}");
        p.cam_effects = vec!["nu-exista".into()];
        assert!(build_record_args(&p).is_err());
        p.cam_effects.clear();
        p.cam_size = "1280x720;rm".into();
        assert!(build_record_args(&p).is_err());
        p.cam_size.clear();
        p.cam = Some("/tmp/demo.MP4".into());
        // pe Windows calea se face absolută (D:/tmp/…), de aceea nu se compară prefixul
        let j = joined(&p);
        assert!(j.contains("-re -stream_loop -1 -i ") && j.contains("/tmp/demo.MP4"), "{j}");
        p.cam = Some("rtsp://cam.local/stream".into());
        assert!(joined(&p).contains("-i rtsp://cam.local/stream"));
        assert_eq!(cam_source_kind("Integrated Camera"), CamSource::Device);
        assert_eq!(cam_source_kind("sigla.png"), CamSource::Image);
    }

    #[test]
    fn virtual_cam_and_netcam_outputs() {
        let mut p = plan(Os::Linux);
        p.mic = Some("default".into());
        p.output = Output::VirtualCam("/dev/video10".into());
        let j = joined(&p);
        assert!(j.ends_with("-c:v rawvideo -f v4l2 /dev/video10") && !j.contains("pulse"), "{j}");
        p.output = Output::VirtualCam("/etc/passwd".into());
        assert!(build_record_args(&p).is_err());
        p.output = Output::MjpegPipe;
        let j = joined(&p);
        assert!(j.contains("format=yuvj420p") && j.ends_with("-c:v mjpeg -q:v 6 -f image2pipe pipe:1"), "{j}");
        let mut w = plan(Os::Windows);
        w.output = Output::VirtualCam("/dev/video10".into());
        assert!(build_record_args(&w).is_err());
        let ph = build_photo_args(Os::Linux, "", "", 0, &["gray".into()], Path::new("/t/o.png")).unwrap().join(" ");
        assert!(ph.contains("-f v4l2 -i /dev/video0 -vf hue=s=0 -ss 0.5 -frames:v 1"), "{ph}");
    }

    #[test]
    fn audio_denoise_separate_tracks_file_sources_and_limits() {
        let mut p = plan(Os::Linux);
        p.mic = Some("default".into());
        p.system_audio = Some("/tmp/muzica.MP3".into());
        p.mic_denoise = true;
        let j = joined(&p);
        assert!(j.contains("-re -stream_loop -1 -i ") && j.contains("/tmp/muzica.MP3"), "{j}");
        assert!(j.contains("[1:a]highpass=f=80,afftdn=nf=-25[mic];[mic][2:a]amix=inputs=2"), "{j}");
        assert!(j.contains("-map [vout] -map [aout] "), "{j}");
        p.separate_audio = true;
        p.max_size_mb = 10;
        let j = joined(&p);
        assert!(j.contains("-map [vout] -map [mic] -map 2:a ") && !j.contains("amix"), "{j}");
        assert!(j.contains("-fs 10485760 "), "{j}");
        // Pistele separate nu au sens la un flux live: acolo se mixează.
        p.output = Output::Rtmp("rtmp://a/b".into());
        assert!(joined(&p).contains("amix"));
    }

    #[test]
    fn follow_mouse_region_border_and_true_lossless() {
        let mut p = plan(Os::Linux);
        p.target = Target::Region(Rect { x: 0, y: 0, w: 640, h: 480 });
        p.grab = GrabOpts { follow_mouse: true, show_region: true };
        p.codec = VCodec::X264Rgb;
        let j = joined(&p);
        assert!(j.contains("-follow_mouse centered -show_region 1 -video_size 640x480"), "{j}");
        assert!(j.contains("format=bgr0[vout]") && j.contains("-c:v libx264rgb -preset ultrafast -qp 0"), "{j}");
        p.output = Output::Rtmp("rtmp://a/b".into());
        assert!(build_record_args(&p).is_err(), "RGB fără pierderi nu se transmite prin RTMP");
    }

    #[test]
    fn native_pcm_audio_source() {
        let mut p = plan(Os::Windows);
        p.system_audio = Some(pcm_marker(50123, 48000, 2));
        let j = joined(&p);
        assert!(j.contains("-f s16le -ar 48000 -ac 2 -i tcp://127.0.0.1:50123"), "{j}");
        assert!(!j.contains("dshow -i audio=pcm"));
    }

    #[test]
    fn codec_resolution_falls_back() {
        let only_mpeg4: HashSet<String> = ["mpeg4".to_string()].into();
        assert_eq!(resolve_codec(Encoder::Nvenc, Container::Mp4, &only_mpeg4), VCodec::Mpeg4);
        assert_eq!(resolve_codec(Encoder::Auto, Container::Webm, &only_mpeg4), VCodec::Vp9);
        let both: HashSet<String> = ["libx264".to_string(), "h264_nvenc".to_string()].into();
        assert_eq!(resolve_codec(Encoder::Nvenc, Container::Mkv, &both), VCodec::Nvenc);
        assert_eq!(resolve_codec(Encoder::Auto, Container::Mp4, &both), VCodec::X264);
    }

    #[test]
    fn duration_parsing() {
        assert_eq!(parse_duration("  Duration: 00:01:05.50, start: 0.0"), Some(65.5));
        assert_eq!(parse_duration("Duration: N/A, bitrate"), None);
    }
}
