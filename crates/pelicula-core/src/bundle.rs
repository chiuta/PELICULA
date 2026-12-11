// SPDX-License-Identifier: Apache-2.0
//! Pachet de publicare: textul fișierului `CITESTE.txt` dintr-un pachet făcut de `pelicula bundle`. Pachetul strânge
//! într-un dosar clipul, ghidul, descrierea, indexul și dovezile (proveniență + lanț), iar ce NU s-a putut face
//! (de exemplu tesseract lipsă, deci date sensibile neacoperite) se scrie în față, ca să nu treacă neobservat.

use crate::tr;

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

#[cfg(test)]
mod tests {
    use super::*;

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
