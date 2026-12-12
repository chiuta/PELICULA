// SPDX-License-Identifier: Apache-2.0
//! Seiful redactării reversibile: bucățile de imagine acoperite de `record-safe --seif` se păstrează într-un fișier
//! criptat (XChaCha20-Poly1305 în construcția STREAM, cheie Argon2id din parolă, același format ca `encrypt`). Cine are
//! parola poate readuce imaginea originală în zonele acoperite cu `restore-safe`; fără ea, seiful nu spune nimic.
//!
//! Limite, spuse deschis: seiful ESTE o a doua copie a datelor sensibile, protejată doar de parolă. Imaginea restaurată
//! trece printr-o a doua codificare cu pierderi, deci nu e identică bit cu bit cu originalul. Cadrele acoperite integral
//! (când analiza OCR nu ține pasul) se păstrează întregi în seif.

use crate::tr;
use anyhow::{anyhow, bail, Result};
use chacha20poly1305::aead::stream::{DecryptorBE32, EncryptorBE32};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 9] = b"PELICULA1";
const CHUNK: usize = 64 * 1024;
const TAG: usize = 16;
const HEAD: &[u8; 4] = b"PVL1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crop {
    pub frame: u64,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// rgb24, `w * h * 3` octeți.
    pub rgb: Vec<u8>,
}

pub fn path_for(clip: &Path) -> PathBuf {
    clip.with_extension("seif")
}

fn key_for(pass: &str, salt: &[u8]) -> Result<[u8; 32]> {
    if pass.is_empty() {
        bail!("{}", tr!("parola nu poate fi goală"));
    }
    let mut key = [0u8; 32];
    argon2::Argon2::default().hash_password_into(pass.as_bytes(), salt, &mut key).map_err(|e| anyhow!("{}", tr!("derivarea cheii a eșuat: {}", e)))?;
    Ok(key)
}

pub struct Writer {
    out: BufWriter<File>,
    tmp: PathBuf,
    dst: PathBuf,
    enc: Option<EncryptorBE32<XChaCha20Poly1305>>,
    buf: Vec<u8>,
    pub bytes: u64,
}

impl Writer {
    pub fn create(dst: &Path, pass: &str, w: u32, h: u32, fps: u32) -> Result<Writer> {
        let mut salt = [0u8; 16];
        let mut nonce = [0u8; 19];
        getrandom::getrandom(&mut salt).map_err(|e| anyhow!("{e}"))?;
        getrandom::getrandom(&mut nonce).map_err(|e| anyhow!("{e}"))?;
        let key = key_for(pass, &salt)?;
        let tmp = dst.with_extension(format!("part{}", crate::random_hex(4)));
        let f = File::create(&tmp)?;
        crate::config::restrict(&tmp);
        let mut out = BufWriter::new(f);
        out.write_all(MAGIC)?;
        out.write_all(&salt)?;
        out.write_all(&nonce)?;
        let mut wr = Writer {
            out,
            tmp,
            dst: dst.to_path_buf(),
            enc: Some(EncryptorBE32::from_aead(XChaCha20Poly1305::new((&key).into()), (&nonce).into())),
            buf: Vec::new(),
            bytes: 0,
        };
        wr.put(HEAD)?;
        wr.put(&w.to_le_bytes())?;
        wr.put(&h.to_le_bytes())?;
        wr.put(&fps.to_le_bytes())?;
        Ok(wr)
    }

    fn put(&mut self, d: &[u8]) -> Result<()> {
        self.buf.extend_from_slice(d);
        self.bytes += d.len() as u64;
        while self.buf.len() > CHUNK {
            let rest = self.buf.split_off(CHUNK);
            let ct = self
                .enc
                .as_mut()
                .ok_or_else(|| anyhow!("seif închis"))?
                .encrypt_next(self.buf.as_slice())
                .map_err(|_| anyhow!("{}", tr!("criptarea a eșuat")))?;
            self.out.write_all(&ct)?;
            self.buf = rest;
        }
        Ok(())
    }

    pub fn add(&mut self, c: &Crop) -> Result<()> {
        if c.w <= 0 || c.h <= 0 || c.rgb.len() != (c.w as usize) * (c.h as usize) * 3 {
            bail!("{}", tr!("zonă de seif invalidă"));
        }
        self.put(&c.frame.to_le_bytes())?;
        for v in [c.x, c.y, c.w, c.h] {
            self.put(&v.to_le_bytes())?;
        }
        self.put(&c.rgb)
    }

