// SPDX-License-Identifier: Apache-2.0
//! Controlul unei înregistrări în curs din alt proces (de exemplu dintr-o
//! scurtătură globală a sistemului legată la `pelicula toggle`).
//! Protocol simplu, portabil, pe fișiere în directorul de date.

use crate::config::{data_dir, write_atomic};
use crate::quiet_command;
use crate::tr;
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

/// Verifică dacă procesul cu acest identificator mai există.
pub fn pid_alive(pid: u32) -> bool {
    if pid == std::process::id() {
        return true;
    }
    if cfg!(target_os = "linux") {
        // „Viu” înseamnă: există, nu este zombi și chiar este un proces PELICULA
        // (identificatorul ar fi putut fi refolosit de alt program).
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { return false };
        return linux_stat_is_live_pelicula(&stat);
    }
    if cfg!(windows) {
        return quiet_command("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{pid}\"")))
            .unwrap_or(true);
    }
    quiet_command("kill").args(["-0", &pid.to_string()]).output().map(|o| o.status.success()).unwrap_or(true)
}

/// Analizează `/proc/<pid>/stat`: „pid (nume) stare …”.
pub fn linux_stat_is_live_pelicula(stat: &str) -> bool {
    let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else { return false };
    let name = &stat[open + 1..close];
    let state = stat[close + 1..].trim_start().chars().next().unwrap_or('Z');
    name.starts_with("pelicula") && !matches!(state, 'Z' | 'X')
}

/// Sesiunea în curs. O sesiune rămasă de la un proces care nu mai există
/// (oprire forțată, pană de curent) este curățată, nu raportată.
pub fn current() -> Option<SessionInfo> {
    let info: SessionInfo = serde_json::from_str(&std::fs::read_to_string(session_path()).ok()?).ok()?;
    if pid_alive(info.pid) {
        Some(info)
    } else {
        clear();
        None
    }
}

/// Refuză pornirea dacă alt proces înregistrează deja: două sesiuni ar împărți
/// același canal de comenzi, iar `stop` ar ajunge la întâmplare la una dintre ele.
pub fn ensure_free() -> Result<()> {
    if let Some(s) = current() {
        if s.pid != std::process::id() {
            bail!("{}", tr!("există deja o înregistrare în curs (procesul {}); opriți-o cu `pelicula stop`", s.pid));
        }
    }
    Ok(())
}

/// Trimite o comandă procesului care înregistrează.
pub fn send(cmd: Command) -> Result<()> {
    if current().is_none() {
        bail!("{}", tr!("nu există nicio înregistrare în curs"));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_or_foreign_pids_do_not_count_as_a_live_session() {
        assert!(linux_stat_is_live_pelicula("4414 (pelicula) S 1 4414 4414 0 -1"));
        assert!(linux_stat_is_live_pelicula("77 (pelicula-gui) R 1 77"));
        assert!(!linux_stat_is_live_pelicula("4414 (pelicula) Z 1 4414"), "zombi");
        assert!(!linux_stat_is_live_pelicula("4414 (firefox) S 1 4414"), "identificator refolosit");
        assert!(!linux_stat_is_live_pelicula("gunoi"));
        assert_eq!(Command::parse("toggle\n"), Some(Command::Toggle));
        assert_eq!(Command::parse("rm -rf"), None);
    }
}
