// SPDX-License-Identifier: Apache-2.0
//! Enumerarea microfoanelor, a surselor de sunet de sistem și a camerelor.

use crate::config::AudioSource;
use crate::{quiet_command, Os};
use anyhow::{anyhow, Result};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Devices {
    pub audio: Vec<String>,
    pub video: Vec<String>,
}

/// Lista DirectShow din `ffmpeg -list_devices true -f dshow -i dummy`
/// (atât formatul nou, cu „(video)”/„(audio)”, cât și cel vechi, pe secțiuni).
pub fn parse_dshow(stderr: &str) -> Devices {
    let mut d = Devices::default();
    let mut section = "";
    for line in stderr.lines() {
        if line.contains("DirectShow video devices") {
            section = "video";
            continue;
        }
        if line.contains("DirectShow audio devices") {
            section = "audio";
            continue;
        }
        if line.contains("Alternative name") {
            continue;
        }
        let Some(a) = line.find('"') else { continue };
        let Some(b) = line[a + 1..].find('"') else { continue };
        let name = line[a + 1..a + 1 + b].to_string();
        let tail = &line[a + 1 + b..];
        let kind = if tail.contains("(video)") {
            "video"
        } else if tail.contains("(audio)") {
            "audio"
        } else {
            section
        };
        match kind {
            "video" => d.video.push(name),
            "audio" => d.audio.push(name),
            _ => {}
        }
    }
    d
}

/// Lista AVFoundation din `ffmpeg -f avfoundation -list_devices true -i ""`.
pub fn parse_avfoundation(stderr: &str) -> Devices {
    let mut d = Devices::default();
    let mut section = "";
    for line in stderr.lines() {
        if line.contains("AVFoundation video devices") {
            section = "video";
            continue;
        }
        if line.contains("AVFoundation audio devices") {
            section = "audio";
            continue;
        }
        let Some(i) = line.rfind("] ") else { continue };
        let name = line[i + 2..].trim().to_string();
        if name.is_empty() || name.starts_with("Capture screen") {
            continue;
        }
        match section {
            "video" => d.video.push(name),
            "audio" => d.audio.push(name),
            _ => {}
        }
    }
    d
}

/// Sursele PulseAudio/PipeWire din `pactl list short sources`.
pub fn parse_pactl_sources(stdout: &str) -> Vec<String> {
    stdout.lines().filter_map(|l| l.split('\t').nth(1)).map(|s| s.to_string()).collect()
}

pub fn list(os: Os, ffmpeg: &Path) -> Devices {
    match os {
        Os::Linux => {
            let audio = quiet_command("pactl")
                .args(["list", "short", "sources"])
                .output()
                .map(|o| parse_pactl_sources(&String::from_utf8_lossy(&o.stdout)))
                .unwrap_or_default();
            let mut video: Vec<String> = std::fs::read_dir("/dev")
                .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path().to_string_lossy().into_owned()).filter(|p| p.starts_with("/dev/video")).collect())
                .unwrap_or_default();
            video.sort();
            Devices { audio, video }
        }
        Os::Windows => quiet_command(ffmpeg)
            .args(["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "dummy"])
            .output()
            .map(|o| parse_dshow(&String::from_utf8_lossy(&o.stderr)))
            .unwrap_or_default(),
        Os::MacOs => quiet_command(ffmpeg)
            .args(["-hide_banner", "-f", "avfoundation", "-list_devices", "true", "-i", ""])
            .output()
            .map(|o| parse_avfoundation(&String::from_utf8_lossy(&o.stderr)))
            .unwrap_or_default(),
    }
}

const LOOPBACK_HINTS: [&str; 7] = ["stereo mix", "mixaj stereo", "virtual-audio-capturer", "cable output", "blackhole", "soundflower", "loopback"];

