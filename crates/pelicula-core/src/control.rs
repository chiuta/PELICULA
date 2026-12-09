// SPDX-License-Identifier: Apache-2.0
//! Controlul unei înregistrări în curs din alt proces (de exemplu dintr-o
//! scurtătură globală a sistemului legată la `pelicula toggle`).
//! Protocol simplu, portabil, pe fișiere în directorul de date.

use crate::config::{data_dir, write_atomic};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Stop,
    Pause,
    Resume,
    Toggle,
    Cancel,
}

impl Command {
    pub fn parse(s: &str) -> Option<Command> {
        Some(match s.trim() {
            "stop" => Command::Stop,
            "pause" => Command::Pause,
            "resume" => Command::Resume,
            "toggle" => Command::Toggle,
            "cancel" => Command::Cancel,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Command::Stop => "stop",
            Command::Pause => "pause",
            Command::Resume => "resume",
            Command::Toggle => "toggle",
            Command::Cancel => "cancel",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SessionInfo {
    pub pid: u32,
    pub started: String,
    pub mode: String,
}

fn session_path() -> PathBuf {
    data_dir().join("session.json")
}

fn cmd_path() -> PathBuf {
    data_dir().join("session.cmd")
}

/// Anunță că acest proces înregistrează.
pub fn announce(mode: &str) -> Result<()> {
    let info = SessionInfo { pid: std::process::id(), started: chrono::Local::now().to_rfc3339(), mode: mode.into() };
    let _ = std::fs::remove_file(cmd_path());
    write_atomic(&session_path(), serde_json::to_string(&info)?.as_bytes())
}

pub fn clear() {
    let _ = std::fs::remove_file(session_path());
    let _ = std::fs::remove_file(cmd_path());
}

pub fn current() -> Option<SessionInfo> {
    serde_json::from_str(&std::fs::read_to_string(session_path()).ok()?).ok()
}

/// Trimite o comandă procesului care înregistrează.
pub fn send(cmd: Command) -> Result<()> {
    if current().is_none() {
        bail!("nu există nicio înregistrare în curs");
    }
    write_atomic(&cmd_path(), cmd.as_str().as_bytes())
}

/// Preia (și consumă) comanda în așteptare, dacă există.
pub fn take() -> Option<Command> {
    let p = cmd_path();
    let text = std::fs::read_to_string(&p).ok()?;
    let _ = std::fs::remove_file(&p);
    Command::parse(&text)
}
