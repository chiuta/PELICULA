// SPDX-License-Identifier: Apache-2.0
//! Editare prin transcript: clipul se transcrie local cu marcaje de timp pe cuvânt (whisper.cpp), cuvintele se exportă ca
//! text, iar cuvintele șterse din text (sau cele de umplutură, la cerere) devin intervale scoase din clip.
//! Nedistructiv: originalul rămâne neatins, rezultatul este un clip nou, iar lista segmentelor păstrate se salvează
//! alături (`nume.editare.json`). Sunt posibile doar ștergeri; mutarea sau rescrierea cuvintelor nu e acceptată.
//!
//! Limite: precizia tăieturii depinde de marcajele de timp ale modelului, care pe cuvânt sunt aproximative;
//! tăietura se face la mijlocul pauzei dintre cuvintele păstrate și cele scoase, ca să nu se taie din vecini.

use crate::config::Settings;
use crate::{quiet_command, tr};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// „00:01:02.500” sau „01:02.500” → secunde.
fn parse_ts(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    let n = |x: &str| x.replace(',', ".").parse::<f64>().ok();
    let v = match parts.as_slice() {
        [h, m, sec] => n(h)? * 3600.0 + n(m)? * 60.0 + n(sec)?,
        [m, sec] => n(m)? * 60.0 + n(sec)?,
        _ => return None,
    };
    (v.is_finite() && v >= 0.0).then_some(v)
}

