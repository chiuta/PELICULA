// SPDX-License-Identifier: Apache-2.0
//! Teste cap-coadă cu FFmpeg real: serverul PCM este citit ca intrare și codificat în WAV și AAC.
//! Dacă FFmpeg lipsește, testele se sar (cu un mesaj), nu eșuează.

use pelicula_audio::{PcmFormat, PcmServer, PcmStats, PcmWriter};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const FORMAT: PcmFormat = PcmFormat { sample_rate: 48_000, channels: 2 };
const RATE: usize = 48_000;

fn ffmpeg() -> Option<String> {
    let exe = std::env::var("PELICULA_FFMPEG").unwrap_or_else(|_| "ffmpeg".into());
    let ok = Command::new(&exe).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        eprintln!("SĂRIT: FFmpeg („{exe}”) nu a fost găsit");
    }
    ok.then_some(exe)
}

/// Producător în timp real: sinus de 440 Hz, stereo, în pachete de 10 ms, timp de `duration`.
fn feed_sine(writer: &PcmWriter, duration: Duration) {
    let start = Instant::now();
    let total = (duration.as_secs_f64() * RATE as f64) as u64;
    let mut written = 0u64;
    while written < total {
        let due = ((start.elapsed().as_secs_f64() * RATE as f64) as u64).min(total);
        let mut chunk = Vec::with_capacity((due - written) as usize * 2);
        for n in written..due {
            let s = ((n as f64 * 440.0 * std::f64::consts::TAU / RATE as f64).sin() * 16_000.0) as i16;
            chunk.extend([s, s]);
        }
        writer.write(&chunk);
        written = due;
        thread::sleep(Duration::from_millis(10));
    }
}

/// Decodifică fișierul cu FFmpeg la mono s16le 48 kHz.
fn decode(exe: &str, file: &Path) -> Vec<i16> {
    let out = Command::new(exe)
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(file)
        .args(["-f", "s16le", "-ac", "1", "-ar", "48000", "-"])
        .output()
        .expect("nu pot porni FFmpeg pentru decodificare");
    assert!(out.status.success(), "decodificarea a eșuat: {}", String::from_utf8_lossy(&out.stderr));
    out.stdout.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect()
}

/// Nivelul RMS în dBFS al intervalului [from, to) secunde.
fn rms_db(samples: &[i16], from: f64, to: f64) -> f64 {
    let a = ((from * RATE as f64) as usize).min(samples.len());
    let b = ((to * RATE as f64) as usize).min(samples.len());
    assert!(b > a, "interval gol: {from}–{to} s din {} eșantioane", samples.len());
    let sum: f64 = samples[a..b].iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    let rms = (sum / (b - a) as f64).sqrt() / 32_768.0;
    if rms == 0.0 {
        -120.0
    } else {
        20.0 * rms.log10()
    }
}

/// Sinus ~1 s, tăcere ~1 s, sinus ~1 s, prin FFmpeg real, către `name` cu argumentele de codificare `codec`.
fn record(name: &str, codec: &[&str]) -> Option<(Vec<i16>, PcmStats)> {
    let exe = ffmpeg()?;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(name);
    let server = PcmServer::start(FORMAT).unwrap();
    let mut child = Command::new(&exe)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
        .args(server.ffmpeg_input_args())
        .args(codec)
        .arg(&file)
        .stdin(Stdio::null())
        .spawn()
        .expect("nu pot porni FFmpeg");
    assert!(server.wait_connected(Duration::from_secs(10)), "FFmpeg nu s-a conectat la serverul PCM");
    let begin = Instant::now();
    let writer = server.writer();
    feed_sine(&writer, Duration::from_secs(1));
    thread::sleep(Duration::from_secs(1)); // producătorul tace, ca WASAPI loopback în liniște
    feed_sine(&writer, Duration::from_secs(1));
    let wall = begin.elapsed().as_secs_f64();
    let stats = server.stop();
    let status = child.wait().unwrap();
    assert!(status.success(), "FFmpeg a ieșit cu {status}");

    let samples = decode(&exe, &file);
    let duration = samples.len() as f64 / RATE as f64;
    let (all, first, middle, last) = (rms_db(&samples, 0.0, duration), rms_db(&samples, 0.2, 0.8), rms_db(&samples, 1.3, 1.8), rms_db(&samples, 2.3, 2.8));
    eprintln!("{name}: durată {duration:.3} s (ceas {wall:.3} s), RMS total {all:.1} dB, prima secundă {first:.1} dB, mijloc {middle:.1} dB, ultima {last:.1} dB, {stats:?}");

    assert!((duration - 3.0).abs() <= 0.3, "durată {duration:.3} s, așteptat ≈3 s");
    assert!((duration - wall).abs() <= 0.15, "durata {duration:.3} s nu urmărește ceasul ({wall:.3} s)");
    assert!(all > -30.0, "ieșirea este tăcută: {all:.1} dB");
    assert!(first > -15.0 && last > -15.0, "sinusul lipsește: {first:.1} dB / {last:.1} dB");
    assert!(middle < -60.0, "secunda din mijloc nu este tăcută: {middle:.1} dB");
    assert_eq!(stats.dropped, 0);
    let rate = RATE as u64;
    assert!((rate * 8 / 10..=rate * 12 / 10).contains(&stats.silence_inserted), "liniște inserată: {} cadre", stats.silence_inserted);
    assert!((stats.samples_sent as f64 / RATE as f64 - wall).abs() <= 0.1, "cadre trimise: {}", stats.samples_sent);
    Some((samples, stats))
}

#[test]
fn wav_tine_pasul_cu_ceasul() {
    if let Some((samples, stats)) = record("iesire.wav", &["-c:a", "pcm_s16le"]) {
        // WAV este fără pierderi: fiecare cadru trimis se regăsește în fișier.
        assert_eq!(samples.len() as u64, stats.samples_sent);
    }
}

#[test]
fn aac_in_m4a_tine_pasul_cu_ceasul() {
    record("iesire.m4a", &["-c:a", "aac", "-b:a", "128k"]);
}
