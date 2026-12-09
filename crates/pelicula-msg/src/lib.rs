// SPDX-License-Identifier: Apache-2.0
//! Mesajele de eroare și de linie de comandă, în cele 27 de limbi.
//!
//! Textul românesc, cu `{}` în locul valorilor, este cheia: `tr!("nu am găsit {}", nume)`.
//! Fiecare limbă are `i18n/msg/<cod>.tsv` (șablon românesc, tab, traducere; `\n` rând nou, `\t` tabulator,
//! `\\` bară inversă). În traducere, `{}` se completează în ordine, iar `{1}`, `{2}`… (de la 1) permit altă ordine.
//! Crate propriu, ca toate celelalte crate-uri să îl poată folosi fără dependențe circulare.
//! Fără traducere se folosește șablonul românesc. Limba curentă se fixează o dată, la pornire.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

const CODES: [&str; 27] = [
    "ro", "en", "fr", "it", "es", "pt", "de", "hu", "uk", "rmy", "tr", "crh", "ru", "sr", "sk", "bg", "hr", "el", "yi", "cs", "pl", "hy", "rue", "sq", "mk",
    "eo", "la",
];

static DATA: [&str; 27] = [
    include_str!("../../pelicula-core/i18n/msg/ro.tsv"),
    include_str!("../../pelicula-core/i18n/msg/en.tsv"),
    include_str!("../../pelicula-core/i18n/msg/fr.tsv"),
    include_str!("../../pelicula-core/i18n/msg/it.tsv"),
    include_str!("../../pelicula-core/i18n/msg/es.tsv"),
    include_str!("../../pelicula-core/i18n/msg/pt.tsv"),
    include_str!("../../pelicula-core/i18n/msg/de.tsv"),
    include_str!("../../pelicula-core/i18n/msg/hu.tsv"),
    include_str!("../../pelicula-core/i18n/msg/uk.tsv"),
    include_str!("../../pelicula-core/i18n/msg/rmy.tsv"),
    include_str!("../../pelicula-core/i18n/msg/tr.tsv"),
    include_str!("../../pelicula-core/i18n/msg/crh.tsv"),
    include_str!("../../pelicula-core/i18n/msg/ru.tsv"),
    include_str!("../../pelicula-core/i18n/msg/sr.tsv"),
    include_str!("../../pelicula-core/i18n/msg/sk.tsv"),
    include_str!("../../pelicula-core/i18n/msg/bg.tsv"),
    include_str!("../../pelicula-core/i18n/msg/hr.tsv"),
    include_str!("../../pelicula-core/i18n/msg/el.tsv"),
    include_str!("../../pelicula-core/i18n/msg/yi.tsv"),
    include_str!("../../pelicula-core/i18n/msg/cs.tsv"),
    include_str!("../../pelicula-core/i18n/msg/pl.tsv"),
    include_str!("../../pelicula-core/i18n/msg/hy.tsv"),
    include_str!("../../pelicula-core/i18n/msg/rue.tsv"),
    include_str!("../../pelicula-core/i18n/msg/sq.tsv"),
    include_str!("../../pelicula-core/i18n/msg/mk.tsv"),
    include_str!("../../pelicula-core/i18n/msg/eo.tsv"),
    include_str!("../../pelicula-core/i18n/msg/la.tsv"),
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Fixează limba mesajelor (cod din `i18n::LANGS`); un cod necunoscut lasă româna.
pub fn set_language(code: &str) {
    let i = CODES.iter().position(|c| *c == code).unwrap_or(0);
    CURRENT.store(i, Ordering::Relaxed);
}

/// Codul limbii curente a mesajelor.
pub fn language() -> &'static str {
    CODES[CURRENT.load(Ordering::Relaxed)]
}

/// `\n`, `\t` și `\\` din fișier devin caracterele lor.
pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Inversul lui `unescape`, pentru fișiere de traduceri.
pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t")
}

