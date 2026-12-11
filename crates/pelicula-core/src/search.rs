// SPDX-License-Identifier: Apache-2.0
//! Căutare în conținutul înregistrărilor: din fiecare clip se iau cadre la interval, se citește textul cu OCR
//! (tesseract) și se salvează un index local `nume.index.json`. Apoi `find` caută un cuvânt sau o expresie în toate
//! indexurile dintr-un dosar și arată clipul și momentul.
//!
//! Confidențialitate: cuvintele pe care euristica `redact` le consideră sensibile (e-mailuri, carduri, IBAN, chei,
//! valori după „parolă:”) NU intră în index, ca indexul să nu devină o listă de secrete. Euristica poate rata; indexul
//! rămâne local, cu permisiuni private. Fără tesseract nu se poate indexa.

use crate::redact::{parse_tsv, sensitive};
use crate::{quiet_command, tr, PrivateDir};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub t: f64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Index {
    pub video: String,
    pub every: f64,
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub video: String,
    pub t: f64,
    pub context: String,
}

pub fn index_path(video: &Path) -> PathBuf {
    video.with_extension("index.json")
}

/// Minuscule, fără diacritice, doar litere și cifre separate prin spațiu: „Salvează!” și „salveaza” se potrivesc.
pub fn fold(s: &str) -> String {
    let mut o = String::new();
    let mut gap = true;
    for c in s.chars() {
        let c = match c {
            'ă' | 'â' | 'á' | 'à' | 'ä' | 'Ă' | 'Â' | 'Á' | 'À' | 'Ä' => 'a',
            'î' | 'í' | 'ì' | 'ï' | 'Î' | 'Í' | 'Ì' | 'Ï' => 'i',
            'ș' | 'ş' | 'ś' | 'Ș' | 'Ş' | 'Ś' => 's',
            'ț' | 'ţ' | 'Ț' | 'Ţ' => 't',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'ó' | 'ò' | 'ô' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            c => c,
        };
        if c.is_alphanumeric() {
            o.extend(c.to_lowercase());
            gap = false;
        } else if !gap {
            o.push(' ');
            gap = true;
        }
    }
    o.trim_end().to_string()
}

/// Cadrele care conțin toate cuvintele interogării (în orice ordine); pentru o expresie între ghilimele, ca expresie.
pub fn matches(frames: &[Frame], query: &str) -> Vec<(f64, String)> {
    let q = query.trim();
    let phrase = q.len() > 1 && q.starts_with('"') && q.ends_with('"');
    let q = fold(q.trim_matches('"'));
    if q.is_empty() {
        return Vec::new();
    }
    let terms: Vec<&str> = q.split(' ').collect();
    frames
        .iter()
        .filter_map(|f| {
            let t = fold(&f.text);
            let hit = if phrase { format!(" {t} ").contains(&format!(" {q} ")) } else { terms.iter().all(|w| t.contains(w)) };
            hit.then(|| (f.t, snippet(&f.text, terms[0])))
        })
        .collect()
}

fn snippet(text: &str, term: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let at = words.iter().position(|w| fold(w).contains(term)).unwrap_or(0);
    let lo = at.saturating_sub(4);
    words[lo..(at + 5).min(words.len())].join(" ")
}

/// Indexează un clip (cadre la `every` secunde, cel mult 2000) și scrie `nume.index.json`.
pub fn build(ffmpeg: &Path, src: &Path, every: f64, langs: &[String]) -> Result<Index> {
    if !every.is_finite() || !(0.5..=3600.0).contains(&every) {
        bail!("{}", tr!("intervalul trebuie să fie între 0,5 și 3600 de secunde"));
    }
    let Some(tess) = crate::redact::which_tesseract() else {
        bail!("{}", tr!("indexarea cere tesseract (OCR), care nu este instalat"));
    };
    let dur = crate::ffmpeg::probe_duration(ffmpeg, src).ok_or_else(|| anyhow::anyhow!("{}", tr!("nu pot determina durata clipului")))?;
    let lang = if langs.is_empty() { "eng".to_string() } else { langs.join("+") };
    let tmp = PrivateDir::new("index")?;
    let mut frames = Vec::new();
    let mut t = 0.0;
    while t < dur && frames.len() < 2000 {
        let png = tmp.path().join("f.png");
        let _ = std::fs::remove_file(&png);
        let ok = quiet_command(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &format!("{t:.3}"), "-i"])
            .arg(crate::config::absolute(src))
            .args(["-frames:v", "1"])
            .arg(&png)
            .stdin(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok && png.is_file() {
            if let Ok(o) = quiet_command(&tess).arg(&png).arg("stdout").args(["-l", &lang, "--psm", "11", "tsv"]).stdin(Stdio::null()).output() {
                if o.status.success() {
                    let words = parse_tsv(&String::from_utf8_lossy(&o.stdout));
                    let hide: std::collections::HashSet<usize> = sensitive(&words).into_iter().collect();
                    let text = words.iter().enumerate().filter(|(i, _)| !hide.contains(i)).map(|(_, w)| w.text.as_str()).collect::<Vec<_>>().join(" ");
                    if !text.trim().is_empty() {
                        frames.push(Frame { t, text });
                    }
                }
            }
        }
        t += every;
    }
    let idx = Index { video: src.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string(), every, frames };
    let p = index_path(src);
    crate::config::write_atomic(&p, serde_json::to_string(&idx)?.as_bytes())?;
    crate::config::restrict(&p);
    Ok(idx)
}

