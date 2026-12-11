// SPDX-License-Identifier: Apache-2.0
//! Audit de redactare: o trecere independentă peste clipul FINAL. Scoate cadre, rulează OCR și caută ce ar fi trebuit
//! acoperit (e-mail, IBAN, token, CNP cu cifră de control, telefon românesc, număr lung de card). Raportul nu repetă
//! secretul, ci doar tipul, momentul și primele litere.
//!
//! Limită, spusă deschis: un audit fără găsiri NU dovedește că nu a rămas nimic; OCR-ul poate rata text mic, stilizat
//! sau parțial acoperit. Raportul spune câte cadre au avut text citibil, ca să se vadă cât din clip a fost privit.

use crate::redact::{is_email, is_iban, is_label, is_token, parse_tsv, Word};
use crate::{quiet_command, tr, PrivateDir};
use anyhow::{bail, Result};
use std::path::Path;
use std::process::Stdio;

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub t: f64,
    pub kind: &'static str,
    /// Primele două caractere și puncte: niciodată valoarea întreagă.
    pub hint: String,
}

pub struct Report {
    pub frames: usize,
    /// Cadre cu cel puțin un cuvânt citit de OCR.
    pub readable: usize,
    pub findings: Vec<Finding>,
}

/// CNP românesc: 13 cifre, sex/secol 1–9, lună și zi plauzibile, județ 01–52 sau 99, cifră de control corectă.
pub fn is_cnp(t: &str) -> bool {
    let d: Vec<u32> = t.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() != 13 || t.chars().filter(|c| !c.is_ascii_digit()).count() > 0 {
        return false;
    }
    let (mm, dd, jj) = (d[3] * 10 + d[4], d[5] * 10 + d[6], d[7] * 10 + d[8]);
    if d[0] == 0 || !(1..=12).contains(&mm) || !(1..=31).contains(&dd) || !((1..=52).contains(&jj) || jj == 99) {
        return false;
    }
    let w = [2, 7, 9, 1, 4, 6, 3, 5, 8, 2, 7, 9];
    let s: u32 = d.iter().zip(w).map(|(a, b)| a * b).sum();
    let c = match s % 11 {
        10 => 1,
        r => r,
    };
    c == d[12]
}

/// Telefon românesc: 07xxxxxxxx sau +40 7xxxxxxxx, cu sau fără spații.
pub fn is_phone(t: &str) -> bool {
    let c: String = t.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
    let plain = c.strip_prefix("+40").or_else(|| c.strip_prefix("0040")).map(|r| format!("0{r}")).unwrap_or(c);
    plain.len() == 10 && plain.starts_with("07") && plain.chars().all(|c| c.is_ascii_digit())
}

fn hint(t: &str) -> String {
    let t = t.trim();
    format!("{}…", t.chars().take(2).collect::<String>())
}

/// Ce a rămas vizibil într-un cadru. Cifrele despărțite în grupuri pe același rând se lipesc înainte de verificare.
pub fn findings_in(words: &[Word], t: f64) -> Vec<Finding> {
    let mut out = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let kind = if is_email(&w.text) {
            Some("email")
        } else if is_iban(&w.text) {
            Some("iban")
        } else if is_token(&w.text) {
            Some("token")
        } else if is_cnp(&w.text) {
            Some("cnp")
        } else if is_phone(&w.text) {
            Some("telefon")
        } else if crate::redact::digits(&w.text) >= 13 {
            Some("numar-lung")
        } else {
            None
        };
        if let Some(k) = kind {
            out.push(Finding { t, kind: k, hint: hint(&w.text) });
        }
        if is_label(&w.text) {
            if let Some(n) = words.get(i + 1).filter(|n| n.line == w.line) {
                out.push(Finding { t, kind: "dupa-eticheta", hint: hint(&n.text) });
            }
        }
    }
    // grupuri de cifre pe același rând: 1 234 567 890 123
    let mut i = 0;
    while i < words.len() {
        let mut j = i;
        let mut run = String::new();
        while j < words.len() && words[j].line == words[i].line && words[j].text.chars().all(|c| c.is_ascii_digit()) {
            run.push_str(&words[j].text);
            j += 1;
        }
        if j - i >= 2 && is_cnp(&run) {
            out.push(Finding { t, kind: "cnp", hint: hint(&run) });
        }
        i = j.max(i + 1);
    }
    out
}

pub fn audit(ffmpeg: &Path, src: &Path, every: f64, langs: &[String]) -> Result<Report> {
    if !every.is_finite() || !(0.5..=3600.0).contains(&every) {
        bail!("{}", tr!("intervalul trebuie să fie între 0,5 și 3600 de secunde"));
    }
    let Some(tess) = crate::redact::which_tesseract() else {
        bail!("{}", tr!("auditul cere tesseract (OCR), care nu este instalat"));
    };
    let dur = crate::ffmpeg::probe_duration(ffmpeg, src).ok_or_else(|| anyhow::anyhow!("{}", tr!("nu pot determina durata clipului")))?;
    let lang = if langs.is_empty() { "eng".to_string() } else { langs.join("+") };
    let tmp = PrivateDir::new("audit")?;
    let png = tmp.path().join("f.png");
    let (mut frames, mut readable) = (0, 0);
    let mut findings = Vec::new();
    let mut t = 0.0;
    while t < dur && frames < 2000 {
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
            frames += 1;
            if let Ok(o) = quiet_command(&tess).arg(&png).arg("stdout").args(["-l", &lang, "--psm", "11", "tsv"]).stdin(Stdio::null()).output() {
                let words = parse_tsv(&String::from_utf8_lossy(&o.stdout));
                if !words.is_empty() {
                    readable += 1;
                }
                findings.extend(findings_in(&words, t));
            }
        }
        t += every;
    }
    Ok(Report { frames, readable, findings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, line: u32, x: i32) -> Word {
        Word { text: text.into(), x, y: 0, w: 10, h: 10, line: (1, 1, line, 1) }
    }

    #[test]
    fn cnp_checks_control_digit() {
        assert!(is_cnp("1800101221144"));
        assert!(!is_cnp("1800101221145"));
        assert!(!is_cnp("1801301221144"));
        assert!(!is_cnp("12345"));
    }

    #[test]
    fn phones() {
        assert!(is_phone("0722 123 456") && is_phone("+40722123456") && !is_phone("0212345678") && !is_phone("12345"));
    }

    #[test]
    fn hints_never_show_the_whole_value() {
        let f = findings_in(&[w("ion@exemplu.ro", 1, 0), w("parola:", 2, 0), w("secret123", 2, 50)], 3.0);
        assert!(f.iter().any(|x| x.kind == "email") && f.iter().any(|x| x.kind == "dupa-eticheta"));
        assert!(f.iter().all(|x| x.hint.chars().count() == 3 && x.t == 3.0));
    }

    #[test]
    fn grouped_digits_are_joined() {
        let f = findings_in(&[w("1800101", 1, 0), w("221144", 1, 50)], 0.0);
        assert!(f.iter().any(|x| x.kind == "cnp"));
    }
}
