// SPDX-License-Identifier: Apache-2.0
//! `guide-policy`: aplică un fișier de reguli pe textele pașilor unui ghid. Un rând pe regulă, `#` e comentariu:
//!
//! ```text
//! interzis: parola          # niciun pas nu conține textul
//! obligatoriu: Salvare      # măcar un pas îl conține
//! maxim-pasi: 12
//! ordine: Deschide < Salvare   # primul apare înaintea celui de-al doilea
//! ```
//! Textele se compară fără diacritice și fără deosebire între litere mari și mici.

use crate::search::fold;
use crate::tr;
use anyhow::{bail, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    Deny(String),
    Require(String),
    MaxSteps(usize),
    Order(String, String),
}

pub fn parse(src: &str) -> Result<Vec<Rule>> {
    let mut out = Vec::new();
    for (n, raw) in src.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else { bail!("{}", tr!("regulă necunoscută la linia {}: {}", n + 1, line)) };
        let v = v.trim();
        let rule = match k.trim().to_lowercase().as_str() {
            "interzis" if !v.is_empty() => Rule::Deny(v.to_string()),
            "obligatoriu" if !v.is_empty() => Rule::Require(v.to_string()),
            "maxim-pasi" => match v.parse() {
                Ok(m) => Rule::MaxSteps(m),
                Err(_) => bail!("{}", tr!("regulă necunoscută la linia {}: {}", n + 1, line)),
            },
            "ordine" => match v.split_once('<') {
                Some((a, b)) if !a.trim().is_empty() && !b.trim().is_empty() => Rule::Order(a.trim().to_string(), b.trim().to_string()),
                _ => bail!("{}", tr!("regulă necunoscută la linia {}: {}", n + 1, line)),
            },
            _ => bail!("{}", tr!("regulă necunoscută la linia {}: {}", n + 1, line)),
        };
        out.push(rule);
    }
    Ok(out)
}

fn first_with(texts: &[String], needle: &str) -> Option<usize> {
    let n = fold(needle);
    texts.iter().position(|t| fold(t).contains(&n))
}

/// Încălcările regulilor, în ordinea regulilor; gol = ghidul respectă politica.
pub fn check(rules: &[Rule], texts: &[String]) -> Vec<String> {
    let mut v = Vec::new();
    for r in rules {
        match r {
            Rule::Deny(w) => {
                let n = fold(w);
                for (i, t) in texts.iter().enumerate() {
                    if fold(t).contains(&n) {
                        v.push(tr!("pasul {} conține textul interzis „{}”", i + 1, w));
                    }
                }
            }
            Rule::Require(w) => {
                if first_with(texts, w).is_none() {
                    v.push(tr!("lipsește textul obligatoriu „{}”", w));
                }
            }
            Rule::MaxSteps(m) => {
                if texts.len() > *m {
                    v.push(tr!("ghidul are {} pași, maxim {}", texts.len(), m));
                }
            }
            Rule::Order(a, b) => {
                if let (Some(x), Some(y)) = (first_with(texts, a), first_with(texts, b)) {
                    if x >= y {
                        v.push(tr!("„{}” nu apare înaintea lui „{}”", a, b));
                    }
                }
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_all_rules_and_comments() {
        let r = parse("# x\ninterzis: Parola # nu\nobligatoriu: salvare\nmaxim-pasi: 3\nordine: A < B\n").unwrap();
        assert_eq!(r.len(), 4);
        assert_eq!(r[3], Rule::Order("A".into(), "B".into()));
    }

    #[test]
    fn bad_lines_are_refused_with_their_number() {
        for bad in ["fel: x", "maxim-pasi: mult", "ordine: A", "interzis:", "fără două puncte"] {
            let e = parse(&format!("\n{bad}")).unwrap_err().to_string();
            assert!(e.contains('2'), "{bad}: {e}");
        }
    }

    #[test]
    fn violations_are_found_without_diacritics_or_case() {
        let rules = parse("interzis: parola\nobligatoriu: Salvare\nmaxim-pasi: 2\nordine: Salvare < Deschide").unwrap();
        let v = check(&rules, &t(&["Introduceți PAROLA", "Apăsați Deschide", "Apăsați Șalvare"]));
        assert_eq!(v.len(), 3);
        assert!(check(&parse("interzis: parola").unwrap(), &t(&["Salvați"])).is_empty());
    }

    #[test]
    fn order_rule_is_silent_when_a_text_is_missing() {
        assert!(check(&parse("ordine: A < B").unwrap(), &t(&["A"])).is_empty());
    }
}
