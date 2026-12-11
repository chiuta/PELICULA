// SPDX-License-Identifier: Apache-2.0
//! Ghid pas cu pas dintr-o înregistrare: fiecare clic din jurnalul de evenimente devine un pas, cu cadrul din acel
//! moment (zona clicului încadrată), iar eticheta elementului apăsat se citește cu OCR din jurul cursorului.
//! Rezultatul este un document autonom (HTML cu imagini încorporate) sau Markdown cu un dosar de imagini.
//!
//! Confidențialitate: tastele tipărite nu intră în ghid (jurnalul păstrează implicit doar combinațiile și tastele
//! netipăribile, iar aici se folosesc numai acelea), iar datele sensibile găsite pe cadre (adrese de e-mail,
//! numere de card, IBAN, chei, valori după „parolă:”) sunt acoperite cu negru; o etichetă care ar fi ea însăși
//! sensibilă nu apare în text. Ca la `redact`, detectarea e euristică: ghidul trebuie citit înainte de partajare.
//! Fără tesseract, pașii nu au etichete și cadrele NU sunt acoperite.

use crate::redact::{parse_tsv, sensitive, Word};
use crate::{quiet_command, tr, PrivateDir};
use anyhow::{bail, Result};
use image::{Rgb, RgbImage};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Debug, PartialEq)]
pub struct Click {
    pub t: f64,
    pub x: f64,
    pub y: f64,
    pub button: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub t: f64,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Click,
    RightClick,
    DoubleClick,
    Keys,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub kind: Kind,
    /// Momentul cadrului ales, în secunde.
    pub frame_t: f64,
    /// Locul clicului în cadru (lipsește la pașii cu taste).
    pub at: Option<(f64, f64)>,
    pub keys: String,
}

const MAX_STEPS: usize = 300;

/// Grupează clicurile și tastele în pași. Două clicuri apropiate în timp și spațiu devin un dublu clic; tastele repetate
/// într-o clipă (auto-repetare) se comprimă.
pub fn plan(clicks: &[Click], keys: &[Key]) -> Vec<Step> {
    let mut cs: Vec<&Click> = clicks.iter().filter(|c| c.t.is_finite() && c.x.is_finite() && c.y.is_finite()).collect();
    cs.sort_by(|a, b| a.t.total_cmp(&b.t));
    let mut steps: Vec<(f64, Step)> = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let mut j = i + 1;
        while j < cs.len() && cs[j].t - cs[j - 1].t <= 0.6 && cs[j].button == c.button && (cs[j].x - c.x).abs() <= 12.0 && (cs[j].y - c.y).abs() <= 12.0 {
            j += 1;
        }
        let kind = if c.button == 3 {
            Kind::RightClick
        } else if j - i >= 2 {
            Kind::DoubleClick
        } else {
            Kind::Click
        };
        steps.push((c.t, Step { kind, frame_t: (c.t - 0.25).max(0.0), at: Some((c.x, c.y)), keys: String::new() }));
        i = j;
    }
    let mut ks: Vec<&Key> = keys.iter().filter(|k| k.t.is_finite() && !k.label.trim().is_empty()).collect();
    ks.sort_by(|a, b| a.t.total_cmp(&b.t));
    let mut last: Option<&Key> = None;
    for k in ks {
        if last.is_some_and(|l| l.label == k.label && k.t - l.t < 0.3) {
            last = Some(k);
            continue;
        }
        steps.push((k.t, Step { kind: Kind::Keys, frame_t: k.t + 0.4, at: None, keys: k.label.trim().to_string() }));
        last = Some(k);
    }
    steps.sort_by(|a, b| a.0.total_cmp(&b.0));
    steps.into_iter().map(|(_, s)| s).collect()
}

