// SPDX-License-Identifier: Apache-2.0
//! Înlocuitor pentru sistemele fără jurnalizare de intrări (Windows, macOS): totul se compilează, dar pornirea dă o eroare clară.

use crate::{InputEvent, LogOptions};
use anyhow::{bail, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;

/// Jurnalizatorul de intrări — nesuportat încă pe acest sistem.
#[derive(Debug)]
pub struct EventLogger {
    _privat: (),
}

impl EventLogger {
    pub fn start(_display: &str, _opts: LogOptions) -> Result<EventLogger> {
        bail!("{}", tr!("Evidențierea clicurilor și a tastelor este nesuportată încă pe acest sistem (deocamdată funcționează doar pe Linux/BSD cu X11)."))
    }

    pub fn stop(self) -> Vec<InputEvent> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inlocuitorul_refuza_clar() {
        let e = EventLogger::start(":0", LogOptions::default()).unwrap_err();
        assert!(e.to_string().contains("nesuportată încă"));
    }
}
