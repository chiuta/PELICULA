// SPDX-License-Identifier: Apache-2.0
//! Compactare după scor perceptual: în loc de o țintă în octeți, se cere o calitate („fără pierdere vizibilă”)
//! și se caută cea mai mare compresie (CRF cel mai mare) care o păstrează.
//!
//! Metoda: câteva ferestre scurte din clip se codifică la mai multe CRF-uri (căutare binară), fiecare rezultat
//! se compară cu originalul prin VMAF (sau, dacă FFmpeg nu are `libvmaf`, prin SSIM), iar scorul unui CRF este cel
//! mai slab dintre ferestre. Limite asumate: scorul e măsurat pe fragmente, nu pe tot clipul, cu un preset rapid și
//! fără decimarea de cadre pe care o folosește codificarea finală; este o estimare, nu o garanție.

use crate::tr;
use crate::{quiet_command, PrivateDir};
use anyhow::{bail, Result};
use std::path::Path;
use std::process::Stdio;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    Vmaf,
    Ssim,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub crf: u8,
    /// Cel mai slab scor dintre ferestrele măsurate, la `crf` (VMAF 0–100, sau SSIM ca procent).
    pub score: f64,
    pub metric: Metric,
    /// `false` când nici cel mai blând CRF încercat nu atinge ținta (se folosește totuși acela).
    pub reached: bool,
}

/// FFmpeg-ul găsit are `libvmaf`? Altfel se folosește SSIM, care există în orice construcție.
pub fn detect(ffmpeg: &Path) -> Metric {
    let out = quiet_command(ffmpeg).args(["-hide_banner", "-filters"]).stdin(Stdio::null()).output();
    match out {
        Ok(o) if String::from_utf8_lossy(&o.stdout).split_whitespace().any(|w| w == "libvmaf") => Metric::Vmaf,
        _ => Metric::Ssim,
    }
}

/// „VMAF score: 93.51” → 93.51
pub fn parse_vmaf(stderr: &str) -> Option<f64> {
    let l = stderr.lines().rev().find(|l| l.contains("VMAF score"))?;
    let v: f64 = l.rsplit(':').next()?.trim().parse().ok()?;
    (v.is_finite() && (0.0..=100.0).contains(&v)).then_some(v)
}

/// „SSIM Y:0.99 … All:0.987654 (19.1)” → 98.7654 (procent)
pub fn parse_ssim(stderr: &str) -> Option<f64> {
    let l = stderr.lines().rev().find(|l| l.contains("SSIM") && l.contains("All:"))?;
    let rest = l.split("All:").nth(1)?;
    let v: f64 = rest.split_whitespace().next()?.parse().ok()?;
    (v.is_finite() && (0.0..=1.0).contains(&v)).then_some(v * 100.0)
}

/// Ferestrele măsurate: tot clipul dacă e scurt, altfel trei ferestre de 6 s la 15%, 50% și 85%.
pub fn windows(duration: f64) -> Vec<(f64, f64)> {
    if !(duration.is_finite() && duration > 0.0) {
        return Vec::new();
    }
    if duration <= 24.0 {
        return vec![(0.0, duration)];
    }
    [0.15, 0.5, 0.85].iter().map(|p| ((duration * p - 3.0).max(0.0), 6.0)).collect()
}

/// Cel mai mare CRF din `lo..=hi` al cărui scor atinge `target`. Presupune scorul descrescător cu CRF-ul.
pub fn search(lo: u8, hi: u8, target: f64, mut eval: impl FnMut(u8) -> Result<f64>) -> Result<Choice> {
    let metric = Metric::Vmaf; // înlocuit de apelant
    let first = eval(lo)?;
    if first < target {
        return Ok(Choice { crf: lo, score: first, metric, reached: false });
    }
    let (mut good, mut good_score) = (lo, first);
    let (mut a, mut b) = (lo as i32 + 1, hi as i32);
    while a <= b {
        let mid = ((a + b) / 2) as u8;
        let sc = eval(mid)?;
        if sc >= target {
            good = mid;
            good_score = sc;
            a = mid as i32 + 1;
        } else {
            b = mid as i32 - 1;
        }
    }
    Ok(Choice { crf: good, score: good_score, metric, reached: true })
}

