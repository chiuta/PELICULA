// SPDX-License-Identifier: Apache-2.0
//! Motorul de înregistrare: pornește/oprește FFmpeg, gestionează pauzele ca
//! segmente și lipește rezultatul fără recodificare.

use crate::config::{AudioSource, Container, Settings};
use crate::ffmpeg::{self, Mode, Output, RecordPlan, Target};
use crate::tr;
use crate::{devices, quiet_command, random_hex, screens, Os};
use anyhow::{anyhow, bail, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

/// Ce fel de sesiune se cere.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Înregistrare obișnuită într-un fișier.
    File,
    /// Flux live către un server RTMP.
    Stream(String),
    /// Tampon circular („salvează ultimele N secunde”).
    Replay,
    /// Cameră virtuală (Linux, v4l2loopback): imaginea apare ca o cameră în alte programe.
    VirtualCam,
    /// Cameră de rețea: MJPEG prin HTTP pentru browser, VLC etc.
    NetCam,
}

/// Tot ce trebuie pentru a porni o sesiune.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub ffmpeg: PathBuf,
    pub plan: RecordPlan,
    pub final_path: Option<PathBuf>,
    pub replay_seconds: u32,
    pub netcam_port: u16,
    pub lan: bool,
    /// Camera de rețea prin HTTPS.
    pub tls: bool,
}

/// Aduce o zonă în interiorul desktopului (FFmpeg refuză capturile care ies din ecran).
pub fn clamp_rect(r: crate::ffmpeg::Rect, bounds: crate::ffmpeg::Rect) -> crate::ffmpeg::Rect {
    let x = r.x.clamp(bounds.x, bounds.x + bounds.w as i32 - 2);
    let y = r.y.clamp(bounds.y, bounds.y + bounds.h as i32 - 2);
    let w = r.w.min((bounds.x + bounds.w as i32 - x) as u32).max(2);
    let h = r.h.min((bounds.y + bounds.h as i32 - y) as u32).max(2);
    crate::ffmpeg::Rect { x, y, w, h }
}

#[derive(Debug, Clone)]
pub struct Request {
    pub mode: Mode,
    pub target: Target,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Recording,
    Paused,
    Finished,
}

const REPLAY_SEG_SECS: u32 = 5;
/// Sursă audio specială: sunetul sistemului capturat de PELICULA (WASAPI pe Windows).
pub const NATIVE_AUDIO: &str = "pelicula-nativ";
/// Sursă audio de probă: un ton de 440 Hz generat intern (verifică lanțul PCM pe orice sistem).
pub const TEST_TONE: &str = "pelicula-ton";

/// Producătorul de eșantioane al unei surse PCM interne.
enum PcmSource {
    Loopback(pelicula_audio::LoopbackHandle),
    Tone(std::sync::Arc<std::sync::atomic::AtomicBool>),
}

struct PcmFeed {
    server: pelicula_audio::PcmServer,
    source: PcmSource,
}

impl PcmFeed {
    fn start(kind: &str) -> Result<(PcmFeed, String)> {
        let format =
            if kind == NATIVE_AUDIO { pelicula_audio::default_output_format()? } else { pelicula_audio::PcmFormat { sample_rate: 48_000, channels: 2 } };
        let server = pelicula_audio::PcmServer::start(format)?;
        let writer = server.writer();
        let source = if kind == NATIVE_AUDIO {
            PcmSource::Loopback(pelicula_audio::start_system_audio(writer, format)?)
        } else {
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let flag = stop.clone();
            std::thread::spawn(move || {
                let mut n = 0u64;
                while !flag.load(std::sync::atomic::Ordering::Relaxed) {
                    // 10 ms de ton pe ciclu, în timp real.
                    let mut buf = Vec::with_capacity(960);
                    for _ in 0..480 {
                        let v = ((n as f64 * 440.0 * std::f64::consts::TAU / 48_000.0).sin() * 9000.0) as i16;
                        buf.extend([v, v]);
                        n += 1;
                    }
                    writer.write(&buf);
                    std::thread::sleep(Duration::from_millis(10));
                }
            });
            PcmSource::Tone(stop)
        };
        let marker = ffmpeg::pcm_marker(server.port(), format.sample_rate, format.channels);
        Ok((PcmFeed { server, source }, marker))
    }

