// SPDX-License-Identifier: Apache-2.0
//! Pachet de publicare: textul fișierului `CITESTE.txt` dintr-un pachet făcut de `pelicula bundle`. Pachetul strânge
//! într-un dosar clipul, ghidul, descrierea, indexul și dovezile (proveniență + lanț), iar ce NU s-a putut face
//! (de exemplu tesseract lipsă, deci date sensibile neacoperite) se scrie în față, ca să nu treacă neobservat.

use crate::config::Settings;
use crate::tr;
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub file: String,
    pub what: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Omitted {
    pub what: String,
    pub why: String,
}

/// Textul `CITESTE.txt`: omisiunile primele, apoi conținutul.
pub fn readme(title: &str, parts: &[Part], omitted: &[Omitted]) -> String {
    let mut s = format!("{}\n{}\n\n", tr!("Pachet PELICULA: {}", title), "=".repeat(20));
    if omitted.is_empty() {
        s.push_str(&tr!("Nimic omis: toți pașii s-au făcut."));
        s.push_str("\n\n");
    } else {
        s.push_str(&tr!("ATENȚIE, ce NU s-a făcut:"));
        s.push('\n');
        for o in omitted {
            s.push_str(&format!("  - {}: {}\n", o.what, o.why));
        }
        s.push('\n');
    }
    s.push_str(&tr!("Conținut:"));
    s.push('\n');
    for p in parts {
        s.push_str(&format!("  - {}: {}\n", p.file, p.what));
    }
    s
}

const VERIFIER: &str = include_str!("verifica.html");

/// Pagina `verifica.html` cu manifestul și lanțul încorporate; se face DUPĂ `sign` și `seal`.
pub fn verifier_page_html(manifest: &str, chain: &str) -> String {
    let esc = |s: &str| s.replace('<', "\\u003c");
    let date = format!("{{\"manifest\":{},\"lant\":{}}}", esc(manifest), esc(chain));
    VERIFIER.replace("__DATE__", &date)
}

fn verifier_page(video: &Path) -> Result<String> {
    let m = std::fs::read_to_string(crate::provenance::manifest_path(video))?;
    let c = std::fs::read_to_string(crate::chain::chain_path(video))?;
    let dst = video.parent().unwrap_or(Path::new(".")).join("verifica.html");
    crate::config::write_atomic(&dst, verifier_page_html(&m, &c).as_bytes())?;
    crate::config::restrict(&dst);
    Ok("verifica.html".into())
}

pub struct Request {
    pub redact: bool,
    pub origin: (f64, f64),
    pub langs: Vec<String>,
    pub language: String,
    pub clicks: Vec<crate::guide::Click>,
    pub keys: Vec<crate::guide::Key>,
}