fn range(codec: crate::compact::Codec) -> Option<(u8, u8)> {
    use crate::compact::Codec;
    match codec {
        Codec::X264 => Some((16, 36)),
        Codec::X265 => Some((18, 38)),
        Codec::Av1 => Some((22, 52)),
        _ => None,
    }
}

fn encoder_args(codec: crate::compact::Codec, crf: u8) -> Vec<String> {
    use crate::compact::Codec;
    let c = crf.to_string();
    match codec {
        Codec::X265 => ["-c:v", "libx265", "-preset", "fast", "-crf", &c, "-x265-params", "log-level=error"].map(String::from).to_vec(),
        Codec::Av1 => ["-c:v", "libsvtav1", "-preset", "8", "-crf", &c].map(String::from).to_vec(),
        _ => ["-c:v", "libx264", "-preset", "fast", "-crf", &c].map(String::from).to_vec(),
    }
}

fn measure(ffmpeg: &Path, src: &Path, enc: &Path, start: f64, len: f64, metric: Metric) -> Result<f64> {
    let prep = "scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p,setpts=PTS-STARTPTS";
    let cmp = match metric {
        Metric::Vmaf => "libvmaf=n_threads=4",
        Metric::Ssim => "ssim",
    };
    let graph = format!("[0:v]setpts=PTS-STARTPTS[d];[1:v]{prep}[r];[d][r]{cmp}");
    let o = quiet_command(ffmpeg)
        .args(["-hide_banner", "-nostats", "-i"])
        .arg(enc)
        .args(["-ss", &format!("{start:.3}"), "-t", &format!("{len:.3}"), "-i"])
        .arg(crate::config::absolute(src))
        .args(["-lavfi", &graph, "-f", "null", "-"])
        .stdin(Stdio::null())
        .output()?;
    let text = String::from_utf8_lossy(&o.stderr).into_owned();
    let v = match metric {
        Metric::Vmaf => parse_vmaf(&text),
        Metric::Ssim => parse_ssim(&text),
    };
    match v {
        Some(v) if o.status.success() => Ok(v),
        _ => bail!("{}", tr!("nu am putut măsura calitatea (FFmpeg: {})", text.lines().last().unwrap_or("").trim())),
    }
}

