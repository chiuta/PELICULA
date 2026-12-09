// SPDX-License-Identifier: Apache-2.0
//! Prelucrări după înregistrare: tăiere, GIF, conversie, extragere audio,
//! miniatură și transcriere locală (opțional, printr-un executabil whisper.cpp).

use crate::config::Settings;
use crate::quiet_command;
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

fn run(ffmpeg: &Path, args: &[String]) -> Result<()> {
    let out = quiet_command(ffmpeg).args(["-hide_banner", "-loglevel", "error", "-y"]).args(args).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        bail!("FFmpeg: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(())
}

/// Cale ca argument FFmpeg: mereu absolută, ca un nume care începe cu „-” să nu fie luat drept opțiune.
fn p(path: &Path) -> String {
    crate::config::absolute(path).to_string_lossy().into_owned()
}

/// Nume derivat lângă sursă: `nume.sufix.ext`, fără a suprascrie.
pub fn derived(src: &Path, suffix: &str, ext: &str) -> PathBuf {
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "fisier".into());
    let dir = src.parent().unwrap_or_else(|| Path::new("."));
    let mut out = dir.join(format!("{stem}.{suffix}.{ext}"));
    let mut n = 2;
    while out.exists() {
        out = dir.join(format!("{stem}.{suffix}{n}.{ext}"));
        n += 1;
    }
    out
}

