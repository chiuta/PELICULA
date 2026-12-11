// SPDX-License-Identifier: Apache-2.0
//! Proveniență semnată: `pelicula sign` scrie lângă clip un manifest `nume.provenienta.json` cu amprenta SHA-256 a
//! fișierului, ora, versiunea PELICULA și pașii de prelucrare declarați, semnat cu Ed25519 de o cheie locală.
//! `pelicula verify` recalculează amprenta și verifică semnătura.
//!
//! Limite, spuse deschis: NU este standardul C2PA (acela cere lanț de certificate și manifest înglobat în fișier) și
//! nu se poate citi cu uneltele C2PA. Dovedește doar că fișierul nu s-a schimbat de la semnare și că manifestul a fost
//! semnat de aceeași cheie locală (cheia publică e în manifest); NU dovedește cine este autorul, iar ora e cea a
//! calculatorului. Cine are cheia privată (`provenienta.cheie` din dosarul de date) poate semna orice. Pașii sunt
//! declarați de cel care semnează, nu verificați.

use crate::tr;
use anyhow::{anyhow, bail, Result};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub instrument: String,
    pub sha256: String,
    pub dimensiune: u64,
    /// Secunde de la 1970-01-01 UTC, după ceasul calculatorului.
    pub creat: u64,
    pub pasi: Vec<String>,
    pub cheie_publica: String,
    pub semnatura: String,
}

const FORMAT: &str = "pelicula-provenienta-v1";

pub fn manifest_path(video: &Path) -> PathBuf {
    video.with_extension("provenienta.json")
}

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub(crate) fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

pub fn sha256_file(p: &Path) -> Result<(String, u64)> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut n = 0u64;
    loop {
        let k = f.read(&mut buf)?;
        if k == 0 {
            break;
        }
        h.update(&buf[..k]);
        n += k as u64;
    }
    Ok((hex(&h.finalize()), n))
}

/// Octeții semnați: câmpuri fixe, în ordine, despărțite prin linii noi; fiecare pas e codificat în hex ca un pas cu
/// linie nouă în el să nu poată deplasa câmpurile.
fn signed_bytes(m: &Manifest) -> Vec<u8> {
    let mut s = format!("{}\n{}\n{}\n{}\n{}\n{}\n", m.format, m.instrument, m.sha256, m.dimensiune, m.creat, m.cheie_publica);
    for p in &m.pasi {
        s.push_str(&hex(p.as_bytes()));
        s.push('\n');
    }
    s.into_bytes()
}

fn key_path() -> PathBuf {
    crate::config::data_dir().join("provenienta.cheie")
}

pub(crate) fn load_or_create_key() -> Result<SigningKey> {
    let p = key_path();
    if let Ok(s) = std::fs::read_to_string(&p) {
        if let Some(b) = unhex(s.trim()).and_then(|b| <[u8; 32]>::try_from(b).ok()) {
            return Ok(SigningKey::from_bytes(&b));
        }
        bail!("{}", tr!("cheia de semnare {} este stricată; ștergeți-o pentru a crea alta (manifestele vechi rămân verificabile)", p.display()));
    }
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).map_err(|e| anyhow!("{}", tr!("nu pot genera cheia: {}", e)))?;
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    crate::config::write_atomic(&p, hex(&seed).as_bytes())?;
    crate::config::restrict(&p);
    Ok(SigningKey::from_bytes(&seed))
}

pub fn sign_with(key: &SigningKey, video: &Path, steps: &[String], now: u64) -> Result<Manifest> {
    let (sha256, dimensiune) = sha256_file(video)?;
    let mut m = Manifest {
        format: FORMAT.into(),
        instrument: format!("PELICULA {}", env!("CARGO_PKG_VERSION")),
        sha256,
        dimensiune,
        creat: now,
        pasi: steps.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
        cheie_publica: hex(key.verifying_key().as_bytes()),
        semnatura: String::new(),
    };
    m.semnatura = hex(&key.sign(&signed_bytes(&m)).to_bytes());
    Ok(m)
}

pub fn sign(video: &Path, steps: &[String]) -> Result<PathBuf> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let m = sign_with(&load_or_create_key()?, video, steps, now)?;
    let p = manifest_path(video);
    crate::config::write_atomic(&p, serde_json::to_string_pretty(&m)?.as_bytes())?;
    Ok(p)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Fișierul e identic cu cel semnat și semnătura e bună.
    Valid,
    /// Semnătura e bună, dar fișierul s-a schimbat de la semnare.
    Modified,
    /// Manifestul în sine a fost alterat sau nu e un manifest PELICULA.
    BadManifest,
}

