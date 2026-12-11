// SPDX-License-Identifier: Apache-2.0
//! `fingerprint` și `match-copy`: amprentă perceptuală a clipului (hash de diferență, dHash, pe cadre eșantionate), care
//! rezistă la recodare, redimensionare și comprimare, spre deosebire de SHA-256. `match-copy ORIGINAL COPIE` arată ce
//! parte din clipul original se regăsește în copie, cu decalaj în timp.
//!
//! LIMITE (măsurate în teste): ecranele aproape goale sau cu puțin text produc amprente slab informative; cadrele
//! cu mai puțin de 40 sau mai mult de 216 biți setați din 256 nu se numără, iar dacă nu rămân destule, nu se decide nimic. Un rezultat „se potrivește” e un indiciu,
//! nu o dovadă: două ghiduri ale aceleiași aplicații pot semăna. Amprenta nu dovedește cine a creat clipul.

use crate::provenance::{hex, unhex};
use crate::tr;
use anyhow::{bail, Context, Result};
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FORMAT: &str = "pelicula-amprenta-v1";
const W: usize = 17;
const H: usize = 16;
pub const MAX_DIST: u32 = 40;
pub const MIN_RATIO: f64 = 0.7;
pub const MIN_MATCHES: usize = 8;
/// Sub atâția biți setați (sau peste 256 minus atâția) cadrul e prea sărac: ecrane aproape goale sau cu puțin text dau
/// amprente aproape identice între clipuri fără legătură (măsurat: două ghiduri diferite, 2 biți diferență din 256).
pub const MIN_BITS: u32 = 40;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Print {
    pub format: String,
    /// Secunde între eșantioane.
    pub pas: f64,
    /// Un hash de 256 de biți (64 de caractere hex) pe eșantion.
    pub hashuri: Vec<String>,
    pub cheie_publica: String,
    pub semnatura: String,
}

pub fn path_for(clip: &Path) -> PathBuf {
    clip.with_extension("amprenta.json")
}

/// dHash din 17×16 pixeli gri: bitul = pixelul din stânga e mai luminos decât cel din dreapta.
pub fn dhash(px: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut bit = 0;
    for y in 0..H {
        for x in 0..W - 1 {
            if px[y * W + x] > px[y * W + x + 1] {
                out[bit / 8] |= 1 << (bit % 8);
            }
            bit += 1;
        }
    }
    out
}

pub fn dist(a: &[u8; 32], b: &[u8; 32]) -> u32 {
    a.iter().zip(b).map(|(x, y)| (x ^ y).count_ones()).sum()
}

pub fn informative(h: &[u8; 32]) -> bool {
    let n: u32 = h.iter().map(|b| b.count_ones()).sum();
    (MIN_BITS..=256 - MIN_BITS).contains(&n)
}

fn signed_bytes(p: &Print) -> Vec<u8> {
    let mut v = format!("{FORMAT}\n{}\n", p.pas).into_bytes();
    for h in &p.hashuri {
        v.extend_from_slice(h.as_bytes());
        v.push(b'\n');
    }
    v
}

/// Eșantionează clipul (un cadru la `pas` secunde) printr-o singură trecere ffmpeg.
pub fn hashes(ffmpeg: &Path, clip: &Path, pas: f64) -> Result<Vec<[u8; 32]>> {
    if !(pas.is_finite() && pas >= 0.1) {
        bail!("{}", tr!("pasul de eșantionare trebuie să fie cel puțin 0,1 secunde"));
    }
    let o = crate::quiet_command(ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(clip)
        .args(["-vf", &format!("fps=1/{pas},scale={W}:{H}:flags=area,format=gray"), "-f", "rawvideo", "-"])
        .stdin(std::process::Stdio::null())
        .output()
        .context("ffmpeg")?;
    if !o.status.success() {
        bail!("{}", tr!("ffmpeg nu a putut citi clipul"));
    }
    Ok(o.stdout.chunks_exact(W * H).map(dhash).collect())
}

pub fn make(ffmpeg: &Path, clip: &Path, pas: f64, key: &SigningKey) -> Result<PathBuf> {
    let hs = hashes(ffmpeg, clip, pas)?;
    if hs.is_empty() {
        bail!("{}", tr!("clipul nu are cadre de eșantionat"));
    }
    let mut p = Print {
        format: FORMAT.into(),
        pas,
        hashuri: hs.iter().map(|h| hex(h)).collect(),
        cheie_publica: hex(key.verifying_key().as_bytes()),
        semnatura: String::new(),
    };
    p.semnatura = hex(&key.sign(&signed_bytes(&p)).to_bytes());
    let dst = path_for(clip);
    crate::config::write_atomic(&dst, serde_json::to_string_pretty(&p)?.as_bytes())?;
    Ok(dst)
}

/// Ca `make`, cu cheia de semnare a aplicației.
pub fn make_default(ffmpeg: &Path, clip: &Path, pas: f64) -> Result<PathBuf> {
    make(ffmpeg, clip, pas, &crate::provenance::load_or_create_key()?)
}

pub fn load(path: &Path) -> Result<(Vec<[u8; 32]>, f64, bool)> {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    let p: Print = serde_json::from_slice(&std::fs::read(path)?).map_err(|_| anyhow::anyhow!("{}", tr!("amprenta nu poate fi citită")))?;
    if p.format != FORMAT {
        bail!("{}", tr!("amprenta nu poate fi citită"));
    }
    let hs = p
        .hashuri
        .iter()
        .map(|h| unhex(h).and_then(|b| <[u8; 32]>::try_from(b).ok()))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| anyhow::anyhow!("{}", tr!("amprenta nu poate fi citită")))?;
    let ok = (|| {
        let k = VerifyingKey::from_bytes(&<[u8; 32]>::try_from(unhex(&p.cheie_publica)?).ok()?).ok()?;
        let s = Signature::from_bytes(&<[u8; 64]>::try_from(unhex(&p.semnatura)?).ok()?);
        k.verify(&signed_bytes(&p), &s).ok()
    })()
    .is_some();
    Ok((hs, p.pas, ok))
}

