// SPDX-License-Identifier: Apache-2.0
//! Textele interfeței în cele 27 de limbi ale aplicațiilor de pe chiuta.ro.
//!
//! Fiecare limbă are un fișier `i18n/<cod>.tsv` (cheie, tab, text; `\n` pentru rând nou).
//! Româna este limba de referință: ordinea și mulțimea cheilor vin din `ro.tsv`.
//! Traducerile în limbile adăugate la alpha.5 sunt asistate de IA și nerevizuite de vorbitori nativi.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub const LANGS: [(&str, &str); 27] = [
    ("ro", "Română"),
    ("en", "English"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("es", "Español"),
    ("pt", "Português"),
    ("de", "Deutsch"),
    ("hu", "Magyar"),
    ("uk", "Українська"),
    ("rmy", "Romani čhib"),
    ("tr", "Türkçe"),
    ("crh", "Qırımtatarca"),
    ("ru", "Русский"),
    ("sr", "Српски"),
    ("sk", "Slovenčina"),
    ("bg", "Български"),
    ("hr", "Hrvatski"),
    ("el", "Ελληνικά"),
    ("yi", "ייִדיש"),
    ("cs", "Čeština"),
    ("pl", "Polski"),
    ("hy", "Հայերեն"),
    ("rue", "Русинська"),
    ("sq", "Shqip"),
    ("mk", "Македонски"),
    ("eo", "Esperanto"),
    ("la", "Latina"),
];

static DATA: [&str; 27] = [
    include_str!("../i18n/ro.tsv"),
    include_str!("../i18n/en.tsv"),
    include_str!("../i18n/fr.tsv"),
    include_str!("../i18n/it.tsv"),
    include_str!("../i18n/es.tsv"),
    include_str!("../i18n/pt.tsv"),
    include_str!("../i18n/de.tsv"),
    include_str!("../i18n/hu.tsv"),
    include_str!("../i18n/uk.tsv"),
    include_str!("../i18n/rmy.tsv"),
    include_str!("../i18n/tr.tsv"),
    include_str!("../i18n/crh.tsv"),
    include_str!("../i18n/ru.tsv"),
    include_str!("../i18n/sr.tsv"),
    include_str!("../i18n/sk.tsv"),
    include_str!("../i18n/bg.tsv"),
    include_str!("../i18n/hr.tsv"),
    include_str!("../i18n/el.tsv"),
    include_str!("../i18n/yi.tsv"),
    include_str!("../i18n/cs.tsv"),
    include_str!("../i18n/pl.tsv"),
    include_str!("../i18n/hy.tsv"),
    include_str!("../i18n/rue.tsv"),
    include_str!("../i18n/sq.tsv"),
    include_str!("../i18n/mk.tsv"),
    include_str!("../i18n/eo.tsv"),
    include_str!("../i18n/la.tsv"),
];

type Map = HashMap<&'static str, &'static str>;

fn parse(data: &'static str) -> Map {
    let mut m = HashMap::new();
    for line in data.lines() {
        if let Some((k, v)) = line.split_once('\t') {
            m.insert(k, v);
        }
    }
    m
}

fn maps() -> &'static Vec<Map> {
    static M: OnceLock<Vec<Map>> = OnceLock::new();
    M.get_or_init(|| DATA.iter().map(|d| parse(d)).collect())
}

/// Textul brut al unei limbi (pentru teste și unelte).
pub fn raw(code: &str) -> Option<&'static str> {
    LANGS.iter().position(|(c, _)| *c == code).map(|i| DATA[i])
}

/// Cheile, în ordinea din fișierul limbii de referință (româna).
pub fn keys() -> &'static [&'static str] {
    static K: OnceLock<Vec<&'static str>> = OnceLock::new();
    K.get_or_init(|| DATA[0].lines().filter_map(|l| l.split_once('\t').map(|(k, _)| k)).collect())
}

/// Limbile scrise de la dreapta la stânga.
pub fn is_rtl(lang: &str) -> bool {
    matches!(lang, "yi")
}

