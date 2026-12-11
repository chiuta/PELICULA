// SPDX-License-Identifier: Apache-2.0
//! `guide-access`: verificări de accesibilitate pe o pagină HTML (ghid, quiz, demo): limba paginii, titlul,
//! titlul principal, textul alternativ al imaginilor și adaptarea la telefon. Nu înlocuiește un cititor de ecran și
//! nu verifică contrastul culorilor; găsește doar lipsurile structurale cele mai des întâlnite.

use crate::tr;

fn tags<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let low = html.to_ascii_lowercase();
    let pat = format!("<{name}");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = low[from..].find(&pat) {
        let start = from + i;
        let after = low.as_bytes().get(start + pat.len()).copied().unwrap_or(b'>');
        let end = low[start..].find('>').map(|e| start + e + 1).unwrap_or(low.len());
        if after == b' ' || after == b'>' || after == b'\n' || after == b'\t' || after == b'/' {
            out.push(&html[start..end]);
        }
        from = end.max(start + 1);
    }
    out
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let low = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = low[from..].find(name) {
        let s = from + i;
        let before = low[..s].chars().last().unwrap_or(' ');
        let rest = low[s + name.len()..].trim_start();
        if before.is_whitespace() && rest.starts_with('=') {
            let off = tag.len() - rest.len() + 1;
            let v = tag[off..].trim_start();
            let (q, body) = match v.chars().next() {
                Some(q @ ('"' | '\'')) => (Some(q), &v[1..]),
                _ => (None, v),
            };
            let end = match q {
                Some(q) => body.find(q).unwrap_or(body.len()),
                None => body.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(body.len()),
            };
            return Some(body[..end].to_string());
        }
        from = s + name.len();
    }
    None
}

/// Lipsurile găsite, în ordinea paginii; gol = nimic de semnalat.
pub fn lint(html: &str) -> Vec<String> {
    let mut v = Vec::new();
    match tags(html, "html").first() {
        Some(t) if attr(t, "lang").is_some_and(|l| !l.trim().is_empty()) => {}
        _ => v.push(tr!("lipsește atributul lang pe <html>")),
    }
    let low = html.to_ascii_lowercase();
    let title_ok = low.find("<title>").and_then(|a| low[a + 7..].find("</title>").map(|b| !html[a + 7..a + 7 + b].trim().is_empty())).unwrap_or(false);
    if !title_ok {
        v.push(tr!("lipsește titlul paginii (<title>)"));
    }
    if tags(html, "h1").is_empty() {
        v.push(tr!("lipsește titlul principal (<h1>)"));
    }
    if !tags(html, "meta").iter().any(|m| attr(m, "name").is_some_and(|n| n.eq_ignore_ascii_case("viewport"))) {
        v.push(tr!("lipsește meta viewport (pagina nu se adaptează pe telefon)"));
    }
    for (i, img) in tags(html, "img").iter().enumerate() {
        if attr(img, "alt").is_none_or(|a| a.trim().is_empty()) {
            v.push(tr!("imaginea {} nu are text alternativ (alt)", i + 1));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "<!doctype html><html lang=\"ro\"><head><meta charset=utf-8><meta name=\"viewport\" content=\"width=device-width\"><title>Ghid</title></head><body><h1>Ghid</h1><img alt=\"pas 1\" src=x></body></html>";

    #[test]
    fn a_good_page_has_nothing_to_report() {
        assert!(lint(GOOD).is_empty());
    }

    #[test]
    fn each_defect_is_found() {
        let bad = "<html><head><title> </title></head><body><img src=a><img alt=\"\" src=b><img alt='ok' src=c></body></html>";
        let v = lint(bad);
        assert_eq!(v.len(), 6, "{v:?}"); // lang, title, h1, viewport, 2 imagini
    }

    #[test]
    fn lookalike_tags_are_not_confused() {
        // <header>, <image>, <htmlx> nu sunt <h1>/<img>/<html>
        assert_eq!(tags("<header><image alt=x>", "img").len(), 0);
        assert_eq!(attr("<img data-alt=\"x\" alt=\"y\">", "alt").as_deref(), Some("y"));
        assert_eq!(attr("<meta NAME=viewport>", "name").as_deref(), Some("viewport"));
    }

    #[test]
    fn generated_guides_pass_the_lint() {
        let h = crate::guide::html("Ghid", &[crate::guide::Rendered { text: "a".into(), image: Some(vec![1, 2, 3]) }]);
        assert!(lint(&h).is_empty(), "{:?}", lint(&h));
    }
}