/// Alege CRF-ul pentru `target`. Pentru codificatoare hardware nu există căutare (scorul nu e comparabil între plăci).
pub fn choose_crf(ffmpeg: &Path, src: &Path, a: &crate::compact::Analysis, codec: crate::compact::Codec, target: f64) -> Result<Choice> {
    let Some((lo, hi)) = range(codec) else { bail!("{}", tr!("scorul perceptual cere un codificator software (x264, x265 sau av1)")) };
    if !(1.0..=100.0).contains(&target) {
        bail!("{}", tr!("scorul cerut trebuie să fie între 1 și 100"));
    }
    let metric = detect(ffmpeg);
    if metric == Metric::Ssim {
        eprintln!("{}", tr!("FFmpeg nu are libvmaf: folosesc SSIM, iar scorul cerut se citește ca procent SSIM (de exemplu 98)"));
    }
    let wins = windows(a.duration);
    if wins.is_empty() {
        bail!("{}", tr!("nu pot determina durata clipului"));
    }
    let tmp = PrivateDir::new("score")?;
    let mut c = search(lo, hi, target, |crf| {
        let mut worst = f64::INFINITY;
        for (i, (start, len)) in wins.iter().enumerate() {
            let enc = tmp.path().join(format!("w{i}-{crf}.mp4"));
            let o = quiet_command(ffmpeg)
                .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &format!("{start:.3}"), "-t", &format!("{len:.3}"), "-i"])
                .arg(crate::config::absolute(src))
                .args(["-an", "-vf", "scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p"])
                .args(encoder_args(codec, crf))
                .arg(&enc)
                .stdin(Stdio::null())
                .output()?;
            if !o.status.success() {
                bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
            }
            let sc = measure(ffmpeg, src, &enc, *start, *len, metric)?;
            let _ = std::fs::remove_file(&enc);
            worst = worst.min(sc);
        }
        Ok(worst)
    })?;
    c.metric = metric;
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scores() {
        assert_eq!(parse_vmaf("[Parsed_libvmaf_2 @ 0x1] VMAF score: 93.512345\n"), Some(93.512345));
        assert_eq!(parse_vmaf("nothing"), None);
        assert_eq!(parse_vmaf("VMAF score: 250"), None);
        let s = "[Parsed_ssim_2 @ 0x1] SSIM Y:0.99 (20.0) U:0.99 (20.0) V:0.99 (20.0) All:0.987600 (19.08)";
        assert!((parse_ssim(s).unwrap() - 98.76).abs() < 1e-9);
        assert_eq!(parse_ssim("SSIM All:1.5"), None);
    }

    #[test]
    fn windows_cover_short_clips_whole_and_long_ones_in_three() {
        assert_eq!(windows(10.0), vec![(0.0, 10.0)]);
        assert!(windows(0.0).is_empty() && windows(f64::NAN).is_empty());
        let w = windows(600.0);
        assert_eq!(w.len(), 3);
        assert!(w.iter().all(|(s, l)| *s >= 0.0 && s + l <= 600.0));
    }

    #[test]
    fn binary_search_finds_the_largest_crf_that_reaches_the_target() {
        // scor = 100 - 2*crf  → ≥ 70 până la crf 15; domeniul începe la 10
        let mut calls = 0;
        let c = search(10, 40, 70.0, |crf| {
            calls += 1;
            Ok(100.0 - 2.0 * crf as f64)
        })
        .unwrap();
        assert_eq!((c.crf, c.reached), (15, true));
        assert!(calls <= 7, "{calls}");
        // ținta nu se atinge nici la cel mai blând CRF
        let c = search(10, 40, 99.0, |crf| Ok(100.0 - 2.0 * crf as f64)).unwrap();
        assert_eq!((c.crf, c.reached), (10, false));
        // se atinge pe tot domeniul
        let c = search(10, 40, 1.0, |_| Ok(50.0)).unwrap();
        assert_eq!(c.crf, 40);
        assert!(search(10, 40, 50.0, |_| bail!("eșec")).is_err());
    }

    #[test]
    fn hardware_encoders_have_no_search() {
        assert!(range(crate::compact::Codec::Hw).is_none());
    }

    #[test]
    fn real_clip_gets_a_higher_crf_for_a_lower_target() {
        let Some(ff) = which("ffmpeg") else { return };
        let dir = PrivateDir::new("perc-test").unwrap();
        let src = dir.path().join("t.mp4");
        let ok = quiet_command(&ff)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x240:rate=25:duration=6",
                "-c:v",
                "libx264",
                "-crf",
                "14",
            ])
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return;
        }
        let a = crate::compact::Analysis { width: 320, height: 240, fps: 25.0, duration: 6.0, has_audio: false, activity: 1.0 };
        let hi = choose_crf(&ff, &src, &a, crate::compact::Codec::X264, 97.0).unwrap();
        let lo = choose_crf(&ff, &src, &a, crate::compact::Codec::X264, 60.0).unwrap();
        assert!(lo.crf >= hi.crf, "{lo:?} {hi:?}");
        assert!(lo.score >= 60.0 || !lo.reached);
    }

    fn which(name: &str) -> Option<std::path::PathBuf> {
        let ok = std::process::Command::new(name).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        ok.then(|| std::path::PathBuf::from(name))
    }
}
