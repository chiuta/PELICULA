// SPDX-License-Identifier: Apache-2.0
//! Scriitor AVI (RIFF) cu un singur flux video `MJPG`, scris după specificațiile publice RIFF/AVI și JPEG.
//!
//! Structura fișierului este fixă, ca antetul să poată fi corectat la final (sau după o cădere, cu [`repair`]):
//!
//! ```text
//! RIFF 'AVI '
//!   LIST 'hdrl'  ( avih , LIST 'strl' ( strh , strf ) )      — 212 octeți cu tot cu antetul RIFF
//!   LIST 'movi'  ( '00dc' cadru JPEG, aliniat la 2 octeți )*
//!   idx1         ( 16 octeți pe cadru; deplasările sunt relative la cuvântul 'movi' )
//! ```

use crate::Frame;
use anyhow::{bail, Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Limita implicită a fișierului: ~1,9 GiB, sub pragul clasic de 2 GiB al formatului AVI fără extensii OpenDML.
pub const DEFAULT_MAX_BYTES: u64 = 1900 * 1024 * 1024;

const OFF_RIFF_SIZE: u64 = 4;
const OFF_AVIH_MAX_BYTES_PER_SEC: u64 = 36;
const OFF_AVIH_TOTAL_FRAMES: u64 = 48;
const OFF_AVIH_SUGGESTED_BUF: u64 = 60;
const OFF_STRH_RATE: u64 = 132;
const OFF_STRH_LENGTH: u64 = 140;
const OFF_STRH_SUGGESTED_BUF: u64 = 144;
const OFF_MOVI_SIZE: u64 = 216;
/// Poziția cuvântului `movi`; deplasările din `idx1` se măsoară de aici.
const OFF_MOVI_FOURCC: u64 = 220;
/// Poziția primului cadru.
const OFF_FIRST_CHUNK: u64 = 224;
const AVIF_HASINDEX: u32 = 0x10;
const AVIIF_KEYFRAME: u32 = 0x10;
const FLUSH_EVERY: u32 = 15;

/// Eroare distinctă: fișierul a atins limita de mărime. Fișierul rămâne valid; apelantul îl poate
/// încheia cu `finish()` și poate deschide altul. Se recunoaște cu [`is_limit_error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AviLimitReached {
    pub max_bytes: u64,
}

impl fmt::Display for AviLimitReached {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "fișierul AVI a atins limita de {} MiB; continuați într-un fișier nou", self.max_bytes / (1024 * 1024))
    }
}

impl std::error::Error for AviLimitReached {}

/// `true` dacă eroarea provine din atingerea limitei de mărime a fișierului AVI.
pub fn is_limit_error(err: &anyhow::Error) -> bool {
    err.downcast_ref::<AviLimitReached>().is_some()
}

/// O intrare de index: deplasarea antetului de bucată față de cuvântul `movi` și lungimea datelor JPEG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct IndexEntry {
    offset: u32,
    size: u32,
}

pub struct AviMjpegWriter {
    out: BufWriter<File>,
    width: u32,
    height: u32,
    fps: u32,
    /// Poziția curentă de scriere (sfârșitul ultimei bucăți).
    pos: u64,
    index: Vec<IndexEntry>,
    last_jpeg: Vec<u8>,
    max_bytes: u64,
    since_flush: u32,
    finished: bool,
}

