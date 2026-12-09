// SPDX-License-Identifier: Apache-2.0
//! Detecția sesiunii grafice și a uneltelor externe care pot consuma un nod video PipeWire.

use anyhow::{Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::path::Path;
use std::process::{Command, Stdio};

/// Tipul sesiunii grafice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    /// Sesiune Wayland: captura trece prin portal.
    Wayland,
    /// Sesiune X11: captura clasică (x11grab) funcționează.
    X11,
    /// Nici Wayland, nici X11 (consolă, SSH fără afișaj, alt sistem).
    Unknown,
}

fn non_empty(v: Option<&str>) -> bool {
    v.is_some_and(|s| !s.trim().is_empty())
}

/// Hotărăște tipul sesiunii din valorile `XDG_SESSION_TYPE`, `WAYLAND_DISPLAY` și `DISPLAY`.
///
/// `WAYLAND_DISPLAY` are întâietate față de `DISPLAY`, fiindcă pe Wayland `DISPLAY` este de obicei setat de XWayland.
pub fn detect_session(xdg_session_type: Option<&str>, wayland_display: Option<&str>, display: Option<&str>) -> SessionKind {
    let kind = xdg_session_type.map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    if kind == "wayland" || non_empty(wayland_display) {
        SessionKind::Wayland
    } else if kind == "x11" || non_empty(display) {
        SessionKind::X11
    } else {
        SessionKind::Unknown
    }
}

/// [`detect_session`] aplicat pe mediul procesului curent. Pe alte sisteme decât Linux întoarce `Unknown`.
pub fn session_from_env() -> SessionKind {
    if !cfg!(target_os = "linux") {
        return SessionKind::Unknown;
    }
    let var = |k: &str| std::env::var(k).ok();
    detect_session(var("XDG_SESSION_TYPE").as_deref(), var("WAYLAND_DISPLAY").as_deref(), var("DISPLAY").as_deref())
}

/// Codificatorul H.264 din GStreamer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum H264Encoder {
    /// `x264enc` (gst-plugins-ugly).
    X264,
    /// `openh264enc` (gst-plugins-bad); rezervă acolo unde x264 lipsește.
    OpenH264,
}

/// Unealta externă care consumă nodul PipeWire.
///
/// Există deocamdată o singură variantă: documentația FFmpeg (ramura principală, decembrie 2026) nu descrie
/// niciun dispozitiv sau filtru de intrare PipeWire, deci nu se construiește nicio comandă FFmpeg pe ghicite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CaptureBackend {
    /// `gst-launch-1.0` cu `pipewiresrc`.
    GstLaunch { encoder: H264Encoder },
}

/// Ce s-a găsit pe sistem. Se completează cu [`probe_system`] sau de mână, în teste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemProbe {
    pub session: SessionKind,
    /// `gst-launch-1.0` poate fi pornit.
    pub gst_launch: bool,
    /// Elementul `pipewiresrc` (pachetul gstreamer-pipewire).
    pub pipewiresrc: bool,
    pub x264enc: bool,
    pub openh264enc: bool,
    /// `videoconvert`, `videorate`, `h264parse` și `matroskamux` — toate patru.
    pub base_elements: bool,
    /// FFmpeg-ul instalat listează o intrare PipeWire (doar informativ; nu este folosită).
    pub ffmpeg_pipewire: bool,
    /// Modulul a fost compilat cu `--features portal`.
    pub portal_compiled: bool,
}

/// Interpretează rezultatul `gst-inspect-1.0 ELEMENT`: cod de ieșire zero și o descriere a fabricii.
///
/// Pentru un element lipsă unealta scrie „No such element or plugin” și iese cu cod nenul.
pub fn gst_inspect_reports_element(exit_ok: bool, stdout: &str) -> bool {
    exit_ok && !stdout.contains("No such element") && (stdout.contains("Factory Details") || stdout.contains("Plugin Details"))
}

