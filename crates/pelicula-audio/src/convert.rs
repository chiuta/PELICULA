// SPDX-License-Identifier: Apache-2.0
//! Conversii pure între formatul amestecului dispozitivului și fluxul s16le: tip de eșantion, canale, frecvență.

use crate::PcmFormat;

/// Eșantion care poate fi adus la 16 biți cu semn.
pub trait ToI16: Copy {
    fn to_i16(self) -> i16;
}

impl ToI16 for i16 {
    fn to_i16(self) -> i16 {
        self
    }
}

impl ToI16 for f32 {
    /// [-1, 1] → [-32767, 32767], cu saturare; NaN devine 0.
    fn to_i16(self) -> i16 {
        if self.is_nan() {
            return 0;
        }
        (self.clamp(-1.0, 1.0) * 32_767.0).round() as i16
    }
}

impl ToI16 for u16 {
    /// Fără semn, cu mijlocul la 32768.
    fn to_i16(self) -> i16 {
        (i32::from(self) - 32_768) as i16
    }
}

impl ToI16 for i32 {
    /// Se păstrează cei mai semnificativi 16 biți.
    fn to_i16(self) -> i16 {
        (self >> 16) as i16
    }
}

/// Convertește un bloc de eșantioane la i16, adăugând la `out`.
pub fn samples_to_i16<T: ToI16>(input: &[T], out: &mut Vec<i16>) {
    out.extend(input.iter().map(|s| s.to_i16()));
}

fn clamp_i16(v: f32) -> i16 {
    v.round().clamp(-32_768.0, 32_767.0) as i16
}

/// Schimbă numărul de canale al unui bloc întrețesut, adăugând la `out`.
///
/// * același număr: copie; * N → 1: media canalelor; * 1 → N: același semnal pe toate;
/// * N > 2 → 2: față stânga/dreapta plus centrul și canalele din spate/laterale la −3 dB
///   (ordinea canalelor WAVE: FL FR FC LFE BL BR SL SR; LFE se omite), cu saturare;
/// * altfel: se copiază canalele comune, restul rămân liniște.
///
/// Un cadru incomplet la sfârșitul intrării este ignorat.
pub fn remix_channels(input: &[i16], in_ch: u16, out_ch: u16, out: &mut Vec<i16>) {
    let (ic, oc) = (usize::from(in_ch), usize::from(out_ch));
    if ic == 0 || oc == 0 {
        return;
    }
    const G: f32 = std::f32::consts::FRAC_1_SQRT_2;
    for frame in input.chunks_exact(ic) {
        if ic == oc {
            out.extend_from_slice(frame);
        } else if oc == 1 {
            let sum: i32 = frame.iter().map(|s| i32::from(*s)).sum();
            out.push((sum / ic as i32) as i16);
        } else if ic == 1 {
            out.extend(std::iter::repeat_n(frame[0], oc));
        } else if oc == 2 {
            let at = |i: usize| frame.get(i).map_or(0.0, |s| f32::from(*s));
            let centre = at(2) * G;
            out.push(clamp_i16(at(0) + centre + (at(4) + at(6)) * G));
            out.push(clamp_i16(at(1) + centre + (at(5) + at(7)) * G));
        } else {
            out.extend((0..oc).map(|i| frame.get(i).copied().unwrap_or(0)));
        }
    }
}

/// Reeșantionare liniară cu stare, pentru blocuri succesive ale aceluiași flux.
///
/// Interpolează între cadre vecine; este suficientă pentru vorbire și sunete de
/// sistem, dar fără filtru trece-jos (la reducerea frecvenței pot apărea replieri).
/// Poziția se ține în numere întregi, deci raportul nu derivă în timp.
#[derive(Debug)]
pub struct LinearResampler {
    in_rate: u64,
    out_rate: u64,
    channels: usize,
    /// Ultimul cadru al blocului anterior (gol până la primul bloc).
    last: Vec<i16>,
    /// Poziția următorului cadru de ieșire față de `last`, în unități de 1/`out_rate` dintr-un cadru de intrare.
    pos: u64,
}

impl LinearResampler {
    /// Frecvențele și numărul de canale sunt aduse la cel puțin 1.
    pub fn new(in_rate: u32, out_rate: u32, channels: u16) -> Self {
        Self { in_rate: u64::from(in_rate.max(1)), out_rate: u64::from(out_rate.max(1)), channels: usize::from(channels.max(1)), last: Vec::new(), pos: 0 }
    }