/// Caută în toate indexurile dintr-un dosar (fără subdosare).
pub fn find(dir: &Path, query: &str) -> Result<Vec<Hit>> {
    let mut hits = Vec::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".index.json")))
        .collect();
    files.sort();
    for f in files {
        let Ok(data) = std::fs::read(&f) else { continue };
        let Ok(idx) = serde_json::from_slice::<Index>(&data) else { continue };
        for (t, context) in matches(&idx.frames, query) {
            hits.push(Hit { video: idx.video.clone(), t, context });
        }
    }
    Ok(hits)
}

pub fn stamp(t: f64) -> String {
    let s = t.max(0.0).round() as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(t: f64, s: &str) -> Frame {
        Frame { t, text: s.into() }
    }

    #[test]
    fn fold_ignores_case_diacritics_and_punctuation() {
        assert_eq!(fold("  Salvează,  FIȘIERUL! "), "salveaza fisierul");
        assert_eq!(fold("Țară-Școală"), "tara scoala");
    }

    #[test]
    fn matching_words_any_order_or_exact_phrase() {
        let fr = vec![f(0.0, "Meniu Fișier Salvează ca"), f(5.0, "Salvează cu succes fișier"), f(9.0, "nimic")];
        assert_eq!(matches(&fr, "salveaza fisier").len(), 2);
        assert_eq!(matches(&fr, "\"salveaza ca\"").len(), 1);
        assert_eq!(matches(&fr, "\"salveaza fisier\"").len(), 0);
        assert!(matches(&fr, "   ").is_empty());
        assert!(matches(&fr, "\"\"").is_empty());
        assert_eq!(matches(&fr, "salveaza")[0].1, "Meniu Fișier Salvează ca");
    }

    #[test]
    fn stamps() {
        assert_eq!(stamp(3725.4), "01:02:05");
        assert_eq!(stamp(-3.0), "00:00:00");
    }

    fn have(cmd: &str) -> Option<PathBuf> {
        std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(cmd)).find(|c| c.is_file()))
    }

    #[test]
    fn real_clip_is_indexed_findable_and_secrets_stay_out() {
        let (Some(ff), Some(_)) = (have("ffmpeg"), have("tesseract")) else { return };
        let font = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
        if !Path::new(font).is_file() {
            return;
        }
        let dir = PrivateDir::new("test-search").unwrap();
        let src = dir.path().join("t.mp4");
        let vf = format!(
            "drawtext=fontfile={font}:text='Raport trimestrial':fontsize=48:fontcolor=white:x=60:y=100:enable='lt(t,3)',drawtext=fontfile={font}:text='ana.pop@example.com':fontsize=48:fontcolor=white:x=60:y=250:enable='lt(t,3)',drawtext=fontfile={font}:text='Buget aprobat':fontsize=48:fontcolor=white:x=60:y=100:enable='gte(t,3)'"
        );
        let ok = quiet_command(&ff)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=black:s=960x540:r=10:d=6", "-vf", &vf, "-pix_fmt", "yuv420p"])
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok);
        let idx = build(&ff, &src, 3.0, &[]).unwrap();
        assert_eq!(idx.frames.len(), 2);
        let h = find(dir.path(), "buget").unwrap();
        assert_eq!(h.len(), 1);
        assert!((h[0].t - 3.0).abs() < 1e-9 && h[0].video == "t.mp4");
        assert_eq!(find(dir.path(), "RAPORT").unwrap().len(), 1);
        assert!(find(dir.path(), "example").unwrap().is_empty(), "e-mailul nu e în index");
        assert!(build(&ff, &src, 0.0, &[]).is_err());
    }
}