#[derive(Debug, PartialEq)]
pub struct Match {
    /// Câte eșantioane informative ale originalului s-au regăsit în copie.
    pub potrivite: usize,
    pub informative: usize,
    /// Decalajul cel mai bun, în eșantioane (copia începe la `decalaj` eșantioane după original; negativ = înainte).
    pub decalaj: i32,
}

impl Match {
    pub fn ratio(&self) -> f64 {
        if self.informative == 0 {
            0.0
        } else {
            self.potrivite as f64 / self.informative as f64
        }
    }
    /// Prea puține cadre cu conținut ca să decidem ceva, în vreun sens.
    pub fn undecidable(&self) -> bool {
        self.informative < MIN_MATCHES
    }
    pub fn is_copy(&self) -> bool {
        self.ratio() >= MIN_RATIO && self.potrivite >= MIN_MATCHES
    }
}

/// Caută decalajul (±`max_shift` eșantioane) la care cele mai multe eșantioane informative ale originalului se regăsesc.
pub fn align(orig: &[[u8; 32]], copy: &[[u8; 32]], max_shift: i32) -> Match {
    let inf: Vec<usize> = (0..orig.len()).filter(|&i| informative(&orig[i])).collect();
    let mut best = Match { potrivite: 0, informative: inf.len(), decalaj: 0 };
    for d in -max_shift..=max_shift {
        let n = inf
            .iter()
            .filter(|&&i| {
                let j = i as i32 + d;
                j >= 0 && (j as usize) < copy.len() && dist(&orig[i], &copy[j as usize]) <= MAX_DIST
            })
            .count();
        if n > best.potrivite {
            best = Match { potrivite: n, informative: inf.len(), decalaj: d };
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hash sintetic rar (circa 100 de biți setați din 256), deosebit pentru fiecare `seed`.
    fn noise(seed: u32) -> [u8; 32] {
        let mut x = seed.wrapping_mul(2654435761) | 1;
        let mut out = [0u8; 32];
        for _ in 0..120 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let bit = (x % 256) as usize;
            out[bit / 8] |= 1 << (bit % 8);
        }
        out
    }

    #[test]
    fn dhash_of_a_flat_image_is_empty_and_not_informative() {
        let h = dhash(&[7u8; W * H]);
        assert_eq!(h, [0u8; 32]);
        assert!(!informative(&h));
        assert!(informative(&noise(3)));
    }

    #[test]
    fn distance_counts_differing_bits() {
        let a = [0u8; 32];
        let mut b = [0u8; 32];
        b[0] = 0b101;
        assert_eq!(dist(&a, &b), 2);
    }

    #[test]
    fn a_shifted_copy_is_found_with_its_offset_and_unrelated_is_not() {
        let orig: Vec<[u8; 32]> = (0..30).map(|i| noise(i + 1)).collect();
        // copia are 4 eșantioane în față, apoi originalul
        let mut copy: Vec<[u8; 32]> = (100..104).map(noise).collect();
        copy.extend(orig.iter().copied());
        let m = align(&orig, &copy, 8);
        assert_eq!(m.decalaj, 4);
        assert!(m.is_copy(), "{m:?}");
        let other: Vec<[u8; 32]> = (500..530).map(noise).collect();
        let m2 = align(&orig, &other, 8);
        assert!(!m2.is_copy(), "{m2:?}");
    }

    #[test]
    fn sparse_screens_of_different_guides_are_undecidable_not_a_match() {
        // două ecrane „text rar”: 12 biți setați, aproape identice (cazul real măsurat)
        let mut a = [0u8; 32];
        a[0] = 0xff;
        a[1] = 0x0f;
        let mut b = a;
        b[5] = 0x03;
        assert!(dist(&a, &b) <= MAX_DIST && !informative(&a));
        let m = align(&vec![a; 20], &vec![b; 20], 2);
        assert!(m.undecidable() && !m.is_copy());
    }

    #[test]
    fn few_informative_frames_never_count_as_a_copy() {
        let flat = vec![[0u8; 32]; 20];
        assert!(!align(&flat, &flat, 3).is_copy());
    }

    #[test]
    fn signed_print_roundtrips_and_tampering_is_seen() {
        let dir = crate::PrivateDir::new("fp").unwrap();
        let key = SigningKey::from_bytes(&[5; 32]);
        let mut p = Print {
            format: FORMAT.into(),
            pas: 1.0,
            hashuri: vec![hex(&noise(1))],
            cheie_publica: hex(key.verifying_key().as_bytes()),
            semnatura: String::new(),
        };
        p.semnatura = hex(&key.sign(&signed_bytes(&p)).to_bytes());
        let f = dir.path().join("a.amprenta.json");
        std::fs::write(&f, serde_json::to_string(&p).unwrap()).unwrap();
        assert!(load(&f).unwrap().2);
        p.hashuri[0] = hex(&noise(2));
        std::fs::write(&f, serde_json::to_string(&p).unwrap()).unwrap();
        assert!(!load(&f).unwrap().2);
    }
}
