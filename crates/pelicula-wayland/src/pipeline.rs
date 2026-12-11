// SPDX-License-Identifier: Apache-2.0
//! Constructori de comenzi (funcții pure) pentru înregistrarea unui nod PipeWire într-un fișier Matroska cu H.264.
//!
//! Cursorul nu apare aici: portalul îl desenează în imagine (modul „embedded”), deci fluxul îl conține deja.

use crate::detect::{CaptureBackend, H264Encoder};
use anyhow::{bail, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::path::Path;

/// Ce trebuie înregistrat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordSpec<'a> {
    /// Identificatorul nodului PipeWire primit de la portal.
    pub node_id: u32,
    /// Numărul descriptorului moștenit de procesul copil (conexiunea PipeWire dată de portal).
    /// `None` = conexiunea implicită la PipeWire, care de regulă NU vede nodurile portalului.
    pub fd: Option<i32>,
    /// Cadre pe secundă, 1–240.
    pub fps: u32,
    /// Debit video în kbit/s, 100–200000.
    pub bitrate_kbps: u32,
    pub output: &'a Path,
}

/// Pune o valoare între ghilimele pentru descrierea unei conducte GStreamer.
///
/// Între ghilimele, spațiile și `!` nu mai au înțeles special. Sunt respinse valorile care nu pot fi
/// citate fără echivoc: cele goale, cele cu ghilimele, bară oblică inversă sau caractere de control.
pub fn gst_quote(value: &str) -> Result<String> {
    if value.is_empty() {
        bail!("{}", tr!("valoare goală într-o conductă GStreamer"));
    }
    if let Some(c) = value.chars().find(|c| matches!(c, '"' | '\\') || c.is_control()) {
        bail!("valoarea «{}» conține caracterul {:?}, care nu poate fi citat sigur într-o conductă GStreamer", value.escape_debug(), c);
    }
    Ok(format!("\"{value}\""))
}

fn check(spec: &RecordSpec) -> Result<String> {
    if !(1..=240).contains(&spec.fps) {
        bail!("{}", tr!("numărul de cadre pe secundă trebuie să fie între 1 și 240 (s-a primit {})", spec.fps));
    }
    if !(100..=200_000).contains(&spec.bitrate_kbps) {
        bail!("{}", tr!("debitul video trebuie să fie între 100 și 200000 kbit/s (s-a primit {})", spec.bitrate_kbps));
    }
    if spec.fd.is_some_and(|fd| fd < 0) {
        bail!("{}", tr!("descriptor de fișier nevalid: {}", spec.fd.unwrap_or_default()));
    }
    let Some(path) = spec.output.to_str() else { bail!("{}", tr!("calea fișierului de ieșire nu este UTF-8 valid")) };
    if !spec.output.is_absolute() {
        bail!("{}", tr!("calea fișierului de ieșire trebuie să fie absolută: {}", path));
    }
    gst_quote(path)
}

/// Argumentele pentru `gst-launch-1.0` (fără numele programului).
///
/// `-e` face ca la SIGINT conducta să primească EOS, astfel încât `matroskamux` să încheie corect fișierul.
/// Fiecare element al conductei este un argument separat; nu trece nimic printr-un interpretor de comenzi.
pub fn gst_launch_args(spec: &RecordSpec, encoder: H264Encoder) -> Result<Vec<String>> {
    let location = check(spec)?;
    let mut a: Vec<String> = vec!["-e".into(), "pipewiresrc".into()];
    if let Some(fd) = spec.fd {
        a.push(format!("fd={fd}"));
    }
    a.push(format!("path={}", spec.node_id));
    a.push("do-timestamp=true".into());
    for s in ["!", "videoconvert", "!", "videorate", "!"] {
        a.push(s.into());
    }
    a.push(format!("video/x-raw,format=I420,framerate={}/1", spec.fps));
    a.push("!".into());
    // Un cadru-cheie la două secunde, ca fișierul să poată fi derulat.
    let gop = spec.fps * 2;
    match encoder {
        H264Encoder::X264 => {
            for s in ["x264enc", "speed-preset=veryfast", "tune=zerolatency"] {
                a.push(s.into());
            }
            a.push(format!("bitrate={}", spec.bitrate_kbps));
            a.push(format!("key-int-max={gop}"));
        }
        H264Encoder::OpenH264 => {
            a.push("openh264enc".into());
            // openh264enc primește debitul în bit/s.
            a.push(format!("bitrate={}", spec.bitrate_kbps * 1000));
            a.push(format!("gop-size={gop}"));
        }
    }
    for s in ["!", "h264parse", "!", "matroskamux", "!", "filesink"] {
        a.push(s.into());
    }
    a.push(format!("location={location}"));
    Ok(a)
}

