// SPDX-License-Identifier: Apache-2.0
//! Viteză adaptivă: intervalele în care ecranul stă nemișcat (și nu se întâmplă nicio acțiune) se accelerează automat,
//! iar la fiecare clic sau tastă clipul revine la viteza normală. Un pătrat portocaliu în colț marchează porțiunile
//! accelerate. Imobilitatea se detectează cu `freezedetect` din FFmpeg, deci fără modele și fără rețea.
//!
//! Limite: graful folosește `trim` + `concat`, deci memoria crește cu clipul (ca la `cut` pe segmente necronologice);
//! sunetul accelerat se aude mai subțire (nu se păstrează tonul); „nemișcat” înseamnă fără nicio schimbare de pixeli,
//! deci un cursor care clipește sau un ceas pe ecran împiedică detectarea.

use crate::quiet_command;
use crate::tr;
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg {
    pub a: f64,
    pub b: f64,
    pub speed: f64,
}

/// Citește ieșirea `freezedetect` și întoarce intervalele nemișcate (început, sfârșit).
pub fn parse_freeze(stderr: &str, duration: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut start: Option<f64> = None;
    for line in stderr.lines() {
        if let Some(v) = line.split("freeze_start:").nth(1) {
            start = v.trim().parse().ok();
        } else if let Some(v) = line.split("freeze_end:").nth(1) {
            if let (Some(s), Ok(e)) = (start.take(), v.trim().parse::<f64>()) {
                if e > s {
                    out.push((s, e));
                }
            }
        }
    }
    if let Some(s) = start {
        if duration > s {
            out.push((s, duration));
        }
    }
    out
}

/// Planul: intervalele nemișcate mai lungi de `min_idle`, din care se scad ferestrele din jurul acțiunilor
/// (`guard_before` înainte, `guard_after` după), devin accelerate cu `factor`; restul rămâne la viteza 1.
pub fn plan(freezes: &[(f64, f64)], actions: &[f64], duration: f64, min_idle: f64, factor: f64) -> Vec<Seg> {
    let (before, after) = (0.4, 0.8);
    let mut fast: Vec<(f64, f64)> = Vec::new();
    for &(s, e) in freezes {
        let (s, e) = (s.max(0.0), e.min(duration));
        // părțile din [s,e] care nu cad într-o fereastră de acțiune
        let mut pieces = vec![(s, e)];
        for &t in actions.iter().filter(|t| t.is_finite()) {
            let (w0, w1) = (t - before, t + after);
            pieces = pieces
                .into_iter()
                .flat_map(|(a, b)| {
                    if w1 <= a || w0 >= b {
                        vec![(a, b)]
                    } else {
                        let mut v = Vec::new();
                        if w0 > a {
                            v.push((a, w0));
                        }
                        if w1 < b {
                            v.push((w1, b));
                        }
                        v
                    }
                })
                .collect();
        }
        fast.extend(pieces.into_iter().filter(|(a, b)| b - a >= min_idle));
    }
    fast.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut segs = Vec::new();
    let mut cur = 0.0;
    for (a, b) in fast {
        if a < cur {
            continue;
        }
        if a - cur > 0.04 {
            segs.push(Seg { a: cur, b: a, speed: 1.0 });
        }
        segs.push(Seg { a, b, speed: factor });
        cur = b;
    }
    if duration - cur > 0.04 {
        segs.push(Seg { a: cur, b: duration, speed: 1.0 });
    }
    segs
}

/// Durata rezultată, în secunde.
pub fn result_duration(segs: &[Seg]) -> f64 {
    segs.iter().map(|s| (s.b - s.a) / s.speed).sum()
}

fn atempo_chain(speed: f64) -> String {
    if (speed - 1.0).abs() < 1e-9 {
        return "anull".into();
    }
    let half = speed.sqrt();
    format!("atempo={half:.5},atempo={half:.5}")
}

pub fn graph(segs: &[Seg], audio: bool) -> String {
    let mut g = String::new();
    for (i, s) in segs.iter().enumerate() {
        let mark = if s.speed > 1.0 { ",drawbox=x=iw-26:y=10:w=16:h=16:color=orange@0.95:t=fill" } else { "" };
        g.push_str(&format!("[0:v]trim=start={:.3}:end={:.3},setpts=(PTS-STARTPTS)/{:.4}{mark}[v{i}];", s.a, s.b, s.speed));
        if audio {
            g.push_str(&format!("[0:a]atrim=start={:.3}:end={:.3},asetpts=PTS-STARTPTS,{}[a{i}];", s.a, s.b, atempo_chain(s.speed)));
        }
    }
    for i in 0..segs.len() {
        g.push_str(&format!("[v{i}]"));
        if audio {
            g.push_str(&format!("[a{i}]"));
        }
    }
    g.push_str(&format!("concat=n={}:v=1:a={}[v]", segs.len(), u8::from(audio)));
    if audio {
        g.push_str("[a]");
    }
    g
}

pub struct Report {
    pub dst: Option<PathBuf>,
    pub original: f64,
    pub result: f64,
    pub fast_segments: usize,
}