/// Tăiere între două momente (secunde). Implicit exactă la cadru (recodifică);
/// cu `fast` copiază fluxurile, dar începutul se rotunjește la cadrul-cheie anterior.
pub fn trim(ffmpeg: &Path, src: &Path, start: f64, end: f64, fast: bool) -> Result<PathBuf> {
    if !(start >= 0.0 && end > start) {
        bail!("interval invalid: sfârșitul trebuie să fie după început");
    }
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let dst = derived(src, "taiat", ext);
    let mut a: Vec<String> = vec!["-ss".into(), start.to_string(), "-to".into(), end.to_string(), "-i".into(), p(src)];
    if fast {
        a.extend(["-c", "copy", "-avoid_negative_ts", "make_zero"].map(String::from));
    } else {
        match ext {
            "webm" => a.extend(["-c:v", "libvpx-vp9", "-crf", "24", "-b:v", "0", "-row-mt", "1", "-c:a", "libopus"].map(String::from)),
            "mp4" | "mkv" | "mov" | "m4v" => {
                a.extend(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k"].map(String::from))
            }
            _ => {}
        }
        if ext == "mp4" {
            a.extend(["-movflags", "+faststart"].map(String::from));
        }
    }
    a.push(p(&dst));
    run(ffmpeg, &a)?;
    Ok(dst)
}

/// GIF animat cu paletă optimizată.
pub fn to_gif(ffmpeg: &Path, src: &Path, fps: u32, width: u32) -> Result<PathBuf> {
    let dst = derived(src, "anim", "gif");
    let vf = format!(
        "fps={},scale={}:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=3",
        fps.clamp(1, 50),
        width.clamp(64, 3840)
    );
    run(ffmpeg, &["-i".into(), p(src), "-filter_complex".into(), vf, p(&dst)])?;
    Ok(dst)
}

/// Conversie în alt container/codec (mp4, webm, mkv).
pub fn convert(ffmpeg: &Path, src: &Path, ext: &str) -> Result<PathBuf> {
    let dst = derived(src, "conv", ext);
    let mut a = vec!["-i".to_string(), p(src)];
    match ext {
        "webm" => a.extend(["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-row-mt", "1", "-c:a", "libopus"].map(String::from)),
        "mp4" => {
            a.extend(["-c:v", "libx264", "-preset", "medium", "-crf", "21", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart"].map(String::from))
        }
        "mkv" => a.extend(["-c", "copy"].map(String::from)),
        _ => bail!("format necunoscut: {ext}"),
    }
    a.push(p(&dst));
    run(ffmpeg, &a)?;
    Ok(dst)
}

pub fn extract_audio(ffmpeg: &Path, src: &Path) -> Result<PathBuf> {
    let dst = derived(src, "audio", "m4a");
    run(ffmpeg, &["-i".into(), p(src), "-vn".into(), "-c:a".into(), "aac".into(), "-b:a".into(), "160k".into(), p(&dst)])?;
    Ok(dst)
}

/// Schimbă viteza (0,25–4×), video și audio.
pub fn speed(ffmpeg: &Path, src: &Path, factor: f64) -> Result<PathBuf> {
    if !(0.25..=4.0).contains(&factor) {
        bail!("viteza trebuie să fie între 0,25 și 4");
    }
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let dst = derived(src, "viteza", ext);
    // atempo acceptă 0,5–2 per instanță; se înlănțuie două.
    let half = factor.sqrt();
    let vf = format!("[0:v]setpts=PTS/{factor}[v]");
    let with_audio = format!("{vf};[0:a]atempo={half},atempo={half}[a]");
    let ok = run(ffmpeg, &["-i".into(), p(src), "-filter_complex".into(), with_audio, "-map".into(), "[v]".into(), "-map".into(), "[a]".into(), p(&dst)]);
    if ok.is_err() {
        run(ffmpeg, &["-i".into(), p(src), "-filter_complex".into(), vf, "-map".into(), "[v]".into(), "-an".into(), p(&dst)])?;
    }
    Ok(dst)
}

/// Păstrează doar ultimele `secs` secunde (copiere de fluxuri; începe la un cadru-cheie).
pub fn keep_tail(ffmpeg: &Path, file: &Path, secs: u32) -> Result<()> {
    let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("mkv");
    let tmp = file.with_extension(format!("coada.{ext}"));
    run(ffmpeg, &["-sseof".into(), format!("-{secs}"), "-i".into(), p(file), "-c".into(), "copy".into(), p(&tmp)])?;
    std::fs::rename(&tmp, file)?;
    Ok(())
}

/// Miniatură PNG luată la o secundă (sau la început).
pub fn thumbnail(ffmpeg: &Path, src: &Path, dst: &Path, width: u32) -> Result<()> {
    let vf = format!("scale={width}:-2");
    run(
        ffmpeg,
        &["-ss".into(), "1".into(), "-i".into(), p(src), "-frames:v".into(), "1".into(), "-vf".into(), vf.clone(), "-update".into(), "1".into(), p(dst)],
    )
    .or_else(|_| run(ffmpeg, &["-i".into(), p(src), "-frames:v".into(), "1".into(), "-vf".into(), vf, "-update".into(), "1".into(), p(dst)]))
}

/// Transcriere locală în subtitrări WebVTT, cu un executabil compatibil
/// whisper.cpp (`whisper-cli`) și un model indicate în Setări. Nimic nu
/// părăsește calculatorul.
pub fn transcribe(settings: &Settings, ffmpeg: &Path, src: &Path, language: &str) -> Result<PathBuf> {
    let bin = settings.whisper_bin.clone().ok_or_else(|| anyhow!("indicați în Setări executabilul whisper-cli"))?;
    let model = settings.whisper_model.clone().ok_or_else(|| anyhow!("indicați în Setări modelul Whisper (.bin)"))?;
    let wav = crate::config::private_tmp()?.join(format!("pelicula-{}.wav", crate::random_hex(6)));
    run(ffmpeg, &["-i".into(), p(src), "-vn".into(), "-ac".into(), "1".into(), "-ar".into(), "16000".into(), "-c:a".into(), "pcm_s16le".into(), p(&wav)])?;
    let base = src.with_extension("");
    let out = quiet_command(&bin)
        .arg("-m")
        .arg(&model)
        .arg("-f")
        .arg(&wav)
        .args(["-l", if language.is_empty() { "auto" } else { language }, "-ovtt", "-of"])
        .arg(&base)
        .stdin(Stdio::null())
        .output();
    let _ = std::fs::remove_file(&wav);
    let out = out.map_err(|e| anyhow!("nu pot porni {}: {e}", bin.display()))?;
    let vtt = PathBuf::from(format!("{}.vtt", base.to_string_lossy()));
    if !out.status.success() || !vtt.exists() {
        bail!("transcrierea a eșuat: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or(""));
    }
    Ok(vtt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_names_do_not_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("clip.mp4");
        let a = derived(&src, "anim", "gif");
        assert_eq!(a.file_name().unwrap(), "clip.anim.gif");
        std::fs::write(&a, b"").unwrap();
        assert_eq!(derived(&src, "anim", "gif").file_name().unwrap(), "clip.anim2.gif");
    }

    #[test]
    fn invalid_ranges_are_rejected_before_running() {
        let none = Path::new("/inexistent/ffmpeg");
        assert!(trim(none, Path::new("a.mp4"), 5.0, 2.0, false).is_err());
        assert!(!p(Path::new("-opțiune.mp4")).starts_with('-'));
        assert!(speed(none, Path::new("a.mp4"), 9.0).is_err());
    }
}