/// Antetul complet (212 octeți) plus antetul listei `movi` (12 octeți), cu contoarele pe zero.
fn build_header(width: u32, height: u32, fps: u32) -> Vec<u8> {
    fn d(v: &mut Vec<u8>, x: u32) {
        v.extend_from_slice(&x.to_le_bytes());
    }
    let mut h = Vec::with_capacity(OFF_FIRST_CHUNK as usize);
    h.extend_from_slice(b"RIFF");
    d(&mut h, 0);
    h.extend_from_slice(b"AVI ");
    h.extend_from_slice(b"LIST");
    d(&mut h, 4 + 64 + 12 + 64 + 48);
    h.extend_from_slice(b"hdrl");
    // avih — antetul principal
    h.extend_from_slice(b"avih");
    d(&mut h, 56);
    d(&mut h, 1_000_000 / fps); // microsecunde pe cadru
    d(&mut h, 0); // debit maxim (corectat la final)
    d(&mut h, 0); // granularitatea umpluturii
    d(&mut h, AVIF_HASINDEX);
    d(&mut h, 0); // total cadre (corectat la final)
    d(&mut h, 0); // cadre inițiale
    d(&mut h, 1); // fluxuri
    d(&mut h, 0); // tampon sugerat (corectat la final)
    d(&mut h, width);
    d(&mut h, height);
    for _ in 0..4 {
        d(&mut h, 0);
    }
    h.extend_from_slice(b"LIST");
    d(&mut h, 4 + 64 + 48);
    h.extend_from_slice(b"strl");
    // strh — antetul fluxului
    h.extend_from_slice(b"strh");
    d(&mut h, 56);
    h.extend_from_slice(b"vids");
    h.extend_from_slice(b"MJPG");
    d(&mut h, 0); // fanioane
    d(&mut h, 0); // prioritate + limbă
    d(&mut h, 0); // cadre inițiale
    d(&mut h, 1); // scală
    d(&mut h, fps); // rată: rată/scală = cadre pe secundă
    d(&mut h, 0); // start
    d(&mut h, 0); // lungime în cadre (corectată la final)
    d(&mut h, 0); // tampon sugerat (corectat la final)
    d(&mut h, u32::MAX); // calitate: implicită
    d(&mut h, 0); // mărimea eșantionului: variabilă
    for v in [0u16, 0, width.min(u16::MAX as u32) as u16, height.min(u16::MAX as u32) as u16] {
        h.extend_from_slice(&v.to_le_bytes());
    }
    // strf — BITMAPINFOHEADER
    h.extend_from_slice(b"strf");
    d(&mut h, 40);
    d(&mut h, 40);
    d(&mut h, width);
    d(&mut h, height);
    h.extend_from_slice(&1u16.to_le_bytes());
    h.extend_from_slice(&24u16.to_le_bytes());
    h.extend_from_slice(b"MJPG");
    d(&mut h, width.saturating_mul(height).saturating_mul(3));
    for _ in 0..4 {
        d(&mut h, 0);
    }
    h.extend_from_slice(b"LIST");
    d(&mut h, 4);
    h.extend_from_slice(b"movi");
    debug_assert_eq!(h.len() as u64, OFF_FIRST_CHUNK);
    h
}

/// Mărimea finală a fișierului dacă ar fi încheiat acum cu `frames` cadre și datele terminate la `pos`.
fn final_size(pos: u64, frames: u64) -> u64 {
    pos + 8 + 16 * frames
}

/// Codifică un cadru RGBA ca JPEG de bază (fără canalul alfa). `quality` este adus în intervalul 1..=100.
pub fn encode_jpeg(frame: &Frame, quality: u8) -> Result<Vec<u8>> {
    frame.check()?;
    let rgb: Vec<u8> = frame.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut buf = Vec::with_capacity(rgb.len() / 8 + 1024);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality.clamp(1, 100))
        .encode(&rgb, frame.width, frame.height, image::ExtendedColorType::Rgb8)
        .context(tr!("codificarea JPEG a cadrului a eșuat"))?;
    Ok(buf)
}

