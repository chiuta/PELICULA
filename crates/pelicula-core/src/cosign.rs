// SPDX-License-Identifier: Apache-2.0
//! `cosign`: aprobare cu mai multe semnături. Fiecare persoană își are cheia Ed25519 într-un fișier al ei și semnează
//! amprenta clipului; `verify-cosign --prag M` cere cel puțin M semnături valide, de la chei diferite (opțional,
//! doar din lista de chei de încredere). Nu există autoritate centrală: cheile publice se schimbă între oameni cu
//! mâna. Dovedește că aceleași chei au semnat ACEST fișier; nu dovedește cine e persoana din spatele cheii, iar ora
//! e cea a calculatorului semnatarului. Cheia pierdută = dreptul de semnare pierdut.

use crate::provenance::{hex, sha256_file, unhex};
use crate::tr;
use anyhow::{anyhow, bail, Result};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FORMAT: &str = "pelicula-cosemnatura-v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub nume: String,
    pub cheie_publica: String,
    pub creat: u64,
    pub semnatura: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    pub format: String,
    pub sha256: String,
    pub dimensiune: u64,
    pub aprobari: Vec<Approval>,
}

pub fn path_for(video: &Path) -> PathBuf {
    video.with_extension("cosemnaturi.json")
}

fn signed_bytes(sha: &str, size: u64, a: &Approval) -> Vec<u8> {
    format!("{FORMAT}\n{sha}\n{size}\n{}\n{}\n{}\n", hex(a.nume.as_bytes()), a.creat, a.cheie_publica).into_bytes()
}

/// Creează un fișier-cheie nou (refuză să suprascrie) și întoarce cheia publică.
pub fn new_key(path: &Path) -> Result<String> {
    if path.exists() {
        bail!("{}", tr!("fișierul există deja: {}", path.display()));
    }
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).map_err(|e| anyhow!("{}", tr!("nu pot genera cheia: {}", e)))?;
    crate::config::write_atomic(path, hex(&seed).as_bytes())?;
    crate::config::restrict(path);
    Ok(hex(SigningKey::from_bytes(&seed).verifying_key().as_bytes()))
}

pub fn load_key(path: &Path) -> Result<SigningKey> {
    let s = std::fs::read_to_string(path).map_err(|_| anyhow!("{}", tr!("fișierul nu există: {}", path.display())))?;
    let b = unhex(s.trim()).and_then(|b| <[u8; 32]>::try_from(b).ok()).ok_or_else(|| anyhow!("{}", tr!("fișier-cheie stricat: {}", path.display())))?;
    Ok(SigningKey::from_bytes(&b))
}

/// Adaugă (sau înlocuiește, pentru aceeași cheie) aprobarea. Dacă clipul s-a schimbat față de aprobările deja
/// făcute, refuză: ar amesteca semnături pe fișiere diferite.
pub fn approve(video: &Path, key: &SigningKey, name: &str, now: u64) -> Result<PathBuf> {
    let name = name.trim();
    if name.is_empty() {
        bail!("{}", tr!("numele semnatarului nu poate fi gol"));
    }
    let (sha, size) = sha256_file(video)?;
    let p = path_for(video);
    let mut f = match std::fs::read(&p) {
        Ok(d) => {
            let f: File = serde_json::from_slice(&d).map_err(|_| anyhow!("{}", tr!("fișierul de cosemnături nu poate fi citit")))?;
            if f.sha256 != sha || f.dimensiune != size {
                bail!("{}", tr!("clipul s-a schimbat de la primele aprobări; ștergeți fișierul de cosemnături și reluați"));
            }
            f
        }
        Err(_) => File { format: FORMAT.into(), sha256: sha.clone(), dimensiune: size, aprobari: Vec::new() },
    };
    let mut a = Approval { nume: name.to_string(), cheie_publica: hex(key.verifying_key().as_bytes()), creat: now, semnatura: String::new() };
    a.semnatura = hex(&key.sign(&signed_bytes(&sha, size, &a)).to_bytes());
    f.aprobari.retain(|x| x.cheie_publica != a.cheie_publica);
    f.aprobari.push(a);
    crate::config::write_atomic(&p, serde_json::to_string_pretty(&f)?.as_bytes())?;
    Ok(p)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Semnatarii cu semnătură bună, de la chei diferite (și de încredere, dacă s-a dat o listă).
    pub valid: Vec<(String, String)>,
    /// Aprobări stricate sau de la chei care nu sunt în lista de încredere.
    pub rejected: usize,
    /// Clipul s-a schimbat după aprobări.
    pub modified: bool,
}