    /// Încheie seiful (ultimul bloc) și îl pune la locul lui.
    pub fn finish(mut self) -> Result<PathBuf> {
        let last =
            self.enc.take().ok_or_else(|| anyhow!("seif închis"))?.encrypt_last(self.buf.as_slice()).map_err(|_| anyhow!("{}", tr!("criptarea a eșuat")))?;
        self.out.write_all(&last)?;
        self.out.flush()?;
        self.out.get_ref().sync_all()?;
        std::fs::rename(&self.tmp, &self.dst)?;
        Ok(self.dst.clone())
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        // un seif neîncheiat nu rămâne pe disc
        if self.enc.is_some() {
            let _ = std::fs::remove_file(&self.tmp);
        }
    }
}

pub struct Reader {
    input: BufReader<File>,
    dec: Option<DecryptorBE32<XChaCha20Poly1305>>,
    cur: Vec<u8>,
    cur_len: usize,
    plain: Vec<u8>,
    pos: usize,
    done: bool,
    pub w: u32,
    pub h: u32,
    pub fps: u32,
}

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

impl Reader {
    pub fn open(path: &Path, pass: &str) -> Result<Reader> {
        let mut input = BufReader::new(File::open(path)?);
        let (mut magic, mut salt, mut nonce) = ([0u8; 9], [0u8; 16], [0u8; 19]);
        let bad = |_| anyhow!("{}", tr!("seiful este deteriorat sau trunchiat"));
        input.read_exact(&mut magic).map_err(bad)?;
        if &magic != MAGIC {
            bail!("{}", tr!("fișierul nu este un seif PELICULA"));
        }
        input.read_exact(&mut salt).map_err(bad)?;
        input.read_exact(&mut nonce).map_err(bad)?;
        let key = key_for(pass, &salt)?;
        let dec = DecryptorBE32::from_aead(XChaCha20Poly1305::new((&key).into()), (&nonce).into());
        let mut cur = vec![0u8; CHUNK + TAG];
        let cur_len = read_full(&mut input, &mut cur)?;
        let mut r = Reader { input, dec: Some(dec), cur, cur_len, plain: Vec::new(), pos: 0, done: false, w: 0, h: 0, fps: 0 };
        let mut head = [0u8; 16];
        r.read_exact(&mut head).map_err(|_| anyhow!("{}", tr!("parolă greșită sau seif deteriorat")))?;
        if &head[..4] != HEAD {
            bail!("{}", tr!("parolă greșită sau seif deteriorat"));
        }
        let u = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap());
        (r.w, r.h, r.fps) = (u(4), u(8), u(12));
        if r.w == 0 || r.h == 0 || r.w > 16384 || r.h > 16384 || r.fps == 0 || r.fps > 1000 {
            bail!("{}", tr!("seiful este deteriorat sau trunchiat"));
        }
        Ok(r)
    }

    fn fill(&mut self) -> std::io::Result<bool> {
        if self.done {
            return Ok(false);
        }
        let wrong = || std::io::Error::new(std::io::ErrorKind::InvalidData, "parolă greșită sau seif deteriorat");
        let mut next = vec![0u8; CHUNK + TAG];
        let next_len = read_full(&mut self.input, &mut next)?;
        let dec = self.dec.take().ok_or_else(wrong)?;
        if next_len == 0 {
            self.plain = dec.decrypt_last(&self.cur[..self.cur_len]).map_err(|_| wrong())?;
            self.done = true;
        } else {
            let mut dec = dec;
            self.plain = dec.decrypt_next(&self.cur[..self.cur_len]).map_err(|_| wrong())?;
            self.dec = Some(dec);
            self.cur = next;
            self.cur_len = next_len;
        }
        self.pos = 0;
        Ok(true)
    }

    /// Următoarea zonă, sau `None` la sfârșit.
    pub fn next_crop(&mut self) -> Result<Option<Crop>> {
        let mut first = [0u8; 8];
        let n = {
            let mut got = 0;
            while got < 8 {
                let k = self.read(&mut first[got..])?;
                if k == 0 {
                    break;
                }
                got += k;
            }
            got
        };
        if n == 0 {
            return Ok(None);
        }
        if n < 8 {
            bail!("{}", tr!("seiful este deteriorat sau trunchiat"));
        }
        let mut hd = [0u8; 16];
        self.read_exact(&mut hd)?;
        let g = |i: usize| i32::from_le_bytes(hd[i..i + 4].try_into().unwrap());
        let (x, y, w, h) = (g(0), g(4), g(8), g(12));
        if w <= 0 || h <= 0 || w > 16384 || h > 16384 {
            bail!("{}", tr!("seiful este deteriorat sau trunchiat"));
        }
        let mut rgb = vec![0u8; (w as usize) * (h as usize) * 3];
        self.read_exact(&mut rgb)?;
        Ok(Some(Crop { frame: u64::from_le_bytes(first), x, y, w, h, rgb }))
    }
}