/// Scrie indexul `idx1` la `end_of_movi`, taie ce urmează și corectează contoarele din antet.
fn finalize(file: &mut File, end_of_movi: u64, index: &[IndexEntry]) -> Result<()> {
    let ctx = "nu s-a putut încheia fișierul AVI";
    let mut tail = Vec::with_capacity(8 + index.len() * 16);
    tail.extend_from_slice(b"idx1");
    tail.extend_from_slice(&((index.len() * 16) as u32).to_le_bytes());
    for e in index {
        tail.extend_from_slice(b"00dc");
        tail.extend_from_slice(&AVIIF_KEYFRAME.to_le_bytes());
        tail.extend_from_slice(&e.offset.to_le_bytes());
        tail.extend_from_slice(&e.size.to_le_bytes());
    }
    file.seek(SeekFrom::Start(end_of_movi)).context(ctx)?;
    file.write_all(&tail).context(ctx)?;
    let total = end_of_movi + tail.len() as u64;
    file.set_len(total).context(ctx)?;

    let mut rate = [0u8; 4];
    file.seek(SeekFrom::Start(OFF_STRH_RATE)).context(ctx)?;
    file.read_exact(&mut rate).context(ctx)?;
    let fps = u32::from_le_bytes(rate).max(1) as u64;
    let frames = index.len() as u32;
    let biggest = index.iter().map(|e| e.size).max().unwrap_or(0);
    let payload: u64 = index.iter().map(|e| e.size as u64).sum();
    let per_sec = if frames == 0 { 0 } else { (payload * fps / frames as u64).min(u32::MAX as u64) as u32 };
    let patches: [(u64, u32); 7] = [
        (OFF_RIFF_SIZE, (total - 8) as u32),
        (OFF_AVIH_MAX_BYTES_PER_SEC, per_sec),
        (OFF_AVIH_TOTAL_FRAMES, frames),
        (OFF_AVIH_SUGGESTED_BUF, biggest),
        (OFF_STRH_LENGTH, frames),
        (OFF_STRH_SUGGESTED_BUF, biggest),
        (OFF_MOVI_SIZE, (end_of_movi - OFF_MOVI_FOURCC) as u32),
    ];
    for (off, val) in patches {
        file.seek(SeekFrom::Start(off)).context(ctx)?;
        file.write_all(&val.to_le_bytes()).context(ctx)?;
    }
    file.sync_data().context(ctx)?;
    Ok(())
}

impl AviMjpegWriter {
    /// Creează fișierul și scrie antetul. `fps` trebuie să fie între 1 și 240.
    pub fn create(path: &Path, width: u32, height: u32, fps: u32) -> Result<Self> {
        if width == 0 || height == 0 || width > 65_535 || height > 65_535 {
            bail!("{}", tr!("dimensiuni video nevalide pentru JPEG: {}x{}", width, height));
        }
        if fps == 0 || fps > 240 {
            bail!("{}", tr!("număr de cadre pe secundă nevalid: {} (permis: 1–240)", fps));
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
            .with_context(|| tr!("nu s-a putut crea fișierul {}", path.display()).to_string())?;
        let mut out = BufWriter::with_capacity(256 * 1024, file);
        out.write_all(&build_header(width, height, fps)).context(tr!("nu s-a putut scrie antetul AVI"))?;
        out.flush().context(tr!("nu s-a putut scrie antetul AVI"))?;
        Ok(Self {
            out,
            width,
            height,
            fps,
            pos: OFF_FIRST_CHUNK,
            index: Vec::new(),
            last_jpeg: Vec::new(),
            max_bytes: DEFAULT_MAX_BYTES,
            since_flush: 0,
            finished: false,
        })
    }

    /// Schimbă limita de mărime a fișierului (cel mult ~4 GiB, cât permit câmpurile RIFF pe 32 de biți).
    pub fn set_max_bytes(&mut self, max_bytes: u64) {
        self.max_bytes = max_bytes.min(u32::MAX as u64 - 1024);
    }

    pub fn frames(&self) -> u32 {
        self.index.len() as u32
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }

    /// Mărimea pe care ar avea-o fișierul dacă ar fi încheiat acum.
    pub fn bytes_if_finished(&self) -> u64 {
        final_size(self.pos, self.index.len() as u64)
    }

    /// Codifică și adaugă un cadru. Dimensiunile trebuie să fie cele date la creare.
    pub fn write_frame(&mut self, frame: &Frame, quality: u8) -> Result<()> {
        if frame.width != self.width || frame.height != self.height {
            bail!("{}", tr!("cadrul are {}x{}, dar fișierul a fost creat pentru {}x{}", frame.width, frame.height, self.width, self.height));
        }
        let jpeg = encode_jpeg(frame, quality)?;
        self.write_jpeg(&jpeg)?;
        self.last_jpeg = jpeg;
        Ok(())
    }

    /// Adaugă încă o dată ultimul cadru scris (pentru a păstra durata reală când captura rămâne în urmă).
    pub fn repeat_last(&mut self) -> Result<()> {
        if self.last_jpeg.is_empty() {
            bail!("{}", tr!("nu există încă niciun cadru de repetat"));
        }
        let jpeg = std::mem::take(&mut self.last_jpeg);
        let r = self.write_jpeg(&jpeg);
        self.last_jpeg = jpeg;
        r
    }

    /// Adaugă un cadru deja codificat JPEG (trebuie să înceapă cu marcajul SOI, `FF D8`).
    pub fn write_jpeg(&mut self, jpeg: &[u8]) -> Result<()> {
        if self.finished {
            bail!("{}", tr!("fișierul AVI a fost deja încheiat"));
        }
        if jpeg.len() < 4 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
            bail!("{}", tr!("datele cadrului nu sunt un JPEG valid (lipsește marcajul SOI)"));
        }
        let padded = jpeg.len() as u64 + (jpeg.len() as u64 & 1);
        if final_size(self.pos + 8 + padded, self.index.len() as u64 + 1) > self.max_bytes {
            return Err(anyhow::Error::new(AviLimitReached { max_bytes: self.max_bytes }));
        }
        let ctx = "scrierea cadrului în fișierul AVI a eșuat";
        self.out.write_all(b"00dc").context(ctx)?;
        self.out.write_all(&(jpeg.len() as u32).to_le_bytes()).context(ctx)?;
        self.out.write_all(jpeg).context(ctx)?;
        if jpeg.len() & 1 == 1 {
            self.out.write_all(&[0]).context(ctx)?;
        }
        self.index.push(IndexEntry { offset: (self.pos - OFF_MOVI_FOURCC) as u32, size: jpeg.len() as u32 });
        self.pos += 8 + padded;
        self.since_flush += 1;
        if self.since_flush >= FLUSH_EVERY {
            self.out.flush().context(ctx)?;
            self.since_flush = 0;
        }
        Ok(())
    }