/// Transformă setarea microfonului în numele de dispozitiv al platformei.
pub fn resolve_mic(os: Os, src: &AudioSource, devices: &Devices) -> Result<Option<String>> {
    Ok(match src {
        AudioSource::Off => None,
        AudioSource::Device(n) => Some(n.clone()),
        AudioSource::Default => Some(match os {
            Os::Linux | Os::MacOs => "default".to_string(),
            Os::Windows => devices
                .audio
                .iter()
                .find(|n| !LOOPBACK_HINTS.iter().any(|h| n.to_lowercase().contains(h)))
                .cloned()
                .ok_or_else(|| anyhow!("nu am găsit niciun microfon"))?,
        }),
    })
}

/// Transformă setarea sunetului de sistem în numele sursei de buclă (loopback).
pub fn resolve_system_audio(os: Os, src: &AudioSource, devices: &Devices) -> Result<Option<String>> {
    Ok(match src {
        AudioSource::Off => None,
        AudioSource::Device(n) => Some(n.clone()),
        AudioSource::Default => Some(match os {
            // Nume special PulseAudio/PipeWire: monitorul ieșirii implicite.
            Os::Linux => "@DEFAULT_MONITOR@".to_string(),
            Os::Windows | Os::MacOs => {
                devices.audio.iter().find(|n| LOOPBACK_HINTS.iter().any(|h| n.to_lowercase().contains(h))).cloned().ok_or_else(|| {
                    anyhow!(
                        "nu am găsit un dispozitiv de buclă pentru sunetul sistemului \
                         (Windows: activați „Stereo Mix” sau instalați un cablu audio virtual; \
                         macOS: instalați BlackHole)"
                    )
                })?
            }
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dshow_new_and_old_formats() {
        let new = "[dshow @ 0x1] \"Integrated Camera\" (video)\n[dshow @ 0x1]   Alternative name \"@device_pnp\"\n\
                   [dshow @ 0x1] \"Microfon (Realtek)\" (audio)\n[dshow @ 0x1] \"Stereo Mix (Realtek)\" (audio)\n";
        let d = parse_dshow(new);
        assert_eq!(d.video, vec!["Integrated Camera"]);
        assert_eq!(d.audio.len(), 2);
        let old = "[dshow @ 1] DirectShow video devices\n[dshow @ 1]  \"USB Cam\"\n[dshow @ 1] DirectShow audio devices\n[dshow @ 1]  \"Mic\"\n";
        let d = parse_dshow(old);
        assert_eq!((d.video.len(), d.audio.len()), (1, 1));
    }

    #[test]
    fn avfoundation_and_defaults() {
        let t = "[AVFoundation indev @ 0x7] AVFoundation video devices:\n[AVFoundation indev @ 0x7] [0] FaceTime HD Camera\n\
                 [AVFoundation indev @ 0x7] [1] Capture screen 0\n[AVFoundation indev @ 0x7] AVFoundation audio devices:\n\
                 [AVFoundation indev @ 0x7] [0] MacBook Pro Microphone\n[AVFoundation indev @ 0x7] [1] BlackHole 2ch\n";
        let d = parse_avfoundation(t);
        assert_eq!(d.video, vec!["FaceTime HD Camera"]);
        assert_eq!(resolve_system_audio(Os::MacOs, &AudioSource::Default, &d).unwrap().unwrap(), "BlackHole 2ch");
        assert_eq!(resolve_system_audio(Os::Linux, &AudioSource::Default, &d).unwrap().unwrap(), "@DEFAULT_MONITOR@");
        assert!(resolve_system_audio(Os::Windows, &AudioSource::Default, &Devices::default()).is_err());
        assert_eq!(resolve_mic(Os::Linux, &AudioSource::Off, &d).unwrap(), None);
    }

    #[test]
    fn pactl() {
        assert_eq!(parse_pactl_sources("0\talsa_out.monitor\tmodule\ts16le\n1\talsa_in\tx\n"), vec!["alsa_out.monitor", "alsa_in"]);
    }
}