pub fn check(video: &Path, trusted: &[String]) -> Result<Outcome> {
    let d = std::fs::read(path_for(video)).map_err(|_| anyhow!("{}", tr!("nu am găsit cosemnăturile; aprobați mai întâi cu `pelicula cosign`")))?;
    let f: File = serde_json::from_slice(&d).map_err(|_| anyhow!("{}", tr!("fișierul de cosemnături nu poate fi citit")))?;
    if f.format != FORMAT {
        bail!("{}", tr!("fișierul de cosemnături nu poate fi citit"));
    }
    let (sha, size) = sha256_file(video)?;
    let modified = sha != f.sha256 || size != f.dimensiune;
    let (mut valid, mut rejected): (Vec<(String, String)>, usize) = (Vec::new(), 0);
    for a in &f.aprobari {
        let ok = (|| {
            let k = VerifyingKey::from_bytes(&<[u8; 32]>::try_from(unhex(&a.cheie_publica)?).ok()?).ok()?;
            let s = Signature::from_bytes(&<[u8; 64]>::try_from(unhex(&a.semnatura)?).ok()?);
            k.verify_strict(&signed_bytes(&f.sha256, f.dimensiune, a), &s).ok()
        })()
        .is_some();
        let trusted_ok = trusted.is_empty() || trusted.iter().any(|t| t.eq_ignore_ascii_case(&a.cheie_publica));
        if ok && trusted_ok && !valid.iter().any(|(_, k)| *k == a.cheie_publica) {
            valid.push((a.nume.clone(), a.cheie_publica.clone()));
        } else {
            rejected += 1;
        }
    }
    Ok(Outcome { valid, rejected, modified })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(body: &[u8]) -> (crate::PrivateDir, PathBuf) {
        let d = crate::PrivateDir::new("cosign").unwrap();
        let p = d.path().join("c.mp4");
        std::fs::write(&p, body).unwrap();
        (d, p)
    }

    #[test]
    fn two_distinct_keys_reach_a_threshold_of_two() {
        let (_d, p) = clip(b"video");
        let (a, b) = (SigningKey::from_bytes(&[1; 32]), SigningKey::from_bytes(&[2; 32]));
        approve(&p, &a, "Ana", 10).unwrap();
        approve(&p, &b, "Bogdan", 11).unwrap();
        approve(&p, &a, "Ana din nou", 12).unwrap(); // aceeași cheie: înlocuiește, nu dublează
        let o = check(&p, &[]).unwrap();
        assert_eq!(o.valid.len(), 2);
        assert!(!o.modified && o.rejected == 0);
    }

    #[test]
    fn changed_clip_is_reported_and_new_approvals_are_refused() {
        let (_d, p) = clip(b"video");
        approve(&p, &SigningKey::from_bytes(&[1; 32]), "Ana", 1).unwrap();
        std::fs::write(&p, b"video schimbat").unwrap();
        assert!(check(&p, &[]).unwrap().modified);
        assert!(approve(&p, &SigningKey::from_bytes(&[2; 32]), "Bogdan", 2).is_err());
    }

    #[test]
    fn forged_name_or_untrusted_key_does_not_count() {
        let (_d, p) = clip(b"video");
        let a = SigningKey::from_bytes(&[1; 32]);
        approve(&p, &a, "Ana", 1).unwrap();
        let mut f: File = serde_json::from_slice(&std::fs::read(path_for(&p)).unwrap()).unwrap();
        f.aprobari[0].nume = "Director".into();
        std::fs::write(path_for(&p), serde_json::to_string(&f).unwrap()).unwrap();
        let o = check(&p, &[]).unwrap();
        assert!(o.valid.is_empty() && o.rejected == 1);
        // cheie reală, dar nelistată
        let (_d2, p2) = clip(b"alt video");
        approve(&p2, &a, "Ana", 1).unwrap();
        let other = hex(SigningKey::from_bytes(&[9; 32]).verifying_key().as_bytes());
        assert!(check(&p2, &[other]).unwrap().valid.is_empty());
        assert_eq!(check(&p2, &[hex(a.verifying_key().as_bytes()).to_uppercase()]).unwrap().valid.len(), 1);
    }

    #[test]
    fn key_files_are_created_once_and_reload() {
        let d = crate::PrivateDir::new("ck").unwrap();
        let k = d.path().join("k.key");
        let pubk = new_key(&k).unwrap();
        assert!(new_key(&k).is_err());
        assert_eq!(hex(load_key(&k).unwrap().verifying_key().as_bytes()), pubk);
    }

    #[test]
    fn small_order_keys_cannot_forge_approvals() {
        let (_d, p) = clip(b"clip");
        let key = SigningKey::from_bytes(&[7u8; 32]);
        approve(&p, &key, "Ana", 1).unwrap();
        // Cheia „identitate” (punct de ordin mic) cu semnătura zero verifică pentru orice mesaj în verificarea nestrictă.
        let mut ident = [0u8; 32];
        ident[0] = 1;
        let mut sig = [0u8; 64];
        sig[0] = 1;
        let mut f: File = serde_json::from_slice(&std::fs::read(path_for(&p)).unwrap()).unwrap();
        f.aprobari.push(Approval { nume: "fals".into(), cheie_publica: hex(&ident), creat: 2, semnatura: hex(&sig) });
        std::fs::write(path_for(&p), serde_json::to_vec(&f).unwrap()).unwrap();
        let o = check(&p, &[]).unwrap();
        assert_eq!(o.valid.len(), 1, "doar semnătura reală contează: {o:?}");
        assert_eq!(o.rejected, 1);
    }
}
