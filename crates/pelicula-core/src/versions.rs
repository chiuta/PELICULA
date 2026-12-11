// SPDX-License-Identifier: Apache-2.0
//! `guide-versions`: istoricul unui ghid. Fiecare instantaneu reține textul pașilor și se leagă de cel dinainte printr-un
//! hash SHA-256 (`prev` → `hash`), deci o versiune veche nu poate fi schimbată pe tăcute: `verify` arată prima versiune
//! stricată. Marcajul „publicat” NU intră în hash (se schimbă după creare), deci nu e protejat de lanț.
//! Fișierul stă lângă clip: `<clip>.versiuni.json`.

use crate::provenance::hex;
use crate::tr;
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const FORMAT: &str = "pelicula-versiuni-v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub n: u32,
    pub creat: u64,
    pub nota: String,
    pub pasi: Vec<String>,
    pub publicat: bool,
    pub prev: String,
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    pub format: String,
    pub versiuni: Vec<Version>,
}

pub fn path_for(clip: &Path) -> PathBuf {
    clip.with_extension("versiuni.json")
}

fn hash_of(prev: &str, n: u32, creat: u64, nota: &str, pasi: &[String]) -> String {
    let mut h = Sha256::new();
    h.update(format!("{FORMAT}\n{prev}\n{n}\n{creat}\n{}\n", hex(nota.as_bytes())));
    for p in pasi {
        h.update(hex(p.as_bytes()));
        h.update(b"\n");
    }
    hex(&h.finalize())
}

pub fn load(clip: &Path) -> Result<History> {
    match std::fs::read(path_for(clip)) {
        Ok(d) => {
            let h: History = serde_json::from_slice(&d).map_err(|_| anyhow!("{}", tr!("istoricul ghidului nu poate fi citit")))?;
            if h.format != FORMAT {
                bail!("{}", tr!("istoricul ghidului nu poate fi citit"));
            }
            Ok(h)
        }
        Err(_) => Ok(History { format: FORMAT.into(), versiuni: Vec::new() }),
    }
}

fn save(clip: &Path, h: &History) -> Result<()> {
    crate::config::write_atomic(&path_for(clip), serde_json::to_string_pretty(h)?.as_bytes())
}

/// Prima versiune cu lanțul stricat (numărul ei), dacă există.
pub fn first_broken(h: &History) -> Option<u32> {
    let mut prev = String::new();
    for (i, v) in h.versiuni.iter().enumerate() {
        if v.n != i as u32 + 1 || v.prev != prev || v.hash != hash_of(&v.prev, v.n, v.creat, &v.nota, &v.pasi) {
            return Some(v.n);
        }
        prev = v.hash.clone();
    }
    None
}

/// Adaugă un instantaneu; refuză dacă pașii sunt identici cu ai ultimei versiuni sau dacă lanțul e deja stricat.
pub fn snapshot(clip: &Path, pasi: &[String], nota: &str, now: u64) -> Result<u32> {
    let mut h = load(clip)?;
    if let Some(n) = first_broken(&h) {
        bail!("{}", tr!("istoricul este stricat la versiunea {}; nu adaug peste el", n));
    }
    if h.versiuni.last().is_some_and(|v| v.pasi == pasi) {
        bail!("{}", tr!("ghidul nu s-a schimbat față de ultima versiune"));
    }
    let prev = h.versiuni.last().map(|v| v.hash.clone()).unwrap_or_default();
    let n = h.versiuni.len() as u32 + 1;
    let hash = hash_of(&prev, n, now, nota, pasi);
    h.versiuni.push(Version { n, creat: now, nota: nota.to_string(), pasi: pasi.to_vec(), publicat: false, prev, hash });
    save(clip, &h)?;
    Ok(n)
}

/// Marchează versiunea `n` ca publicată (doar una odată).
pub fn publish(clip: &Path, n: u32) -> Result<()> {
    let mut h = load(clip)?;
    if !h.versiuni.iter().any(|v| v.n == n) {
        bail!("{}", tr!("versiunea {} nu există", n));
    }
    for v in &mut h.versiuni {
        v.publicat = v.n == n;
    }
    save(clip, &h)
}

/// Diferențe între două liste de pași, prin cel mai lung subșir comun: `=`, `-` (dispărut), `+` (apărut).
pub fn diff(a: &[String], b: &[String]) -> Vec<(char, String)> {
    let (n, m) = (a.len(), b.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if a[i] == b[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            out.push(('=', a[i].clone()));
            i += 1;
            j += 1;
        } else if i < n && (j == m || l[i + 1][j] >= l[i][j + 1]) {
            out.push(('-', a[i].clone()));
            i += 1;
        } else {
            out.push(('+', b[j].clone()));
            j += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn clip() -> (crate::PrivateDir, PathBuf) {
        let d = crate::PrivateDir::new("ver").unwrap();
        let p = d.path().join("c.mp4");
        (d, p)
    }

    #[test]
    fn snapshots_chain_and_identical_ones_are_refused() {
        let (_d, p) = clip();
        assert_eq!(snapshot(&p, &s(&["a", "b"]), "prima", 1).unwrap(), 1);
        assert_eq!(snapshot(&p, &s(&["a", "c"]), "", 2).unwrap(), 2);
        assert!(snapshot(&p, &s(&["a", "c"]), "", 3).is_err());
        let h = load(&p).unwrap();
        assert_eq!(h.versiuni[1].prev, h.versiuni[0].hash);
        assert_eq!(first_broken(&h), None);
    }

    #[test]
    fn rewriting_an_old_version_is_detected_with_its_number() {
        let (_d, p) = clip();
        snapshot(&p, &s(&["a"]), "", 1).unwrap();
        snapshot(&p, &s(&["a", "b"]), "", 2).unwrap();
        snapshot(&p, &s(&["a", "b", "c"]), "", 3).unwrap();
        let mut h = load(&p).unwrap();
        h.versiuni[1].pasi[1] = "x".into();
        assert_eq!(first_broken(&h), Some(2));
        std::fs::write(path_for(&p), serde_json::to_string(&h).unwrap()).unwrap();
        assert!(snapshot(&p, &s(&["z"]), "", 4).is_err());
        let mut h = load(&p).unwrap();
        h.versiuni.remove(0);
        assert_eq!(first_broken(&h), Some(2));
    }

    #[test]
    fn only_one_version_is_published_and_flag_is_outside_the_hash() {
        let (_d, p) = clip();
        snapshot(&p, &s(&["a"]), "", 1).unwrap();
        snapshot(&p, &s(&["b"]), "", 2).unwrap();
        publish(&p, 1).unwrap();
        publish(&p, 2).unwrap();
        let h = load(&p).unwrap();
        assert_eq!(h.versiuni.iter().filter(|v| v.publicat).count(), 1);
        assert!(h.versiuni[1].publicat && first_broken(&h).is_none());
        assert!(publish(&p, 9).is_err());
    }

    #[test]
    fn diff_marks_removed_and_added() {
        let d = diff(&s(&["a", "b", "c"]), &s(&["a", "x", "c", "d"]));
        let marks: String = d.iter().map(|(c, _)| *c).collect();
        assert_eq!(marks, "=-+=+");
    }
}
