// SPDX-License-Identifier: Apache-2.0
//! Narare: transformă o listă de replici cu moment (de la `guide`, de la `describe`) într-o voce sintetică locală și o
//! amestecă peste clip. Nu trimite nimic în rețea; folosește un motor TTS deja instalat (espeak-ng, espeak, `say` pe
//! macOS sau `piper`, dacă îl indicați).
//!
//! Limite, spuse deschis: calitatea depinde de motor; espeak-ng are voce pentru limbile mari, dar nu pentru romani
//! (rmy), tătara crimeeană (crh), idiș (yi) și rusina (rue). Pentru acestea comanda refuză cu un mesaj clar, în loc să
//! citească cu o voce greșită. Replicile care s-ar suprapune se mută după precedenta (nu se grăbește vorbirea).

use crate::quiet_command;
use crate::tr;
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    EspeakNg,
    Espeak,
    Say,
}

pub(crate) fn on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.is_file())
}

pub fn detect() -> Option<(Engine, PathBuf)> {
    [("espeak-ng", Engine::EspeakNg), ("espeak", Engine::Espeak), ("say", Engine::Say)].into_iter().find_map(|(n, e)| on_path(n).map(|p| (e, p)))
}

/// Codul de voce pentru limba aplicației, sau `None` când motorul nu are voce pentru ea.
pub fn voice_for(engine: Engine, lang: &str) -> Option<&'static str> {
    let code = match lang {
        "ro" => "ro",
        "en" => "en",
        "fr" => "fr",
        "it" => "it",
        "es" => "es",
        "pt" => "pt",
        "de" => "de",
        "hu" => "hu",
        "uk" => "uk",
        "tr" => "tr",
        "ru" => "ru",
        "sr" => "sr",
        "sk" => "sk",
        "bg" => "bg",
        "hr" => "hr",
        "el" => "el",
        "cs" => "cs",
        "pl" => "pl",
        "hy" => "hy",
        "sq" => "sq",
        "mk" => "mk",
        "eo" if engine != Engine::Say => "eo",
        "la" if engine != Engine::Say => "la",
        _ => return None,
    };
    // `say` pe macOS are voci după nume, nu după cod: se lasă vocea implicită a sistemului pentru limba curentă
    Some(code)
}