fn catalogs() -> &'static Vec<HashMap<String, String>> {
    static C: OnceLock<Vec<HashMap<String, String>>> = OnceLock::new();
    C.get_or_init(|| DATA.iter().map(|d| d.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (unescape(k), unescape(v))).collect()).collect())
}

/// Șabloanele românești, în ordinea din `msg/ro.tsv` (pentru teste și unelte).
pub fn templates() -> Vec<String> {
    DATA[0].lines().filter_map(|l| l.split_once('\t')).map(|(k, _)| unescape(k)).collect()
}

/// Textul brut al fișierului unei limbi (pentru teste).
pub fn raw(code: &str) -> Option<&'static str> {
    CODES.iter().position(|c| *c == code).map(|i| DATA[i])
}

/// Completează `{}` (în ordine) și `{N}` (de la 1); `{{` și `}}` sunt acolade literale.
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let (mut next, mut chars) = (0usize, template.chars().peekable());
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                let mut num = String::new();
                while let Some(&d) = chars.peek() {
                    chars.next();
                    if d == '}' {
                        break;
                    }
                    num.push(d);
                }
                let idx = if num.is_empty() {
                    next += 1;
                    next - 1
                } else {
                    num.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).unwrap_or(usize::MAX)
                };
                if let Some(a) = args.get(idx) {
                    out.push_str(&a.to_string());
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// Traduce șablonul în limba curentă și îl completează cu valorile date.
pub fn tr(template: &'static str, args: &[&dyn Display]) -> String {
    let i = CURRENT.load(Ordering::Relaxed);
    let text = if i == 0 { None } else { catalogs()[i].get(template).filter(|s| !s.is_empty()) };
    fill(text.map(String::as_str).unwrap_or(template), args)
}

/// Traducerea unui text fix, căutat după forma lui românească (pentru ajutorul din linia de comandă);
/// fără traducere se întoarce textul dat.
pub fn lookup(template: &str) -> String {
    let i = CURRENT.load(Ordering::Relaxed);
    if i == 0 {
        return template.to_string();
    }
    catalogs()[i].get(template).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| template.to_string())
}

/// `tr!("text cu {} și {nume}", valoare)` — vezi modulul.
#[macro_export]
macro_rules! tr {
    ($t:literal $(, $a:expr)* $(,)?) => {
        $crate::tr($t, &[$(&$a as &dyn ::std::fmt::Display),*])
    };
}

/// Codurile limbilor, în ordinea din `msg/` (pentru teste).
pub fn codes() -> &'static [&'static str] {
    &CODES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_are_complete_and_placeholders_match() {
        let ro = templates();
        let ph = |s: &str| {
            let s = s.replace("{{", "").replace("}}", "");
            let mut v: Vec<String> = s.split('{').skip(1).filter_map(|x| x.split('}').next().map(str::to_string)).collect();
            v.sort();
            v
        };
        for c in codes() {
            let map: std::collections::HashMap<String, String> =
                raw(c).unwrap().lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (unescape(k), unescape(v))).collect();
            for k in &ro {
                let v = map.get(k).unwrap_or_else(|| panic!("{c}: lipsește «{k}»"));
                assert!(!v.trim().is_empty(), "{c}: gol «{k}»");
                if ph(k) != ph(v) {
                    panic!("{c}: marcaje diferite pentru «{k}» → «{v}»");
                }
            }
        }
    }

    #[test]
    fn fill_handles_positions_and_braces() {
        assert_eq!(fill("a {} b {}", &[&1, &"x"]), "a 1 b x");
        assert_eq!(fill("{2} înainte de {1}", &[&"A", &"B"]), "B înainte de A");
        assert_eq!(fill("{{}} {}", &[&5]), "{} 5");
        assert_eq!(fill("lipsă {} {}", &[&1]), "lipsă 1 ");
        assert_eq!(fill("{9}", &[&1]), "");
    }

    #[test]
    fn escape_round_trips() {
        let s = "a\nb\tc\\d";
        assert_eq!(unescape(&escape(s)), s);
    }
}
