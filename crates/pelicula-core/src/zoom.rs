// SPDX-License-Identifier: Apache-2.0
//! Auto-zoom în stil „demonstrație”: la fiecare clic imaginea se apropie lin de locul respectiv, rămâne
//! acolo cât durează acțiunea și revine la imaginea întreagă. Mișcarea este netezită exponențial, ca să
//! nu sară; decuparea se schimbă în timp prin `sendcmd`, apoi imaginea se aduce la mărimea originală.

use crate::quiet_command;
use crate::tr;
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub t: f64,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Factorul de apropiere (1,2–4).
    pub zoom: f64,
    /// Cât rămâne apropiat după ultimul clic apropiat în timp, în secunde.
    pub hold: f64,
    /// Constanta de timp a netezirii, în secunde (mai mare = mai lin).
    pub smooth: f64,
    /// Pași de comandă pe secundă.
    pub rate: f64,
}

impl Default for Options {
    fn default() -> Options {
        Options { zoom: 1.8, hold: 1.8, smooth: 0.35, rate: 12.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub t: f64,
    pub cx: f64,
    pub cy: f64,
    pub z: f64,
}

/// Țintele nenetezite: ultimul clic activ ține zoom-ul; altfel imaginea întreagă, centrată.
fn target(clicks: &[Click], moves: &[Click], t: f64, o: &Options, w: f64, h: f64) -> (f64, f64, f64) {
    let lead = 0.25; // începe puțin înainte de clic, ca privirea să ajungă la timp
    match clicks.iter().rev().find(|c| c.t - lead <= t && t <= c.t + o.hold) {
        Some(c) => {
            // cât ține zoom-ul, camera urmărește cursorul (dacă a fost înregistrat), nu doar locul clicului
            let cur = moves.iter().rev().find(|m| m.t <= t.max(c.t)).filter(|m| m.t >= c.t - 1.0);
            match cur {
                Some(m) => (m.x, m.y, o.zoom),
                None => (c.x, c.y, o.zoom),
            }
        }
        None => (w / 2.0, h / 2.0, 1.0),
    }
}

/// Traiectoria netezită (centru + zoom) a camerei virtuale.
pub fn path(clicks: &[Click], moves: &[Click], duration: f64, w: f64, h: f64, o: &Options) -> Vec<Frame> {
    let dt = 1.0 / o.rate.max(1.0);
    let k = 1.0 - (-dt / o.smooth.max(0.05)).exp();
    let (mut cx, mut cy, mut z) = (w / 2.0, h / 2.0, 1.0);
    let mut out = Vec::new();
    let mut t = 0.0;
    while t <= duration + dt {
        let (tx, ty, tz) = target(clicks, moves, t, o, w, h);
        cx += (tx - cx) * k;
        cy += (ty - cy) * k;
        z += (tz - z) * k;
        out.push(Frame { t, cx, cy, z });
        t += dt;
    }
    out
}

/// Dreptunghiul decupat (x, y, w, h), pare, în interiorul imaginii.
pub fn crop_of(f: &Frame, w: f64, h: f64) -> (i64, i64, i64, i64) {
    let z = f.z.max(1.0);
    let cw = ((w / z).round() as i64 & !1).clamp(2, w as i64);
    let ch = ((h / z).round() as i64 & !1).clamp(2, h as i64);
    let x = ((f.cx - cw as f64 / 2.0).round() as i64).clamp(0, w as i64 - cw);
    let y = ((f.cy - ch as f64 / 2.0).round() as i64).clamp(0, h as i64 - ch);
    (x, y, cw, ch)
}

/// Fișierul de comenzi pentru `sendcmd`.
pub fn sendcmd(frames: &[Frame], w: f64, h: f64) -> String {
    let mut s = String::new();
    for f in frames {
        let (x, y, cw, ch) = crop_of(f, w, h);
        s.push_str(&format!("{:.3} crop w {cw}, crop h {ch}, crop x {x}, crop y {y};\n", f.t));
    }
    s
}

/// Calea unui fișier așezată într-un filtru FFmpeg, între ghilimele simple: '\\' devine '/', ':' se scapă,
/// iar un apostrof din cale (ex. `TMPDIR` ciudat) închide ghilimelele, se scapă și le redeschide.
pub fn filter_path(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/").replace(':', "\\:").replace('\'', "'\\''")
}

pub struct Report {
    pub dst: PathBuf,
    pub clicks: usize,
}

/// Aplică auto-zoom pe `src`, după clicurile date (secunde de la începutul clipului, coordonate în clip).
pub fn apply(ffmpeg: &Path, src: &Path, clicks: &[Click], moves: &[Click], o: &Options) -> Result<Report> {
    if clicks.is_empty() {
        bail!("{}", tr!("nu există niciun clic pe baza căruia să se facă zoom (înregistrați cu --clicks)"));
    }
    let (Some((vw, vh)), _) = crate::post::probe_streams(ffmpeg, src) else { bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
    let duration = crate::ffmpeg::probe_duration(ffmpeg, src).unwrap_or(0.0);
    if duration <= 0.0 {
        bail!("{}", tr!("nu pot determina durata clipului"));
    }
    let (fw, fh) = (vw as f64, vh as f64);
    let frames = path(clicks, moves, duration, fw, fh, o);
    let tmp = crate::PrivateDir::new("zoom")?;
    let cmd = tmp.path().join("comenzi.txt");
    std::fs::write(&cmd, sendcmd(&frames, fw, fh))?;
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let dst = crate::post::derived(src, "zoom", ext);
    let cmd_s = filter_path(&cmd);
    let vf = format!("sendcmd=f='{cmd_s}',crop=w=iw:h=ih:x=0:y=0:exact=1,scale={vw}:{vh}:flags=bicubic,setsar=1");
    let mut a: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
        "-i".into(),
        crate::config::absolute(src).to_string_lossy().into_owned(),
        "-vf".into(),
        vf,
        "-map".into(),
        "0:v".into(),
        "-map".into(),
        "0:a?".into(),
    ];
    if ext == "webm" {
        a.extend(["-c:v", "libvpx-vp9", "-crf", "28", "-b:v", "0"].map(String::from));
    } else {
        a.extend(["-c:v", "libx264", "-preset", "veryfast", "-crf", "19", "-pix_fmt", "yuv420p"].map(String::from));
    }
    a.extend(["-c:a".to_string(), "copy".to_string(), dst.to_string_lossy().into_owned()]);
    let o = quiet_command(ffmpeg).args(&a).stdin(Stdio::null()).output()?;
    if !o.status.success() {
        let _ = std::fs::remove_file(&dst);
        bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    crate::config::restrict(&dst);
    Ok(Report { dst, clicks: clicks.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    const O: Options = Options { zoom: 2.0, hold: 1.0, smooth: 0.3, rate: 10.0 };

    #[test]
    fn camera_zooms_towards_click_and_returns_smoothly() {
        let clicks = [Click { t: 2.0, x: 1500.0, y: 200.0 }];
        let p = path(&clicks, &[], 8.0, 1920.0, 1080.0, &O);
        let at = |t: f64| p.iter().min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs())).copied().unwrap();
        assert!((at(0.5).z - 1.0).abs() < 1e-9, "before the click: no zoom");
        assert!(at(2.8).z > 1.7 && at(2.8).cx > 1300.0, "during: zoomed on the click");
        assert!(at(7.5).z < 1.05 && (at(7.5).cx - 960.0).abs() < 60.0, "long after: back to full frame");
        // smooth: no step bigger than a fraction of the full change between two samples
        assert!(p.windows(2).all(|w| (w[1].z - w[0].z).abs() < 0.45));
    }

    #[test]
    fn camera_follows_the_recorded_cursor_while_zoomed() {
        let clicks = [Click { t: 2.0, x: 400.0, y: 300.0 }];
        let moves: Vec<Click> = (0..20).map(|i| Click { t: 2.0 + i as f64 * 0.05, x: 400.0 + i as f64 * 60.0, y: 300.0 }).collect();
        let with = path(&clicks, &moves, 6.0, 1920.0, 1080.0, &O);
        let without = path(&clicks, &[], 6.0, 1920.0, 1080.0, &O);
        let at = |p: &[Frame], t: f64| p.iter().min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs())).copied().unwrap();
        assert!(at(&with, 2.9).cx > at(&without, 2.9).cx + 100.0, "the camera moves right with the cursor");
    }

    #[test]
    fn crop_is_even_and_stays_inside_the_frame() {
        let f = Frame { t: 0.0, cx: 1900.0, cy: 1070.0, z: 2.5 };
        let (x, y, w, h) = crop_of(&f, 1920.0, 1080.0);
        assert!(w % 2 == 0 && h % 2 == 0);
        assert!(x >= 0 && y >= 0 && x + w <= 1920 && y + h <= 1080);
        assert_eq!(crop_of(&Frame { t: 0.0, cx: 960.0, cy: 540.0, z: 1.0 }, 1920.0, 1080.0), (0, 0, 1920, 1080));
    }

    #[test]
    fn filter_paths_are_escaped_for_windows_colons_and_quotes() {
        assert_eq!(filter_path(Path::new("C:\\Temp\\a b\\c.txt")), "C\\:/Temp/a b/c.txt");
        assert_eq!(filter_path(Path::new("/tmp/it's/c.txt")), "/tmp/it'\\''s/c.txt");
    }

    #[test]
    fn sendcmd_has_one_line_per_step() {
        let p = path(&[Click { t: 1.0, x: 10.0, y: 10.0 }], &[], 2.0, 1280.0, 720.0, &O);
        let s = sendcmd(&p, 1280.0, 720.0);
        assert_eq!(s.lines().count(), p.len());
        assert!(s.lines().next().unwrap().starts_with("0.000 crop w "));
    }
}