    fn stop(self) {
        match self.source {
            PcmSource::Loopback(h) => h.stop(),
            PcmSource::Tone(flag) => flag.store(true, std::sync::atomic::Ordering::Relaxed),
        }
        let _ = self.server.stop();
    }
}
/// Sub acest prag nu se pornește o înregistrare.
const MIN_FREE_START: u64 = 300 * 1024 * 1024;
/// Sub acest prag o înregistrare în curs trebuie oprită, cât încă se mai poate finaliza.
const MIN_FREE_RUNNING: u64 = 120 * 1024 * 1024;

/// Spațiul liber (octeți) pe discul unui dosar, dacă poate fi aflat.
pub fn free_space(dir: &Path) -> Option<u64> {
    let mut probe = dir;
    while !probe.exists() {
        probe = probe.parent()?;
    }
    fs4::available_space(probe).ok()
}

/// Rezolvă setările și cererea într-un plan concret pentru platforma curentă.
pub fn prepare(settings: &Settings, req: &Request) -> Result<Prepared> {
    prepare_scene(settings, req, None)
}

/// Ca `prepare`, dar imaginea vine dintr-o scenă (compoziție liberă) când aceasta este dată.
/// Sunetul, codificatorul, limitele și felul sesiunii rămân cele din setări și din cerere.
pub fn prepare_scene(settings: &Settings, req: &Request, scene: Option<&crate::scene::Scene>) -> Result<Prepared> {
    crate::control::ensure_free()?;
    let os = Os::current();
    let ffmpeg_path = ffmpeg::locate(settings)?;
    let encoders = ffmpeg::probe_encoders(&ffmpeg_path);
    let display = screens::effective_display(&settings.display);
    let needs_screen = match scene {
        Some(sc) => sc.has_screen(),
        None => matches!(req.mode, Mode::Screen | Mode::ScreenAndCam),
    };
    if needs_screen && os == Os::Linux && screens::is_wayland() && std::env::var_os("PELICULA_ALLOW_WAYLAND").is_none() {
        bail!("{}", tr!("sesiunea rulează pe Wayland, unde captura X11 nu vede ferestrele native. Porniți o sesiune X11 (Xorg) sau setați PELICULA_ALLOW_WAYLAND=1 pentru a încerca oricum."));
    }

    let monitors = if needs_screen { screens::list_monitors(os, &display, Some(&ffmpeg_path)) } else { Vec::new() };
    let mut target = req.target.clone();
    if let Target::Monitor { index, rect: None } = &target {
        let m = monitors.iter().find(|m| m.index == *index).ok_or_else(|| anyhow!("{}", tr!("monitorul {} nu există", index + 1)))?;
        target = Target::Monitor { index: *index, rect: m.rect };
    }
    if os == Os::Linux {
        if let Target::Window(title) = &target {
            let r = screens::linux_window_rect(title, &display)
                .ok_or_else(|| anyhow!("{}", tr!("nu am găsit fereastra „{}” (este nevoie de utilitarul xwininfo)", title)))?;
            target = Target::Region(r);
        }
    }
    if let (Target::Region(r), Some(bounds)) = (&target, screens::desktop_bounds(&monitors)) {
        target = Target::Region(clamp_rect(*r, bounds));
    }
    let frame_width = match &target {
        Target::Region(r) | Target::Monitor { rect: Some(r), .. } => Some(r.w),
        _ => screens::desktop_bounds(&monitors).map(|r| r.w),
    };

    let need_devices = settings.mic == AudioSource::Default || settings.system_audio == AudioSource::Default;
    let devs = if need_devices && os != Os::Linux { devices::list(os, &ffmpeg_path) } else { devices::Devices::default() };
    let mic = devices::resolve_mic(os, &settings.mic, &devs)?;
    // Pe Windows, dacă nu există un dispozitiv de buclă, sunetul sistemului se ia nativ (WASAPI).
    let system_audio = match devices::resolve_system_audio(os, &settings.system_audio, &devs) {
        Ok(v) => v,
        Err(_) if os == Os::Windows && settings.system_audio == AudioSource::Default => Some(NATIVE_AUDIO.to_string()),
        Err(e) => return Err(e),
    };

    let webm = settings.container == Container::Webm;
    let mut codec = ffmpeg::resolve_codec(settings.encoder, settings.container, &encoders);
    // „Fără pierderi” înseamnă fără pierderi: RGB, fără subeșantionarea culorii.
    let to_disk = matches!(req.kind, Kind::File | Kind::Replay);
    if settings.quality == crate::config::Quality::Lossless && codec == ffmpeg::VCodec::X264 && to_disk && encoders.contains("libx264rgb") {
        codec = ffmpeg::VCodec::X264Rgb;
    }
    if to_disk {
        if let Some(free) = free_space(&settings.output_dir) {
            if free < MIN_FREE_START {
                bail!("{}", tr!("spațiu insuficient pe disc ({} MiB liberi); eliberați spațiu sau alegeți alt dosar de ieșire", free / 1024 / 1024));
            }
        }
    }
    let (prefix, ext) = match req.mode {
        _ if scene.is_some() => ("scena", settings.container.ext()),
        Mode::AudioOnly => ("audio", if webm { "opus" } else { "m4a" }),
        Mode::CamOnly => ("camera", settings.container.ext()),
        _ => ("ecran", settings.container.ext()),
    };
    let final_path = match req.kind {
        Kind::Stream(_) | Kind::VirtualCam | Kind::NetCam => None,
        Kind::Replay => Some(settings.new_output_path("reluare", ext)?),
        Kind::File => Some(settings.new_output_path(prefix, ext)?),
    };
    let output = match &req.kind {
        Kind::Stream(url) => Output::Rtmp(url.clone()),
        Kind::Replay => {
            Output::Replay { dir: PathBuf::new(), seg_secs: REPLAY_SEG_SECS, count: settings.replay_seconds.max(REPLAY_SEG_SECS).div_ceil(REPLAY_SEG_SECS) + 1 }
        }
        Kind::File => Output::File(PathBuf::new()),
        Kind::VirtualCam => Output::VirtualCam(settings.virtual_cam_device.clone()),
        Kind::NetCam => Output::MjpegPipe,
    };
    // Scena: textul devine imagini temporare, iar zonele de ecran sunt aduse în desktop.
    let scene = match scene {
        Some(sc) => {
            let mut sc = sc.resolve(&crate::config::private_tmp()?)?;
            if let Some(bounds) = screens::desktop_bounds(&monitors) {
                sc.clamp_screens(bounds);
            }
            Some(sc)
        }
        None => None,
    };
    let plan = RecordPlan {
        os,
        mode: req.mode,
        target,
        fps: settings.fps.clamp(1, 120),
        cursor: settings.show_cursor,
        mic,
        system_audio,
        cam: Some(settings.webcam_device.clone()),
        cam_size: settings.cam_size.clone(),
        cam_fps: settings.cam_fps,
        cam_effects: settings.cam_effects.clone(),
        mic_denoise: settings.mic_denoise,
        separate_audio: settings.separate_audio,
        grab: ffmpeg::GrabOpts { follow_mouse: settings.follow_mouse, show_region: settings.show_region },
        max_size_mb: settings.max_size_mb,
        pip: settings.pip.clone(),
        frame_width,
        codec,
        quality: settings.quality,
        webm,
        display,
        max_duration_secs: settings.max_duration_secs,
        output,
        scene,
    };
    // Validare timpurie a planului.
    if let Err(e) = ffmpeg::build_record_args(&plan) {
        if let Some(sc) = &plan.scene {
            sc.cleanup();
        }
        return Err(e);
    }
    Ok(Prepared {
        ffmpeg: ffmpeg_path,
        plan,
        final_path,
        replay_seconds: settings.replay_seconds,
        netcam_port: settings.netcam_port,
        lan: settings.share_lan,
        tls: settings.share_tls,
    })
}

