// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Alexandru-Ionuț Chiuță (Alexio) și contribuitorii PELICULA
//! Nucleul PELICULA — înregistrare de ecran, capturi adnotate, bibliotecă
//! locală, criptare și partajare auto-găzduită.
//!
//! Implementare clean-room: vezi `CLEANROOM.md` în rădăcina depozitului.

pub mod access;
pub mod anchor;
pub mod annotate;
pub mod audiodesc;
pub mod audit;
pub mod branch;
pub mod bundle;
pub mod c2pa;
pub mod chain;
pub mod chapters;
pub mod coach;
pub mod compact;
pub mod config;
pub mod control;
pub mod cosign;
pub mod crypto;
pub mod describe;
pub mod devices;
pub mod dub;
pub mod effects;
pub mod ffmpeg;
pub mod fingerprint;
pub mod guide;
pub mod heal;
pub mod hotspot;
pub mod i18n;
pub mod mcp;
pub mod policy;
pub mod pronounce;
pub mod quiz;
pub mod scorm;
pub mod track;
pub mod versions;
pub use pelicula_msg as msg;
pub use pelicula_msg::tr;
pub mod library;
pub mod narrate;
pub mod netcam;
pub mod pair;
pub mod perceptual;
pub mod post;
pub mod provenance;
pub mod qr;
pub mod ramp;
pub mod recorder;
pub mod redact;
pub mod redactlive;
pub mod relay;
pub mod scene;
pub mod screens;
pub mod screenshot;
pub mod search;
pub mod share;
pub mod textedit;
pub mod ticket;
pub mod update;
pub mod upload;
pub mod vault;
pub mod zoom;

pub const APP_NAME: &str = "PELICULA";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Sistemul de operare pentru care se construiesc comenzile de captură.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
    MacOs,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(target_os = "windows") {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }
}

/// Identificator aleator hexazecimal (n octeți de entropie).
pub fn random_hex(n: usize) -> String {
    let mut buf = vec![0u8; n];
    getrandom::getrandom(&mut buf).expect("sursa de entropie a sistemului nu este disponibilă");
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

/// Director temporar privat: creat exclusiv (nu urmează un link pus dinainte), cu permisiuni 0700 pe Unix și șters la ieșire.
/// Aici stau fișierele intermediare care pot conține imagini sau sunet din înregistrare.
pub struct PrivateDir(std::path::PathBuf);

impl PrivateDir {
    pub fn new(tag: &str) -> std::io::Result<PrivateDir> {
        for _ in 0..16 {
            let p = std::env::temp_dir().join(format!("pelicula-{tag}-{}-{}", std::process::id(), random_hex(8)));
            let mut b = std::fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                b.mode(0o700);
            }
            match b.create(&p) {
                Ok(()) => return Ok(PrivateDir(p)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::ErrorKind::AlreadyExists.into())
    }

    pub fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for PrivateDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Rulează un proces fără fereastră de consolă pe Windows.
pub fn quiet_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut c = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}