    /// Prelucrează un bloc întrețesut și adaugă rezultatul la `out`.
    /// Un cadru incomplet la sfârșitul intrării este ignorat.
    pub fn process(&mut self, input: &[i16], out: &mut Vec<i16>) {
        let ch = self.channels;
        let frames = input.len() / ch;
        if frames == 0 {
            return;
        }
        if self.in_rate == self.out_rate {
            out.extend_from_slice(&input[..frames * ch]);
            return;
        }
        if self.last.is_empty() {
            self.last.extend_from_slice(&input[..ch]);
        }
        // Șirul prelungit: indicele 0 = `last`, indicii 1..=frames = blocul curent.
        let end = frames as u64 * self.out_rate;
        while self.pos < end {
            let idx = (self.pos / self.out_rate) as usize;
            let frac = (self.pos % self.out_rate) as i64;
            let den = self.out_rate as i64;
            for c in 0..ch {
                let a = i64::from(if idx == 0 { self.last[c] } else { input[(idx - 1) * ch + c] });
                let b = i64::from(input[idx * ch + c]);
                out.push((a + (b - a) * frac / den) as i16);
            }
            self.pos += self.in_rate;
        }
        self.pos -= end;
        self.last.clear();
        self.last.extend_from_slice(&input[(frames - 1) * ch..frames * ch]);
    }
}

/// Lanțul complet: tip de eșantion → canale → frecvență, de la formatul dispozitivului la cel țintă.
#[derive(Debug)]
pub struct Converter {
    source: PcmFormat,
    target: PcmFormat,
    resampler: LinearResampler,
    as_i16: Vec<i16>,
    remixed: Vec<i16>,
}

impl Converter {
    pub fn new(source: PcmFormat, target: PcmFormat) -> Self {
        Self {
            source,
            target,
            resampler: LinearResampler::new(source.sample_rate, target.sample_rate, target.channels),
            as_i16: Vec::new(),
            remixed: Vec::new(),
        }
    }

    pub fn source(&self) -> PcmFormat {
        self.source
    }

    pub fn target(&self) -> PcmFormat {
        self.target
    }

