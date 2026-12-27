// SPDX-License-Identifier: Apache-2.0
//! Estompare automată a datelor sensibile dintr-un clip: se extrage câte un cadru pe secundă, tesseract
//! citește cuvintele cu pozițiile lor, iar adresele de e-mail, numerele lungi (carduri), IBAN-urile, cheile/token-urile
//! și cuvintele de după „parola:” sunt acoperite (negru opac) doar cât sunt vizibile.
//! Detectarea e euristică: nu garantează că a prins tot, deci clipul rezultat trebuie verificat.

use crate::quiet_command;
use crate::tr;
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub line: (u32, u32, u32, u32),
}

/// Un dreptunghi de estompat, între `t0` și `t1` secunde.
#[derive(Clone, Debug, PartialEq)]
pub struct Box {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub t0: f64,
    pub t1: f64,
}

/// Citește ieșirea `tesseract … tsv` (cuvintele sunt nivelul 5).
pub fn parse_tsv(tsv: &str) -> Vec<Word> {
    tsv.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() < 12 || c[0] != "5" {
                return None;
            }
            let text = c[11].trim().to_string();
            let conf: f32 = c[10].parse().ok()?;
            if text.is_empty() || conf < 30.0 {
                return None;
            }
            let n = |i: usize| c[i].parse::<i32>().ok();
            Some(Word { text, x: n(6)?, y: n(7)?, w: n(8)?, h: n(9)?, line: (n(1)? as u32, n(2)? as u32, n(3)? as u32, n(4)? as u32) })
        })
        .collect()
}

pub(crate) fn is_email(t: &str) -> bool {
    let t = t.trim_matches(|c: char| !c.is_alphanumeric());
    match t.split_once('@') {
        Some((a, b)) => !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.'),
        None => false,
    }
}

pub(crate) fn digits(t: &str) -> usize {
    t.chars().filter(|c| c.is_ascii_digit()).count()
}

pub(crate) fn is_iban(t: &str) -> bool {
    let t: String = t.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    t.len() >= 15 && t.len() <= 34 && t[..2].chars().all(|c| c.is_ascii_uppercase()) && t[2..4].chars().all(|c| c.is_ascii_digit())
}

pub(crate) fn is_token(t: &str) -> bool {
    let t: String = t.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')).collect();
    t.len() >= 24 && t.chars().any(|c| c.is_ascii_digit()) && t.chars().any(|c| c.is_ascii_alphabetic())
}

pub(crate) fn is_label(t: &str) -> bool {
    let l = t.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    matches!(
        l.as_str(),
        "password"
            | "parola"
            | "parolă"
            | "pass"
            | "passwd"
            | "passphrase"
            | "secret"
            | "token"
            | "pin"
            | "apikey"
            | "api_key"
            | "api-key"
            | "key"
            | "bearer"
            | "cvv"
            | "cvc"
            | "passwort"
            | "kennwort"
            | "mdp"
            | "contraseña"
            | "contrasena"
            | "senha"
            | "jeton"
            | "parol"
            | "пароль"
            | "парола"
            | "lozinka"
            | "heslo"
            | "hasło"
            | "jelszó"
            | "şifre"
            | "sifre"
    ) && t.ends_with([':', '='])
}

/// Indicii cuvintelor care trebuie acoperite.
pub fn sensitive(words: &[Word]) -> Vec<usize> {
    let mut hit = vec![false; words.len()];
    for (i, w) in words.iter().enumerate() {
        if is_email(&w.text) || is_iban(&w.text) || is_token(&w.text) || digits(&w.text) >= 13 {
            hit[i] = true;
        }
        if is_label(&w.text) {
            if let Some(n) = words.get(i + 1) {
                if n.line == w.line {
                    hit[i + 1] = true;
                }
            }
        }
    }
    // IBAN tipărit în grupuri de câte 4 („RO49 AAAA 1B31 0075 9384 0000”): niciun grup singur nu arată a IBAN
    for (i, w) in words.iter().enumerate() {
        let t = &w.text;
        let head = t.len() == 4 && t[..2].chars().all(|c| c.is_ascii_uppercase()) && t[2..].chars().all(|c| c.is_ascii_digit());
        if !head {
            continue;
        }
        let (mut j, mut total) = (i + 1, 4usize);
        while j < words.len()
            && words[j].line == w.line
            && !words[j].text.is_empty()
            && words[j].text.len() <= 4
            && words[j].text.chars().all(|c| c.is_ascii_alphanumeric())
            && total + words[j].text.len() <= 34
        {
            total += words[j].text.len();
            j += 1;
        }
        if total >= 15 && j - i >= 4 {
            for h in hit.iter_mut().take(j).skip(i) {
                *h = true;
            }
        }
    }
    // numere împărțite în grupuri pe același rând (ex. 4111 1111 1111 1111)
    let mut i = 0;
    while i < words.len() {
        let mut j = i;
        let mut total = 0;
        while j < words.len() && words[j].line == words[i].line && words[j].text.chars().all(|c| c.is_ascii_digit() || c == '-') && digits(&words[j].text) > 0 {
            total += digits(&words[j].text);
            j += 1;
        }
        if total >= 13 {
            for h in hit.iter_mut().take(j).skip(i) {
                *h = true;
            }
        }
        i = j.max(i + 1);
    }
    hit.iter().enumerate().filter_map(|(i, h)| h.then_some(i)).collect()
}