/// Eticheta din jurul punctului: cuvântul sub cursor (sau cel mai apropiat, la cel mult 40 px) plus vecinii de pe același
/// rând care îi sunt lipiți. `None` dacă nu e text citibil sau dacă textul e sensibil.
pub fn label_at(words: &[Word], x: f64, y: f64) -> Option<String> {
    let hidden: std::collections::HashSet<usize> = sensitive(words).into_iter().collect();
    let dist = |w: &Word| -> f64 {
        let dx = (w.x as f64 - x).max(0.0).max(x - (w.x + w.w) as f64);
        let dy = (w.y as f64 - y).max(0.0).max(y - (w.y + w.h) as f64);
        (dx * dx + dy * dy).sqrt()
    };
    let (hit, d) = words.iter().enumerate().map(|(i, w)| (i, dist(w))).min_by(|a, b| a.1.total_cmp(&b.1))?;
    if d > 40.0 || hidden.contains(&hit) {
        return None;
    }
    let line = words[hit].line;
    let mut same: Vec<usize> = (0..words.len()).filter(|&i| words[i].line == line).collect();
    same.sort_by_key(|&i| words[i].x);
    let pos = same.iter().position(|&i| i == hit)?;
    let near = |a: &Word, b: &Word| (b.x - (a.x + a.w)).abs() as f64 <= (a.h.max(b.h).max(10)) as f64;
    let (mut lo, mut hi) = (pos, pos);
    while hi - lo < 5 && hi + 1 < same.len() && near(&words[same[hi]], &words[same[hi + 1]]) && !hidden.contains(&same[hi + 1]) {
        hi += 1;
    }
    while hi - lo < 5 && lo > 0 && near(&words[same[lo - 1]], &words[same[lo]]) && !hidden.contains(&same[lo - 1]) {
        lo -= 1;
    }
    let text = same[lo..=hi]
        .iter()
        .map(|&i| words[i].text.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '+' | '#' | '&' | '.' | '-' | '/')).to_string())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let letters = text.chars().filter(|c| c.is_alphanumeric()).count();
    (letters >= 2 && text.chars().count() <= 60).then_some(text)
}