/// Sintetizează `text` într-un WAV.
pub fn synth(engine: Engine, bin: &Path, lang: &str, text: &str, out: &Path) -> Result<()> {
    let voice = voice_for(engine, lang).ok_or_else(|| anyhow!("{}", tr!("motorul de voce nu are voce pentru limba „{}”", lang)))?;
    let text = crate::pronounce::apply(text, &crate::pronounce::current());
    let text: String = text.chars().filter(|c| !c.is_control()).take(400).collect();
    if text.trim().is_empty() {
        bail!("{}", tr!("replică goală"));
    }
    let mut c = quiet_command(bin);
    match engine {
        Engine::EspeakNg | Engine::Espeak => {
            // `--` încheie opțiunile: o replică care începe cu „-” nu e luată drept opțiune
            c.args(["-v", voice, "-w"]).arg(out).arg("--").arg(&text);
        }
        Engine::Say => {
            c.arg("-o").arg(out).arg("--data-format=LEI16@22050").arg("--").arg(&text);
        }
    }
    let o = c.stdin(Stdio::null()).output()?;
    if !o.status.success() || !out.is_file() {
        bail!("{}", tr!("motorul de voce a eșuat: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub t: f64,
    pub text: String,
}

/// Momentele de pornire: fiecare replică începe la `t`, dar nu înainte să se termine precedenta (+ `gap`).
pub fn schedule(cues: &[(f64, f64)], gap: f64) -> Vec<f64> {
    let mut starts = Vec::with_capacity(cues.len());
    let mut free = 0.0f64;
    for &(t, dur) in cues {
        let s = t.max(free).max(0.0);
        starts.push(s);
        free = s + dur + gap;
    }
    starts
}

/// Graful de amestec: fiecare WAV (intrarea `i+1`) întârziat la momentul lui, apoi însumat cu audio-ul clipului.
pub fn mix_graph(starts: &[f64], has_audio: bool) -> String {
    let mut g = String::new();
    for (i, s) in starts.iter().enumerate() {
        let ms = (s * 1000.0).round() as u64;
        g.push_str(&format!("[{}:a]adelay={ms}:all=1[n{i}];", i + 1));
    }
    let mut labels = String::new();
    if has_audio {
        labels.push_str("[0:a]");
    }
    for i in 0..starts.len() {
        labels.push_str(&format!("[n{i}]"));
    }
    let n = starts.len() + usize::from(has_audio);
    g.push_str(&format!("{labels}amix=inputs={n}:normalize=0:dropout_transition=0,alimiter=limit=0.95[a]"));
    g
}

pub struct Report {
    pub dst: PathBuf,
    pub cues: usize,
}

/// Amestecă vocea peste clip. Fiecare replică devine un WAV într-un dosar privat.
pub fn narrate(ffmpeg: &Path, src: &Path, cues: &[Cue], lang: &str) -> Result<Report> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    narrate_to(ffmpeg, src, cues, lang, &crate::post::derived(src, "narat", ext))
}

/// Ca `narrate`, dar scrie în `dst` (pentru pachetul multilingv, unde fiecare limbă are fișierul ei).
pub fn narrate_to(ffmpeg: &Path, src: &Path, cues: &[Cue], lang: &str, dst: &Path) -> Result<Report> {
    let (engine, bin) = detect().ok_or_else(|| anyhow!("{}", tr!("nu găsesc un motor de voce local (espeak-ng, espeak sau `say`); instalați unul")))?;
    if voice_for(engine, lang).is_none() {
        bail!("{}", tr!("motorul de voce nu are voce pentru limba „{}”", lang));
    }
    let cues: Vec<&Cue> = cues.iter().filter(|c| c.t.is_finite() && !c.text.trim().is_empty()).take(300).collect();
    if cues.is_empty() {
        bail!("{}", tr!("nu am nicio replică de citit"));
    }
    let tmp = crate::PrivateDir::new("narrate")?;
    let mut wavs = Vec::new();
    let mut durs = Vec::new();
    for (i, c) in cues.iter().enumerate() {
        let w = tmp.path().join(format!("r{i}.wav"));
        synth(engine, &bin, lang, &c.text, &w)?;
        durs.push((c.t, crate::ffmpeg::probe_duration(ffmpeg, &w).unwrap_or(2.0)));
        wavs.push(w);
    }
    let starts = schedule(&durs, 0.25);
    let (_, has_audio) = crate::post::probe_streams(ffmpeg, src);
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let mut a: Vec<String> = vec!["-i".into(), crate::post::p(src)];
    for w in &wavs {
        a.extend(["-i".into(), crate::post::p(w)]);
    }
    a.extend(crate::post::filter_complex_args(ffmpeg, &mix_graph(&starts, has_audio), tmp.path())?);
    a.extend(["-map", "0:v", "-map", "[a]", "-c:v", "copy", "-c:a", if ext == "webm" { "libopus" } else { "aac" }].map(String::from));
    a.push(crate::post::p(dst));
    crate::post::run(ffmpeg, &a)?;
    Ok(Report { dst: dst.to_path_buf(), cues: cues.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_cues_are_pushed_back_not_rushed() {
        let s = schedule(&[(1.0, 3.0), (2.0, 1.0), (10.0, 1.0)], 0.25);
        assert_eq!(s, vec![1.0, 4.25, 10.0]);
    }

    #[test]
    fn unsupported_languages_are_refused() {
        for l in ["rmy", "crh", "yi", "rue", "xx"] {
            assert_eq!(voice_for(Engine::EspeakNg, l), None, "{l}");
        }
        assert_eq!(voice_for(Engine::EspeakNg, "ro"), Some("ro"));
        assert_eq!(voice_for(Engine::Say, "eo"), None);
    }

    #[test]
    fn mix_graph_with_and_without_original_audio() {
        let g = mix_graph(&[1.0, 4.25], true);
        assert!(g.contains("[1:a]adelay=1000:all=1[n0]") && g.contains("[2:a]adelay=4250"));
        assert!(g.contains("[0:a][n0][n1]amix=inputs=3"));
        assert!(mix_graph(&[0.5], false).contains("[n0]amix=inputs=1"));
    }

    #[test]
    fn mix_actually_runs_with_ffmpeg_and_a_synthetic_wav() {
        // fără motor TTS aici: se construiește un WAV de probă și se verifică doar amestecul
        let Some(ff) = crate::ffmpeg::locate(&crate::config::Settings::default()).ok() else { return };
        let d = crate::PrivateDir::new("narr-test").unwrap();
        let (v, w, o) = (d.path().join("v.mp4"), d.path().join("w.wav"), d.path().join("o.mp4"));
        let ok = |a: &[&str]| quiet_command(&ff).args(["-hide_banner", "-loglevel", "error", "-y"]).args(a).status().map(|s| s.success()).unwrap_or(false);
        assert!(ok(&["-f", "lavfi", "-i", "color=c=black:s=64x64:d=4", "-pix_fmt", "yuv420p", v.to_str().unwrap()]));
        assert!(ok(&["-f", "lavfi", "-i", "sine=d=1", w.to_str().unwrap()]));
        let g = mix_graph(&[1.0], false);
        assert!(ok(&[
            "-i",
            v.to_str().unwrap(),
            "-i",
            w.to_str().unwrap(),
            "-filter_complex",
            &g,
            "-map",
            "0:v",
            "-map",
            "[a]",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            o.to_str().unwrap()
        ]));
        assert!(crate::ffmpeg::probe_duration(&ff, &o).unwrap() >= 3.9);
    }
}
