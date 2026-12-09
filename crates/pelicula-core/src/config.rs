// SPDX-License-Identifier: Apache-2.0
//! Setări persistente și directoare de lucru (inclusiv mod portabil).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Low,
    Medium,
    High,
    Lossless,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    Mp4,
    Mkv,
    Webm,
}

impl Container {
    pub fn ext(self) -> &'static str {
        match self {
            Container::Mp4 => "mp4",
            Container::Mkv => "mkv",
            Container::Webm => "webm",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Encoder {
    Auto,
    X264,
    Vp9,
    Nvenc,
    Qsv,
    VideoToolbox,
    Mpeg4,
}

/// Sursă audio: oprită, dispozitivul implicit al sistemului sau unul numit.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AudioSource {
    Off,
    Default,
    Device(String),
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Pip {
    pub corner: Corner,
    /// Lățimea camerei ca procent din lățimea imaginii (5–60).
    pub width_percent: u32,
    pub margin: u32,
}

impl Default for Pip {
    fn default() -> Self {
        Pip { corner: Corner::BottomRight, width_percent: 22, margin: 24 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct WebDav {
    pub url: String,
    pub user: String,
    pub password: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct CustomUploader {
    pub url: String,
    pub field: String,
    /// Antete suplimentare „Nume: valoare”.
    pub headers: Vec<String>,
    /// Cheia JSON din răspuns care conține adresa; gol = răspunsul întreg.
    pub json_key: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub language: String,
    pub output_dir: PathBuf,
    pub ffmpeg_path: Option<PathBuf>,
    pub fps: u32,
    pub quality: Quality,
    pub container: Container,
    pub encoder: Encoder,
    pub show_cursor: bool,
    pub countdown_secs: u32,
    /// 0 = fără limită.
    pub max_duration_secs: u32,
    pub mic: AudioSource,
    pub system_audio: AudioSource,
    pub webcam_device: String,
    pub pip: Pip,
    /// Afișajul X11 (gol = variabila DISPLAY).
    pub display: String,
    pub share_port: u16,
    pub share_lan: bool,
    pub copy_link: bool,
    pub minimize_on_record: bool,
    pub screenshot_jpeg: bool,
    pub replay_seconds: u32,
    pub whisper_bin: Option<PathBuf>,
    pub whisper_model: Option<PathBuf>,
    pub webdav: WebDav,
    pub uploader: CustomUploader,
}

impl Default for Settings {
    fn default() -> Self {
        let output_dir = directories::UserDirs::new()
            .and_then(|u| u.video_dir().map(|p| p.to_path_buf()).or_else(|| Some(u.home_dir().to_path_buf())))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("PELICULA");
        Settings {
            language: "ro".into(),
            output_dir,
            ffmpeg_path: None,
            fps: 30,
            quality: Quality::Medium,
            container: Container::Mp4,
            encoder: Encoder::Auto,
            show_cursor: true,
            countdown_secs: 3,
            max_duration_secs: 0,
            mic: AudioSource::Off,
            system_audio: AudioSource::Off,
            webcam_device: String::new(),
            pip: Pip::default(),
            display: String::new(),
            share_port: 7878,
            share_lan: true,
            copy_link: true,
            minimize_on_record: true,
            screenshot_jpeg: false,
            replay_seconds: 30,
            whisper_bin: None,
            whisper_model: None,
            webdav: WebDav::default(),
            uploader: CustomUploader::default(),
        }
    }
}

/// Directorul de date. Ordinea: `PELICULA_HOME`, mod portabil (`Data/` lângă
/// executabil, ca la PortableApps), apoi directorul standard al platformei.
pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("PELICULA_HOME") {
        return PathBuf::from(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["Data", "data"] {
                let p = dir.join(name);
                if p.is_dir() {
                    return p;
                }
            }
        }
    }
    directories::ProjectDirs::from("ro", "chiuta", "PELICULA").map(|d| d.data_dir().to_path_buf()).unwrap_or_else(|| PathBuf::from(".pelicula"))
}

impl Settings {
    pub fn path() -> PathBuf {
        data_dir().join("settings.json")
    }

    pub fn load() -> Settings {
        Self::load_from(&Self::path()).unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Result<Settings> {
        let text = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&text)?)
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&Self::path())
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        write_atomic(path, serde_json::to_string_pretty(self)?.as_bytes())
    }

    /// Nume de fișier nou în directorul de ieșire: `prefix_AAAA-LL-ZZ_HH-MM-SS.ext`.
    pub fn new_output_path(&self, prefix: &str, ext: &str) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.output_dir).with_context(|| format!("nu pot crea {}", self.output_dir.display()))?;
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let mut p = self.output_dir.join(format!("{prefix}_{stamp}.{ext}"));
        let mut n = 2;
        while p.exists() {
            p = self.output_dir.join(format!("{prefix}_{stamp}_{n}.{ext}"));
            n += 1;
        }
        Ok(p)
    }
}

/// Scriere atomică: fișier temporar în același director, apoi redenumire.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_tolerates_missing_fields() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("s.json");
        let s = Settings { fps: 60, mic: AudioSource::Device("Microfon USB".into()), ..Default::default() };
        s.save_to(&p).unwrap();
        assert_eq!(Settings::load_from(&p).unwrap(), s);
        std::fs::write(&p, r#"{"fps": 15}"#).unwrap();
        let t = Settings::load_from(&p).unwrap();
        assert_eq!(t.fps, 15);
        assert_eq!(t.container, Container::Mp4);
    }
}