pub fn check(video: &Path, m: &Manifest) -> Result<Verdict> {
    let sig_ok = (|| {
        if m.format != FORMAT {
            return None;
        }
        let k = VerifyingKey::from_bytes(&<[u8; 32]>::try_from(unhex(&m.cheie_publica)?).ok()?).ok()?;
        let s = Signature::from_bytes(&<[u8; 64]>::try_from(unhex(&m.semnatura)?).ok()?);
        k.verify(&signed_bytes(m), &s).ok()
    })()
    .is_some();
    if !sig_ok {
        return Ok(Verdict::BadManifest);
    }
    let (sha, size) = sha256_file(video)?;
    Ok(if sha == m.sha256 && size == m.dimensiune { Verdict::Valid } else { Verdict::Modified })
}

pub fn verify(video: &Path) -> Result<(Verdict, Manifest)> {
    let data =
        std::fs::read(manifest_path(video)).map_err(|_| anyhow!("{}", tr!("nu am găsit manifestul de proveniență; semnați mai întâi cu `pelicula sign`")))?;
    let m: Manifest = serde_json::from_slice(&data).map_err(|_| anyhow!("{}", tr!("manifestul de proveniență nu poate fi citit")))?;
    let v = check(video, &m)?;
    Ok((v, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn tmp(name: &str, body: &[u8]) -> (crate::PrivateDir, PathBuf) {
        let d = crate::PrivateDir::new("prov").unwrap();
        let p = d.path().join(name);
        std::fs::write(&p, body).unwrap();
        (d, p)
    }

    #[test]
    fn signed_file_verifies_and_every_tampering_is_caught() {
        let (_d, p) = tmp("c.mp4", b"continut video");
        let m = sign_with(&key(), &p, &["tăiat cu cut".into(), "  ".into(), "redact".into()], 1_700_000_000).unwrap();
        assert_eq!(m.pasi, vec!["tăiat cu cut", "redact"]);
        assert_eq!(check(&p, &m).unwrap(), Verdict::Valid);

        std::fs::write(&p, b"continut video!").unwrap();
        assert_eq!(check(&p, &m).unwrap(), Verdict::Modified);
        std::fs::write(&p, b"continut video").unwrap();
        assert_eq!(check(&p, &m).unwrap(), Verdict::Valid);

        let mut t = m.clone();
        t.creat += 1;
        assert_eq!(check(&p, &t).unwrap(), Verdict::BadManifest);
        let mut t = m.clone();
        t.pasi.push("extra".into());
        assert_eq!(check(&p, &t).unwrap(), Verdict::BadManifest);
        let mut t = m.clone();
        t.sha256 = "0".repeat(64);
        assert_eq!(check(&p, &t).unwrap(), Verdict::BadManifest, "amprenta schimbată în manifest strică semnătura");
        let mut t = m.clone();
        t.semnatura = "zz".into();
        assert_eq!(check(&p, &t).unwrap(), Verdict::BadManifest);
        let mut t = m.clone();
        t.format = "altceva".into();
        assert_eq!(check(&p, &t).unwrap(), Verdict::BadManifest);
        // un pas cu linie nouă nu poate glisa câmpurile
        let a = sign_with(&key(), &p, &["a\nb".into()], 1).unwrap();
        let b = sign_with(&key(), &p, &["a".into(), "b".into()], 1).unwrap();
        assert_ne!(a.semnatura, b.semnatura);
    }

    #[test]
    fn manifest_round_trips_through_the_file_and_other_keys_do_not_forge() {
        let (_d, p) = tmp("c.mp4", b"x");
        let m = sign_with(&key(), &p, &[], 5).unwrap();
        std::fs::write(manifest_path(&p), serde_json::to_vec(&m).unwrap()).unwrap();
        let (v, m2) = verify(&p).unwrap();
        assert_eq!((v, m2), (Verdict::Valid, m.clone()));
        // cheie publică înlocuită cu alta: semnătura nu mai corespunde
        let other = SigningKey::from_bytes(&[9u8; 32]);
        let mut f = m.clone();
        f.cheie_publica = hex(other.verifying_key().as_bytes());
        assert_eq!(check(&p, &f).unwrap(), Verdict::BadManifest);
        std::fs::remove_file(manifest_path(&p)).unwrap();
        assert!(verify(&p).is_err());
        assert_eq!(unhex("abc"), None);
        assert_eq!(unhex("0aff"), Some(vec![10, 255]));
    }
}
