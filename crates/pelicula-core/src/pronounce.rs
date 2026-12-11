// SPDX-License-Identifier: Apache-2.0
//! Dicționar de pronunție pentru vocea locală. Fișier text, un rând pe regulă, `#` e comentariu:
//!
//! ```text
//! CNRED = ce en er e de
//! IMI = i em i
//! ```
//! Termenul e un singur cuvânt (litere și cifre); se înlocuiește întreg, fără deosebire între litere mari și mici.
//! Dacă nu s-a dat un fișier cu `--pronuntie`, se citește `pronuntie.txt` din dosarul de date, când există.

use crate::tr;
use anyhow::{bail, Result};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

pub type Rules = Vec<(String, String)>;

fn slot() -> &'static Mutex<Option<Rules>> {
    static S: OnceLock<Mutex<Option<Rules>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

pub fn parse(src: &str) -> Result<Rules> {
    let mut out = Vec::new();
    for (n, raw) in src.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let ok =
            line.split_once('=').map(|(k, v)| (k.trim(), v.trim())).filter(|(k, v)| !k.is_empty() && !v.is_empty() && k.chars().all(|c| c.is_alphanumeric()));
        let Some((k, v)) = ok else { bail!("{}", tr!("regulă de pronunție nevalidă la linia {}: {}", n + 1, line)) };
        out.push((k.to_string(), v.to_string()));
    }
    Ok(out)
}

/// Înlocuiește cuvintele întregi; restul textului rămâne neschimbat.
pub fn apply(text: &str, rules: &Rules) -> String {
    if rules.is_empty() {
        return text.to_string();
    }
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if word.is_empty() {
            return;
        }
        let low = word.to_lowercase();
        match rules.iter().find(|(k, _)| k.to_lowercase() == low) {
            Some((_, v)) => out.push_str(v),
            None => out.push_str(word),
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

pub fn load_file(path: &Path) -> Result<()> {
    let s = std::fs::read_to_string(path).map_err(|_| anyhow::anyhow!("{}", tr!("fișierul nu există: {}", path.display())))?;
    set(parse(&s)?);
    Ok(())
}

pub fn set(rules: Rules) {
    *slot().lock().unwrap_or_else(|e| e.into_inner()) = Some(rules);
}

/// Regulile active: cele date explicit, altfel `pronuntie.txt` din dosarul de date (dacă există și e valid).
pub fn current() -> Rules {
    if let Some(r) = slot().lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return r;
    }
    std::fs::read_to_string(crate::config::data_dir().join("pronuntie.txt")).ok().and_then(|s| parse(&s).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_are_replaced_case_insensitively() {
        let r = parse("CNRED = ce en er e de\nimi = i em i # sigla").unwrap();
        assert_eq!(apply("Trimiteți la CNRED, prin IMI. Cnred2 rămâne.", &r), "Trimiteți la ce en er e de, prin i em i. Cnred2 rămâne.");
    }

    #[test]
    fn bad_lines_name_their_number() {
        for bad in ["fără egal", "= x", "a b = c", "a ="] {
            let e = parse(&format!("\n{bad}")).unwrap_err().to_string();
            assert!(e.contains('2'), "{bad}: {e}");
        }
    }

    #[test]
    fn no_rules_means_unchanged_text() {
        assert_eq!(apply("la fel", &Vec::new()), "la fel");
    }
}