/// Caută o intrare PipeWire în ieșirile `ffmpeg -hide_banner -devices` și `ffmpeg -hide_banner -filters`.
///
/// La dispozitive contează doar cele cu demultiplexare (`D`), la filtre doar sursele (`|->V`), ca să nu
/// fie luată drept intrare o eventuală ieșire. Liniile au forma „steaguri nume descriere”.
pub fn ffmpeg_lists_pipewire(devices: &str, filters: &str) -> bool {
    let device = devices.lines().any(|l| {
        let mut it = l.split_whitespace();
        matches!((it.next(), it.next()), (Some(flags), Some(name)) if flags.len() <= 2 && flags.starts_with('D') && name.split(',').any(|n| n.contains("pipewire")))
    });
    let filter = filters.lines().any(|l| {
        let mut it = l.split_whitespace();
        matches!((it.next(), it.next(), it.next()), (Some(_), Some(name), Some(io)) if name.contains("pipewire") && io.starts_with("|->"))
    });
    device || filter
}

/// Alege unealta de captură din ce s-a găsit; `None` dacă lipsește ceva obligatoriu.
pub fn choose_backend(p: &SystemProbe) -> Option<CaptureBackend> {
    if !(p.gst_launch && p.pipewiresrc && p.base_elements) {
        return None;
    }
    if p.x264enc {
        Some(CaptureBackend::GstLaunch { encoder: H264Encoder::X264 })
    } else if p.openh264enc {
        Some(CaptureBackend::GstLaunch { encoder: H264Encoder::OpenH264 })
    } else {
        None
    }
}

/// Explică, în română, ce lipsește pentru captura pe Wayland. Listă goală = totul este pregătit.
pub fn diagnose(p: &SystemProbe) -> Vec<String> {
    let mut out = Vec::new();
    match p.session {
        SessionKind::Wayland => {}
        SessionKind::X11 => out.push("Sesiunea este X11, nu Wayland: folosiți captura X11 obișnuită; portalul nu este necesar.".to_string()),
        SessionKind::Unknown => out.push("Nu s-a găsit nicio sesiune grafică (XDG_SESSION_TYPE, WAYLAND_DISPLAY și DISPLAY lipsesc).".to_string()),
    }
    if !p.portal_compiled {
        out.push("PELICULA a fost compilată fără sprijin pentru portal: recompilați cu `--features portal`.".to_string());
    }
    if !p.gst_launch {
        out.push("Lipsește programul `gst-launch-1.0` (pachetul gstreamer1.0-tools / gstreamer1).".to_string());
    }
    if !p.pipewiresrc {
        out.push("Lipsește elementul GStreamer `pipewiresrc` (pachetul gstreamer1.0-pipewire / pipewire-gstreamer).".to_string());
    }
    if !p.base_elements {
        out.push(
            "Lipsesc elemente GStreamer de bază (`videoconvert`, `videorate`, `h264parse`, `matroskamux`): instalați gstreamer1.0-plugins-base, -good și -bad."
                .to_string(),
        );
    }
    if !p.x264enc && !p.openh264enc {
        out.push(
            "Lipsește un codificator H.264 pentru GStreamer: `x264enc` (gstreamer1.0-plugins-ugly) sau `openh264enc` (gstreamer1.0-plugins-bad).".to_string(),
        );
    }
    if !out.is_empty() && p.ffmpeg_pipewire {
        out.push("Notă: FFmpeg-ul instalat anunță o intrare PipeWire, dar PELICULA nu o folosește încă (nu este descrisă în documentația FFmpeg).".to_string());
    }
    out
}

fn run_capture(program: &str, args: &[&str]) -> Option<(bool, String)> {
    let o = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some((o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned()))
}

fn has_element(name: &str) -> bool {
    run_capture("gst-inspect-1.0", &[name]).is_some_and(|(ok, text)| gst_inspect_reports_element(ok, &text))
}