/// WebVTT cu un cuvânt pe indicație (`-ml 1`): ignoră etichetele de non-vorbire ([MUSIC], (zgomot)).
pub fn parse_vtt_words(vtt: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut lines = vtt.lines().peekable();
    while let Some(l) = lines.next() {
        let Some((a, b)) = l.split_once("-->") else { continue };
        let (Some(start), Some(end)) = (parse_ts(a), parse_ts(b.split_whitespace().next().unwrap_or(""))) else { continue };
        let mut text = String::new();
        while let Some(t) = lines.peek() {
            if t.trim().is_empty() {
                break;
            }
            text.push_str(t.trim());
            text.push(' ');
            lines.next();
        }
        for w in text.split_whitespace() {
            let non_speech = (w.starts_with('[') && w.ends_with(']')) || (w.starts_with('(') && w.ends_with(')')) || w.starts_with('♪');
            if !non_speech && end > start {
                out.push(Word { start, end, text: w.to_string() });
            }
        }
    }
    out
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Cuvintele ca text curgător, unul după altul; o linie nouă după fiecare semn de sfârșit de propoziție.
pub fn to_text(words: &[Word]) -> String {
    let mut s = String::new();
    for w in words {
        s.push_str(&w.text);
        s.push(if w.text.ends_with(['.', '?', '!']) { '\n' } else { ' ' });
    }
    s.trim_end().to_string() + "\n"
}

/// Care cuvinte lipsesc din textul editat. Doar ștergeri: dacă textul conține un cuvânt care nu mai poate fi pus în
/// ordinea originalului, se refuză (altfel o greșeală de tastare ar șterge în tăcere jumătate din clip).
pub fn removed_from_edit(original: &[Word], edited: &str) -> Result<Vec<bool>> {
    let toks: Vec<String> = edited.split_whitespace().map(norm).filter(|t| !t.is_empty()).collect();
    let mut removed = vec![true; original.len()];
    let mut k = 0;
    for (i, w) in original.iter().enumerate() {
        let n = norm(&w.text);
        if n.is_empty() {
            removed[i] = false; // semne de punctuație rămase singure nu se taie
            continue;
        }
        if k < toks.len() && toks[k] == n {
            removed[i] = false;
            k += 1;
        }
    }
    if k < toks.len() {
        bail!(
            "{}",
            tr!(
                "textul editat conține cuvinte care nu există în original (după „{}”); sunt posibile doar ștergeri",
                if k == 0 { String::new() } else { toks[k - 1].clone() }
            )
        );
    }
    Ok(removed)
}

pub const FILLERS: &[&str] = &["um", "umm", "uh", "uhh", "uhm", "hmm", "hm", "er", "erm", "ah", "eh", "mm", "mmm", "ă", "ăă", "ăăă", "ăm", "îhm"];

pub fn fillers(words: &[Word]) -> Vec<bool> {
    words.iter().map(|w| FILLERS.contains(&norm(&w.text).as_str())).collect()
}

/// Intervalele păstrate (secunde) după scoaterea cuvintelor marcate. Intervalele sub 80 ms se renunță.
pub fn keep_ranges(words: &[Word], removed: &[bool], duration: f64) -> Vec<(f64, f64)> {
    assert_eq!(words.len(), removed.len());
    let mut cuts: Vec<(f64, f64)> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        if !removed[i] {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < words.len() && removed[j + 1] {
            j += 1;
        }
        let from = if i == 0 {
            0.0
        } else {
            mid(words[(0..i).rev().find(|&k| !removed[k]).map_or(0, |k| k)].end, words[i].start, i > 0 && (0..i).any(|k| !removed[k]))
        };
        let to = match (j + 1..words.len()).find(|&k| !removed[k]) {
            Some(k) => mid(words[j].end, words[k].start, true),
            None => duration,
        };
        cuts.push((from.max(0.0), to.min(duration)));
        i = j + 1;
    }
    let mut keep = Vec::new();
    let mut pos = 0.0;
    for (a, b) in cuts {
        if a - pos >= 0.08 {
            keep.push((pos, a));
        }
        pos = pos.max(b);
    }
    if duration - pos >= 0.08 {
        keep.push((pos, duration));
    }
    keep
}

/// Mijlocul pauzei dintre sfârșitul unui cuvânt și începutul altuia; fără pauză, locul în care se ating.
fn mid(end_prev: f64, start_next: f64, has_prev: bool) -> f64 {
    if !has_prev {
        return start_next;
    }
    if start_next > end_prev {
        (end_prev + start_next) / 2.0
    } else {
        start_next
    }
}

/// Cuvinte care, rostite în narațiune, atrag privirea spre cursor („aici”, „uitați-vă”, „look here”…), comparate fără
/// diacritice și majuscule. Lista e scurtă și intenționat prudentă: un cuvânt prea comun ar umple clipul de zoom.
pub const CUE_WORDS: &[&str] = &[
    "aici",
    "uitati",
    "observati",
    "atentie",
    "look",
    "here",
    "notice",
    "watch",
    "ici",
    "regardez",
    "regardons",
    "mira",
    "mirad",
    "aqui",
    "schau",
    "hier",
    "guarda",
    "qui",
    "olhe",
    "aqui",
];

/// Momentele în care narațiunea cere atenția; două semnale la mai puțin de 2 s unul de altul se contopesc.
pub fn cue_times(words: &[Word]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for w in words {
        let n = crate::search::fold(&w.text);
        if CUE_WORDS.contains(&n.as_str()) && out.last().is_none_or(|l| w.start - l >= 2.0) {
            out.push(w.start);
        }
    }
    out
}

pub fn words_path(video: &Path) -> PathBuf {
    video.with_extension("cuvinte.json")
}
pub fn text_path(video: &Path) -> PathBuf {
    video.with_extension("transcript.txt")
}
pub fn edl_path(video: &Path) -> PathBuf {
    video.with_extension("editare.json")
}

/// Transcrie cu timpi pe cuvânt și scrie `nume.cuvinte.json` și `nume.transcript.txt`.
pub fn transcribe_words(settings: &Settings, ffmpeg: &Path, src: &Path, language: &str) -> Result<Vec<Word>> {
    let bin = settings.whisper_bin.clone().ok_or_else(|| anyhow!("{}", tr!("indicați în Setări executabilul whisper-cli")))?;
    let model = settings.whisper_model.clone().ok_or_else(|| anyhow!("{}", tr!("indicați în Setări modelul Whisper (.bin)")))?;
    let tmp = crate::PrivateDir::new("words")?;
    let wav = tmp.path().join("a.wav");
    let o = quiet_command(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(crate::config::absolute(src))
        .args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"])
        .arg(&wav)
        .stdin(Stdio::null())
        .output()?;
    if !o.status.success() {
        bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    let base = tmp.path().join("w");
    // „-ml 1 -sow”: un cuvânt pe segment, cu timpii lui (opțiuni ale whisper.cpp).
    let out = quiet_command(&bin)
        .arg("-m")
        .arg(&model)
        .arg("-f")
        .arg(&wav)
        .args(["-l", if language.is_empty() { "auto" } else { language }, "-ml", "1", "-sow", "-ovtt", "-of"])
        .arg(&base)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| anyhow!("{}", tr!("nu pot porni {}: {}", bin.display(), e)))?;
    let vtt = base.with_extension("vtt");
    if !out.status.success() || !vtt.exists() {
        bail!("{}", tr!("transcrierea a eșuat: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")));
    }
    let words = parse_vtt_words(&std::fs::read_to_string(&vtt)?);
    if words.is_empty() {
        bail!("{}", tr!("nu am găsit cuvinte în clip"));
    }
    save_words(src, &words)?;
    Ok(words)
}

pub fn save_words(src: &Path, words: &[Word]) -> Result<()> {
    crate::config::write_atomic(&words_path(src), serde_json::to_string_pretty(words)?.as_bytes())?;
    crate::config::write_atomic(&text_path(src), to_text(words).as_bytes())?;
    crate::config::restrict(&words_path(src));
    crate::config::restrict(&text_path(src));
    Ok(())
}

pub fn load_words(src: &Path) -> Result<Vec<Word>> {
    let p = words_path(src);
    let data = std::fs::read(&p).map_err(|_| anyhow!("{}", tr!("nu am găsit cuvintele clipului; rulați mai întâi `pelicula words`")))?;
    Ok(serde_json::from_slice(&data)?)
}

pub struct Report {
    pub dst: PathBuf,
    pub removed_words: usize,
    pub kept: Vec<(f64, f64)>,
}

/// Taie din clip cuvintele marcate. Lista segmentelor păstrate se salvează în `nume.editare.json`.
pub fn apply(ffmpeg: &Path, src: &Path, words: &[Word], removed: &[bool]) -> Result<Report> {
    let n = removed.iter().filter(|r| **r).count();
    if n == 0 {
        bail!("{}", tr!("nu am găsit nimic de șters"));
    }
    let duration = crate::ffmpeg::probe_duration(ffmpeg, src).ok_or_else(|| anyhow!("{}", tr!("nu pot determina durata clipului")))?;
    let keep = keep_ranges(words, removed, duration);
    if keep.is_empty() {
        bail!("{}", tr!("nu a rămas nimic din clip: nu pot crea un clip gol"));
    }
    let dst = crate::post::cut(ffmpeg, src, &keep)?;
    crate::config::write_atomic(&edl_path(src), serde_json::to_string_pretty(&keep)?.as_bytes())?;
    crate::config::restrict(&edl_path(src));
    Ok(Report { dst, removed_words: n, kept: keep })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(t: &str, s: f64, e: f64) -> Word {
        Word { start: s, end: e, text: t.into() }
    }

    #[test]
    fn parses_word_per_cue_vtt_and_skips_non_speech() {
        let v = "WEBVTT\n\n00:00:00.000 --> 00:00:00.400\n Salut,\n\n00:00:00.400 --> 00:00:00.800\n[MUSIC]\n\n00:00:01.000 --> 00:00:01.500\n lume\n\n00:01:02,000 --> 00:01:03.000\nîn\n";
        let ws = parse_vtt_words(v);
        assert_eq!(ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), vec!["Salut,", "lume", "în"]);
        assert!((ws[2].start - 62.0).abs() < 1e-9);
        assert!(parse_vtt_words("nimic").is_empty());
    }

    #[test]
    fn deleting_words_in_the_text_marks_them_and_extra_words_are_refused() {
        let ws = vec![w("Salut,", 0.0, 0.4), w("ă", 0.5, 0.8), w("lume.", 1.0, 1.5), w("Bine", 2.0, 2.3), w("ai", 2.4, 2.6), w("venit.", 2.7, 3.0)];
        assert_eq!(to_text(&ws), "Salut, ă lume.\nBine ai venit.\n");
        let r = removed_from_edit(&ws, "Salut, lume.\nBine venit.").unwrap();
        assert_eq!(r, vec![false, true, false, false, true, false]);
        assert_eq!(removed_from_edit(&ws, &to_text(&ws)).unwrap(), vec![false; 6]);
        assert!(removed_from_edit(&ws, "Salut lume bună").is_err(), "cuvânt nou");
        assert_eq!(removed_from_edit(&ws, "salut LUME bine ai venit").unwrap(), vec![false, true, false, false, false, false]);
        assert_eq!(fillers(&ws), vec![false, true, false, false, false, false]);
    }

    #[test]
    fn keep_ranges_cut_in_the_middle_of_the_pauses() {
        let ws = vec![w("a", 0.0, 1.0), w("ă", 1.4, 1.8), w("b", 2.2, 3.0), w("c", 3.0, 4.0)];
        let k = keep_ranges(&ws, &[false, true, false, false], 4.0);
        assert_eq!(k.len(), 2);
        assert!((k[0].0 - 0.0).abs() < 1e-9 && (k[0].1 - 1.2).abs() < 1e-9, "{k:?}");
        assert!((k[1].0 - 2.0).abs() < 1e-9 && (k[1].1 - 4.0).abs() < 1e-9, "{k:?}");
        // cuvânt scos la început și la sfârșit
        let k = keep_ranges(&ws, &[true, false, false, true], 4.5);
        assert!((k[0].0 - 1.2).abs() < 1e-9, "{k:?}");
        assert!((k.last().unwrap().1 - 3.0).abs() < 1e-9 || k.last().unwrap().1 < 3.6, "{k:?}");
        // tot scos
        assert!(keep_ranges(&ws, &[true; 4], 4.0).is_empty());
    }

    #[test]
    fn cue_words_are_found_once_per_burst() {
        let ws = vec![w("Uitați-vă", 1.0, 1.4), w("aici,", 1.5, 1.8), w("și", 2.0, 2.1), w("Look", 10.0, 10.3), w("HERE", 10.4, 10.7), w("acasă", 20.0, 20.5)];
        // „Uitați-vă” se pliază în „uitati va” și nu e în listă; „aici” da
        assert_eq!(cue_times(&ws), vec![1.5, 10.0]);
        assert!(cue_times(&[]).is_empty());
    }

    fn have(cmd: &str) -> Option<PathBuf> {
        std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(cmd)).find(|c| c.is_file()))
    }

    #[test]
    fn real_clip_gets_shorter_by_the_removed_words() {
        let (Some(ff), Some(_)) = (have("ffmpeg"), have("ffprobe")) else { return };
        let dir = crate::PrivateDir::new("test-textedit").unwrap();
        let src = dir.path().join("t.mp4");
        let ok = quiet_command(&ff)
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=320x240:rate=25:duration=10",
                "-f",
                "lavfi",
                "-i",
                "sine=d=10",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok);
        let ws = vec![w("unu", 0.5, 1.5), w("ă", 3.0, 4.0), w("doi", 5.5, 6.5), w("trei", 8.0, 9.0)];
        let r = apply(&ff, &src, &ws, &[false, true, false, false]).unwrap();
        assert_eq!(r.removed_words, 1);
        let o = quiet_command(&ff).arg("-hide_banner").arg("-i").arg(&r.dst).output().unwrap();
        let d = crate::compact::parse_duration(&String::from_utf8_lossy(&o.stderr)).unwrap();
        // se taie de la 2,25 la 4,75 → 2,5 s dispar din 10 s
        assert!((d - 7.5).abs() < 0.15, "{d}");
        assert!(edl_path(&src).is_file());
        assert!(apply(&ff, &src, &ws, &[false; 4]).is_err());
        assert!(apply(&ff, &src, &ws, &[true; 4]).is_err());
    }
}
