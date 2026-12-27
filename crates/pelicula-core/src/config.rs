// SPDX-License-Identifier: Apache-2.0
//! Setări persistente și directoare de lucru (inclusiv mod portabil).

use crate::tr;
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
    /// Camera decupată ca un cerc („bulă”).
    pub circle: bool,
}

impl Default for Pip {
    fn default() -> Self {
        Pip { corner: Corner::BottomRight, width_percent: 22, margin: 24, circle: false }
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
    /// Dispozitiv, sau un fișier video/imagine ori o adresă de flux folosite drept „cameră”.
    pub webcam_device: String,
    /// Rezoluția cerută camerei, „LxH” (gol = implicită).
    pub cam_size: String,
    /// Cadre pe secundă cerute camerei (0 = implicit).
    pub cam_fps: u32,
    /// Efecte aplicate camerei, în ordine (vezi `effects::CATALOG`).
    pub cam_effects: Vec<String>,
    pub pip: Pip,
    /// Afișajul X11 (gol = variabila DISPLAY).
    pub display: String,
    /// Reguli (text din titlul sau clasa ferestrei) pentru ferestrele care nu trebuie înregistrate: înregistrarea stă în pauză cât timp una e activă.
    pub deny_windows: Vec<String>,
    pub share_port: u16,
    pub share_lan: bool,
    /// Servește linkurile și camera de rețea prin HTTPS, cu un certificat propriu autosemnat.
    pub share_tls: bool,
    /// Păstrează adresele IP ale vizitatorilor (altfel doar un pseudonim nereversibil).
    pub share_log_ips: bool,
    /// Dispozitivul v4l2loopback pentru camera virtuală (Linux).
    pub virtual_cam_device: String,
    /// Portul camerei de rețea (MJPEG prin HTTP).
    pub netcam_port: u16,
    pub copy_link: bool,
    /// Creează și copiază automat un link după fiecare înregistrare.
    pub auto_share: bool,
    /// Reducerea zgomotului pe microfon.
    pub mic_denoise: bool,
    /// Microfonul și sunetul sistemului pe piste separate (doar la înregistrarea în fișier).
    pub separate_audio: bool,
    /// Zona capturată urmărește cursorul (Linux/X11).
    pub follow_mouse: bool,
    /// Desenează pe ecran chenarul zonei capturate (Linux/X11).
    pub show_region: bool,
    /// Mărimea maximă a fișierului, în MiB (0 = fără limită).
    pub max_size_mb: u32,
    /// Evidențiază clicurile în clipul rezultat (Linux/X11).
    pub highlight_clicks: bool,
    /// Arată scurtăturile și tastele speciale apăsate (niciodată textul tastat).
    pub highlight_keys: bool,
    /// Scurtături globale în interfața grafică (F9, F10, F8 cu Ctrl+Alt).
    pub global_hotkeys: bool,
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
            cam_size: String::new(),
            cam_fps: 0,
            cam_effects: Vec::new(),
            pip: Pip::default(),
            display: String::new(),
            deny_windows: Vec::new(),
            share_port: 7878,
            share_lan: true,
            share_tls: false,
            share_log_ips: false,
            virtual_cam_device: "/dev/video10".into(),
            netcam_port: 8090,
            copy_link: true,
            auto_share: false,
            mic_denoise: false,
            separate_audio: false,
            follow_mouse: false,
            show_region: false,
            max_size_mb: 0,
            highlight_clicks: false,
            highlight_keys: false,
            global_hotkeys: true,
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

    /// Încarcă setările. Un fișier corupt nu este suprascris în tăcere:
    /// se păstrează o copie `.corupt` înainte de revenirea la valorile implicite.
    pub fn load() -> Settings {
        let path = Self::path();
        match Self::load_from(&path) {
            Ok(s) => s,
            Err(_) => {
                if path.is_file() {
                    let _ = std::fs::copy(&path, path.with_extension("json.corupt"));
                }
                Settings::default()
            }
        }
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
        std::fs::create_dir_all(&self.output_dir).with_context(|| tr!("nu pot crea {}", self.output_dir.display()))?;
        // Cale absolută: un nume relativ care începe cu „-” ar fi luat de FFmpeg drept opțiune.
        let dir = std::fs::canonicalize(&self.output_dir).unwrap_or_else(|_| absolute(&self.output_dir));
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
        let mut p = dir.join(format!("{prefix}_{stamp}.{ext}"));
        let mut n = 2;
        while p.exists() {
            p = dir.join(format!("{prefix}_{stamp}_{n}.{ext}"));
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
    // Sufix aleator: două fire ale aceluiași proces nu se calcă pe fișierul temporar.
    let tmp = path.with_extension(format!("tmp{}", crate::random_hex(4)));
    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            // Setările pot conține parole, iar jurnalele adrese: doar proprietarul le citește.
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// Dosar temporar privat (0700 pe Unix), în directorul de date — nu în `/tmp`
/// comun, unde o captură ar putea fi citită o clipă de alți utilizatori.
pub fn private_tmp() -> Result<PathBuf> {
    let dir = data_dir().join("tmp");
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(dir)
}

/// Restrânge un fișier sau dosar la proprietar (0600 / 0700 pe Unix).
/// Înregistrările de ecran conțin adesea parole, mesaje sau date personale;
/// implicit, alți utilizatori ai calculatorului nu trebuie să le poată citi.
pub fn restrict(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if path.is_dir() { 0o700 } else { 0o600 };
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Șterge resturile mai vechi de o zi din dosarul temporar privat (rămase după o oprire forțată).
pub fn clean_private_tmp() {
    let Ok(dir) = private_tmp() else { return };
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.filter_map(|e| e.ok()) {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() > 86_400).unwrap_or(false);
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

struct LockGuard(PathBuf);

impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Rulează `f` ținând un zăvor pe fișierul dat, ca interfața grafică și linia
/// de comandă să nu-și suprascrie una alteia modificările. Zăvorul este un
/// fișier `.lock` creat exclusiv; unul mai vechi de 10 secunde este socotit abandonat.
pub fn with_lock<R>(target: &Path, f: impl FnOnce() -> Result<R>) -> Result<R> {
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let lock = target.with_extension("lock");
    let start = std::time::Instant::now();
    loop {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // Dacă metadatele lipsesc, blocarea tocmai a fost eliberată: reîncercăm, nu o ștergem
                // (altfel am putea șterge blocarea proaspătă a altui fir).
                let stale = std::fs::metadata(&lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() >= 10).unwrap_or(false);
                if stale {
                    let _ = std::fs::remove_file(&lock);
                } else if start.elapsed().as_secs() >= 5 {
                    anyhow::bail!("{}", tr!("fișierul {} este ținut ocupat de alt proces", target.display()));
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
            }
            // Pe Windows, un zăvor șters care mai are un mâner deschis (ex. `metadata` din alt fir)
            // răspunde la creare cu „Access is denied”, nu cu „există deja”: tot concurență este.
            // După 5 secunde se întoarce eroarea originală, ca o lipsă reală de drepturi să se vadă.
            Err(e) if cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied && start.elapsed().as_secs() < 5 => {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            Err(e) => return Err(e.into()),
        }
    }
    let _guard = LockGuard(lock);
    f()
}

/// Face o cale sigură ca argument FFmpeg: absolută, deci niciodată începând cu „-”.
pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map(|d| d.join(path)).unwrap_or_else(|_| Path::new(".").join(path))
    }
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

    #[cfg(unix)]
    #[test]
    fn data_files_are_private_and_paths_absolute() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("secret.json");
        write_atomic(&p, b"{}").unwrap();
        write_atomic(&p, b"[1]").unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "fără resturi temporare");
        assert!(absolute(Path::new("-rău.mp4")).is_absolute());
        let f = dir.path().join("clip.mp4");
        std::fs::write(&f, b"x").unwrap();
        restrict(&f);
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn lock_serialises_writers_and_is_released() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("index.json");
        std::fs::write(&target, b"0").unwrap();
        let mut threads = Vec::new();
        for _ in 0..8 {
            let t = target.clone();
            threads.push(std::thread::spawn(move || {
                for _ in 0..25 {
                    with_lock(&t, || {
                        let n: u32 = std::fs::read_to_string(&t)?.trim().parse()?;
                        std::fs::write(&t, (n + 1).to_string())?;
                        Ok(())
                    })
                    .unwrap();
                }
            }));
        }
        threads.into_iter().for_each(|t| t.join().unwrap());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "200", "nicio actualizare pierdută");
        assert!(!target.with_extension("lock").exists());
    }
}