    /// Convertește un bloc întrețesut în formatul sursă; `out` este golit și primește blocul în formatul țintă.
    pub fn convert<T: ToI16>(&mut self, input: &[T], out: &mut Vec<i16>) {
        out.clear();
        self.as_i16.clear();
        samples_to_i16(input, &mut self.as_i16);
        self.remixed.clear();
        remix_channels(&self.as_i16, self.source.channels, self.target.channels, &mut self.remixed);
        self.resampler.process(&self.remixed, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f32_la_i16() {
        assert_eq!(0.0f32.to_i16(), 0);
        assert_eq!(1.0f32.to_i16(), 32_767);
        assert_eq!((-1.0f32).to_i16(), -32_767);
        assert_eq!(0.5f32.to_i16(), 16_384);
        assert_eq!(7.5f32.to_i16(), 32_767);
        assert_eq!(f32::NEG_INFINITY.to_i16(), -32_767);
        assert_eq!(f32::NAN.to_i16(), 0);
    }

    #[test]
    fn u16_si_i32_la_i16() {
        assert_eq!(32_768u16.to_i16(), 0);
        assert_eq!(0u16.to_i16(), -32_768);
        assert_eq!(65_535u16.to_i16(), 32_767);
        assert_eq!(i32::MAX.to_i16(), 32_767);
        assert_eq!(i32::MIN.to_i16(), -32_768);
        assert_eq!((1i32 << 16).to_i16(), 1);
        assert_eq!((-5i16).to_i16(), -5);
        let mut out = vec![7];
        samples_to_i16(&[0.0f32, 1.0], &mut out);
        assert_eq!(out, [7, 0, 32_767]);
    }

    fn remix(input: &[i16], ic: u16, oc: u16) -> Vec<i16> {
        let mut out = Vec::new();
        remix_channels(input, ic, oc, &mut out);
        out
    }

    #[test]
    fn canale() {
        assert_eq!(remix(&[1, 2, 3, 4], 2, 2), [1, 2, 3, 4]);
        assert_eq!(remix(&[100, 200, -50, 50], 2, 1), [150, 0]);
        assert_eq!(remix(&[32_767, 32_767], 2, 1), [32_767]);
        assert_eq!(remix(&[5, -6], 1, 2), [5, 5, -6, -6]);
        assert_eq!(remix(&[5], 1, 3), [5, 5, 5]);
        assert_eq!(remix(&[1, 2, 3, 4], 2, 4), [1, 2, 0, 0, 3, 4, 0, 0]);
        assert_eq!(remix(&[1, 2, 3, 4, 5, 6], 6, 4), [1, 2, 3, 4]);
        assert_eq!(remix(&[1, 2, 3], 2, 2), [1, 2]); // cadru incomplet
        assert!(remix(&[1, 2], 0, 2).is_empty());
        assert!(remix(&[1, 2], 2, 0).is_empty());
    }

    #[test]
    fn surround_la_stereo() {
        // 5.1: FL FR FC LFE BL BR
        assert_eq!(remix(&[1000, 2000, 0, 9999, 0, 0], 6, 2), [1000, 2000]); // LFE omis
        assert_eq!(remix(&[0, 0, 1000, 0, 0, 0], 6, 2), [707, 707]);
        assert_eq!(remix(&[0, 0, 0, 0, 1000, -1000], 6, 2), [707, -707]);
        assert_eq!(remix(&[30_000, -30_000, 30_000, 0, 30_000, -30_000], 6, 2), [32_767, -30_000]); // saturare
                                                                                                    // 7.1: și lateralele
        assert_eq!(remix(&[0, 0, 0, 0, 0, 0, 1000, 2000], 8, 2), [707, 1414]);
        // 2.1 (trei canale): al treilea este tratat ca centru
        assert_eq!(remix(&[100, 200, 1000], 3, 2), [807, 907]);
    }

    fn resample_chunks(in_rate: u32, out_rate: u32, ch: u16, input: &[i16], chunk: usize) -> Vec<i16> {
        let mut r = LinearResampler::new(in_rate, out_rate, ch);
        let mut out = Vec::new();
        for c in input.chunks(chunk * usize::from(ch)) {
            r.process(c, &mut out);
        }
        out
    }

    #[test]
    fn aceeasi_frecventa_este_copie() {
        assert_eq!(resample_chunks(48_000, 48_000, 2, &[1, 2, 3, 4, 5, 6], 2), [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn dublarea_frecventei_interpoleaza() {
        // Primul cadru se repetă o dată (întârziere de un cadru), apoi punctele de mijloc.
        assert_eq!(resample_chunks(1, 2, 1, &[0, 100, 200, 300], 4), [0, 0, 0, 50, 100, 150, 200, 250]);
    }

    #[test]
    fn injumatatirea_frecventei() {
        assert_eq!(resample_chunks(2, 1, 1, &[0, 10, 20, 30, 40, 50, 60, 70], 8), [0, 10, 30, 50]);
    }

    #[test]
    fn canalele_raman_separate() {
        let out = resample_chunks(1, 2, 2, &[0, 1000, 100, 2000, 200, 3000], 3);
        assert_eq!(out, [0, 1000, 0, 1000, 0, 1000, 50, 1500, 100, 2000, 150, 2500]);
    }

    #[test]
    fn impartirea_in_blocuri_nu_schimba_rezultatul() {
        let input: Vec<i16> = (0..4_410).map(|i| ((i as f32 * 0.05).sin() * 20_000.0) as i16).collect();
        let whole = resample_chunks(44_100, 48_000, 1, &input, input.len());
        for chunk in [1, 7, 441, 1_000] {
            assert_eq!(resample_chunks(44_100, 48_000, 1, &input, chunk), whole, "blocuri de {chunk}");
        }
    }

    #[test]
    fn numarul_de_cadre_urmeaza_raportul() {
        for (i, o) in [(44_100u32, 48_000u32), (48_000, 44_100), (96_000, 48_000), (22_050, 48_000), (192_000, 44_100)] {
            let input = vec![0i16; i as usize * 2]; // o secundă, stereo
            let out = resample_chunks(i, o, 2, &input, 480);
            assert_eq!(out.len() % 2, 0);
            let frames = out.len() as i64 / 2;
            assert!((frames - i64::from(o)).abs() <= 1, "{i} → {o}: {frames} cadre");
        }
    }

    #[test]
    fn sinusul_ramane_sinus() {
        // 440 Hz de la 44,1 kHz la 48 kHz: forma se păstrează (eroare mică față de sinusul ideal întârziat cu un cadru).
        let input: Vec<i16> = (0..44_100).map(|n| ((n as f64 * 440.0 * std::f64::consts::TAU / 44_100.0).sin() * 20_000.0) as i16).collect();
        let out = resample_chunks(44_100, 48_000, 1, &input, 441);
        let mut worst = 0.0f64;
        for (k, s) in out.iter().enumerate().skip(100) {
            let t = k as f64 / 48_000.0 - 1.0 / 44_100.0;
            let ideal = (t * 440.0 * std::f64::consts::TAU).sin() * 20_000.0;
            worst = worst.max((f64::from(*s) - ideal).abs());
        }
        assert!(worst < 60.0, "abatere maximă {worst}");
    }

    #[test]
    fn lantul_complet() {
        // f32 stereo la 48 kHz → mono la 48 kHz
        let mut c = Converter::new(PcmFormat { sample_rate: 48_000, channels: 2 }, PcmFormat { sample_rate: 48_000, channels: 1 });
        let mut out = vec![99];
        c.convert(&[1.0f32, 0.0, -0.5, -0.5], &mut out);
        assert_eq!(out, [16_383, -16_384]);
        assert_eq!(c.source().channels, 2);
        assert_eq!(c.target().channels, 1);
        // u16 mono la 24 kHz → stereo la 48 kHz: de două ori mai multe cadre, pe două canale
        let mut c = Converter::new(PcmFormat { sample_rate: 24_000, channels: 1 }, PcmFormat { sample_rate: 48_000, channels: 2 });
        c.convert(&[32_768u16; 240], &mut out);
        assert_eq!(out.len(), 480 * 2);
        assert!(out.iter().all(|s| *s == 0));
    }
}
