// SPDX-License-Identifier: Apache-2.0
//! Jurnal înlănțuit: fișierul se împarte în blocuri (implicit 1 MiB), iar amprenta fiecărui bloc include amprenta
//! blocului dinainte, numărul blocului și octeții lui. Capătul lanțului se semnează (Ed25519, ca la `sign`).
//! Cine scoate, mută sau înlocuiește un bloc din mijloc strică toate amprentele de acolo încolo, iar `verify-chain`
//! spune de la ce octet începe diferența.
//!
//! Limite, spuse deschis: lanțul se calculează DUPĂ înregistrare, pe fișierul final (FFmpeg rescrie antetul Matroska la
//! sfârșit, deci blocurile de la început nu rămân stabile cât timp se înregistrează). Dovedește integritatea de la
//! sigilare încolo, nu autenticitatea clipului sau a momentului înregistrării (ora e a calculatorului, cheia e locală).

use crate::provenance::{hex, load_or_create_key, unhex};
use crate::tr;
use anyhow::{anyhow, bail, Result};
use ed25519_dalek::{Signature, Signer, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

const FORMAT: &str = "pelicula-lant-v1";
pub const DEFAULT_BLOCK: u64 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chain {
    pub format: String,
    pub bloc: u64,
    pub dimensiune: u64,
    pub creat: u64,
    /// Amprenta lanțului după fiecare bloc (hex).
    pub lant: Vec<String>,
    pub cheie_publica: String,
    pub semnatura: String,
}

pub fn chain_path(video: &Path) -> PathBuf {
    video.with_extension("lant.json")
}

fn seed() -> [u8; 32] {
    Sha256::digest(b"pelicula-lant-v1").into()
}

fn step(prev: &[u8; 32], index: u64, block: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(prev);
    h.update(index.to_le_bytes());
    h.update(block);
    h.finalize().into()
}

/// Lanțul de amprente al unui flux de octeți.
pub fn hash_chain(mut r: impl Read, block: u64) -> Result<(Vec<String>, u64)> {
    let mut prev = seed();
    let mut out = Vec::new();
    let mut total = 0u64;
    let mut buf = vec![0u8; block as usize];
    let mut i = 0u64;
    loop {
        let mut n = 0;
        while n < buf.len() {
            let k = r.read(&mut buf[n..])?;
            if k == 0 {
                break;
            }
            n += k;
        }
        if n == 0 {
            break;
        }
        prev = step(&prev, i, &buf[..n]);
        out.push(hex(&prev));
        total += n as u64;
        i += 1;
        if n < buf.len() {
            break;
        }
    }
    Ok((out, total))
}

fn signed_bytes(c: &Chain) -> Vec<u8> {
    let head = c.lant.last().cloned().unwrap_or_default();
    format!("{}\n{}\n{}\n{}\n{}\n{}\n{}\n", c.format, c.bloc, c.dimensiune, c.creat, c.lant.len(), head, c.cheie_publica).into_bytes()
}

pub fn seal_with(key: &ed25519_dalek::SigningKey, video: &Path, block: u64, now: u64) -> Result<Chain> {
    if !(4096..=(64 << 20)).contains(&block) {
        bail!("{}", tr!("dimensiunea blocului trebuie să fie între 4 KiB și 64 MiB"));
    }
    let (lant, dimensiune) = hash_chain(std::fs::File::open(video)?, block)?;
    if lant.is_empty() {
        bail!("{}", tr!("fișierul este gol"));
    }
    let mut c = Chain {
        format: FORMAT.into(),
        bloc: block,
        dimensiune,
        creat: now,
        lant,
        cheie_publica: hex(key.verifying_key().as_bytes()),
        semnatura: String::new(),
    };
    c.semnatura = hex(&key.sign(&signed_bytes(&c)).to_bytes());
    Ok(c)
}

pub fn seal(video: &Path, block: u64) -> Result<PathBuf> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let c = seal_with(&load_or_create_key()?, video, block, now)?;
    let p = chain_path(video);
    crate::config::write_atomic(&p, serde_json::to_string(&c)?.as_bytes())?;
    crate::config::restrict(&p);
    Ok(p)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Intact,
    /// Primul bloc care nu se mai potrivește și poziția lui în fișier (octet).
    Broken {
        block: u64,
        offset: u64,
    },
    /// Fișierul are altă lungime (tăiat sau adăugat), dar blocurile comune sunt intacte.
    Resized {
        expected: u64,
        found: u64,
    },
    BadManifest,
}

