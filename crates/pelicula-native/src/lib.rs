// SPDX-License-Identifier: Apache-2.0
//! PELICULA — motor de captură nativ, fără FFmpeg.
//!
//! Oferă capturi de ecran (PNG) și o înregistrare de bază (AVI cu video MJPEG, fără sunet) atunci când
//! FFmpeg lipsește. Linux/BSD: protocolul X11 (`x11rb`); Windows: GDI; macOS: încă nesuportat.
//!
//! Scris clean-room, numai după standarde publice: protocolul X11 și extensia XFixes, formatul RIFF/AVI,
//! JPEG (prin biblioteca `image`) și documentația Win32 GDI.
//!
//! Testele care au nevoie de un server X11 sunt marcate `#[ignore]`; se rulează așa:
//!
//! ```text
//! Xvfb :81 -screen 0 1280x720x24 -noreset &
//! PELICULA_TEST_DISPLAY=:81 cargo test -p pelicula-native --release -- --ignored
//! ```
//!
//! Cu `PELICULA_TEST_OUT=/un/dosar` fișierele produse sunt păstrate, pentru verificare cu un instrument extern.

pub mod avi;
pub mod pixel;

#[cfg(all(unix, not(target_os = "macos")))]
#[path = "x11.rs"]
mod backend;
#[cfg(windows)]
#[path = "win.rs"]
mod backend;
#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
#[path = "unsupported.rs"]
mod backend;

pub use avi::{is_limit_error, repair, AviLimitReached, AviMjpegWriter};
pub use backend::Grabber;

use anyhow::{bail, Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Un cadru RGBA, 8 biți pe canal, linii de sus în jos, fără umplutură.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    /// Verifică potrivirea dintre dimensiuni și lungimea tamponului.
    pub fn check(&self) -> Result<()> {
        let need = self.width as u64 * self.height as u64 * 4;
        if self.width == 0 || self.height == 0 || self.rgba.len() as u64 != need {
            bail!("{}", tr!("cadru nevalid: {}x{} cu {} octeți (ar trebui {})", self.width, self.height, self.rgba.len(), need));
        }
        Ok(())
    }
}

/// Dimensiunea ecranului. `display` contează doar la X11 (șirul gol înseamnă `$DISPLAY`).
pub fn screen_size(display: &str) -> Result<(u32, u32)> {
    Grabber::open(display)?.size()
}

/// O singură captură, fără cursor. Pentru capturi repetate folosiți [`Grabber`].
pub fn grab(display: &str, region: Option<(i32, i32, u32, u32)>) -> Result<Frame> {
    Grabber::open(display)?.grab(region)
}

/// Salvează cadrul ca PNG.
pub fn save_png(frame: &Frame, path: &Path) -> Result<()> {
    frame.check()?;
    image::save_buffer_with_format(path, &frame.rgba, frame.width, frame.height, image::ExtendedColorType::Rgba8, image::ImageFormat::Png)
        .with_context(|| tr!("nu s-a putut salva imaginea PNG în {}", path.display()).to_string())
}

/// Rezultatul unei înregistrări.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordStats {
    /// Cadre scrise în fișier, inclusiv cele repetate.
    pub frames: u64,
    /// Durata fișierului: `frames / fps`.
    pub duration_secs: f64,
    /// Câte dintre cadre sunt repetări ale celui anterior, fiindcă s-a rămas în urma ceasului.
    pub dropped: u64,
    /// `true` dacă înregistrarea s-a oprit fiindcă fișierul a atins limita AVI (~1,9 GiB); fișierul este valid.
    pub limit_reached: bool,
}

/// Câte cadre trebuiau deja scrise la `elapsed` de la pornire: cadrul `n` este datorat la momentul `n / fps`.
pub fn frames_due(elapsed: Duration, fps: u32) -> u64 {
    (elapsed.as_nanos() * fps as u128 / 1_000_000_000) as u64
}

/// Câte repetări trebuie adăugate după ce s-au scris `written` cadre, ca fișierul să țină pasul cu ceasul.
pub fn duplicates_needed(written: u64, elapsed: Duration, fps: u32) -> u64 {
    frames_due(elapsed, fps).saturating_sub(written)
}