pub fn step_text(s: &Step, label: Option<&str>) -> String {
    match (s.kind, label) {
        (Kind::Keys, _) => tr!("Apăsați {}", s.keys),
        (Kind::Click, Some(l)) => tr!("Clic pe „{}”", l),
        (Kind::RightClick, Some(l)) => tr!("Clic dreapta pe „{}”", l),
        (Kind::DoubleClick, Some(l)) => tr!("Dublu clic pe „{}”", l),
        (Kind::Click, None) => tr!("Clic în zona încadrată"),
        (Kind::RightClick, None) => tr!("Clic dreapta în zona încadrată"),
        (Kind::DoubleClick, None) => tr!("Dublu clic în zona încadrată"),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Markdown: caracterele care ar putea fi interpretate se scapă.
fn md_esc(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|') {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

pub struct Rendered {
    pub text: String,
    /// JPEG-ul pasului, deja redus și cu zonele sensibile acoperite.
    pub image: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Html,
    Markdown,
}

pub fn html(title: &str, steps: &[Rendered]) -> String {
    use base64::Engine as _;
    let mut h = format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{t}</title>\n<style>body{{font:16px/1.5 system-ui,sans-serif;max-width:56rem;margin:2rem auto;padding:0 1rem;color:#1b1b1b}}li{{margin:0 0 2rem}}li p{{font-weight:600;margin:.2rem 0 .6rem}}img{{max-width:100%;border:1px solid #bbb;border-radius:6px}}.n{{color:#555;font-size:.9rem}}</style></head><body>\n<h1>{t}</h1>\n<p class=\"n\">{note}</p>\n<ol>\n",
        t = esc(title),
        note = esc(&tr!("Zona clicului este încadrată cu roșu; datele sensibile găsite sunt acoperite. Verificați ghidul înainte de a-l partaja."))
    );
    for s in steps {
        h.push_str(&format!("<li><p>{}</p>", esc(&s.text)));
        if let Some(img) = &s.image {
            h.push_str(&format!("<img alt=\"{}\" src=\"data:image/jpeg;base64,{}\">", esc(&s.text), base64::engine::general_purpose::STANDARD.encode(img)));
        }
        h.push_str("</li>\n");
    }
    h.push_str("</ol>\n</body></html>\n");
    h
}

pub fn markdown(title: &str, steps: &[Rendered], images_dir_name: &str) -> String {
    let mut m = format!(
        "# {}\n\n{}\n\n",
        md_esc(title),
        md_esc(&tr!("Zona clicului este încadrată cu roșu; datele sensibile găsite sunt acoperite. Verificați ghidul înainte de a-l partaja."))
    );
    for (i, s) in steps.iter().enumerate() {
        m.push_str(&format!("{}. {}\n", i + 1, md_esc(&s.text)));
        if s.image.is_some() {
            m.push_str(&format!("\n    ![{}]({}/{:03}.jpg)\n", md_esc(&s.text), images_dir_name, i + 1));
        }
        m.push('\n');
    }
    m
}

#[allow(clippy::too_many_arguments)]
fn draw_rect(img: &mut RgbImage, x0: i64, y0: i64, x1: i64, y1: i64, color: Rgb<u8>, thickness: i64, filled: bool) {
    let (w, h) = (img.width() as i64, img.height() as i64);
    for y in y0.max(0)..y1.min(h) {
        for x in x0.max(0)..x1.min(w) {
            let edge = x < x0 + thickness || x >= x1 - thickness || y < y0 + thickness || y >= y1 - thickness;
            if filled || edge {
                img.put_pixel(x as u32, y as u32, color);
            }
        }
    }
}

/// Acoperă cuvintele sensibile, încadrează locul clicului și reduce imaginea la cel mult 1280 px lățime; JPEG.
pub fn annotate(mut img: RgbImage, words: &[Word], at: Option<(f64, f64)>) -> Result<Vec<u8>> {
    for k in sensitive(words) {
        let w = &words[k];
        draw_rect(&mut img, (w.x - 4) as i64, (w.y - 4) as i64, (w.x + w.w + 4) as i64, (w.y + w.h + 4) as i64, Rgb([0, 0, 0]), 0, true);
    }
    if let Some((x, y)) = at {
        let (x, y) = (x.round() as i64, y.round() as i64);
        if x >= 0 && y >= 0 && x < img.width() as i64 && y < img.height() as i64 {
            draw_rect(&mut img, x - 34, y - 22, x + 34, y + 22, Rgb([230, 30, 30]), 4, false);
        }
    }
    let img = if img.width() > 1280 {
        let h = (img.height() as f64 * 1280.0 / img.width() as f64).round().max(1.0) as u32;
        image::imageops::resize(&img, 1280, h, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78).encode_image(&img)?;
    Ok(out)
}

pub struct Report {
    pub dst: PathBuf,
    pub steps: usize,
    /// `false` când tesseract lipsește: fără etichete și fără acoperirea datelor sensibile.
    pub ocr: bool,
}

fn grab(ffmpeg: &Path, src: &Path, t: f64, out: &Path) -> Result<()> {
    let o = quiet_command(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &format!("{t:.3}"), "-i"])
        .arg(crate::config::absolute(src))
        .args(["-frames:v", "1"])
        .arg(out)
        .stdin(Stdio::null())
        .output()?;
    if !o.status.success() || !out.is_file() {
        bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(())
}

/// Construiește ghidul. `origin` = colțul zonei capturate în coordonatele ecranului (ca la `zoom`).
pub fn build(ffmpeg: &Path, src: &Path, clicks: &[Click], keys: &[Key], origin: (f64, f64), langs: &[String], fmt: Format) -> Result<Report> {
    let mut steps = plan(clicks, keys);
    if steps.is_empty() {
        bail!("{}", tr!("nu am găsit niciun clic sau nicio tastă de transformat în pași; înregistrați cu --clicks"));
    }
    steps.truncate(MAX_STEPS);
    let tess = crate::redact::which_tesseract();
    let lang = if langs.is_empty() { "eng".to_string() } else { langs.join("+") };
    let tmp = PrivateDir::new("guide")?;
    let mut rendered = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        let png = tmp.path().join(format!("s{i}.png"));
        let at = s.at.map(|(x, y)| (x - origin.0, y - origin.1));
        let mut words = Vec::new();
        let mut image = None;
        if grab(ffmpeg, src, s.frame_t, &png).is_ok() {
            if let Some(t) = &tess {
                if let Ok(o) = quiet_command(t).arg(&png).arg("stdout").args(["-l", &lang, "--psm", "11", "tsv"]).stdin(Stdio::null()).output() {
                    if o.status.success() {
                        words = parse_tsv(&String::from_utf8_lossy(&o.stdout));
                    }
                }
            }
            if let Ok(img) = image::open(&png) {
                image = annotate(img.to_rgb8(), &words, at).ok();
            }
            let _ = std::fs::remove_file(&png);
        }
        let label = at.and_then(|(x, y)| label_at(&words, x, y));
        rendered.push(Rendered { text: step_text(s, label.as_deref()), image });
    }
    let title = src.file_stem().and_then(|s| s.to_str()).map(|s| tr!("Ghid: {}", s)).unwrap_or_else(|| tr!("Ghid pas cu pas"));
    let dst = match fmt {
        Format::Html => {
            let dst = crate::post::derived(src, "ghid", "html");
            crate::config::write_atomic(&dst, html(&title, &rendered).as_bytes())?;
            dst
        }
        Format::Markdown => {
            let dst = crate::post::derived(src, "ghid", "md");
            let dir = dst.with_extension("");
            std::fs::create_dir_all(&dir)?;
            for (i, r) in rendered.iter().enumerate() {
                if let Some(img) = &r.image {
                    crate::config::write_atomic(&dir.join(format!("{:03}.jpg", i + 1)), img)?;
                }
            }
            let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("ghid").to_string();
            crate::config::write_atomic(&dst, markdown(&title, &rendered, &name).as_bytes())?;
            dst
        }
    };
    crate::config::restrict(&dst);
    Ok(Report { dst, steps: rendered.len(), ocr: tess.is_some() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(t: &str, x: i32, y: i32, line: u32) -> Word {
        Word { text: t.into(), x, y, w: (t.chars().count() as i32) * 9, h: 14, line: (1, 1, 1, line) }
    }

    #[test]
    fn plan_merges_double_clicks_marks_right_clicks_and_dedups_key_repeat() {
        let clicks = vec![
            Click { t: 2.0, x: 100.0, y: 50.0, button: 1 },
            Click { t: 2.3, x: 102.0, y: 51.0, button: 1 },
            Click { t: 5.0, x: 400.0, y: 300.0, button: 3 },
            Click { t: 9.0, x: 10.0, y: 10.0, button: 1 },
            Click { t: f64::NAN, x: 0.0, y: 0.0, button: 1 },
        ];
        let keys = vec![Key { t: 7.0, label: "Ctrl+S".into() }, Key { t: 7.1, label: "Ctrl+S".into() }, Key { t: 7.2, label: "".into() }];
        let p = plan(&clicks, &keys);
        let kinds: Vec<Kind> = p.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, vec![Kind::DoubleClick, Kind::RightClick, Kind::Keys, Kind::Click]);
        assert!((p[0].frame_t - 1.75).abs() < 1e-9, "cadrul e luat chiar înaintea clicului");
        assert_eq!(p[2].keys, "Ctrl+S");
        assert!(p[2].at.is_none());
    }

    #[test]
    fn label_comes_from_the_words_around_the_click_and_never_from_sensitive_text() {
        let words = vec![word("Salvează", 100, 100, 1), word("fișierul", 180, 100, 1), word("Anulează", 400, 100, 1), word("ana.pop@example.com", 100, 200, 2)];
        assert_eq!(label_at(&words, 120.0, 105.0).as_deref(), Some("Salvează fișierul"));
        assert_eq!(label_at(&words, 405.0, 108.0).as_deref(), Some("Anulează"));
        assert_eq!(label_at(&words, 130.0, 205.0), None, "textul sensibil nu devine etichetă");
        assert_eq!(label_at(&words, 700.0, 700.0), None, "prea departe de orice text");
        assert_eq!(label_at(&[], 1.0, 1.0), None);
    }

    #[test]
    fn annotate_blacks_out_sensitive_words_and_frames_the_click() {
        let img = RgbImage::from_pixel(400, 200, Rgb([255, 255, 255]));
        let words = vec![word("ana.pop@example.com", 20, 20, 1)];
        let jpg = annotate(img, &words, Some((300.0, 150.0))).unwrap();
        let out = image::load_from_memory(&jpg).unwrap().to_rgb8();
        assert!(out.get_pixel(60, 27)[0] < 40, "zona sensibilă e neagră");
        let p = out.get_pixel(300 - 34 + 1, 150);
        assert!(p[0] > 180 && p[1] < 90, "chenarul roșu: {p:?}");
        assert!(out.get_pixel(300, 150)[0] > 200, "interiorul rămâne neatins");
        // imaginile mari se reduc
        let big = annotate(RgbImage::new(2560, 1440), &[], None).unwrap();
        assert_eq!(image::load_from_memory(&big).unwrap().width(), 1280);
    }

    #[test]
    fn rendered_documents_escape_untrusted_text() {
        let steps = vec![Rendered { text: "Clic pe „<script>alert(1)</script> & |*_”".into(), image: Some(vec![1, 2, 3]) }];
        let h = html("t<b>", &steps);
        assert!(!h.contains("<script>") && h.contains("&lt;script&gt;") && h.contains("t&lt;b&gt;"));
        assert!(h.contains("data:image/jpeg;base64,AQID"));
        let m = markdown("t", &steps, "g");
        assert!(m.contains("\\<script\\>") && m.contains("\\|\\*\\_") && m.contains("g/001.jpg"));
    }

    fn have(cmd: &str) -> Option<PathBuf> {
        std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(cmd)).find(|c| c.is_file()))
    }

    #[test]
    fn real_clip_gives_labeled_steps_with_redacted_email() {
        let (Some(ff), Some(_)) = (have("ffmpeg"), have("tesseract")) else { return };
        let font = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
        if !Path::new(font).is_file() {
            return;
        }
        let dir = PrivateDir::new("test-guide").unwrap();
        let src = dir.path().join("t.mp4");
        let vf = format!(
            "drawtext=fontfile={font}:text='Salvează':fontsize=48:fontcolor=white:x=100:y=150,drawtext=fontfile={font}:text='ana.pop@example.com':fontsize=48:fontcolor=white:x=100:y=300"
        );
        let ok = quiet_command(&ff)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=black:s=960x540:r=10:d=6", "-vf", &vf, "-pix_fmt", "yuv420p"])
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok);
        let clicks = vec![Click { t: 2.0, x: 160.0, y: 175.0, button: 1 }];
        let r = build(&ff, &src, &clicks, &[Key { t: 4.0, label: "Ctrl+S".into() }], (0.0, 0.0), &["eng".to_string()], Format::Html).unwrap();
        assert_eq!(r.steps, 2);
        let page = std::fs::read_to_string(&r.dst).unwrap();
        assert!(page.contains("Clic pe „Salveaz") || page.contains("Clic pe „Salve"), "{}", &page[..page.len().min(900)]);
        assert!(page.contains("Ctrl+S"));
        assert!(!page.contains("example.com"));
    }
}