/// Traduce cheia în limba cerută; cade pe română, apoi pe cheia însăși.
/// Textul rămâne în ordine logică (potrivit pentru pagini web, unde browserul face ordonarea).
pub fn t(lang: &str, key: &'static str) -> &'static str {
    let col = LANGS.iter().position(|(c, _)| *c == lang).unwrap_or(0);
    let ms = maps();
    match ms[col].get(key).filter(|s| !s.is_empty()).or_else(|| ms[0].get(key)) {
        Some(s) => unescape(s),
        None => key,
    }
}

/// `\n` din fișiere devine rând nou; rezultatul este memorat o singură dată.
fn unescape(s: &'static str) -> &'static str {
    if !s.contains("\\n") {
        return s;
    }
    static CACHE: OnceLock<Mutex<HashMap<&'static str, &'static str>>> = OnceLock::new();
    let mut c = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    c.entry(s).or_insert_with(|| Box::leak(s.replace("\\n", "\n").into_boxed_str()))
}

/// Ca `t`, dar pentru interfața grafică: limbile de la dreapta la stânga sunt aduse în ordine vizuală,
/// fiindcă egui nu face ordonare bidirecțională.
pub fn t_ui(lang: &str, key: &'static str) -> &'static str {
    let s = t(lang, key);
    if !is_rtl(lang) {
        return s;
    }
    static CACHE: OnceLock<Mutex<HashMap<&'static str, &'static str>>> = OnceLock::new();
    let mut c = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    c.entry(s).or_insert_with(|| Box::leak(visual_rtl(s).into_boxed_str()))
}

/// Ordonare vizuală simplă pentru un rând: inversează tot, apoi readuce în ordine secvențele
/// de litere latine și cifre; parantezele sunt oglindite. Nu tratează rânduri împărțite de egui.
pub fn visual_rtl(s: &str) -> String {
    let ltr = |c: char| c.is_ascii_alphanumeric() || (c.is_alphabetic() && !('\u{0590}'..='\u{05FF}').contains(&c) && !('\u{FB1D}'..='\u{FB4F}').contains(&c));
    let rev: Vec<char> = s.chars().rev().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < rev.len() {
        if ltr(rev[i]) {
            let mut j = i;
            while j < rev.len() && ltr(rev[j]) {
                j += 1;
            }
            out.extend(rev[i..j].iter().rev());
            i = j;
        } else {
            out.push(match rev[i] {
                '(' => ')',
                ')' => '(',
                '[' => ']',
                ']' => '[',
                '<' => '>',
                '>' => '<',
                '«' => '»',
                '»' => '«',
                c => c,
            });
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(code: &str) -> Vec<(&'static str, &'static str)> {
        raw(code).unwrap().lines().filter_map(|l| l.split_once('\t')).collect()
    }

    #[test]
    fn reference_keys_are_unique_and_filled() {
        let mut seen = std::collections::HashSet::new();
        for (k, v) in rows("ro") {
            assert!(seen.insert(k), "cheie dublată: {k}");
            assert!(!v.trim().is_empty(), "ro: {k} gol");
        }
        assert!(seen.len() > 150);
    }

    #[test]
    fn every_language_has_exactly_the_reference_keys() {
        let refk: Vec<&str> = keys().to_vec();
        for (code, _) in LANGS {
            let r = rows(code);
            let ks: Vec<&str> = r.iter().map(|(k, _)| *k).collect();
            assert_eq!(ks, refk, "{code}: chei diferite de cele din ro");
            for (k, v) in r {
                assert!(!v.trim().is_empty(), "{code}: {k} lipsește");
                assert!(!v.contains('\t'), "{code}: {k} conține tab");
            }
        }
    }

    #[test]
    fn placeholders_and_markers_match_reference() {
        let marks = |s: &str| -> Vec<char> { s.chars().filter(|c| matches!(c, '{' | '}' | '%' | '$')).collect() };
        let re: std::collections::HashMap<_, _> = rows("ro").into_iter().collect();
        for (code, _) in LANGS {
            for (k, v) in rows(code) {
                assert_eq!(marks(v), marks(re[k]), "{code}: {k} are alți marcatori");
            }
        }
    }

    #[test]
    fn non_latin_languages_use_their_script() {
        type Pred = fn(char) -> bool;
        let ranges: &[(&str, Pred)] = &[
            ("uk", |c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            ("ru", |c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            ("bg", |c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            ("mk", |c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            ("sr", |c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            ("rue", |c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            ("el", |c| ('\u{0370}'..='\u{03FF}').contains(&c) || ('\u{1F00}'..='\u{1FFF}').contains(&c)),
            ("hy", |c| ('\u{0530}'..='\u{058F}').contains(&c)),
            ("yi", |c| ('\u{0590}'..='\u{05FF}').contains(&c) || ('\u{FB1D}'..='\u{FB4F}').contains(&c)),
        ];
        let refm: std::collections::HashMap<_, _> = rows("ro").into_iter().collect();
        for (code, f) in ranges {
            let r = rows(code);
            let hit = r.iter().filter(|(k, v)| v.chars().any(f) || *v == refm[k]).count();
            assert!(hit * 100 >= r.len() * 97, "{code}: prea multe texte fără scrierea limbii ({hit}/{})", r.len());
        }
        // sârba: doar chirilică
        for (k, v) in rows("sr") {
            let latin = v.chars().filter(|c| c.is_ascii_alphabetic()).count();
            let cyr = v.chars().filter(|c| ('\u{0400}'..='\u{04FF}').contains(c)).count();
            assert!(latin <= cyr || cyr == 0 && latin <= 12, "sr: {k} pare scris cu litere latine");
        }
    }

    #[test]
    fn new_latin_languages_are_not_copies_of_english() {
        let en: std::collections::HashMap<_, _> = rows("en").into_iter().collect();
        for code in ["rmy", "tr", "crh", "sk", "hr", "cs", "pl", "sq", "eo", "la"] {
            let r = rows(code);
            let same = r.iter().filter(|(k, v)| *v == en[k]).count();
            assert!(same * 100 <= r.len() * 25, "{code}: {same}/{} texte identice cu engleza", r.len());
        }
    }

    #[test]
    fn lookup_and_fallbacks() {
        assert_eq!(t("hu", "pause"), "Szünet");
        assert_eq!(t("xx", "pause"), "Pauză");
        assert_eq!(t("en", "cheie_inexistenta"), "cheie_inexistenta");
    }

    #[test]
    fn rtl_visual_order() {
        assert_eq!(visual_rtl("אב"), "בא");
        assert_eq!(visual_rtl("אב ab 12"), "12 ab בא");
        assert_eq!(visual_rtl("(אב)"), "(בא)");
        assert!(is_rtl("yi") && !is_rtl("he") && !is_rtl("ro"));
    }
}