    /// Scrie indexul și corectează antetul. Poate fi apelată o singură dată; fără ea fișierul are nevoie de [`repair`].
    pub fn finish(&mut self) -> Result<()> {
        if self.finished {
            return Ok(());
        }
        self.out.flush().context(tr!("nu s-au putut scrie ultimele cadre în fișierul AVI"))?;
        finalize(self.out.get_mut(), self.pos, &self.index)?;
        self.finished = true;
        Ok(())
    }
}

/// Repară un fișier scris de [`AviMjpegWriter`] și rămas neîncheiat (cădere, întrerupere de curent):
/// parcurge bucățile `00dc` întregi, taie restul, rescrie indexul și corectează antetul.
/// Întoarce numărul de cadre păstrate. Pe un fișier deja încheiat nu schimbă conținutul.
pub fn repair(path: &Path) -> Result<u32> {
    let mut file = OpenOptions::new().read(true).write(true).open(path).with_context(|| tr!("nu s-a putut deschide {}", path.display()).to_string())?;
    let len = file.metadata().context(tr!("nu s-a putut citi mărimea fișierului"))?.len();
    let mut head = vec![0u8; OFF_FIRST_CHUNK as usize];
    let recognised = len >= OFF_FIRST_CHUNK
        && file.read_exact(&mut head).is_ok()
        && &head[0..4] == b"RIFF"
        && &head[8..12] == b"AVI "
        && &head[112..116] == b"MJPG"
        && &head[212..216] == b"LIST"
        && &head[220..224] == b"movi";
    if !recognised {
        bail!("{}", tr!("{} nu este un fișier AVI-MJPEG scris de PELICULA; nu poate fi reparat", path.display()));
    }
    let mut index = Vec::new();
    let mut pos = OFF_FIRST_CHUNK;
    let mut hdr = [0u8; 10];
    while pos + 10 <= len {
        file.seek(SeekFrom::Start(pos)).context(tr!("citirea fișierului AVI a eșuat"))?;
        file.read_exact(&mut hdr).context(tr!("citirea fișierului AVI a eșuat"))?;
        let size = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as u64;
        let padded = size + (size & 1);
        // o bucată este păstrată numai dacă e întreagă și începe cu marcajul JPEG SOI
        if &hdr[0..4] != b"00dc" || size < 4 || hdr[8] != 0xFF || hdr[9] != 0xD8 || pos + 8 + padded > len {
            break;
        }
        index.push(IndexEntry { offset: (pos - OFF_MOVI_FOURCC) as u32, size: size as u32 });
        pos += 8 + padded;
    }
    finalize(&mut file, pos, &index)?;
    Ok(index.len() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn le32(b: &[u8], off: usize) -> u32 {
        u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
    }

    fn test_frame(w: u32, h: u32, seed: u8) -> Frame {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                rgba.extend_from_slice(&[(x * 7) as u8 ^ seed, (y * 5) as u8, seed.wrapping_mul(31), 255]);
            }
        }
        Frame { width: w, height: h, rgba }
    }

    /// Analizor independent de scriitor: parcurge structura RIFF și verifică toate invariantele.
    /// Întoarce (numărul de cadre, fps).
    fn parse_and_check(bytes: &[u8], width: u32, height: u32) -> (u32, u32) {
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(le32(bytes, 4) as usize, bytes.len() - 8, "mărimea RIFF");
        assert_eq!(&bytes[8..12], b"AVI ");
        let mut pos = 12;
        let (mut avih, mut strh, mut strf, mut movi, mut idx1) = (None, None, None, None, None);
        while pos + 8 <= bytes.len() {
            let id = &bytes[pos..pos + 4];
            let size = le32(bytes, pos + 4) as usize;
            assert!(pos + 8 + size <= bytes.len(), "bucata {:?} depășește fișierul", std::str::from_utf8(id));
            match id {
                b"LIST" if &bytes[pos + 8..pos + 12] == b"hdrl" => {
                    let end = pos + 8 + size;
                    let mut p = pos + 12;
                    while p + 8 <= end {
                        let (cid, csz) = (&bytes[p..p + 4], le32(bytes, p + 4) as usize);
                        if cid == b"LIST" {
                            assert_eq!(&bytes[p + 8..p + 12], b"strl");
                            assert!(p + 8 + csz <= end);
                            p += 12; // intră în listă
                            continue;
                        }
                        match cid {
                            b"avih" => avih = Some(p + 8),
                            b"strh" => strh = Some(p + 8),
                            b"strf" => strf = Some(p + 8),
                            other => panic!("bucată neașteptată în hdrl: {other:?}"),
                        }
                        p += 8 + csz + (csz & 1);
                    }
                    assert_eq!(p, end, "lista hdrl nu se închide exact");
                }
                b"LIST" if &bytes[pos + 8..pos + 12] == b"movi" => movi = Some((pos + 8, size)),
                b"idx1" => idx1 = Some((pos + 8, size)),
                other => panic!("bucată neașteptată la nivelul de sus: {other:?}"),
            }
            pos += 8 + size + (size & 1);
        }
        assert_eq!(pos, bytes.len(), "fișierul nu se termină la o graniță de bucată");
        let (avih, strh, strf) = (avih.unwrap(), strh.unwrap(), strf.unwrap());
        let (movi, movi_size) = movi.unwrap();
        let (idx, idx_size) = idx1.unwrap();

        // bucățile din movi
        let mut chunks = Vec::new();
        let mut p = movi + 4;
        while p < movi + movi_size {
            assert_eq!(&bytes[p..p + 4], b"00dc");
            let sz = le32(bytes, p + 4) as usize;
            assert_eq!(&bytes[p + 8..p + 10], [0xFF, 0xD8], "SOI");
            assert_eq!(&bytes[p + 8 + sz - 2..p + 8 + sz], [0xFF, 0xD9], "EOI");
            chunks.push((p, sz));
            p += 8 + sz + (sz & 1);
        }
        assert_eq!(p, movi + movi_size, "lista movi nu se închide exact");
        let frames = chunks.len() as u32;

        // indexul
        assert_eq!(idx_size, chunks.len() * 16);
        for (i, (cpos, csz)) in chunks.iter().enumerate() {
            let e = idx + i * 16;
            assert_eq!(&bytes[e..e + 4], b"00dc");
            assert_eq!(le32(bytes, e + 4), AVIIF_KEYFRAME);
            let off = movi + le32(bytes, e + 8) as usize; // relativ la cuvântul 'movi'
            assert_eq!(off, *cpos);
            assert_eq!(le32(bytes, e + 12) as usize, *csz);
            assert_eq!(&bytes[off + 8..off + 10], [0xFF, 0xD8], "intrarea {i} din idx1 nu duce la un SOI");
        }

        // antetele
        assert_eq!(le32(bytes, avih + 12) & AVIF_HASINDEX, AVIF_HASINDEX);
        assert_eq!(le32(bytes, avih + 16), frames);
        assert_eq!(le32(bytes, avih + 24), 1);
        assert_eq!((le32(bytes, avih + 32), le32(bytes, avih + 36)), (width, height));
        assert_eq!(&bytes[strh..strh + 8], b"vidsMJPG");
        assert_eq!(le32(bytes, strh + 20), 1);
        let fps = le32(bytes, strh + 24);
        assert_eq!(le32(bytes, avih), 1_000_000 / fps);
        assert_eq!(le32(bytes, strh + 32), frames);
        assert_eq!(le32(bytes, strf), 40);
        assert_eq!((le32(bytes, strf + 4), le32(bytes, strf + 8)), (width, height));
        assert_eq!(&bytes[strf + 16..strf + 20], b"MJPG");
        let biggest = chunks.iter().map(|c| c.1).max().unwrap_or(0) as u32;
        assert_eq!(le32(bytes, strh + 36), biggest);

        // fiecare cadru se decodifică și are dimensiunile corecte
        for (cpos, csz) in &chunks {
            let img = image::load_from_memory_with_format(&bytes[cpos + 8..cpos + 8 + csz], image::ImageFormat::Jpeg).unwrap();
            assert_eq!((img.width(), img.height()), (width, height));
        }
        (frames, fps)
    }

    #[test]
    fn deplasarile_din_antet_sunt_cele_declarate() {
        let h = build_header(320, 200, 25);
        assert_eq!(h.len() as u64, OFF_FIRST_CHUNK);
        assert_eq!(&h[24..28], b"avih");
        assert_eq!(&h[100..104], b"strh");
        assert_eq!(le32(&h, OFF_STRH_RATE as usize), 25);
        assert_eq!(&h[164..168], b"strf");
        assert_eq!(&h[OFF_MOVI_FOURCC as usize..OFF_FIRST_CHUNK as usize], b"movi");
    }

    #[test]
    fn structura_avi_este_consistenta() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.avi");
        let mut w = AviMjpegWriter::create(&path, 65, 33, 12).unwrap();
        for i in 0..20u8 {
            w.write_frame(&test_frame(65, 33, i), 40 + i).unwrap();
        }
        w.repeat_last().unwrap();
        assert_eq!(w.frames(), 21);
        let predicted = w.bytes_if_finished();
        w.finish().unwrap();
        w.finish().unwrap();
        assert!(w.write_frame(&test_frame(65, 33, 0), 80).is_err());
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.len() as u64, predicted);
        assert_eq!(parse_and_check(&bytes, 65, 33), (21, 12));
    }

    #[test]
    fn fisier_fara_cadre_ramane_valid() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gol.avi");
        let mut w = AviMjpegWriter::create(&path, 16, 16, 30).unwrap();
        assert!(w.repeat_last().is_err());
        w.finish().unwrap();
        assert_eq!(parse_and_check(&std::fs::read(&path).unwrap(), 16, 16), (0, 30));
    }

    #[test]
    fn argumente_nevalide_sunt_refuzate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.avi");
        assert!(AviMjpegWriter::create(&path, 0, 10, 10).is_err());
        assert!(AviMjpegWriter::create(&path, 10, 10, 0).is_err());
        assert!(AviMjpegWriter::create(&path, 70_000, 10, 10).is_err());
        let mut w = AviMjpegWriter::create(&path, 10, 10, 10).unwrap();
        assert!(w.write_frame(&test_frame(11, 10, 0), 80).is_err());
        assert!(w.write_jpeg(b"nu e jpeg").is_err());
        assert!(w.write_frame(&Frame { width: 10, height: 10, rgba: vec![0; 5] }, 80).is_err());
        assert_eq!(w.frames(), 0);
    }

    #[test]
    fn repararea_unui_fisier_neincheiat() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cazut.avi");
        let reference = dir.path().join("ref.avi");
        for p in [&path, &reference] {
            let mut w = AviMjpegWriter::create(p, 48, 32, 10).unwrap();
            for i in 0..7u8 {
                w.write_frame(&test_frame(48, 32, i), 70).unwrap();
            }
            if p == &reference {
                w.finish().unwrap();
            } else {
                // simulăm căderea: datele ajung pe disc, dar indexul și antetul nu
                w.out.flush().unwrap();
                std::mem::forget(w);
            }
        }
        let good = std::fs::read(&reference).unwrap();
        // 1) neîncheiat, dar cu toate cadrele întregi
        assert_eq!(le32(&std::fs::read(&path).unwrap(), 48), 0);
        assert_eq!(repair(&path).unwrap(), 7);
        assert_eq!(std::fs::read(&path).unwrap(), good, "fișierul reparat trebuie să fie identic cu unul încheiat normal");
        // 2) repararea unui fișier bun nu schimbă nimic
        assert_eq!(repair(&path).unwrap(), 7);
        assert_eq!(std::fs::read(&path).unwrap(), good);
        // 3) ultimul cadru tăiat la jumătate: se păstrează 6
        let movi_end = OFF_MOVI_FOURCC as usize + le32(&good, OFF_MOVI_SIZE as usize) as usize;
        std::fs::write(&path, &good[..movi_end - 9]).unwrap();
        assert_eq!(repair(&path).unwrap(), 6);
        assert_eq!(parse_and_check(&std::fs::read(&path).unwrap(), 48, 32), (6, 10));
        // 4) doar antetul
        std::fs::write(&path, &good[..OFF_FIRST_CHUNK as usize + 3]).unwrap();
        assert_eq!(repair(&path).unwrap(), 0);
        assert_eq!(parse_and_check(&std::fs::read(&path).unwrap(), 48, 32), (0, 10));
        // 5) alt fel de fișier este refuzat și lăsat neatins
        std::fs::write(&path, b"RIFF....WAVEfmt ").unwrap();
        assert!(repair(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"RIFF....WAVEfmt ");
    }

    #[test]
    fn limita_de_marime_da_o_eroare_distincta() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plin.avi");
        let mut w = AviMjpegWriter::create(&path, 64, 64, 10).unwrap();
        w.set_max_bytes(20_000);
        let mut written = 0;
        let err = loop {
            match w.write_frame(&test_frame(64, 64, written as u8), 90) {
                Ok(()) => written += 1,
                Err(e) => break e,
            }
            assert!(written < 1000, "limita nu a fost aplicată");
        };
        assert!(is_limit_error(&err), "eroare neașteptată: {err:#}");
        assert!(err.to_string().contains("limita"));
        assert!(!is_limit_error(&anyhow::anyhow!("altceva")));
        assert!(written >= 1);
        assert_eq!(w.frames(), written);
        // și repetarea e refuzată la fel, iar fișierul încheiat respectă limita și e valid
        assert!(is_limit_error(&w.repeat_last().unwrap_err()));
        w.finish().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() <= 20_000);
        assert_eq!(parse_and_check(&bytes, 64, 64), (written, 10));
        const { assert!(DEFAULT_MAX_BYTES < 2 * 1024 * 1024 * 1024) };
    }
}
