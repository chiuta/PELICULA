// SPDX-License-Identifier: Apache-2.0
//! Pachet multilingv: din pașii unui ghid face, pentru fiecare limbă cerută, subtitrări WebVTT și, dacă motorul local de
//! voce are voce pentru limba aceea, o versiune a clipului cu narare. Rezultatul stă într-un dosar `nume.dublaj`.
//!
//! Limite, spuse deschis: se traduce formularea pașilor („Clic pe…”, „Apăsați…”), cu traducerile aplicației, NU
//! etichetele din interfața clipului (acestea sunt textul citit de pe ecran). Traducerile pentru romani, tătara
//! crimeeană, idiș, rusină, esperanto și latină sunt făcute automat și sunt cele mai slabe. Limbile fără voce locală
//! primesc doar subtitrări, iar raportul spune care.

use crate::guide::{step_text, Step};
use crate::narrate::{self, Cue};
use crate::tr;
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};

pub struct Made {
    pub lang: String,
    pub vtt: PathBuf,
    /// Clipul cu voce, dacă s-a putut.
    pub video: Option<PathBuf>,
    /// De ce lipsește vocea.
    pub no_voice: Option<String>,
}

pub struct Report {
    pub dir: PathBuf,
    pub made: Vec<Made>,
}

/// Redă limba aplicației la loc chiar dacă ceva eșuează la mijloc.
struct Restore(&'static str);
impl Drop for Restore {
    fn drop(&mut self) {
        pelicula_msg::set_language(self.0);
    }
}

/// Replicile unui ghid în limba `lang` (limba curentă a mesajelor se schimbă doar cât durează apelul).
pub fn cues_in(lang: &str, steps: &[(Step, Option<String>)]) -> Vec<(f64, String)> {
    let _g = Restore(pelicula_msg::language());
    pelicula_msg::set_language(lang);
    steps.iter().map(|(s, l)| (s.frame_t, step_text(s, l.as_deref()))).collect()
}

pub fn pack(ffmpeg: &Path, src: &Path, steps: &[(Step, Option<String>)], langs: &[String]) -> Result<Report> {
    if langs.is_empty() {
        bail!("{}", tr!("cereți cel puțin o limbă (--langs ro,en,fr)"));
    }
    for l in langs {
        if !pelicula_msg::codes().contains(&l.as_str()) {
            bail!("{}", tr!("limba „{}” nu e între cele 27 ale aplicației", l));
        }
    }
    if steps.is_empty() {
        bail!("{}", tr!("nu am nicio replică de citit"));
    }
    let dur = crate::ffmpeg::probe_duration(ffmpeg, src).unwrap_or(0.0);
    let dir = {
        let base = src.with_extension("dublaj");
        let mut d = base.clone();
        let mut n = 2;
        while d.exists() {
            d = src.with_extension(format!("dublaj{n}"));
            n += 1;
        }
        d
    };
    std::fs::create_dir_all(&dir)?;
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_string();
    let stem = src.file_stem().and_then(|s| s.to_str()).ok_or_else(|| anyhow!("{}", tr!("cale invalidă")))?.to_string();
    let mut made = Vec::new();
    for lang in langs {
        let texts = cues_in(lang, steps);
        let vtt = dir.join(format!("{stem}.{lang}.vtt"));
        crate::config::write_atomic(&vtt, crate::describe::webvtt(&texts, dur).as_bytes())?;
        crate::config::restrict(&vtt);
        let cues: Vec<Cue> = texts.into_iter().map(|(t, text)| Cue { t, text }).collect();
        let video = dir.join(format!("{stem}.{lang}.{ext}"));
        let (video, no_voice) = match narrate::narrate_to(ffmpeg, src, &cues, lang, &video) {
            Ok(_) => (Some(video), None),
            Err(e) => (None, Some(e.to_string())),
        };
        made.push(Made { lang: lang.clone(), vtt, video, no_voice });
    }
    Ok(Report { dir, made })
}