pub fn check(video: &Path, c: &Chain) -> Result<Verdict> {
    let sig_ok = (|| {
        if c.format != FORMAT || !(4096..=(64 << 20)).contains(&c.bloc) {
            return None;
        }
        let pk = <[u8; 32]>::try_from(unhex(&c.cheie_publica)?).ok()?;
        let sig = Signature::from_slice(&unhex(&c.semnatura)?).ok()?;
        VerifyingKey::from_bytes(&pk).ok()?.verify(&signed_bytes(c), &sig).ok()
    })()
    .is_some();
    if !sig_ok {
        return Ok(Verdict::BadManifest);
    }
    let (now, total) = hash_chain(std::fs::File::open(video)?, c.bloc)?;
    for (i, expect) in c.lant.iter().enumerate() {
        match now.get(i) {
            Some(got) if got == expect => {}
            Some(_) => return Ok(Verdict::Broken { block: i as u64, offset: i as u64 * c.bloc }),
            // fișierul s-a scurtat: blocurile rămase sunt intacte, dar lipsește coada
            None => return Ok(Verdict::Resized { expected: c.dimensiune, found: total }),
        }
    }
    if total != c.dimensiune || now.len() != c.lant.len() {
        return Ok(Verdict::Resized { expected: c.dimensiune, found: total });
    }
    Ok(Verdict::Intact)
}

pub fn verify(video: &Path) -> Result<(Verdict, Chain)> {
    let p = chain_path(video);
    let data = std::fs::read(&p).map_err(|e| anyhow!("{}", tr!("nu pot citi {}: {}", p.display(), e)))?;
    let c: Chain = serde_json::from_slice(&data).map_err(|_| anyhow!("{}", tr!("jurnalul înlănțuit nu este valid")))?;
    let v = check(video, &c)?;
    Ok((v, c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&[9u8; 32])
    }

    fn file(name: &str, data: &[u8]) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pel-lant-{}-{name}", std::process::id()));
        std::fs::write(&d, data).unwrap();
        d
    }

    fn sample() -> Vec<u8> {
        (0..40_000u32).map(|i| (i * 7 + i / 13) as u8).collect()
    }

    #[test]
    fn intact_then_each_tamper_is_caught_with_position() {
        let data = sample();
        let f = file("a", &data);
        let c = seal_with(&key(), &f, 4096, 1).unwrap();
        assert_eq!(check(&f, &c).unwrap(), Verdict::Intact);

        // octet schimbat în blocul 3
        let mut t = data.clone();
        t[3 * 4096 + 10] ^= 1;
        let g = file("b", &t);
        assert_eq!(check(&g, &c).unwrap(), Verdict::Broken { block: 3, offset: 3 * 4096 });

        // un bloc întreg scos din mijloc: totul de la el încolo se strică
        let mut t = data.clone();
        t.drain(2 * 4096..3 * 4096);
        let g = file("c", &t);
        assert_eq!(check(&g, &c).unwrap(), Verdict::Broken { block: 2, offset: 2 * 4096 });

        // două blocuri schimbate între ele
        let mut t = data.clone();
        let (a, b) = (t[4096..8192].to_vec(), t[8192..12288].to_vec());
        t[4096..8192].copy_from_slice(&b);
        t[8192..12288].copy_from_slice(&a);
        let g = file("d", &t);
        assert_eq!(check(&g, &c).unwrap(), Verdict::Broken { block: 1, offset: 4096 });

        // coada tăiată
        let g = file("e", &data[..4096 * 4]);
        assert!(matches!(check(&g, &c).unwrap(), Verdict::Resized { .. }));
        // coadă adăugată
        let mut t = data.clone();
        t.extend_from_slice(&[1; 100]);
        let g = file("f", &t);
        assert!(matches!(check(&g, &c).unwrap(), Verdict::Broken { .. } | Verdict::Resized { .. }));
    }

    #[test]
    fn altered_manifest_is_rejected() {
        let f = file("m", &sample());
        let mut c = seal_with(&key(), &f, 4096, 1).unwrap();
        // o amprentă intermediară falsificată nu se potrivește cu fișierul; capătul semnat nu poate fi schimbat
        c.lant[0] = c.lant[1].clone();
        assert_eq!(check(&f, &c).unwrap(), Verdict::Broken { block: 0, offset: 0 });
        let mut c = seal_with(&key(), &f, 4096, 1).unwrap();
        *c.lant.last_mut().unwrap() = c.lant[0].clone();
        assert_eq!(check(&f, &c).unwrap(), Verdict::BadManifest);
        let mut c = seal_with(&key(), &f, 4096, 1).unwrap();
        c.bloc = 8192;
        assert_eq!(check(&f, &c).unwrap(), Verdict::BadManifest);
    }

    #[test]
    fn last_partial_block_handled() {
        let f = file("p", &vec![5u8; 4096 * 2 + 17]);
        let c = seal_with(&key(), &f, 4096, 1).unwrap();
        assert_eq!(c.lant.len(), 3);
        assert_eq!(c.dimensiune, 8209);
    }
}
