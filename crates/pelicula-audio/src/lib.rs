// SPDX-License-Identifier: Apache-2.0
//! PELICULA — sunetul sistemului („ce se aude”).
//!
//! Pe Windows FFmpeg nu poate înregistra singur sunetul redat de sistem. Acest
//! modul îl captează prin WASAPI loopback ([`loopback`]) și îl predă procesului
//! FFmpeg printr-un soclu TCP local ([`PcmServer`]), fiindcă intrarea standard
//! a FFmpeg este rezervată comenzilor.
//!
//! Serverul ține fluxul în pas cu ceasul: când nu se redă nimic (WASAPI
//! loopback nu livrează pachete în liniște) inserează liniște, astfel încât
//! durata sunetului urmărește mereu timpul real și rămâne sincronă cu imaginea.

pub mod convert;
pub mod loopback;
pub mod pacing;
pub mod ring;
mod server;

pub use loopback::{default_output_format, start_system_audio, LoopbackHandle};
pub use server::{PcmServer, PcmStats, PcmWriter};

/// Formatul fluxului PCM: întotdeauna 16 biți cu semn, little-endian, întrețesut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcmFormat {
    /// Cadre pe secundă (Hz).
    pub sample_rate: u32,
    /// Numărul de canale.
    pub channels: u16,
}

impl PcmFormat {
    /// Verifică dacă formatul poate fi folosit.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!((8_000..=384_000).contains(&self.sample_rate), "frecvență de eșantionare nepermisă: {} Hz", self.sample_rate);
        anyhow::ensure!((1..=8).contains(&self.channels), "număr de canale nepermis: {}", self.channels);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatul_se_valideaza() {
        assert!(PcmFormat { sample_rate: 48_000, channels: 2 }.validate().is_ok());
        assert!(PcmFormat { sample_rate: 0, channels: 2 }.validate().is_err());
        assert!(PcmFormat { sample_rate: 48_000, channels: 0 }.validate().is_err());
        assert!(PcmFormat { sample_rate: 48_000, channels: 9 }.validate().is_err());
    }
}