fn overlaps(a: &Box, b: &Box) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// Unește aceleași zone văzute în secunde consecutive, ca să nu se creeze sute de filtre.
pub fn merge(boxes: Vec<Box>) -> Vec<Box> {
    let mut out: Vec<Box> = Vec::new();
    for b in boxes {
        if let Some(o) = out.iter_mut().find(|o| overlaps(o, &b) && b.t0 <= o.t1 + 0.01) {
            let (x0, y0) = (o.x.min(b.x), o.y.min(b.y));
            let (x1, y1) = ((o.x + o.w).max(b.x + b.w), (o.y + o.h).max(b.y + b.h));
            *o = Box { x: x0, y: y0, w: x1 - x0, h: y1 - y0, t0: o.t0.min(b.t0), t1: o.t1.max(b.t1) };
        } else {
            out.push(b);
        }
    }
    out
}

/// Lanțul de filtre: fiecare zonă e acoperită cu un dreptunghi negru opac doar în intervalul ei. Fără estompare sau
/// mozaic: acelea păstrează informație din care codurile scurte se pot recupera.
pub fn filter_graph(boxes: &[Box], vw: i32, vh: i32) -> String {
    let mut g = String::new();
    let mut cur = "0:v".to_string();
    for (i, b) in boxes.iter().enumerate() {
        let x = b.x.min(vw - 4).max(0);
        let y = b.y.min(vh - 4).max(0);
        let w = b.w.min(vw - x).max(4);
        let h = b.h.min(vh - y).max(4);
        let next = format!("v{i}");
        g.push_str(&format!("[{cur}]drawbox=x={x}:y={y}:w={w}:h={h}:color=black:t=fill:enable='between(t,{:.2},{:.2})'[{next}];", b.t0, b.t1));
        cur = next;
    }
    g.pop();
    g
}

pub(crate) fn which_tesseract() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "tesseract.exe" } else { "tesseract" };
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(exe)).find(|c| c.is_file()))
}

/// Secunde de clip analizate odată (un cadru pe secundă).
const CHUNK_SECS: u32 = 600;

pub struct Report {
    pub dst: PathBuf,
    pub zones: usize,
}

/// Acoperă datele sensibile din `src`. `langs` = limbi tesseract (ex. `eng`, `ron`).
pub fn redact(ffmpeg: &Path, src: &Path, langs: &[String]) -> Result<Report> {
    redact_chunked(ffmpeg, src, langs, CHUNK_SECS)
}

