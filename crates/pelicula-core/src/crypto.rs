// SPDX-License-Identifier: Apache-2.0
//! Criptarea fișierelor „în repaus” cu parolă.
//!
//! Format: `PELICULA1` | sare (16) | prefix nonce (19) | blocuri.
//! Cheie: Argon2id(parolă, sare) → 32 de octeți.
//! Cifru: XChaCha20-Poly1305 în construcția STREAM (blocuri de 64 KiB,
//! contor big-endian pe 32 de biți și marcaj de „ultim bloc”), astfel încât
//! trunchierea, reordonarea sau modificarea oricărui bloc este detectată.

use crate::tr;
use anyhow::{anyhow, bail, Result};
use chacha20poly1305::aead::stream::{DecryptorBE32, EncryptorBE32};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

const MAGIC: &[u8; 9] = b"PELICULA1";
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<[u8; 32]> {
    let mut key = [0u8; 32];
    argon2::Argon2::default().hash_password_into(passphrase.as_bytes(), salt, &mut key).map_err(|e| anyhow!("{}", tr!("derivarea cheii a eșuat: {}", e)))?;
    Ok(key)
}

/// Citește până umple tamponul sau până la sfârșit; întoarce câți octeți a citit.
fn read_full(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

pub fn is_encrypted(path: &Path) -> bool {
    let mut head = [0u8; 9];
    File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok() && &head == MAGIC
}

pub fn encrypt_file(src: &Path, dst: &Path, passphrase: &str) -> Result<()> {
    if passphrase.is_empty() {
        bail!("{}", tr!("parola nu poate fi goală"));
    }
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 19];
    getrandom::getrandom(&mut salt).map_err(|e| anyhow!("{e}"))?;
    getrandom::getrandom(&mut nonce).map_err(|e| anyhow!("{e}"))?;
    let key = derive_key(passphrase, &salt)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    let mut enc = EncryptorBE32::from_aead(cipher, (&nonce).into());

    let mut input = BufReader::new(File::open(src)?);
    // Se scrie într-un fișier temporar: o criptare întreruptă nu lasă un `.pelicula` trunchiat.
    let tmp = dst.with_extension(format!("part{}", crate::random_hex(4)));
    let result = (|| -> Result<()> {
        let mut out = BufWriter::new(File::create(&tmp)?);
        out.write_all(MAGIC)?;
        out.write_all(&salt)?;
        out.write_all(&nonce)?;
        let mut cur = vec![0u8; CHUNK];
        let mut next = vec![0u8; CHUNK];
        let mut cur_len = read_full(&mut input, &mut cur)?;
        loop {
            let next_len = read_full(&mut input, &mut next)?;
            if next_len == 0 {
                let ct = enc.encrypt_last(&cur[..cur_len]).map_err(|_| anyhow!("{}", tr!("criptarea a eșuat")))?;
                out.write_all(&ct)?;
                break;
            }
            let ct = enc.encrypt_next(&cur[..cur_len]).map_err(|_| anyhow!("{}", tr!("criptarea a eșuat")))?;
            out.write_all(&ct)?;
            std::mem::swap(&mut cur, &mut next);
            cur_len = next_len;
        }
        out.flush()?;
        out.get_ref().sync_all()?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            std::fs::rename(&tmp, dst)?;
            Ok(())
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

pub fn decrypt_file(src: &Path, dst: &Path, passphrase: &str) -> Result<()> {
    let mut input = BufReader::new(File::open(src)?);
    let mut magic = [0u8; 9];
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 19];
    input.read_exact(&mut magic).map_err(|_| anyhow!("{}", tr!("fișierul nu este criptat cu PELICULA")))?;
    if &magic != MAGIC {
        bail!("{}", tr!("fișierul nu este criptat cu PELICULA"));
    }
    let damaged = |_| anyhow!("{}", tr!("fișierul criptat este deteriorat sau trunchiat"));
    input.read_exact(&mut salt).map_err(damaged)?;
    input.read_exact(&mut nonce).map_err(damaged)?;
    let key = derive_key(passphrase, &salt)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    let mut dec = DecryptorBE32::from_aead(cipher, (&nonce).into());

    let tmp = dst.with_extension(format!("part{}", crate::random_hex(4)));
    let result = (|| -> Result<()> {
        let mut out = BufWriter::new(File::create(&tmp)?);
        let mut cur = vec![0u8; CHUNK + TAG];
        let mut next = vec![0u8; CHUNK + TAG];
        let mut cur_len = read_full(&mut input, &mut cur)?;
        loop {
            let next_len = read_full(&mut input, &mut next)?;
            let wrong = || anyhow!("{}", tr!("parolă greșită sau fișier deteriorat"));
            if next_len == 0 {
                let pt = dec.decrypt_last(&cur[..cur_len]).map_err(|_| wrong())?;
                out.write_all(&pt)?;
                break;
            }
            let pt = dec.decrypt_next(&cur[..cur_len]).map_err(|_| wrong())?;
            out.write_all(&pt)?;
            std::mem::swap(&mut cur, &mut next);
            cur_len = next_len;
        }
        out.flush()?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            std::fs::rename(&tmp, dst)?;
            Ok(())
        }
        Err(e) => {
            // Nu se lasă niciodată pe disc text clar neautentificat.
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(len: usize) {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, c) = (dir.path().join("a"), dir.path().join("b"), dir.path().join("c"));
        let data: Vec<u8> = (0..len).map(|i| (i * 31 % 251) as u8).collect();
        std::fs::write(&a, &data).unwrap();
        encrypt_file(&a, &b, "parolă lungă").unwrap();
        assert!(is_encrypted(&b) && !is_encrypted(&a));
        decrypt_file(&b, &c, "parolă lungă").unwrap();
        assert_eq!(std::fs::read(&c).unwrap(), data, "len {len}");
    }

    #[test]
    fn roundtrips_at_chunk_boundaries() {
        for len in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK, 2 * CHUNK + 7] {
            roundtrip(len);
        }
    }

    #[test]
    fn rejects_wrong_password_tampering_and_truncation() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b, c) = (dir.path().join("a"), dir.path().join("b"), dir.path().join("c"));
        std::fs::write(&a, vec![7u8; 3 * CHUNK]).unwrap();
        encrypt_file(&a, &b, "corect").unwrap();
        assert!(decrypt_file(&b, &c, "greșit").is_err());
        assert!(!c.exists());

        let mut bytes = std::fs::read(&b).unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 1;
        std::fs::write(&b, &bytes).unwrap();
        assert!(decrypt_file(&b, &c, "corect").is_err());
        bytes[mid] ^= 1;

        // Trunchiere exact la granița unui bloc: trebuie detectată.
        let header = 9 + 16 + 19;
        std::fs::write(&b, &bytes[..header + 2 * (CHUNK + TAG)]).unwrap();
        assert!(decrypt_file(&b, &c, "corect").is_err());
        assert!(!c.exists());
        assert!(encrypt_file(&a, &b, "").is_err());
    }
}