/// Cercetează sistemul curent pornind `gst-launch-1.0 --version`, `gst-inspect-1.0 …` și `ffmpeg -devices/-filters`.
pub fn probe_system() -> SystemProbe {
    let gst_launch = run_capture("gst-launch-1.0", &["--version"]).is_some_and(|(ok, _)| ok);
    let devices = run_capture("ffmpeg", &["-hide_banner", "-devices"]).map(|(_, t)| t).unwrap_or_default();
    let filters = run_capture("ffmpeg", &["-hide_banner", "-filters"]).map(|(_, t)| t).unwrap_or_default();
    SystemProbe {
        session: session_from_env(),
        gst_launch,
        pipewiresrc: has_element("pipewiresrc"),
        x264enc: has_element("x264enc"),
        openh264enc: has_element("openh264enc"),
        base_elements: ["videoconvert", "videorate", "h264parse", "matroskamux"].iter().all(|e| has_element(e)),
        ffmpeg_pipewire: ffmpeg_lists_pipewire(&devices, &filters),
        portal_compiled: cfg!(all(feature = "portal", target_os = "linux")),
    }
}

/// Unealta de captură disponibilă pe sistemul curent.
pub fn detect_backend() -> Option<CaptureBackend> {
    choose_backend(&probe_system())
}

/// Citește jetonul de restaurare păstrat de la ultima înregistrare; `None` dacă fișierul lipsește sau este gol.
pub fn load_restore_token(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let token = text.trim();
    (!token.is_empty() && !token.contains(char::is_control)).then(|| token.to_string())
}

