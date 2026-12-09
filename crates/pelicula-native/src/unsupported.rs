// SPDX-License-Identifier: Apache-2.0
//! Platforme fără captură nativă (deocamdată macOS): aceeași interfață, dar fiecare apel întoarce o eroare clară.

use crate::Frame;
use anyhow::{bail, Result};

const MSG: &str = "captura nativă nu este încă disponibilă pe acest sistem de operare (macOS); instalați FFmpeg pentru captură";

pub struct Grabber {
    _private: (),
}

impl Grabber {
    pub fn open(_display: &str) -> Result<Self> {
        bail!(MSG)
    }

    pub fn set_draw_cursor(&mut self, _on: bool) {}

    pub fn cursor_available(&self) -> bool {
        false
    }

    pub fn size(&self) -> Result<(u32, u32)> {
        bail!(MSG)
    }

    pub fn grab(&self, _region: Option<(i32, i32, u32, u32)>) -> Result<Frame> {
        bail!(MSG)
    }
}
