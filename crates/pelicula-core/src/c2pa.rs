// SPDX-License-Identifier: Apache-2.0
//! `c2pa-manifest`: pregătește un manifest de proveniență pentru standardul C2PA (Content Credentials). PELICULA NU
//! implementează standardul și NU semnează: scrie definiția manifestului (`<clip>.c2pa.json`, în formatul cerut de
//! `c2patool`) și, dacă `c2patool` este în PATH și s-au dat certificatul (`--cert`) și cheia privată (`--cheie`), ambele PEM, ES256, îl rulează ca să producă `<clip>.c2pa.<ext>`.
//! Semnătura cere un certificat valid; fără el, manifestul nu este un acreditiv verificabil.

use crate::tr;
use anyhow::{bail, Context, Result};
use serde_json::json;
use std::path::{Path, PathBuf};

pub fn definition(title: &str, version: &str, sha256_hex: &str, edited: bool) -> serde_json::Value {
    let mut actions = vec![
        json!({"action": "c2pa.created", "digitalSourceType": "http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture", "softwareAgent": format!("PELICULA {version}")}),
    ];
    if edited {
        actions.push(json!({"action": "c2pa.edited", "softwareAgent": format!("PELICULA {version}")}));
    }
    json!({
        "claim_generator": format!("PELICULA/{version}"),
        "title": title,
        "format": "video/mp4",
        "assertions": [
            {"label": "c2pa.actions", "data": {"actions": actions}},
            {"label": "stds.schema-org.CreativeWork", "data": {"@context": "http://schema.org/", "@type": "CreativeWork", "name": title}},
            {"label": "org.pelicula.sha256", "data": {"sha256": sha256_hex}}
        ]
    })
}

pub fn definition_path(clip: &Path) -> PathBuf {
    clip.with_extension("c2pa.json")
}

pub enum Signed {
    /// Manifest scris, dar nesemnat; motivul e pentru utilizator.
    DefinitionOnly(String),
    Done(PathBuf),
}

/// Scrie definiția și încearcă semnarea cu `c2patool` (`cert` = fișier cu certificat și cheie, în formatul acestuia).
/// `cert` = lanțul de certificate (PEM), `key` = cheia privată (PEM). Ambele sunt obligatorii: fără ele `c2patool` ar folosi
/// certificatul de TEST inclus în el, cunoscut de oricine, iar rezultatul ar părea semnat fără să fie un acreditiv.
pub fn run(clip: &Path, title: &str, version: &str, edited: bool, cert: Option<&Path>, key: Option<&Path>) -> Result<(PathBuf, Signed)> {
    let (sha, _) = crate::provenance::sha256_file(clip)?;
    let def = definition(title, version, &sha, edited);
    let dp = definition_path(clip);
    crate::config::write_atomic(&dp, serde_json::to_string_pretty(&def)?.as_bytes())?;
    let Some(tool) = crate::narrate::on_path(if cfg!(windows) { "c2patool.exe" } else { "c2patool" }) else {
        return Ok((dp, Signed::DefinitionOnly(tr!("c2patool nu este instalat; manifestul nu a fost semnat"))));
    };
    let (Some(cert), Some(key)) = (cert, key) else {
        return Ok((dp, Signed::DefinitionOnly(tr!("lipsește certificatul (--cert) sau cheia privată (--cheie); manifestul nu a fost semnat"))));
    };
    let (cert, key) = match (std::fs::canonicalize(cert), std::fs::canonicalize(key)) {
        (Ok(c), Ok(k)) => (c, k),
        _ => return Ok((dp, Signed::DefinitionOnly(tr!("certificatul sau cheia privată nu există; manifestul nu a fost semnat")))),
    };
    let ext = clip.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let out = clip.with_extension(format!("c2pa.{ext}"));
    if out.exists() {
        bail!("{}", tr!("există deja: {}", out.display()));
    }
    // Definiția de semnare (cu căile cheii și certificatului) stă într-un dosar privat temporar, nu lângă clip.
    let tmp = crate::PrivateDir::new("c2pa-sign")?;
    let mut sd = def.clone();
    sd["private_key"] = json!(key);
    sd["sign_cert"] = json!(cert);
    sd["alg"] = json!("es256");
    let sp = tmp.path().join("semnare.json");
    std::fs::write(&sp, serde_json::to_vec_pretty(&sd)?)?;
    let o = crate::quiet_command(tool).arg(clip).arg("-m").arg(&sp).arg("-o").arg(&out).stdin(std::process::Stdio::null()).output().context("c2patool")?;
    if !o.status.success() {
        return Ok((dp, Signed::DefinitionOnly(tr!("c2patool a eșuat: {}", String::from_utf8_lossy(&o.stderr).trim()))));
    }
    Ok((dp, Signed::Done(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_names_the_generator_and_the_hash() {
        let d = definition("Ghid", "1.2.3", "ab12", true);
        assert_eq!(d["claim_generator"], "PELICULA/1.2.3");
        let a = &d["assertions"][0]["data"]["actions"];
        assert_eq!(a.as_array().unwrap().len(), 2);
        assert_eq!(d["assertions"][2]["data"]["sha256"], "ab12");
    }

    #[test]
    fn without_c2patool_only_the_definition_is_written() {
        let dir = crate::PrivateDir::new("c2pa").unwrap();
        let clip = dir.path().join("c.mp4");
        std::fs::write(&clip, b"x").unwrap();
        let (dp, s) = run(&clip, "c", "0", false, None, None).unwrap();
        assert!(dp.is_file());
        assert!(matches!(s, Signed::DefinitionOnly(_)) || crate::narrate::on_path("c2patool").is_some());
    }
}