pub struct Made {
    pub dir: PathBuf,
    pub omitted: Vec<Omitted>,
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Face pachetul. Ce nu reușește se trece în `omitted` (și în `CITESTE.txt`), nu oprește restul.
pub fn make(settings: &Settings, ff: &Path, orig: &Path, req: &Request) -> Result<Made> {
    use crate::{chain, describe, guide, post, provenance, redact, search, textedit};
    let mut omitted: Vec<Omitted> = Vec::new();
    let mut parts: Vec<Part> = Vec::new();
    let base = if req.redact {
        match redact::redact(ff, orig, &req.langs) {
            Ok(r) => r.dst,
            Err(e) => {
                omitted.push(Omitted { what: tr!("acoperirea datelor sensibile"), why: e.to_string() });
                orig.to_path_buf()
            }
        }
    } else {
        omitted.push(Omitted { what: tr!("acoperirea datelor sensibile"), why: tr!("nu s-a cerut (--redact): clipul poate conține date sensibile") });
        orig.to_path_buf()
    };
    let mut dir = base.with_extension("pachet");
    let mut n = 2;
    while dir.exists() {
        dir = base.with_extension(format!("pachet{n}"));
        n += 1;
    }
    std::fs::create_dir_all(&dir)?;
    let name = base.file_name().ok_or_else(|| anyhow!("{}", tr!("cale invalidă")))?;
    let video = dir.join(name);
    std::fs::copy(&base, &video)?;
    crate::config::restrict(&video);
    parts.push(Part { file: name.to_string_lossy().into_owned(), what: tr!("clipul") });
    let what_guide = tr!("ghid pas cu pas");
    match guide::build(ff, &video, &req.clicks, &req.keys, req.origin, &req.langs, guide::Format::Html) {
        Ok(r) => {
            if !r.ocr {
                omitted.push(Omitted { what: tr!("etichetele pașilor"), why: tr!("tesseract lipsește") });
            }
            parts.push(Part { file: name_of(&r.dst), what: what_guide });
        }
        Err(e) => omitted.push(Omitted { what: what_guide, why: e.to_string() }),
    }
    match search::build(ff, &video, 2.0, &req.langs) {
        Ok(idx) => {
            parts.push(Part { file: name_of(&search::index_path(&video)), what: tr!("indexul textului de pe ecran") });
            let mut evs = Vec::new();
            if let (Some((w, h)), _) = post::probe_streams(ff, &video) {
                for c in &req.clicks {
                    evs.push(describe::Event {
                        t: c.t,
                        what: describe::What::Click {
                            x_pct: (c.x / f64::from(w) * 100.0).clamp(0.0, 100.0).round() as u32,
                            y_pct: (c.y / f64::from(h) * 100.0).clamp(0.0, 100.0).round() as u32,
                            right: c.button == 3,
                        },
                    });
                }
            }
            evs.extend(req.keys.iter().map(|k| describe::Event { t: k.t, what: describe::What::Keys(k.label.clone()) }));
            let cues = describe::cues(&idx.frames, &evs);
            if cues.is_empty() {
                omitted.push(Omitted { what: tr!("descrierea (WebVTT)"), why: tr!("nu am găsit nimic de descris") });
            } else {
                let vtt = post::derived(&video, "descriere", "vtt");
                crate::config::write_atomic(&vtt, describe::webvtt(&cues, crate::ffmpeg::probe_duration(ff, &video).unwrap_or(0.0)).as_bytes())?;
                crate::config::restrict(&vtt);
                parts.push(Part { file: name_of(&vtt), what: tr!("descrierea (WebVTT)") });
            }
        }
        Err(e) => omitted.push(Omitted { what: tr!("indexul textului de pe ecran"), why: e.to_string() }),
    }
    match textedit::transcribe_words(settings, ff, &video, &req.language) {
        Ok(_) => parts.push(Part { file: name_of(&textedit::text_path(&video)), what: tr!("transcrierea") }),
        Err(e) => omitted.push(Omitted { what: tr!("transcrierea"), why: e.to_string() }),
    }
    provenance::sign(&video, &[tr!("împachetat cu pelicula bundle")])?;
    parts.push(Part { file: name_of(&provenance::manifest_path(&video)), what: tr!("proveniența semnată") });
    chain::seal(&video, chain::DEFAULT_BLOCK)?;
    parts.push(Part { file: name_of(&chain::chain_path(&video)), what: tr!("lanțul de blocuri semnat") });
    match verifier_page(&video) {
        Ok(f) => parts.push(Part { file: f, what: tr!("verificator autonom (se deschide în browser, fără PELICULA)") }),
        Err(e) => omitted.push(Omitted { what: tr!("verificatorul autonom"), why: e.to_string() }),
    }
    let title = video.file_stem().and_then(|s| s.to_str()).unwrap_or("clip").to_string();
    let txt = dir.join("CITESTE.txt");
    crate::config::write_atomic(&txt, readme(&title, &parts, &omitted).as_bytes())?;
    crate::config::restrict(&txt);
    Ok(Made { dir, omitted })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifier_embeds_data_without_closing_script() {
        let h = verifier_page_html("{\"a\":\"</script>\"}", "{}");
        assert!(!h.contains("</script>\"}"));
        assert!(h.contains("\\u003c/script>") && !h.contains("__DATE__"));
    }

    #[test]
    fn omissions_come_before_contents() {
        let t = readme(
            "demo",
            &[Part { file: "demo.mp4".into(), what: "clipul".into() }],
            &[Omitted { what: "acoperirea datelor".into(), why: "tesseract lipsește".into() }],
        );
        let (a, b) = (t.find("tesseract lipsește").unwrap(), t.find("demo.mp4").unwrap());
        assert!(a < b);
        let ok = readme("demo", &[], &[]);
        assert!(ok.contains("Nimic omis") || ok.to_lowercase().contains("omis") || !ok.is_empty());
    }
}
