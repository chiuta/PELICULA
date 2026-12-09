// SPDX-License-Identifier: Apache-2.0
//! Tampon circular mărginit de eșantioane întrețesute: la depășire se pierd cele mai vechi cadre.

use std::collections::VecDeque;

/// Tampon circular de cadre (un cadru = câte un eșantion pentru fiecare canal).
#[derive(Debug)]
pub struct RingBuffer {
    data: VecDeque<i16>,
    channels: usize,
    capacity_frames: usize,
    dropped_frames: u64,
}

impl RingBuffer {
    /// `channels` și `capacity_frames` sunt aduse la cel puțin 1.
    pub fn new(channels: u16, capacity_frames: usize) -> Self {
        let channels = usize::from(channels.max(1));
        let capacity_frames = capacity_frames.max(1);
        Self { data: VecDeque::with_capacity(channels * capacity_frames), channels, capacity_frames, dropped_frames: 0 }
    }

    /// Câte cadre așteaptă în tampon.
    pub fn len_frames(&self) -> usize {
        self.data.len() / self.channels
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Câte cadre s-au pierdut până acum (depășire sau cadru incomplet la scriere).
    pub fn dropped_frames(&self) -> u64 {
        self.dropped_frames
    }

    /// Adaugă eșantioane întrețesute. Un cadru incomplet la sfârșit este ignorat și numărat ca pierdut.
    /// Întoarce numărul de cadre pierdute la acest apel.
    pub fn push(&mut self, samples: &[i16]) -> u64 {
        let mut dropped = 0u64;
        let whole = samples.len() / self.channels * self.channels;
        if whole != samples.len() {
            dropped += 1;
        }
        let mut samples = &samples[..whole];
        let cap = self.capacity_frames * self.channels;
        if samples.len() > cap {
            // Scriere mai mare decât tot tamponul: rămân doar cele mai noi cadre.
            dropped += ((samples.len() - cap) / self.channels) as u64;
            samples = &samples[samples.len() - cap..];
        }
        let overflow = (self.data.len() + samples.len()).saturating_sub(cap);
        if overflow > 0 {
            self.data.drain(..overflow);
            dropped += (overflow / self.channels) as u64;
        }
        self.data.extend(samples);
        self.dropped_frames += dropped;
        dropped
    }

    /// Scoate cel mult `max_frames` cadre (cele mai vechi) și le adaugă la `out`. Întoarce câte cadre a scos.
    pub fn pop_into(&mut self, max_frames: usize, out: &mut Vec<i16>) -> usize {
        let frames = max_frames.min(self.len_frames());
        out.extend(self.data.drain(..frames * self.channels));
        frames
    }

    /// Golește tamponul fără a număra cadrele ca pierdute.
    pub fn clear(&mut self) {
        self.data.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrie_si_citeste_in_ordine() {
        let mut r = RingBuffer::new(2, 4);
        assert!(r.is_empty());
        assert_eq!(r.push(&[1, 2, 3, 4]), 0);
        assert_eq!(r.len_frames(), 2);
        let mut out = Vec::new();
        assert_eq!(r.pop_into(1, &mut out), 1);
        assert_eq!(out, [1, 2]);
        assert_eq!(r.pop_into(10, &mut out), 1);
        assert_eq!(out, [1, 2, 3, 4]);
        assert_eq!(r.pop_into(10, &mut out), 0);
    }

    #[test]
    fn la_depasire_se_pierd_cele_mai_vechi() {
        let mut r = RingBuffer::new(1, 4);
        r.push(&[1, 2, 3]);
        assert_eq!(r.push(&[4, 5, 6]), 2);
        assert_eq!(r.dropped_frames(), 2);
        let mut out = Vec::new();
        r.pop_into(10, &mut out);
        assert_eq!(out, [3, 4, 5, 6]);
    }

    #[test]
    fn depasirea_pastreaza_cadrele_intregi() {
        let mut r = RingBuffer::new(2, 2);
        r.push(&[1, 2, 3, 4]);
        assert_eq!(r.push(&[5, 6]), 1);
        let mut out = Vec::new();
        r.pop_into(10, &mut out);
        assert_eq!(out, [3, 4, 5, 6]);
    }

    #[test]
    fn scriere_mai_mare_decat_tamponul() {
        let mut r = RingBuffer::new(1, 3);
        r.push(&[9]);
        assert_eq!(r.push(&[1, 2, 3, 4, 5]), 3); // 2 din scriere + cel vechi
        let mut out = Vec::new();
        r.pop_into(10, &mut out);
        assert_eq!(out, [3, 4, 5]);
        assert_eq!(r.dropped_frames(), 3);
    }

    #[test]
    fn cadrul_incomplet_este_ignorat() {
        let mut r = RingBuffer::new(2, 4);
        assert_eq!(r.push(&[1, 2, 3]), 1);
        assert_eq!(r.len_frames(), 1);
        let mut out = Vec::new();
        r.pop_into(10, &mut out);
        assert_eq!(out, [1, 2]);
    }

    #[test]
    fn golirea_nu_numara_pierderi() {
        let mut r = RingBuffer::new(1, 4);
        r.push(&[1, 2]);
        r.clear();
        assert!(r.is_empty());
        assert_eq!(r.dropped_frames(), 0);
    }
}