/// Înregistrează ecranul (sau o regiune) în `out`, ca AVI-MJPEG fără sunet, cu cursorul desenat când se poate.
///
/// Se oprește când `stop` devine `true`, după `max_secs` secunde sau când fișierul atinge limita AVI.
/// Ritmul urmează ceasul real: dacă captura și codificarea nu țin pasul, ultimul cadru este repetat
/// (și numărat în `dropped`), astfel încât durata fișierului să fie cea reală.
/// La o eroare de captură apărută pe parcurs fișierul este totuși încheiat corect înainte de a o întoarce.
pub fn record(
    display: &str,
    region: Option<(i32, i32, u32, u32)>,
    fps: u32,
    stop: Arc<AtomicBool>,
    max_secs: Option<u32>,
    out: &Path,
    quality: u8,
) -> Result<RecordStats> {
    let mut grabber = Grabber::open(display)?;
    grabber.set_draw_cursor(true);
    let first = grabber.grab(region)?;
    let mut writer = AviMjpegWriter::create(out, first.width, first.height, fps)?;
    let result = record_loop(&grabber, region, fps, &stop, max_secs, &mut writer, quality, first);
    let finished = writer.finish();
    let (dropped, limit_reached) = result?;
    finished?;
    let frames = writer.frames() as u64;
    Ok(RecordStats { frames, duration_secs: frames as f64 / fps as f64, dropped, limit_reached })
}

/// Bucla de înregistrare; întoarce (cadre repetate, limită atinsă).
#[allow(clippy::too_many_arguments)]
fn record_loop(
    grabber: &Grabber,
    region: Option<(i32, i32, u32, u32)>,
    fps: u32,
    stop: &AtomicBool,
    max_secs: Option<u32>,
    writer: &mut AviMjpegWriter,
    quality: u8,
    first: Frame,
) -> Result<(u64, bool)> {
    let max_frames = max_secs.map(|s| s as u64 * fps as u64);
    let start = Instant::now();
    let mut pending = Some(first);
    let mut written = 0u64;
    let mut dropped = 0u64;
    'outer: loop {
        if stop.load(Ordering::Relaxed) || max_frames.is_some_and(|m| written >= m) {
            break;
        }
        let frame = match pending.take() {
            Some(f) => f,
            None => grabber.grab(region)?,
        };
        match writer.write_frame(&frame, quality) {
            Ok(()) => written += 1,
            Err(e) if is_limit_error(&e) => return Ok((dropped, true)),
            Err(e) => return Err(e),
        }
        // recuperarea întârzierii: repetăm ultimul cadru pentru fiecare interval deja pierdut
        let mut missing = duplicates_needed(written, start.elapsed(), fps);
        if let Some(m) = max_frames {
            missing = missing.min(m - written);
        }
        for _ in 0..missing {
            match writer.repeat_last() {
                Ok(()) => {
                    written += 1;
                    dropped += 1;
                }
                Err(e) if is_limit_error(&e) => return Ok((dropped, true)),
                Err(e) => return Err(e),
            }
        }
        // așteptăm momentul cadrului următor, în pași scurți, ca oprirea să fie promptă
        let due = Duration::from_nanos(written * 1_000_000_000 / fps as u64);
        loop {
            let now = start.elapsed();
            if now >= due {
                break;
            }
            if stop.load(Ordering::Relaxed) {
                break 'outer;
            }
            std::thread::sleep((due - now).min(Duration::from_millis(20)));
        }
    }
    Ok((dropped, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ritmul_dupa_ceas() {
        assert_eq!(frames_due(Duration::from_millis(0), 10), 0);
        assert_eq!(frames_due(Duration::from_millis(99), 10), 0);
        assert_eq!(frames_due(Duration::from_millis(100), 10), 1);
        assert_eq!(frames_due(Duration::from_millis(2050), 10), 20);
        assert_eq!(frames_due(Duration::from_secs(3600), 30), 108_000);
        // la timp: nicio repetare; captură de 350 ms la 10 fps după primul cadru: 2 repetări
        assert_eq!(duplicates_needed(1, Duration::from_millis(40), 10), 0);
        assert_eq!(duplicates_needed(1, Duration::from_millis(350), 10), 2);
        assert_eq!(duplicates_needed(5, Duration::from_millis(100), 10), 0);
    }

    #[test]
    fn cadru_nevalid_este_refuzat() {
        assert!(Frame { width: 2, height: 2, rgba: vec![0; 16] }.check().is_ok());
        assert!(Frame { width: 2, height: 2, rgba: vec![0; 15] }.check().is_err());
        assert!(Frame { width: 0, height: 2, rgba: vec![] }.check().is_err());
    }

    #[test]
    fn png_se_poate_reciti() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.png");
        let frame = Frame { width: 2, height: 1, rgba: vec![255, 0, 0, 255, 0, 128, 255, 255] };
        save_png(&frame, &path).unwrap();
        let back = image::open(&path).unwrap().to_rgba8();
        assert_eq!((back.width(), back.height()), (2, 1));
        assert_eq!(back.into_raw(), frame.rgba);
        assert!(save_png(&Frame { width: 3, height: 1, rgba: vec![0; 4] }, &path).is_err());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn afisaj_inexistent_da_eroare_in_romana() {
        let err = screen_size(":59000").unwrap_err();
        assert!(format!("{err:#}").contains("nu s-a putut deschide conexiunea X11"), "{err:#}");
    }
}
