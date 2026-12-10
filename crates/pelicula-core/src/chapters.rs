//! Capitole automate: împarte un clip în părți după schimbările de scenă.
//!
//! Este analiză euristică a imaginii (diferența dintre cadre), nu înțelegerea conținutului:
//! titlurile sunt „Capitolul N”. Capitolele se scriu în fișier (MP4/MKV/MOV/WebM) fără recodificare,
//! iar lângă clip apare și un fișier `.vtt` cu aceleași repere.

use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::post::derived;
use crate::tr;

/// Rezultatul: clipul cu capitole și momentele de început (secunde).
pub struct Chapters {
    pub dst: PathBuf,
    pub vtt: PathBuf,
    pub starts: Vec<f64>,
}

/// Momentele `pts_time` din ieșirea `showinfo` (stderr FFmpeg).
pub fn parse_scenes(stderr: &str) -> Vec<f64> {
    stderr
        .lines()
        .filter(|l| l.contains("showinfo"))
        .filter_map(|l| {
            let rest = l.split("pts_time:").nth(1)?;
            rest.split_whitespace().next()?.parse::<f64>().ok()
        })
        .collect()
}

/// Alege începuturile capitolelor: mereu 0, apoi candidații la cel puțin `min_gap` secunde unul de altul
/// și de sfârșit; dacă sunt prea mulți, rămân cei distribuiți uniform (cel mult `max`).
pub fn pick(candidates: &[f64], duration: f64, min_gap: f64, max: usize) -> Vec<f64> {
    let mut c: Vec<f64> = candidates.iter().copied().filter(|t| t.is_finite() && *t > 0.0 && *t < duration).collect();
    c.sort_by(f64::total_cmp);
    let mut out = vec![0.0];
    for t in c {
        let last = out.last().copied().unwrap_or(0.0);
        if t - last >= min_gap && duration - t >= min_gap {
            out.push(t);
        }
    }
    let max = max.max(1);
    if out.len() > max {
        let n = out.len();
        out = (0..max).map(|i| out[i * n / max]).collect();
    }
    out
}

fn ms(t: f64) -> i64 {
    (t * 1000.0).round() as i64
}

/// Fișierul `ffmetadata` cu capitolele.
pub fn ffmetadata(starts: &[f64], duration: f64) -> String {
    let mut s = String::from(";FFMETADATA1\n");
    for (i, a) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(duration);
        let (b, e) = (ms(*a), ms(end).max(ms(*a) + 1));
        s.push_str(&format!("[CHAPTER]\nTIMEBASE=1/1000\nSTART={b}\nEND={e}\ntitle={}\n", tr!("Capitolul {}", i + 1)));
    }
    s
}

fn stamp(t: f64) -> String {
    let m = ms(t).max(0);
    format!("{:02}:{:02}:{:02}.{:03}", m / 3_600_000, m / 60_000 % 60, m / 1000 % 60, m % 1000)
}

/// Aceleași capitole în format WebVTT.
pub fn vtt(starts: &[f64], duration: f64) -> String {
    let mut s = String::from("WEBVTT\n\n");
    for (i, a) in starts.iter().enumerate() {
        let end = starts.get(i + 1).copied().unwrap_or(duration);
        s.push_str(&format!("{} --> {}\n{}\n\n", stamp(*a), stamp(end), tr!("Capitolul {}", i + 1)));
    }
    s
}

struct Cleanup(PathBuf);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Împarte clipul în capitole. `None` dacă nu găsește unde (clip scurt sau fără schimbări).
pub fn apply(ffmpeg: &Path, src: &Path, threshold: f64, min_gap: f64, max: usize) -> Result<Option<Chapters>> {
    let Some(duration) = crate::ffmpeg::probe_duration(ffmpeg, src) else { bail!("{}", tr!("nu pot determina durata clipului")) };
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_ascii_lowercase();
    if !["mp4", "mkv", "mov", "webm"].contains(&ext.as_str()) {
        bail!("{}", tr!("capitolele merg doar în mp4, mkv, mov sau webm"));
    }
    let o = crate::quiet_command(ffmpeg)
        .args(["-hide_banner", "-nostats", "-i"])
        .arg(crate::config::absolute(src))
        .args(["-an", "-vf", &format!("select='gt(scene,{})',showinfo", threshold.clamp(0.05, 0.9)), "-f", "null", "-"])
        .stdin(Stdio::null())
        .output()?;
    let starts = pick(&parse_scenes(&String::from_utf8_lossy(&o.stderr)), duration, min_gap.max(1.0), max);
    if starts.len() < 2 {
        return Ok(None);
    }
    let meta = std::env::temp_dir().join(format!(
        "pelicula-cap-{}-{}.txt",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    std::fs::write(&meta, ffmetadata(&starts, duration))?;
    let _guard = Cleanup(meta.clone());
    let dst = derived(src, "capitole", &ext);
    let out = crate::quiet_command(ffmpeg)
        .args(["-hide_banner", "-nostats", "-y", "-i"])
        .arg(crate::config::absolute(src))
        .arg("-i")
        .arg(&meta)
        .args(["-map", "0:v?", "-map", "0:a?", "-map_metadata", "1", "-map_chapters", "1", "-c", "copy"])
        .arg(&dst)
        .stdin(Stdio::null())
        .output()?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("ffmpeg"));
    }
    let vtt_path = dst.with_extension("vtt");
    std::fs::write(&vtt_path, vtt(&starts, duration))?;
    Ok(Some(Chapters { dst, vtt: vtt_path, starts }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_showinfo_times() {
        let log = "[Parsed_showinfo_1 @ 0x1] n:   0 pts:  25600 pts_time:2.5 duration: 1\n[Parsed_showinfo_1 @ 0x1] n:   1 pts: 5 pts_time:11.04 pos: 3\nfrumos fără\n";
        assert_eq!(parse_scenes(log), vec![2.5, 11.04]);
        assert!(parse_scenes("pts_time:3 dintr-o altă linie").is_empty());
    }

    #[test]
    fn picks_respect_gap_edges_and_max() {
        let v = pick(&[30.0, 4.0, 31.0, 55.0, 59.0, f64::NAN, -2.0, 100.0], 60.0, 10.0, 12);
        // 4 e prea aproape de 0, 31 de 30, iar 55 și 59 prea aproape de sfârșit; 100 și valorile nevalide cad.
        assert_eq!(v, vec![0.0, 30.0]);
        let many: Vec<f64> = (1..100).map(|i| i as f64 * 5.0).collect();
        let v = pick(&many, 600.0, 5.0, 8);
        assert_eq!(v.len(), 8);
        assert_eq!(v[0], 0.0);
        assert!(v.windows(2).all(|w| w[1] - w[0] >= 5.0));
        assert_eq!(pick(&[], 60.0, 10.0, 5), vec![0.0]);
    }

    #[test]
    fn metadata_and_vtt_are_consistent() {
        let m = ffmetadata(&[0.0, 12.5], 40.0);
        assert!(m.starts_with(";FFMETADATA1\n"));
        assert!(m.contains("START=0\nEND=12500\n") && m.contains("START=12500\nEND=40000\n"));
        let v = vtt(&[0.0, 3725.25], 3800.0);
        assert!(v.starts_with("WEBVTT\n\n00:00:00.000 --> 01:02:05.250\n"));
        assert!(v.contains("01:02:05.250 --> 01:03:20.000\n"));
    }
}