fn redact_chunked(ffmpeg: &Path, src: &Path, langs: &[String], chunk_secs: u32) -> Result<Report> {
    let Some(tess) = which_tesseract() else { bail!("{}", tr!("tesseract nu este instalat; este necesar pentru a găsi datele sensibile")) };
    let (Some((vw, vh)), _) = crate::post::probe_streams(ffmpeg, src) else { bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
    let tmp = crate::PrivateDir::new("redact")?;
    let dir = tmp.path().to_path_buf();
    let duration = crate::ffmpeg::probe_duration(ffmpeg, src).unwrap_or(0.0);
    let pat = dir.join("f%05d.png");
    let lang = if langs.is_empty() { "eng".to_string() } else { langs.join("+") };
    let mut raw: Vec<Box> = Vec::new();
    // Tot clipul, în bucăți de 10 minute, ca să nu rămână nicio parte neanalizată și să nu umplem discul cu cadre.
    let mut start = 0.0_f64;
    loop {
        let o = quiet_command(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-y", "-ss"])
            .arg(format!("{start}"))
            .args(["-t", &chunk_secs.to_string(), "-i"])
            .arg(crate::config::absolute(src))
            .args(["-vf", "fps=1", "-frames:v", &chunk_secs.to_string()])
            .arg(&pat)
            .stdin(Stdio::null())
            .output()?;
        if !o.status.success() {
            bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
        }
        let mut frames: Vec<PathBuf> = std::fs::read_dir(&dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
        frames.sort();
        if frames.is_empty() {
            break;
        }
        for (i, f) in frames.iter().enumerate() {
            let out = quiet_command(&tess).arg(f).arg("stdout").args(["-l", &lang, "--psm", "11", "tsv"]).stdin(Stdio::null()).output()?;
            let _ = std::fs::remove_file(f);
            if !out.status.success() {
                continue;
            }
            let words = parse_tsv(&String::from_utf8_lossy(&out.stdout));
            let t = start + i as f64;
            for k in sensitive(&words) {
                let w = &words[k];
                let pad = 6;
                raw.push(Box { x: w.x - pad, y: w.y - pad, w: w.w + 2 * pad, h: w.h + 2 * pad, t0: (t - 0.5).max(0.0), t1: t + 1.5 });
            }
        }
        start += f64::from(chunk_secs);
        if duration > 0.0 && start >= duration {
            break;
        }
    }
    let boxes = merge(raw);
    if boxes.is_empty() {
        bail!("{}", tr!("nu am găsit date sensibile în clip"));
    }
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let dst = crate::post::derived(src, "redactat", ext);
    let mut a: Vec<String> =
        vec!["-hide_banner".into(), "-loglevel".into(), "error".into(), "-y".into(), "-i".into(), crate::config::absolute(src).to_string_lossy().into_owned()];
    a.extend(crate::post::filter_complex_args(ffmpeg, &filter_graph(&boxes, vw as i32, vh as i32), &dir)?);
    a.extend(["-map".into(), format!("[v{}]", boxes.len() - 1), "-map".into(), "0:a?".into()]);
    if ext == "webm" {
        a.extend(["-c:v", "libvpx-vp9", "-crf", "28", "-b:v", "0"].map(String::from));
    } else {
        a.extend(["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p"].map(String::from));
    }
    a.extend(["-c:a".to_string(), "copy".to_string(), dst.to_string_lossy().into_owned()]);
    let o = quiet_command(ffmpeg).args(&a).stdin(Stdio::null()).output()?;
    if !o.status.success() {
        let _ = std::fs::remove_file(&dst);
        bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    crate::config::restrict(&dst);
    Ok(Report { dst, zones: boxes.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(t: &str, x: i32, line: u32) -> Word {
        Word { text: t.into(), x, y: 10, w: 50, h: 12, line: (1, 1, 1, line) }
    }

    #[test]
    fn detects_email_card_iban_token_and_password_value() {
        let ws = vec![
            w("contact:", 0, 1),
            w("ana.pop@example.com", 60, 1),
            w("4111", 0, 2),
            w("1111", 60, 2),
            w("1111", 120, 2),
            w("1111", 180, 2),
            w("RO49AAAA1B31007593840000", 0, 3),
            w("parola:", 0, 4),
            w("hunter2", 60, 4),
            w("zq9aBcDeFgHiJkLmNoPqRsTuVw7", 0, 5),
            w("salut", 0, 6),
            w("2026", 60, 6),
        ];
        let hit = sensitive(&ws);
        assert_eq!(hit, vec![1, 2, 3, 4, 5, 6, 8, 9]);
    }

    #[test]
    fn spaced_iban_and_more_password_labels_are_caught() {
        let ws = vec![
            w("RO49", 0, 1),
            w("AAAA", 60, 1),
            w("1B31", 120, 1),
            w("0075", 180, 1),
            w("9384", 240, 1),
            w("0000", 300, 1),
            w("Passwort:", 0, 2),
            w("geheim", 60, 2),
            w("2026", 0, 3),
        ];
        assert_eq!(sensitive(&ws), vec![0, 1, 2, 3, 4, 5, 7]);
    }

    #[test]
    fn short_numbers_and_plain_words_are_left_alone() {
        let ws = vec![w("an", 0, 1), w("2026", 40, 1), w("tel", 90, 1), w("0722123", 130, 1)];
        assert!(sensitive(&ws).is_empty());
    }

    #[test]
    fn tsv_parsing_keeps_only_confident_words() {
        let t = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n5\t1\t1\t1\t1\t1\t10\t20\t30\t12\t91.5\ta@b.ro\n5\t1\t1\t1\t1\t2\t50\t20\t30\t12\t10\tzgomot\n4\t1\t1\t1\t1\t0\t0\t0\t9\t9\t-1\t";
        let ws = parse_tsv(t);
        assert_eq!(ws.len(), 1);
        assert_eq!((ws[0].x, ws[0].y, ws[0].w), (10, 20, 30));
    }

    #[test]
    fn tiny_frames_do_not_panic() {
        let b = Box { x: 50, y: 50, w: 10, h: 10, t0: 0.0, t1: 1.0 };
        let g = filter_graph(&[b], 2, 2);
        assert!(g.contains("[0:v]drawbox"));
    }

    #[test]
    fn same_area_in_consecutive_seconds_merges_and_filter_is_chained() {
        let b = |t0, t1| Box { x: 100, y: 100, w: 200, h: 20, t0, t1 };
        let m = merge(vec![b(0.0, 2.0), b(1.0, 3.0), Box { x: 900, y: 500, w: 100, h: 20, t0: 1.0, t1: 3.0 }]);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].t0, m[0].t1), (0.0, 3.0));
        let g = filter_graph(&m, 1280, 720);
        assert!(g.contains("[0:v]drawbox") && g.contains("[v0]drawbox") && g.ends_with("[v1]"));
        assert!(g.contains("enable='between(t,0.00,3.00)'"));
    }

    /// Două cadre care diferă doar prin textul din zonă trebuie să iasă identice după acoperire.
    #[test]
    fn covered_area_keeps_nothing_of_the_original() {
        let Some(ff) = have("ffmpeg") else { return };
        let g = filter_graph(&[Box { x: 11, y: 13, w: 101, h: 31, t0: 0.0, t1: 1.0 }], 160, 64);
        let frame = |bar: &str| {
            let src = format!("color=c=white:s=160x64:d=0.04,format=yuv420p,drawbox={bar}:color=red:t=fill");
            let o = std::process::Command::new(&ff)
                .args(["-loglevel", "error", "-f", "lavfi", "-i", &src, "-filter_complex", &g, "-map", "[v0]"])
                .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "yuv420p", "-"])
                .output()
                .unwrap();
            assert!(o.status.success() && !o.stdout.is_empty());
            o.stdout
        };
        assert_eq!(frame("x=20:y=20:w=10:h=10"), frame("x=60:y=18:w=30:h=14"));
    }

    fn have(cmd: &str) -> Option<PathBuf> {
        std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(cmd)).find(|c| c.is_file()))
    }

    /// Text sensibil care apare abia după prima bucată analizată trebuie acoperit și el (clipul nu e analizat parțial).
    #[test]
    fn text_after_the_first_chunk_is_redacted_too() {
        let (Some(ff), Some(tess)) = (have("ffmpeg"), have("tesseract")) else { return };
        let font = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
        if !Path::new(font).is_file() {
            return;
        }
        let dir = crate::PrivateDir::new("test-redact").unwrap();
        let src = dir.path().join("t.mp4");
        let vf = format!("drawtext=fontfile={font}:text='ana.pop@example.com':fontsize=60:fontcolor=white:x=60:y=200:enable='between(t,8,13)'");
        let ok = quiet_command(&ff)
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=black:s=960x540:r=10:d=14", "-vf", &vf, "-pix_fmt", "yuv420p"])
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "nu am putut genera clipul de probă");
        // bucăți de 5 s: textul (8–13 s) cade în a doua și a treia bucată
        let r = redact_chunked(&ff, &src, &["eng".to_string()], 5).expect("redactare");
        assert!(r.zones >= 1);
        let frame = dir.path().join("f.png");
        assert!(quiet_command(&ff).args(["-v", "error", "-y", "-ss", "11", "-i"]).arg(&r.dst).args(["-frames:v", "1"]).arg(&frame).status().unwrap().success());
        let out = quiet_command(&tess).arg(&frame).arg("stdout").args(["--psm", "11"]).output().unwrap();
        assert!(!String::from_utf8_lossy(&out.stdout).contains("example.com"), "adresa a rămas lizibilă");
    }
}