/// Programul și argumentele pentru unealta aleasă.
pub fn recorder_command(spec: &RecordSpec, backend: CaptureBackend) -> Result<(&'static str, Vec<String>)> {
    match backend {
        CaptureBackend::GstLaunch { encoder } => Ok(("gst-launch-1.0", gst_launch_args(spec, encoder)?)),
    }
}

// Wayland există doar pe Linux; testele folosesc căi POSIX, deci rulează doar pe Unix.
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn spec(path: &str) -> RecordSpec<'_> {
        RecordSpec { node_id: 57, fd: Some(9), fps: 30, bitrate_kbps: 8000, output: Path::new(path) }
    }

    #[test]
    fn conducta_x264() {
        let a = gst_launch_args(&spec("/tmp/film de test.mkv"), H264Encoder::X264).unwrap();
        assert_eq!(
            a.join(" "),
            "-e pipewiresrc fd=9 path=57 do-timestamp=true ! videoconvert ! videorate ! video/x-raw,format=I420,framerate=30/1 ! \
             x264enc speed-preset=veryfast tune=zerolatency bitrate=8000 key-int-max=60 ! h264parse ! matroskamux ! filesink location=\"/tmp/film de test.mkv\""
        );
        // Calea cu spații rămâne un singur argument.
        assert_eq!(a.last().unwrap(), "location=\"/tmp/film de test.mkv\"");
    }

    #[test]
    fn conducta_openh264_si_fara_descriptor() {
        let s = RecordSpec { fd: None, fps: 25, ..spec("/v/a.mkv") };
        let a = gst_launch_args(&s, H264Encoder::OpenH264).unwrap().join(" ");
        assert!(a.starts_with("-e pipewiresrc path=57 do-timestamp=true !"), "{a}");
        assert!(a.contains("openh264enc bitrate=8000000 gop-size=50 ! h264parse"), "{a}");
        assert!(!a.contains("fd="));
    }

    #[test]
    fn valori_respinse() {
        for rea in ["/tmp/a\"b.mkv", "/tmp/a\\b.mkv", "/tmp/a\nb.mkv", "relativ.mkv", ""] {
            assert!(gst_launch_args(&spec(rea), H264Encoder::X264).is_err(), "{rea:?} ar fi trebuit respinsă");
        }
        assert!(gst_launch_args(&RecordSpec { fps: 0, ..spec("/a.mkv") }, H264Encoder::X264).is_err());
        assert!(gst_launch_args(&RecordSpec { fps: 241, ..spec("/a.mkv") }, H264Encoder::X264).is_err());
        assert!(gst_launch_args(&RecordSpec { fd: Some(-1), ..spec("/a.mkv") }, H264Encoder::X264).is_err());
        assert!(gst_launch_args(&RecordSpec { bitrate_kbps: 5, ..spec("/a.mkv") }, H264Encoder::X264).is_err());
    }

    #[test]
    fn caractere_speciale_dar_sigure() {
        // „!”, apostroful, diacriticele și spațiile sunt inofensive între ghilimele.
        let a = gst_launch_args(&spec("/tmp/Înregistrări/a ! b's.mkv"), H264Encoder::X264).unwrap();
        assert_eq!(a.last().unwrap(), "location=\"/tmp/Înregistrări/a ! b's.mkv\"");
        assert_eq!(gst_quote("a b").unwrap(), "\"a b\"");
    }

    #[cfg(unix)]
    #[test]
    fn cale_care_nu_este_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let p = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/\xff.mkv"));
        assert!(gst_launch_args(&RecordSpec { output: p, ..spec("/x") }, H264Encoder::X264).is_err());
    }

    #[test]
    fn comanda_completa() {
        let (prog, args) = recorder_command(&spec("/a.mkv"), CaptureBackend::GstLaunch { encoder: H264Encoder::X264 }).unwrap();
        assert_eq!(prog, "gst-launch-1.0");
        assert_eq!(args[0], "-e");
    }
}