/// Păstrează jetonul de restaurare (portalul dă unul nou la fiecare pornire; cel vechi nu mai e valabil).
pub fn save_restore_token(path: &Path, token: &str) -> Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| tr!("nu se poate crea dosarul {}", dir.display()).to_string())?;
    }
    std::fs::write(path, token.trim()).with_context(|| tr!("nu se poate scrie jetonul de restaurare în {}", path.display()).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sesiunea_se_deduce_din_mediu() {
        assert_eq!(detect_session(Some("wayland"), None, None), SessionKind::Wayland);
        assert_eq!(detect_session(Some("Wayland\n"), None, Some(":0")), SessionKind::Wayland);
        // XWayland setează DISPLAY, dar sesiunea rămâne Wayland.
        assert_eq!(detect_session(None, Some("wayland-0"), Some(":0")), SessionKind::Wayland);
        assert_eq!(detect_session(Some("x11"), None, Some(":0")), SessionKind::X11);
        assert_eq!(detect_session(None, Some(""), Some(":1")), SessionKind::X11);
        assert_eq!(detect_session(Some("tty"), None, None), SessionKind::Unknown);
        assert_eq!(detect_session(None, None, Some("  ")), SessionKind::Unknown);
    }

    const INSPECT_OK: &str = "Factory Details:\n  Rank                     primary (256)\n  Long-name                PipeWire source\n  Klass                    Source/Video\n\nPlugin Details:\n  Name                     pipewire\n";

    #[test]
    fn gst_inspect_se_interpreteaza() {
        assert!(gst_inspect_reports_element(true, INSPECT_OK));
        assert!(!gst_inspect_reports_element(false, INSPECT_OK));
        assert!(!gst_inspect_reports_element(false, "No such element or plugin 'pipewiresrc'\n"));
        assert!(!gst_inspect_reports_element(true, ""));
    }

    const DEVICES: &str = "Devices:\n D. = Demuxing supported\n .E = Muxing supported\n --\n DE alsa            ALSA audio output\n D  kmsgrab         KMS screen capture\n DE video4linux2,v4l2 Video4Linux2 output device\n D  x11grab         X11 screen capture, using XCB\n";
    const FILTERS: &str = "Filters:\n  T.. = Timeline support\n ... abench            A->A       Benchmark part of a filtergraph.\n ... testsrc           |->V       Generate test pattern.\n";

    #[test]
    fn ffmpeg_fara_pipewire() {
        assert!(!ffmpeg_lists_pipewire(DEVICES, FILTERS));
        assert!(!ffmpeg_lists_pipewire("", ""));
        // O ieșire (doar E) sau un filtru care nu este sursă nu se pun la socoteală.
        assert!(!ffmpeg_lists_pipewire("  E pipewire        PipeWire output\n", " ... pipewiresink      V->|       Sink.\n"));
        // Cuvântul apare doar în descriere.
        assert!(!ffmpeg_lists_pipewire(" D  foo             uses pipewire internally\n", ""));
    }

    #[test]
    fn ffmpeg_cu_pipewire() {
        assert!(ffmpeg_lists_pipewire(&format!("{DEVICES} D  pipewiregrab    PipeWire screen capture\n"), FILTERS));
        assert!(ffmpeg_lists_pipewire(DEVICES, &format!("{FILTERS} ... pipewiregrab      |->V       Capture screen through PipeWire.\n")));
    }

    fn complete() -> SystemProbe {
        SystemProbe {
            session: SessionKind::Wayland,
            gst_launch: true,
            pipewiresrc: true,
            x264enc: true,
            openh264enc: false,
            base_elements: true,
            ffmpeg_pipewire: false,
            portal_compiled: true,
        }
    }

    #[test]
    fn alegerea_uneltei() {
        assert_eq!(choose_backend(&complete()), Some(CaptureBackend::GstLaunch { encoder: H264Encoder::X264 }));
        let p = SystemProbe { x264enc: false, openh264enc: true, ..complete() };
        assert_eq!(choose_backend(&p), Some(CaptureBackend::GstLaunch { encoder: H264Encoder::OpenH264 }));
        assert_eq!(choose_backend(&SystemProbe { x264enc: false, ..complete() }), None);
        assert_eq!(choose_backend(&SystemProbe { pipewiresrc: false, ..complete() }), None);
        assert_eq!(choose_backend(&SystemProbe { gst_launch: false, ..complete() }), None);
        assert_eq!(choose_backend(&SystemProbe { base_elements: false, ..complete() }), None);
        // FFmpeg cu PipeWire nu ține loc de GStreamer.
        assert_eq!(choose_backend(&SystemProbe { gst_launch: false, ffmpeg_pipewire: true, ..complete() }), None);
    }

    #[test]
    fn diagnosticul_spune_ce_lipseste() {
        assert!(diagnose(&complete()).is_empty());
        let gol = SystemProbe {
            session: SessionKind::Unknown,
            gst_launch: false,
            pipewiresrc: false,
            x264enc: false,
            openh264enc: false,
            base_elements: false,
            ffmpeg_pipewire: true,
            portal_compiled: false,
        };
        let d = diagnose(&gol).join("\n");
        for cuvant in ["sesiune grafică", "--features portal", "gst-launch-1.0", "pipewiresrc", "matroskamux", "x264enc", "FFmpeg"] {
            assert!(d.contains(cuvant), "lipsește «{cuvant}» din:\n{d}");
        }
        let x11 = diagnose(&SystemProbe { session: SessionKind::X11, ..complete() });
        assert_eq!(x11.len(), 1);
        assert!(x11[0].contains("X11"));
        // Orice lipsă înseamnă că nu există unealtă, și invers.
        assert_eq!(choose_backend(&gol), None);
    }

    #[test]
    fn cercetarea_sistemului_nu_cade() {
        let p = probe_system();
        assert_eq!(choose_backend(&p).is_none(), !(p.gst_launch && p.pipewiresrc && p.base_elements && (p.x264enc || p.openh264enc)));
    }

    #[test]
    fn jetonul_se_pastreaza() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("sub").join("jeton.txt");
        assert_eq!(load_restore_token(&f), None);
        save_restore_token(&f, " abc-123 \n").unwrap();
        assert_eq!(load_restore_token(&f).as_deref(), Some("abc-123"));
        save_restore_token(&f, "").unwrap();
        assert_eq!(load_restore_token(&f), None);
    }
}