/// `actions` = momentele clicurilor și tastelor (secunde). Fără intervale nemișcate nu se scrie niciun fișier.
pub fn run(ffmpeg: &Path, src: &Path, actions: &[f64], min_idle: f64, factor: f64) -> Result<Report> {
    if !(1.5..=16.0).contains(&factor) {
        bail!("{}", tr!("factorul de accelerare trebuie să fie între 1,5 și 16"));
    }
    if !min_idle.is_finite() || !(0.5..=600.0).contains(&min_idle) {
        bail!("{}", tr!("pauza minimă trebuie să fie între 0,5 și 600 de secunde"));
    }
    let dur = crate::ffmpeg::probe_duration(ffmpeg, src).ok_or_else(|| anyhow::anyhow!("{}", tr!("nu pot determina durata clipului")))?;
    let o = quiet_command(ffmpeg)
        .args(["-hide_banner", "-nostats", "-i"])
        .arg(crate::config::absolute(src))
        .args(["-vf", &format!("freezedetect=n=0.001:d={min_idle}"), "-an", "-f", "null", "-"])
        .stdin(Stdio::null())
        .output()?;
    let freezes = parse_freeze(&String::from_utf8_lossy(&o.stderr), dur);
    let mut segs = plan(&freezes, actions, dur, min_idle, factor);
    // graful nu crește fără limită: se păstrează cele mai lungi 40 de porțiuni accelerate
    let mut fast: Vec<f64> = segs.iter().filter(|s| s.speed > 1.0).map(|s| s.b - s.a).collect();
    if fast.len() > 40 {
        fast.sort_by(|a, b| b.total_cmp(a));
        let cut = fast[39];
        for s in segs.iter_mut().filter(|s| s.speed > 1.0 && s.b - s.a < cut) {
            s.speed = 1.0;
        }
        segs = merge(segs);
    }
    let n_fast = segs.iter().filter(|s| s.speed > 1.0).count();
    if n_fast == 0 {
        return Ok(Report { dst: None, original: dur, result: dur, fast_segments: 0 });
    }
    let (_, audio) = crate::post::probe_streams(ffmpeg, src);
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let dst = crate::post::derived(src, "adaptiv", ext);
    let tmp = crate::PrivateDir::new("ramp")?;
    let mut a: Vec<String> = vec!["-i".into(), crate::post::p(src)];
    a.extend(crate::post::filter_complex_args(ffmpeg, &graph(&segs, audio), tmp.path())?);
    a.extend(["-map".to_string(), "[v]".to_string()]);
    if audio {
        a.extend(["-map".to_string(), "[a]".to_string()]);
    }
    a.extend(crate::post::video_codec_for(ext));
    a.push(crate::post::p(&dst));
    crate::post::run(ffmpeg, &a)?;
    Ok(Report { dst: Some(dst), original: dur, result: result_duration(&segs), fast_segments: n_fast })
}

fn merge(segs: Vec<Seg>) -> Vec<Seg> {
    let mut out: Vec<Seg> = Vec::new();
    for s in segs {
        match out.last_mut() {
            Some(l) if (l.speed - s.speed).abs() < 1e-9 && (l.b - s.a).abs() < 1e-6 => l.b = s.b,
            _ => out.push(s),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_freezedetect() {
        let s = "[freezedetect @ 0x1] lavfi.freezedetect.freeze_start: 2.5\n[freezedetect @ 0x1] lavfi.freezedetect.freeze_end: 9\n[freezedetect @ 0x1] lavfi.freezedetect.freeze_start: 15\n";
        assert_eq!(parse_freeze(s, 20.0), vec![(2.5, 9.0), (15.0, 20.0)]);
    }

    #[test]
    fn actions_split_idle_and_short_idle_stays_normal() {
        // 2–12 nemișcat, clic la 7 => două porțiuni rapide: 2–6,6 și 7,8–12
        let segs = plan(&[(2.0, 12.0)], &[7.0], 20.0, 2.0, 4.0);
        let fast: Vec<_> = segs.iter().filter(|s| s.speed > 1.0).collect();
        assert_eq!(fast.len(), 2);
        assert!((fast[0].b - 6.6).abs() < 1e-9 && (fast[1].a - 7.8).abs() < 1e-9);
        // acoperire continuă, fără goluri
        assert!((segs.first().unwrap().a).abs() < 1e-9 && (segs.last().unwrap().b - 20.0).abs() < 1e-9);
        for w in segs.windows(2) {
            assert!((w[0].b - w[1].a).abs() < 1e-9);
        }
        // o pauză de 1 s sub prag nu se accelerează
        assert!(plan(&[(2.0, 3.0)], &[], 10.0, 2.0, 4.0).iter().all(|s| s.speed == 1.0));
    }

    #[test]
    fn duration_shrinks() {
        let segs = plan(&[(0.0, 10.0)], &[], 10.0, 2.0, 4.0);
        assert!((result_duration(&segs) - 2.5).abs() < 1e-9);
    }

    #[test]
    fn graph_marks_fast_parts() {
        let g = graph(&plan(&[(2.0, 10.0)], &[], 12.0, 2.0, 4.0), true);
        assert!(g.contains("drawbox") && g.contains("concat=n=3:v=1:a=1"));
    }
}