impl Read for Reader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        while self.pos >= self.plain.len() {
            if !self.fill()? {
                return Ok(0);
            }
        }
        let n = out.len().min(self.plain.len() - self.pos);
        out[..n].copy_from_slice(&self.plain[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Pune zona înapoi într-un cadru rgb24 (decupată la marginile cadrului).
pub fn paste(frame: &mut [u8], fw: usize, fh: usize, c: &Crop) {
    for row in 0..c.h as i64 {
        let y = c.y as i64 + row;
        if y < 0 || y >= fh as i64 {
            continue;
        }
        let (x0, x1) = ((c.x as i64).max(0), (c.x as i64 + c.w as i64).min(fw as i64));
        if x0 >= x1 {
            continue;
        }
        let src = (row as usize * c.w as usize + (x0 - c.x as i64) as usize) * 3;
        let n = (x1 - x0) as usize * 3;
        let dst = (y as usize * fw + x0 as usize) * 3;
        frame[dst..dst + n].copy_from_slice(&c.rgb[src..src + n]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crop(frame: u64, n: usize) -> Crop {
        Crop { frame, x: 3, y: 4, w: 5, h: 2, rgb: (0..30).map(|i| (i * 7 + n) as u8).collect() }
    }

    #[test]
    fn roundtrip_across_many_chunks_and_wrong_password_fails() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("c.seif");
        let mut w = Writer::create(&p, "parola mea", 64, 48, 5).unwrap();
        let big = Crop { frame: 1, x: 0, y: 0, w: 200, h: 100, rgb: (0..60000).map(|i| (i % 251) as u8).collect() };
        w.add(&crop(0, 1)).unwrap();
        w.add(&big).unwrap();
        w.add(&big).unwrap();
        w.add(&crop(9, 2)).unwrap();
        w.finish().unwrap();
        let raw = std::fs::read(&p).unwrap();
        assert!(!raw.windows(8).any(|x| x == &big.rgb[100..108]), "textul clar nu apare în fișier");
        let mut r = Reader::open(&p, "parola mea").unwrap();
        assert_eq!((r.w, r.h, r.fps), (64, 48, 5));
        assert_eq!(r.next_crop().unwrap().unwrap(), crop(0, 1));
        assert_eq!(r.next_crop().unwrap().unwrap(), big);
        assert_eq!(r.next_crop().unwrap().unwrap(), big);
        assert_eq!(r.next_crop().unwrap().unwrap(), crop(9, 2));
        assert!(r.next_crop().unwrap().is_none());
        assert!(Reader::open(&p, "alta").is_err());
    }

    #[test]
    fn truncation_is_detected() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("c.seif");
        let mut w = Writer::create(&p, "p", 8, 8, 1).unwrap();
        for i in 0..40 {
            w.add(&Crop { frame: i, x: 0, y: 0, w: 100, h: 100, rgb: vec![i as u8; 30000] }).unwrap();
        }
        w.finish().unwrap();
        let mut raw = std::fs::read(&p).unwrap();
        raw.truncate(raw.len() - 70000);
        std::fs::write(&p, &raw).unwrap();
        let mut r = Reader::open(&p, "p").unwrap();
        let mut failed = false;
        loop {
            match r.next_crop() {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => {
                    failed = true;
                    break;
                }
            }
        }
        assert!(failed);
    }

    #[test]
    fn paste_clips_to_frame() {
        let mut f = vec![0u8; 10 * 10 * 3];
        paste(&mut f, 10, 10, &Crop { frame: 0, x: 8, y: 9, w: 5, h: 3, rgb: vec![9; 45] });
        assert_eq!(f.iter().filter(|b| **b == 9).count(), 2 * 3);
    }
}
