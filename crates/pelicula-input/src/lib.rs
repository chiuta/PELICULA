// SPDX-License-Identifier: Apache-2.0
//! PELICULA — evidențierea clicurilor și a tastelor apăsate.
//!
//! Abordarea are doi pași:
//! 1. în timpul înregistrării, [`EventLogger`] notează evenimentele de intrare (fișier JSON alăturat, vezi [`save`]/[`load`]);
//! 2. după înregistrare, [`ass_overlay`] produce un script de subtitrare ASS, iar [`burn`] îl „arde” peste video cu FFmpeg.
//!
//! CONFIDENȚIALITATE: implicit se notează numai tastele care nu tipăresc nimic (Enter, Esc, săgeți, F1…)
//! și combinațiile cu Ctrl/Alt/Super. Caracterele tipăribile simple — care ar putea fi parole — se notează
//! doar dacă `LogOptions { all_keys: true }` este cerut explicit. Decizia se ia în [`keys::should_record`].

use anyhow::{Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

pub mod ass;
pub mod burn;
pub mod keys;
pub mod replay;
pub mod window;

#[cfg(all(unix, not(target_os = "macos")))]
mod x11;
#[cfg(all(unix, not(target_os = "macos")))]
pub use x11::EventLogger;

#[cfg(any(test, not(all(unix, not(target_os = "macos")))))]
#[cfg_attr(all(unix, not(target_os = "macos")), allow(dead_code))]
mod stub;
#[cfg(not(all(unix, not(target_os = "macos"))))]
pub use stub::EventLogger;

pub use ass::{ass_overlay, OverlayStyle};
pub use burn::burn;

/// Un eveniment de intrare; `t_ms` este timpul scurs de la pornirea jurnalizării.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct InputEvent {
    pub t_ms: u64,
    #[serde(flatten)]
    pub kind: InputKind,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum InputKind {
    /// Apăsare de buton al mausului, în coordonatele ecranului (fereastra rădăcină).
    Click { x: i32, y: i32, button: u8 },
    /// Apăsare de tastă, deja transformată în etichetă lizibilă („Ctrl+S”, „Enter”, „F5”).
    Key { label: String },
    /// Poziția indicatorului (eșantionată de ~20 de ori pe secundă, doar când se schimbă), pentru urmărirea lină a cursorului.
    Move { x: i32, y: i32 },
}

impl InputEvent {
    pub fn mv(t_ms: u64, x: i32, y: i32) -> Self {
        InputEvent { t_ms, kind: InputKind::Move { x, y } }
    }

    pub fn click(t_ms: u64, x: i32, y: i32, button: u8) -> Self {
        InputEvent { t_ms, kind: InputKind::Click { x, y, button } }
    }

    pub fn key(t_ms: u64, label: impl Into<String>) -> Self {
        InputEvent { t_ms, kind: InputKind::Key { label: label.into() } }
    }
}

/// Opțiunile jurnalizării.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogOptions {
    /// `false` (implicit): numai taste netipăribile și combinații cu Ctrl/Alt/Super.
    /// `true`: toate tastele, inclusiv caracterele tipăribile — ATENȚIE, pot fi parole.
    pub all_keys: bool,
    /// Notează și mișcarea indicatorului (fișierul de evenimente crește: ~20 de intrări pe secundă de mișcare).
    pub track_moves: bool,
}

/// Scrie evenimentele ca JSON. Pe Unix fișierul este creat cu drepturi 0600 (conține date despre tastare).
pub fn save(path: &Path, events: &[InputEvent]) -> Result<()> {
    let json = serde_json::to_vec_pretty(events).context(tr!("Nu am putut serializa evenimentele de intrare"))?;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path).with_context(|| tr!("Nu am putut crea fișierul de evenimente {}", path.display()).to_string())?;
    f.write_all(&json).with_context(|| tr!("Nu am putut scrie fișierul de evenimente {}", path.display()).to_string())?;
    Ok(())
}

/// Citește evenimentele salvate cu [`save`].
pub fn load(path: &Path) -> Result<Vec<InputEvent>> {
    let data = std::fs::read(path).with_context(|| tr!("Nu am putut citi fișierul de evenimente {}", path.display()).to_string())?;
    serde_json::from_slice(&data).with_context(|| tr!("Fișierul de evenimente {} nu este valid", path.display()).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_dus_intors() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("ev.json");
        let ev = vec![InputEvent::click(1000, 10, -3, 1), InputEvent::key(1500, "Ctrl+S")];
        save(&p, &ev).unwrap();
        assert_eq!(load(&p).unwrap(), ev);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn forma_json_este_stabila() {
        let s = serde_json::to_string(&InputEvent::click(7, 1, 2, 3)).unwrap();
        assert_eq!(s, r#"{"t_ms":7,"type":"click","x":1,"y":2,"button":3}"#);
        let s = serde_json::to_string(&InputEvent::key(8, "Enter")).unwrap();
        assert_eq!(s, r#"{"t_ms":8,"type":"key","label":"Enter"}"#);
    }

    #[test]
    fn json_stricat_da_eroare() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("ev.json");
        std::fs::write(&p, b"{nu e json").unwrap();
        assert!(load(&p).is_err());
        assert!(load(&dir.path().join("lipsa.json")).is_err());
    }

    #[test]
    fn optiunile_implicite_sunt_cele_sigure() {
        assert!(!LogOptions::default().all_keys);
    }
}
