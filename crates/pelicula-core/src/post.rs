// SPDX-License-Identifier: Apache-2.0
//! Prelucrări după înregistrare: tăiere, GIF, conversie, extragere audio,
//! miniatură și transcriere locală (opțional, printr-un executabil whisper.cpp).

use crate::config::Settings;
use crate::quiet_command;
use crate::tr;
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

fn run(ffmpeg: &Path, args: &[String]) -> Result<()> {
    let out = quiet_command(ffmpeg).args(["-hide_banner", "-loglevel", "error", "-y"]).args(args).stdin(Stdio::null()).output()?;
    if !out.status.success() {
        bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    // Ultimul argument este fișierul rezultat: rămâne privat, ca și originalul.
    if let Some(dst) = args.last() {
        crate::config::restrict(Path::new(dst));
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
    if !(start.is_finite() && end.is_finite() && start >= 0.0 && end > start) {
        bail!("{}", tr!("interval invalid: sfârșitul trebuie să fie după început (valori finite, în secunde)"));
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

/// Filtrul care păstrează doar intervalele date (secunde) și le lipește în ordine; `audio` adaugă și pista audio.
pub fn cut_graph(keep: &[(f64, f64)], audio: bool) -> String {
    let mut g = String::new();
    for (i, (a, b)) in keep.iter().enumerate() {
        g.push_str(&format!("[0:v]trim=start={a:.3}:end={b:.3},setpts=PTS-STARTPTS[v{i}];"));
        if audio {
            g.push_str(&format!("[0:a]atrim=start={a:.3}:end={b:.3},asetpts=PTS-STARTPTS[a{i}];"));
        }
    }
    for i in 0..keep.len() {
        g.push_str(&format!("[v{i}]"));
        if audio {
            g.push_str(&format!("[a{i}]"));
        }
    }
    g.push_str(&format!("concat=n={}:v=1:a={}[v]", keep.len(), u8::from(audio)));
    if audio {
        g.push_str("[a]");
    }
    g
}

/// Păstrează doar intervalele date (începutul, sfârșitul în secunde, în ordinea dorită) și le lipește într-un clip nou:
/// o tăiere cu mai multe segmente, exactă la cadru.
pub fn cut(ffmpeg: &Path, src: &Path, keep: &[(f64, f64)]) -> Result<PathBuf> {
    if keep.is_empty() || keep.iter().any(|(a, b)| !(a.is_finite() && b.is_finite() && *a >= 0.0 && b > a)) {
        bail!("{}", tr!("interval invalid: sfârșitul trebuie să fie după început (valori finite, în secunde)"));
    }
    let (_, audio) = probe_streams(ffmpeg, src);
    let ext = ext_of(src);
    let dst = derived(src, "montat", ext);
    let mut a: Vec<String> = vec!["-i".into(), p(src), "-filter_complex".into(), cut_graph(keep, audio), "-map".into(), "[v]".into()];
    if audio {
        a.extend(["-map".to_string(), "[a]".to_string()]);
    }
    a.extend(video_codec_for(ext));
    if audio {
        a.extend(["-c:a", if ext == "webm" { "libopus" } else { "aac" }].map(String::from));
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
        // Animații fără sunet, redate direct de browsere și de programele de mesagerie.
        "apng" => a.extend(["-vf", "fps=12", "-an", "-plays", "0", "-f", "apng"].map(String::from)),
        "webp" => a.extend(["-vf", "fps=15", "-an", "-c:v", "libwebp", "-q:v", "70", "-loop", "0"].map(String::from)),
        _ => bail!("{}", tr!("format necunoscut: {}", ext)),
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
        bail!("{}", tr!("viteza trebuie să fie între 0,25 și 4"));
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
    let bin = settings.whisper_bin.clone().ok_or_else(|| anyhow!("{}", tr!("indicați în Setări executabilul whisper-cli")))?;
    let model = settings.whisper_model.clone().ok_or_else(|| anyhow!("{}", tr!("indicați în Setări modelul Whisper (.bin)")))?;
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
    let out = out.map_err(|e| anyhow!("{}", tr!("nu pot porni {}: {}", bin.display(), e)))?;
    let vtt = PathBuf::from(format!("{}.vtt", base.to_string_lossy()));
    if !out.status.success() || !vtt.exists() {
        bail!("{}", tr!("transcrierea a eșuat: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")));
    }
    Ok(vtt)
}

/// Dimensiunea primului flux video și dacă există sunet, din diagnosticul `ffmpeg -i`.
pub fn parse_streams(stderr: &str) -> (Option<(u32, u32)>, bool) {
    let mut size = None;
    let mut audio = false;
    for line in stderr.lines().filter(|l| l.contains("Stream #")) {
        if line.contains("Audio:") {
            audio = true;
        }
        if line.contains("Video:") && size.is_none() {
            size = line.split([' ', ',']).find_map(|tok| {
                let (w, h) = tok.split_once('x')?;
                let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
                (w >= 16 && h >= 16).then_some((w, h))
            });
        }
    }
    (size, audio)
}

pub fn probe_streams(ffmpeg: &Path, file: &Path) -> (Option<(u32, u32)>, bool) {
    quiet_command(ffmpeg)
        .arg("-hide_banner")
        .arg("-i")
        .arg(crate::config::absolute(file))
        .output()
        .map(|o| parse_streams(&String::from_utf8_lossy(&o.stderr)))
        .unwrap_or((None, false))
}

fn video_codec_for(ext: &str) -> Vec<String> {
    match ext {
        "webm" => ["-c:v", "libvpx-vp9", "-crf", "28", "-b:v", "0", "-row-mt", "1"].map(String::from).to_vec(),
        _ => ["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p"].map(String::from).to_vec(),
    }
}

fn ext_of(src: &Path) -> &str {
    src.extension().and_then(|e| e.to_str()).unwrap_or("mp4")
}

/// Estompează definitiv o zonă pe toată durata clipului (o parolă, un e-mail, o față).
pub fn blur_region(ffmpeg: &Path, src: &Path, r: crate::ffmpeg::Rect) -> Result<PathBuf> {
    let (Some((vw, vh)), _) = probe_streams(ffmpeg, src) else { bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
    let x = (r.x.max(0) as u32).min(vw.saturating_sub(4));
    let y = (r.y.max(0) as u32).min(vh.saturating_sub(4));
    let w = r.w.min(vw - x).max(4) & !1;
    let h = r.h.min(vh - y).max(4) & !1;
    let dst = derived(src, "estompat", ext_of(src));
    // Culoarea medie a zonei, mărită la loc: nu rămâne niciun detaliu de reconstituit.
    let fc = format!("[0:v]crop={w}:{h}:{x}:{y},scale=8:8:flags=area,scale={w}:{h}:flags=bilinear,boxblur=4:1[b];[0:v][b]overlay={x}:{y}[v]");
    let mut a: Vec<String> = vec!["-i".into(), p(src), "-filter_complex".into(), fc, "-map".into(), "[v]".into(), "-map".into(), "0:a?".into()];
    a.extend(video_codec_for(ext_of(src)));
    a.extend(["-c:a".to_string(), "copy".to_string(), p(&dst)]);
    run(ffmpeg, &a)?;
    Ok(dst)
}

/// Suprapune o siglă (imagine) într-un colț, la 15 % din lățimea clipului.
pub fn watermark(ffmpeg: &Path, src: &Path, image: &Path, opacity: f32) -> Result<PathBuf> {
    if !image.is_file() {
        bail!("{}", tr!("imaginea nu există: {}", image.display()));
    }
    let (Some((vw, _)), _) = probe_streams(ffmpeg, src) else { bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
    let ww = ((vw * 15 / 100).max(32)) & !1;
    let dst = derived(src, "sigla", ext_of(src));
    let fc = format!("[1:v]scale={ww}:-1,format=rgba,colorchannelmixer=aa={:.2}[w];[0:v][w]overlay=W-w-16:16[v]", opacity.clamp(0.05, 1.0));
    let mut a: Vec<String> =
        vec!["-i".into(), p(src), "-i".into(), p(image), "-filter_complex".into(), fc, "-map".into(), "[v]".into(), "-map".into(), "0:a?".into()];
    a.extend(video_codec_for(ext_of(src)));
    a.extend(["-c:a".to_string(), "copy".to_string(), p(&dst)]);
    run(ffmpeg, &a)?;
    Ok(dst)
}

/// Arde subtitrările (.vtt sau .srt) în imagine. Fișierul este copiat cu un
/// nume simplu într-un dosar privat și FFmpeg rulează acolo: astfel calea nu
/// trebuie „scăpată” în sintaxa filtrelor.
pub fn burn_subtitles(ffmpeg: &Path, src: &Path, subs: &Path) -> Result<PathBuf> {
    let ext = subs.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !subs.is_file() || !matches!(ext.as_str(), "vtt" | "srt") {
        bail!("{}", tr!("am nevoie de un fișier de subtitrări .vtt sau .srt existent"));
    }
    let work = crate::config::private_tmp()?.join(format!("sub-{}", crate::random_hex(4)));
    std::fs::create_dir_all(&work)?;
    let local = format!("s.{ext}");
    std::fs::copy(subs, work.join(&local))?;
    let dst = derived(src, "subtitrat", ext_of(src));
    let mut a: Vec<String> =
        vec!["-hide_banner".into(), "-loglevel".into(), "error".into(), "-y".into(), "-i".into(), p(src), "-vf".into(), format!("subtitles={local}")];
    a.extend(video_codec_for(ext_of(src)));
    a.extend(["-c:a".to_string(), "copy".to_string(), p(&dst)]);
    let out = quiet_command(ffmpeg).args(&a).current_dir(&work).stdin(Stdio::null()).output();
    let _ = std::fs::remove_dir_all(&work);
    let out = out?;
    if !out.status.success() {
        bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    crate::config::restrict(&dst);
    Ok(dst)
}

/// Curăță sunetul: reduce zgomotul de fond și/sau aduce volumul la un nivel standard.
pub fn audio_fix(ffmpeg: &Path, src: &Path, denoise: bool, normalize: bool) -> Result<PathBuf> {
    let mut af: Vec<&str> = Vec::new();
    if denoise {
        af.extend(["highpass=f=80", "afftdn=nf=-25"]);
    }
    if normalize {
        af.push("loudnorm=I=-16:TP=-1.5:LRA=11");
    }
    if af.is_empty() {
        bail!("{}", tr!("alegeți cel puțin una dintre reducerea zgomotului și normalizare"));
    }
    if !probe_streams(ffmpeg, src).1 {
        bail!("{}", tr!("clipul nu are sunet"));
    }
    let ext = ext_of(src);
    let dst = derived(src, "sunet", ext);
    let codec = if matches!(ext, "webm" | "opus" | "ogg") { "libopus" } else { "aac" };
    run(
        ffmpeg,
        &["-i".into(), p(src), "-c:v".into(), "copy".into(), "-af".into(), af.join(","), "-c:a".into(), codec.into(), "-b:a".into(), "160k".into(), p(&dst)],
    )?;
    Ok(dst)
}

/// Culoare „RRGGBB” validată (nu ajunge text liber în graficul de filtre).
pub fn parse_hex_color(hex: &str) -> Result<[u8; 3]> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("{}", tr!("culoarea trebuie scrisă ca RRGGBB, de exemplu 1e293b"));
    }
    let v = u32::from_str_radix(h, 16).map_err(|_| anyhow!("{}", tr!("culoare invalidă")))?;
    Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Încadrează clipul pe un fundal colorat, cu margine (ca la „studio”).
pub fn frame(ffmpeg: &Path, src: &Path, padding_percent: u32, color: &str) -> Result<PathBuf> {
    let c = parse_hex_color(color)?;
    let k = 1.0 + 2.0 * padding_percent.clamp(1, 40) as f32 / 100.0;
    let dst = derived(src, "incadrat", ext_of(src));
    let vf = format!("pad=ceil(iw*{k:.2}/2)*2:ceil(ih*{k:.2}/2)*2:(ow-iw)/2:(oh-ih)/2:color=0x{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let mut a: Vec<String> = vec!["-i".into(), p(src), "-vf".into(), vf];
    a.extend(video_codec_for(ext_of(src)));
    a.extend(["-c:a".to_string(), "copy".to_string(), p(&dst)]);
    run(ffmpeg, &a)?;
    Ok(dst)
}

/// Lipește mai multe clipuri într-unul singur (MP4). Clipurile sunt aduse la
/// dimensiunea primului; sunetul se păstrează doar dacă îl au toate.
pub fn join(ffmpeg: &Path, parts: &[PathBuf]) -> Result<PathBuf> {
    if parts.len() < 2 {
        bail!("{}", tr!("pentru lipire este nevoie de cel puțin două clipuri"));
    }
    let probes: Vec<(Option<(u32, u32)>, bool)> = parts.iter().map(|f| probe_streams(ffmpeg, f)).collect();
    let Some((w, h)) = probes[0].0 else { bail!("{}", tr!("primul fișier nu are imagine")) };
    if probes.iter().any(|(size, _)| size.is_none()) {
        bail!("{}", tr!("toate fișierele trebuie să aibă imagine"));
    }
    let (w, h) = (w & !1, h & !1);
    let with_audio = probes.iter().all(|(_, a)| *a);
    let mut a: Vec<String> = Vec::new();
    let mut fc = String::new();
    let mut inputs = String::new();
    for (i, f) in parts.iter().enumerate() {
        a.extend(["-i".to_string(), p(f)]);
        fc.push_str(&format!(
            "[{i}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=30,format=yuv420p[v{i}];"
        ));
        inputs.push_str(&format!("[v{i}]"));
        if with_audio {
            fc.push_str(&format!("[{i}:a]aformat=sample_rates=48000:channel_layouts=stereo[a{i}];"));
            inputs.push_str(&format!("[a{i}]"));
        }
    }
    fc.push_str(&format!("{inputs}concat=n={}:v=1:a={}[v]{}", parts.len(), u8::from(with_audio), if with_audio { "[a]" } else { "" }));
    let dst = derived(&parts[0], "lipit", "mp4");
    a.extend(["-filter_complex".to_string(), fc, "-map".to_string(), "[v]".to_string()]);
    if with_audio {
        a.extend(["-map", "[a]", "-c:a", "aac", "-b:a", "160k"].map(String::from));
    }
    a.extend(video_codec_for("mp4"));
    a.extend(["-movflags".to_string(), "+faststart".to_string(), p(&dst)]);
    run(ffmpeg, &a)?;
    Ok(dst)
}

#[cfg(test)]
mod tests {
    #[test]
    fn cut_graph_concatenates_the_kept_ranges() {
        let g = super::cut_graph(&[(1.0, 2.5), (10.0, 12.0)], true);
        assert!(g.contains("trim=start=1.000:end=2.500") && g.contains("atrim=start=10.000:end=12.000"));
        assert!(g.ends_with("concat=n=2:v=1:a=1[v][a]"));
        assert!(super::cut_graph(&[(0.0, 1.0)], false).ends_with("[v0]concat=n=1:v=1:a=0[v]"));
    }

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
    fn stream_probing_and_color_validation() {
        let t = "  Stream #0:0: Video: h264 (High), yuv420p(progressive), 1280x720 [SAR 1:1 DAR 16:9], 30 fps\n  Stream #0:1: Audio: aac, 48000 Hz, stereo";
        assert_eq!(parse_streams(t), (Some((1280, 720)), true));
        assert_eq!(parse_streams("  Stream #0:0: Audio: opus"), (None, true));
        assert_eq!(parse_hex_color("#1E293b").unwrap(), [0x1e, 0x29, 0x3b]);
        assert!(parse_hex_color("red:x=1").is_err());
        let none = Path::new("/inexistent/ffmpeg");
        assert!(join(none, &[PathBuf::from("a.mp4")]).is_err());
        assert!(audio_fix(none, Path::new("a.mp4"), false, false).is_err());
    }

    #[test]
    fn invalid_ranges_are_rejected_before_running() {
        let none = Path::new("/inexistent/ffmpeg");
        assert!(trim(none, Path::new("a.mp4"), 5.0, 2.0, false).is_err());
        assert!(!p(Path::new("-opțiune.mp4")).starts_with('-'));
        assert!(speed(none, Path::new("a.mp4"), 9.0).is_err());
    }
}
