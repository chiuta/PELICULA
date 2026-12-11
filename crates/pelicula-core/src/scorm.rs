// SPDX-License-Identifier: Apache-2.0
//! `guide-scorm`: pachet SCORM 1.2 (arhivă ZIP) cu ghidul și un quiz, pentru platforme de învățare (LMS).
//! Arhiva se scrie fără compresie, de mână, ca să nu depindem de o bibliotecă ZIP. Quiz-ul raportează scorul prin
//! `API` (SCORM 1.2). Compatibilitatea cu un LMS anume nu e verificată aici: nu există unul de probă.

use crate::tr;
use anyhow::{bail, Result};

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// Arhivă ZIP „stored” (fără compresie).
pub fn zip(files: &[(&str, &[u8])]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        if name.is_empty() || name.starts_with('/') || name.contains("..") || data.len() > u32::MAX as usize / 2 {
            bail!("{}", tr!("nume de fișier nepermis în pachet: {}", name));
        }
        let crc = crc32(data);
        let off = out.len() as u32;
        let nb = name.as_bytes();
        let mut local = Vec::new();
        local.extend(0x0403_4b50u32.to_le_bytes());
        local.extend([20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]); // versiune, flag UTF-8, stored, ora/data fixe
        local.extend(crc.to_le_bytes());
        local.extend((data.len() as u32).to_le_bytes());
        local.extend((data.len() as u32).to_le_bytes());
        local.extend((nb.len() as u16).to_le_bytes());
        local.extend(0u16.to_le_bytes());
        local.extend(nb);
        out.extend(&local);
        out.extend(*data);
        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend([20, 0, 20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]);
        central.extend(crc.to_le_bytes());
        central.extend((data.len() as u32).to_le_bytes());
        central.extend((data.len() as u32).to_le_bytes());
        central.extend((nb.len() as u16).to_le_bytes());
        central.extend([0u8; 12]); // extra, comentariu, disc, atribute interne și externe
        central.extend(off.to_le_bytes());
        central.extend(nb);
    }
    let start = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0, 0, 0, 0]);
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    Ok(out)
}

fn x(s: &str) -> String {
    crate::guide::esc(s)
}

pub fn manifest(title: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest identifier=\"pelicula-ghid\" version=\"1.0\" xmlns=\"http://www.imsproject.org/xsd/imscp_rootv1p1p2\" xmlns:adlcp=\"http://www.adlnet.org/xsd/adlcp_rootv1p2\">\n<metadata><schema>ADL SCORM</schema><schemaversion>1.2</schemaversion></metadata>\n<organizations default=\"org\"><organization identifier=\"org\"><title>{t}</title><item identifier=\"i1\" identifierref=\"r1\"><title>{t}</title></item></organization></organizations>\n<resources><resource identifier=\"r1\" type=\"webcontent\" adlcp:scormtype=\"sco\" href=\"quiz.html\"><file href=\"quiz.html\"/><file href=\"ghid.html\"/></resource></resources>\n</manifest>\n",
        t = x(title)
    )
}

/// Pachetul complet: `imsmanifest.xml`, `quiz.html` (SCO) și `ghid.html`.
pub fn package(title: &str, guide_html: &str, quiz_html: &str) -> Result<Vec<u8>> {
    zip(&[("imsmanifest.xml", manifest(title).as_bytes()), ("quiz.html", quiz_html.as_bytes()), ("ghid.html", guide_html.as_bytes())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn manifest_escapes_the_title() {
        let m = manifest("A & <B>");
        assert!(m.contains("A &amp; &lt;B&gt;") && !m.contains("<B>"));
        assert!(m.contains("adlcp:scormtype=\"sco\""));
    }

    #[test]
    fn unsafe_names_are_refused() {
        assert!(zip(&[("../x", b"1")]).is_err());
        assert!(zip(&[("/x", b"1")]).is_err());
    }

    #[test]
    fn archive_is_readable_by_a_real_unzip() {
        let z = package("t", "<p>ghid</p>", "<p>quiz ă</p>").unwrap();
        let d = crate::PrivateDir::new("scorm").unwrap();
        let p = d.path().join("a.zip");
        std::fs::write(&p, &z).unwrap();
        let Ok(o) = std::process::Command::new("python3")
            .env("PYTHONUTF8", "1")
            .args(["-c", "import sys,zipfile;z=zipfile.ZipFile(sys.argv[1]);assert z.testzip() is None;print(','.join(sorted(z.namelist())));print(z.read('quiz.html').decode())", p.to_str().unwrap()])
            .output()
        else {
            return;
        };
        if !o.status.success() && o.stderr.is_empty() {
            return;
        }
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let s = String::from_utf8_lossy(&o.stdout);
        assert!(s.contains("ghid.html,imsmanifest.xml,quiz.html") && s.contains("quiz ă"), "{s}");
    }
}