pub struct Recorder {
    ffmpeg: PathBuf,
    plan: RecordPlan,
    work: PathBuf,
    segments: Vec<PathBuf>,
    child: Option<Child>,
    state: State,
    seg_started: Instant,
    elapsed: Duration,
    final_path: Option<PathBuf>,
    log: PathBuf,
    replay_seconds: u32,
    netcam: Option<crate::netcam::NetCam>,
    netcam_cfg: (u16, bool),
    netcam_tls: bool,
    pcm: Vec<PcmFeed>,
    spawned: Instant,
    pauses: u32,
}

impl Recorder {
    pub fn start(prepared: Prepared) -> Result<Recorder> {
        let Prepared { ffmpeg, plan, final_path, replay_seconds, netcam_port, lan, tls } = prepared;
        let base = final_path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(std::env::temp_dir);
        let work = base.join(format!(".pelicula-{}", random_hex(4)));
        std::fs::create_dir_all(&work).with_context(|| tr!("nu pot crea {}", work.display()))?;
        crate::config::restrict(&work);
        crate::config::clean_private_tmp();
        let log = work.join("ffmpeg.log");
        let mut r = Recorder {
            ffmpeg,
            plan,
            work,
            segments: Vec::new(),
            child: None,
            state: State::Finished,
            seg_started: Instant::now(),
            elapsed: Duration::ZERO,
            final_path,
            log,
            replay_seconds,
            netcam: None,
            netcam_cfg: (netcam_port, lan),
            netcam_tls: tls,
            pcm: Vec::new(),
            spawned: Instant::now(),
            pauses: 0,
        };
        if let Err(e) = r.start_segment() {
            let _ = std::fs::remove_dir_all(&r.work);
            return Err(e);
        }
        Ok(r)
    }

