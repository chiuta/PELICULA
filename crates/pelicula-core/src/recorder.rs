// SPDX-License-Identifier: Apache-2.0
//! Motorul de înregistrare: pornește/oprește FFmpeg, gestionează pauzele ca
//! segmente și lipește rezultatul fără recodificare.

use crate::config::{AudioSource, Container, Settings};
use crate::ffmpeg::{self, Mode, Output, RecordPlan, Target};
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

/// Rezolvă setările și cererea într-un plan concret pentru platforma curentă.
pub fn prepare(settings: &Settings, req: &Request) -> Result<(PathBuf, RecordPlan, Option<PathBuf>)> {
    let os = Os::current();
    let ffmpeg_path = ffmpeg::locate(settings)?;
    let encoders = ffmpeg::probe_encoders(&ffmpeg_path);
    let display = screens::effective_display(&settings.display);
    let needs_screen = matches!(req.mode, Mode::Screen | Mode::ScreenAndCam);
    if needs_screen && os == Os::Linux && screens::is_wayland() && std::env::var_os("PELICULA_ALLOW_WAYLAND").is_none() {
        bail!(
            "sesiunea rulează pe Wayland, unde captura X11 nu vede ferestrele native. \
             Porniți o sesiune X11 (Xorg) sau setați PELICULA_ALLOW_WAYLAND=1 pentru a încerca oricum."
        );
    }

    let monitors = if needs_screen { screens::list_monitors(os, &display, Some(&ffmpeg_path)) } else { Vec::new() };
    let mut target = req.target.clone();
    if let Target::Monitor { index, rect: None } = &target {
        let m = monitors.iter().find(|m| m.index == *index).ok_or_else(|| anyhow!("monitorul {} nu există", index + 1))?;
        target = Target::Monitor { index: *index, rect: m.rect };
    }
    if os == Os::Linux {
        if let Target::Window(title) = &target {
            let r =
                screens::linux_window_rect(title, &display).ok_or_else(|| anyhow!("nu am găsit fereastra „{title}” (este nevoie de utilitarul xwininfo)"))?;
            target = Target::Region(r);
        }
    }
    let frame_width = match &target {
        Target::Region(r) | Target::Monitor { rect: Some(r), .. } => Some(r.w),
        _ => screens::desktop_bounds(&monitors).map(|r| r.w),
    };

    let need_devices = settings.mic == AudioSource::Default || settings.system_audio == AudioSource::Default;
    let devs = if need_devices && os != Os::Linux { devices::list(os, &ffmpeg_path) } else { devices::Devices::default() };
    let mic = devices::resolve_mic(os, &settings.mic, &devs)?;
    let system_audio = devices::resolve_system_audio(os, &settings.system_audio, &devs)?;

    let webm = settings.container == Container::Webm;
    let codec = ffmpeg::resolve_codec(settings.encoder, settings.container, &encoders);
    let (prefix, ext) = match req.mode {
        Mode::AudioOnly => ("audio", if webm { "opus" } else { "m4a" }),
        Mode::CamOnly => ("camera", settings.container.ext()),
        _ => ("ecran", settings.container.ext()),
    };
    let final_path = match req.kind {
        Kind::Stream(_) => None,
        Kind::Replay => Some(settings.new_output_path("reluare", ext)?),
        Kind::File => Some(settings.new_output_path(prefix, ext)?),
    };
    let output = match &req.kind {
        Kind::Stream(url) => Output::Rtmp(url.clone()),
        Kind::Replay => {
            Output::Replay { dir: PathBuf::new(), seg_secs: REPLAY_SEG_SECS, count: settings.replay_seconds.max(REPLAY_SEG_SECS).div_ceil(REPLAY_SEG_SECS) + 1 }
        }
        Kind::File => Output::File(PathBuf::new()),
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
        pip: settings.pip.clone(),
        frame_width,
        codec,
        quality: settings.quality,
        webm,
        display,
        max_duration_secs: settings.max_duration_secs,
        output,
    };
    // Validare timpurie a planului.
    ffmpeg::build_record_args(&plan)?;
    Ok((ffmpeg_path, plan, final_path))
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
}

impl Recorder {
    pub fn start(ffmpeg: PathBuf, plan: RecordPlan, final_path: Option<PathBuf>) -> Result<Recorder> {
        let base = final_path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(std::env::temp_dir);
        let work = base.join(format!(".pelicula-{}", random_hex(4)));
        std::fs::create_dir_all(&work).with_context(|| format!("nu pot crea {}", work.display()))?;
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
            Output::Rtmp(_) => {}
        }
        if plan.max_duration_secs > 0 {
            let left = (plan.max_duration_secs as u64).saturating_sub(self.elapsed.as_secs());
            if left == 0 {
                bail!("durata maximă a fost atinsă");
            }
            plan.max_duration_secs = left as u32;
        }
        let args = ffmpeg::build_record_args(&plan)?;
        let logf = std::fs::OpenOptions::new().create(true).append(true).open(&self.log)?;
        let mut child = quiet_command(&self.ffmpeg)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::from(logf))
            .spawn()
            .context("nu pot porni FFmpeg")?;
        std::thread::sleep(Duration::from_millis(700));
        if let Ok(Some(status)) = child.try_wait() {
            if !status.success() {
                bail!("FFmpeg s-a oprit imediat:\n{}", self.log_tail());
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

    pub fn can_pause(&self) -> bool {
        matches!(self.plan.output, Output::File(_))
    }

    pub fn pause(&mut self) -> Result<()> {
        if !self.can_pause() {
            bail!("pauza este disponibilă doar la înregistrarea în fișier");
        }
        if self.poll() == State::Recording {
            self.stop_child();
            self.state = State::Paused;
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
        let _ = std::fs::remove_dir_all(&self.work);
    }

    /// Oprește și finalizează. Întoarce fișierul rezultat (nimic pentru flux live).
    pub fn stop(mut self) -> Result<Option<PathBuf>> {
        self.stop_child();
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
            bail!("înregistrarea nu a produs date:\n{tail}");
        }
        match concat(&self.ffmpeg, &parts, &final_path, &self.work) {
            Ok(()) => {
                let _ = std::fs::remove_dir_all(&self.work);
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
    cmd.args(["-c", "copy"]);
    if matches!(dest.extension().and_then(|e| e.to_str()), Some("mp4") | Some("m4a")) {
        cmd.args(["-movflags", "+faststart"]);
    }
    let out = cmd.arg(dest).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        let _ = std::fs::remove_file(dest);
        bail!("finalizarea a eșuat: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}