    fn start_segment(&mut self) -> Result<()> {
        let mut plan = self.plan.clone();
        match &mut plan.output {
            Output::File(p) => {
                *p = self.work.join(format!("seg_{:03}.mkv", self.segments.len()));
                self.segments.push(p.clone());
            }
            Output::Replay { dir, .. } => *dir = self.work.clone(),
            Output::Rtmp(_) | Output::VirtualCam(_) | Output::MjpegPipe => {}
        }
        if plan.max_duration_secs > 0 {
            let left = (plan.max_duration_secs as u64).saturating_sub(self.elapsed.as_secs());
            if left == 0 {
                bail!("{}", tr!("durata maximă a fost atinsă"));
            }
            plan.max_duration_secs = left as u32;
        }
        // Sursele audio interne: câte un server PCM nou pe segment (FFmpeg se conectează o singură dată).
        for slot in [&mut plan.mic, &mut plan.system_audio] {
            if let Some(kind) = slot.as_deref().filter(|k| *k == NATIVE_AUDIO || *k == TEST_TONE).map(|k| k.to_string()) {
                let (feed, marker) = PcmFeed::start(&kind)?;
                self.pcm.push(feed);
                *slot = Some(marker);
            }
        }
        let args = ffmpeg::build_record_args(&plan)?;
        if self.segments.len() <= 1 {
            self.spawned = Instant::now();
        }
        let pipe_out = matches!(plan.output, Output::MjpegPipe);
        let logf = std::fs::OpenOptions::new().create(true).append(true).open(&self.log)?;
        let mut child = quiet_command(&self.ffmpeg)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(if pipe_out { Stdio::piped() } else { Stdio::null() })
            .stderr(Stdio::from(logf))
            .spawn()
            .context(tr!("nu pot porni FFmpeg"))?;
        std::thread::sleep(Duration::from_millis(700));
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                bail!("{}", tr!("FFmpeg s-a oprit imediat:\n{}", self.log_tail()));
            }
        }
        if pipe_out {
            let stdout = child.stdout.take().ok_or_else(|| anyhow!("{}", tr!("FFmpeg nu și-a deschis ieșirea")))?;
            let identity = if self.netcam_tls { Some(crate::share::tls_identity()?) } else { None };
            match crate::netcam::NetCam::start_with(stdout, self.netcam_cfg.0, self.netcam_cfg.1, identity.as_ref()) {
                Ok(cam) => self.netcam = Some(cam),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(e);
                }
            }
        }
        self.child = Some(child);
        self.seg_started = Instant::now();
        self.state = State::Recording;
        Ok(())
    }

    fn stop_child(&mut self) {
        if let Some(mut child) = self.child.take() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(b"q\n");
                let _ = stdin.flush();
            }
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
            if self.state == State::Recording {
                self.elapsed += self.seg_started.elapsed();
            }
        }
        for feed in self.pcm.drain(..) {
            feed.stop();
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Verifică dacă FFmpeg s-a încheiat singur (durată maximă sau eroare).
    pub fn poll(&mut self) -> State {
        if self.state == State::Recording {
            if let Some(child) = self.child.as_mut() {
                if let Ok(Some(_)) = child.try_wait() {
                    self.elapsed += self.seg_started.elapsed();
                    self.child = None;
                    self.state = State::Finished;
                }
            }
        }
        self.state
    }

    pub fn elapsed(&self) -> Duration {
        if self.state == State::Recording {
            self.elapsed + self.seg_started.elapsed()
        } else {
            self.elapsed
        }
    }

    /// Adevărat când discul este aproape plin: apelantul trebuie să oprească acum,
    /// cât mai este loc pentru finalizarea fișierului.
    pub fn low_disk(&self) -> bool {
        matches!(self.plan.output, Output::File(_) | Output::Replay { .. }) && free_space(&self.work).map(|f| f < MIN_FREE_RUNNING).unwrap_or(false)
    }

    /// Timpul scurs de la pornirea capturii primului segment (aproximativ: FFmpeg
    /// are nevoie de o fracțiune de secundă până la primul cadru).
    pub fn since_capture_start(&self) -> Duration {
        self.spawned.elapsed().saturating_sub(Duration::from_millis(150))
    }

    /// De câte ori a fost pusă pe pauză înregistrarea.
    pub fn pauses(&self) -> u32 {
        self.pauses
    }

    /// Colțul din stânga-sus al zonei capturate, în coordonatele ecranului.
    pub fn capture_origin(&self) -> (i32, i32) {
        match &self.plan.target {
            Target::Region(r) | Target::Monitor { rect: Some(r), .. } => (r.x, r.y),
            _ => (0, 0),
        }
    }

    /// Adresa camerei de rețea, dacă sesiunea este una.
    pub fn netcam_url(&self) -> Option<String> {
        self.netcam.as_ref().map(|c| c.url())
    }

    pub fn can_pause(&self) -> bool {
        matches!(self.plan.output, Output::File(_))
    }

    pub fn pause(&mut self) -> Result<()> {
        if !self.can_pause() {
            bail!("{}", tr!("pauza este disponibilă doar la înregistrarea în fișier"));
        }
        if self.poll() == State::Recording {
            self.stop_child();
            self.state = State::Paused;
            self.pauses += 1;
        }
        Ok(())
    }

    pub fn resume(&mut self) -> Result<()> {
        if self.state == State::Paused {
            self.start_segment()?;
        }
        Ok(())
    }

    pub fn log_tail(&self) -> String {
        let text = std::fs::read_to_string(&self.log).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(12)..].join("\n")
    }

    /// Renunță la înregistrare și șterge fișierele temporare.
    pub fn cancel(mut self) {
        self.stop_child();
        if let Some(cam) = self.netcam.take() {
            cam.stop();
        }
        let _ = std::fs::remove_dir_all(&self.work);
    }

    /// Oprește și finalizează. Întoarce fișierul rezultat (nimic pentru flux live).
    pub fn stop(mut self) -> Result<Option<PathBuf>> {
        self.stop_child();
        if let Some(cam) = self.netcam.take() {
            cam.stop();
        }
        self.state = State::Finished;
        let Some(final_path) = self.final_path.clone() else {
            let _ = std::fs::remove_dir_all(&self.work);
            return Ok(None);
        };
        let mut parts: Vec<PathBuf> = match &self.plan.output {
            Output::Replay { .. } => {
                let mut v: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&self.work)?
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().map(|x| x == "mkv").unwrap_or(false))
                    .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
                    .collect();
                v.sort();
                v.into_iter().map(|(_, p)| p).collect()
            }
            _ => self.segments.clone(),
        };
        parts.retain(|p| p.metadata().map(|m| m.len() > 0).unwrap_or(false));
        if parts.is_empty() {
            let tail = self.log_tail();
            let _ = std::fs::remove_dir_all(&self.work);
            bail!("{}", tr!("înregistrarea nu a produs date:\n{}", tail));
        }
        match concat(&self.ffmpeg, &parts, &final_path, &self.work) {
            Ok(()) => {
                let _ = std::fs::remove_dir_all(&self.work);
                crate::config::restrict(&final_path);
                if matches!(self.plan.output, Output::Replay { .. }) {
                    // Segmentele acoperă ceva mai mult decât s-a cerut: se păstrează doar coada.
                    let long = ffmpeg::probe_duration(&self.ffmpeg, &final_path).map(|d| d > self.replay_seconds as f64 + 1.0).unwrap_or(false);
                    if long {
                        let _ = crate::post::keep_tail(&self.ffmpeg, &final_path, self.replay_seconds);
                        crate::config::restrict(&final_path);
                    }
                }
                Ok(Some(final_path))
            }
            Err(e) => {
                // Nu se pierde nimic: segmentul brut rămâne lângă destinație.
                let rescue = final_path.with_extension("mkv");
                if parts.len() == 1 && std::fs::rename(&parts[0], &rescue).is_ok() {
                    let _ = std::fs::remove_dir_all(&self.work);
                    return Ok(Some(rescue));
                }
                Err(e.context(format!("segmentele brute au rămas în {}", self.work.display())))
            }
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // Imaginile temporare ale scenei (textul desenat) nu mai sunt necesare.
        if let Some(sc) = &self.plan.scene {
            sc.cleanup();
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Lipește segmente fără recodificare și le pune în containerul final.
pub fn concat(ffmpeg: &Path, parts: &[PathBuf], dest: &Path, work: &Path) -> Result<()> {
    let mut cmd = quiet_command(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
    if parts.len() == 1 {
        cmd.arg("-i").arg(&parts[0]);
    } else {
        let list = work.join("list.txt");
        let mut text = String::new();
        for p in parts {
            let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
            let s = abs.to_string_lossy().replace('\\', "/").replace('\'', "'\\''");
            text.push_str(&format!("file '{s}'\n"));
        }
        std::fs::write(&list, text)?;
        cmd.args(["-f", "concat", "-safe", "0", "-i"]).arg(&list);
    }
    // „-map 0”: se păstrează toate pistele (altfel FFmpeg ar alege o singură pistă audio).
    cmd.args(["-map", "0", "-c", "copy"]);
    if matches!(dest.extension().and_then(|e| e.to_str()), Some("mp4") | Some("m4a")) {
        cmd.args(["-movflags", "+faststart"]);
    }
    let out = cmd.arg(dest).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        let _ = std::fs::remove_file(dest);
        bail!("{}", tr!("finalizarea a eșuat: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// Recuperează înregistrările rămase neterminate după o oprire forțată
/// (pană de curent, proces omorât): lipește segmentele din fiecare dosar
/// temporar `.pelicula-*` din directorul de ieșire într-un fișier `.mkv`.
pub fn recover_orphans(settings: &Settings) -> Result<(Vec<PathBuf>, usize)> {
    crate::control::ensure_free()?;
    if crate::control::current().is_some() {
        bail!("{}", tr!("o înregistrare este în curs în acest proces"));
    }
    let ffmpeg_path = ffmpeg::locate(settings)?;
    let mut recovered = Vec::new();
    let mut too_fresh = 0usize;
    let Ok(entries) = std::fs::read_dir(&settings.output_dir) else { return Ok((recovered, 0)) };
    for dir in entries.filter_map(|e| e.ok()).map(|e| e.path()) {
        let is_work = dir.is_dir() && dir.file_name().map(|n| n.to_string_lossy().starts_with(".pelicula-")).unwrap_or(false);
        if !is_work {
            continue;
        }
        // Un dosar în care s-a scris în ultimele 15 secunde poate aparține unei
        // înregistrări vii (de pildă a altui profil cu același dosar de ieșire): nu se atinge.
        let fresh = std::fs::read_dir(&dir)
            .map(|rd| rd.filter_map(|e| e.ok()).filter_map(|e| e.metadata().ok()?.modified().ok()?.elapsed().ok()).any(|age| age.as_secs() < 15))
            .unwrap_or(true);
        if fresh {
            too_fresh += 1;
            continue;
        }
        let mut parts: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&dir)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x == "mkv").unwrap_or(false) && p.metadata().map(|m| m.len() > 0).unwrap_or(false))
            .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
            .collect();
        parts.sort();
        let parts: Vec<PathBuf> = parts.into_iter().map(|(_, p)| p).collect();
        if parts.is_empty() {
            let _ = std::fs::remove_dir_all(&dir);
            continue;
        }
        let dest = settings.new_output_path("recuperat", "mkv")?;
        // Un segment întrerupt brusc poate avea indexul lipsă; copierea de fluxuri îl reface.
        if concat(&ffmpeg_path, &parts, &dest, &dir).is_ok() {
            crate::config::restrict(&dest);
            let _ = std::fs::remove_dir_all(&dir);
            recovered.push(dest);
        }
    }
    Ok((recovered, too_fresh))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffmpeg::Rect;

    #[test]
    fn regions_are_clamped_into_the_desktop() {
        let b = Rect { x: 0, y: 0, w: 1920, h: 1080 };
        assert_eq!(clamp_rect(Rect { x: 1800, y: 1000, w: 500, h: 500 }, b), Rect { x: 1800, y: 1000, w: 120, h: 80 });
        assert_eq!(clamp_rect(Rect { x: -50, y: -10, w: 100, h: 100 }, b), Rect { x: 0, y: 0, w: 100, h: 100 });
        assert_eq!(clamp_rect(Rect { x: 5000, y: 5000, w: 10, h: 10 }, b), Rect { x: 1918, y: 1078, w: 2, h: 2 });
        let neg = Rect { x: -1280, y: 0, w: 3200, h: 1080 };
        assert_eq!(clamp_rect(Rect { x: -1280, y: 0, w: 800, h: 600 }, neg).x, -1280);
    }
}
