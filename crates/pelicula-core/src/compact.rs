// SPDX-License-Identifier: Apache-2.0
//! Recodare „compactă”: același clip, mult mai puțini octeți, la o calitate vizuală apropiată.
//!
//! Optimizatorul este euristic, nu o rețea neuronală: analizează clipul (rezoluție, durată, cât din imagine
//! se schimbă efectiv, cu `mpdecimate`) și alege singur codecul, profilul și parametrii. Un ecran aproape
//! static (demonstrații, cursuri) primește cadre variabile fără dubluri și o cuantizare mai agresivă;
//! un clip cu mișcare multă primește o cuantizare mai prudentă. Opțional: dimensiune țintă în MiB (două treceri).

use crate::quiet_command;
use crate::tr;
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Auto,
    X265,
    X264,
    Av1,
    /// Codificator hardware (NVENC, QSV, AMF sau VideoToolbox), primul disponibil: mai rapid, mai puțin eficient.
    Hw,
}

impl Codec {
    pub fn parse(s: &str) -> Option<Codec> {
        match s.to_ascii_lowercase().as_str() {
            "auto" => Some(Codec::Auto),
            "x265" | "hevc" | "h265" => Some(Codec::X265),
            "x264" | "h264" | "avc" => Some(Codec::X264),
            "av1" => Some(Codec::Av1),
            "hw" | "gpu" => Some(Codec::Hw),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Options {
    pub codec: Codec,
    /// Dimensiunea țintă în MiB; `None` = calitate constantă aleasă automat.
    pub target_mib: Option<u32>,
    /// Reduce zgomotul (utilă pentru cameră); degradează textul fin, deci nu e implicită.
    pub denoise: bool,
    /// Calitate constantă (CRF) impusă; are prioritate față de profilul ales automat. Ignorată când există o dimensiune țintă.
    pub crf: Option<u8>,
    /// Scor perceptual cerut (VMAF 0–100; cu SSIM de rezervă, procent SSIM): programul caută cea mai mare compresie care îl păstrează.
    pub score: Option<f64>,
}

impl Default for Options {
    fn default() -> Options {
        Options { codec: Codec::Auto, target_mib: None, denoise: false, crf: None, score: None }
    }
}

/// Ce știm despre clip.
#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration: f64,
    pub has_audio: bool,
    /// Fracția de cadre eșantionate care aduc imagine nouă (0 = ecran înghețat, 1 = mișcare continuă).
    pub activity: f64,
}

/// Codificatoarele disponibile în FFmpeg-ul găsit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    pub x265: bool,
    pub x264: bool,
    pub av1: bool,
    pub hw: Option<&'static str>,
}

pub fn parse_caps(encoders_output: &str) -> Caps {
    let hw = ["hevc_nvenc", "hevc_qsv", "hevc_amf", "hevc_videotoolbox"].into_iter().find(|n| encoders_output.contains(n));
    Caps { x265: encoders_output.contains("libx265"), x264: encoders_output.contains("libx264"), av1: encoders_output.contains("libsvtav1"), hw }
}

/// Profilul ales și argumentele FFmpeg (fără intrare/ieșire) ale fiecărei treceri.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub codec: Codec,
    pub profile: &'static str,
    /// O trecere (calitate constantă / un singur pas de bitrate) sau două (dimensiune țintă).
    pub passes: Vec<Vec<String>>,
    /// Bitrate-ul video țintă (kbit/s), dacă s-a cerut o dimensiune.
    pub video_kbps: Option<u32>,
}

fn s(x: impl ToString) -> String {
    x.to_string()
}

pub fn parse_duration(stderr: &str) -> Option<f64> {
    let line = stderr.lines().find(|l| l.contains("Duration:"))?;
    let t = line.split("Duration:").nth(1)?.trim().split(',').next()?.trim();
    let mut it = t.split(':');
    let (h, m, sec) = (it.next()?.parse::<f64>().ok()?, it.next()?.parse::<f64>().ok()?, it.next()?.parse::<f64>().ok()?);
    let d = h * 3600.0 + m * 60.0 + sec;
    (d.is_finite() && d > 0.0).then_some(d)
}

pub fn parse_fps(stderr: &str) -> Option<f64> {
    let line = stderr.lines().find(|l| l.contains("Video:"))?;
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    parts.iter().find_map(|p| p.strip_suffix(" fps")?.trim().parse::<f64>().ok()).filter(|f| *f > 0.0 && *f <= 240.0)
}

/// Numără cadrele păstrate de `mpdecimate` (linii `showinfo` cu `n:`).
pub fn count_kept(stderr: &str) -> u64 {
    stderr.lines().filter(|l| l.contains("Parsed_showinfo") && l.contains(" n:")).count() as u64
}

/// Calitatea constantă (CRF) și presetul pentru fiecare profil.
fn profile(activity: f64) -> (&'static str, u8) {
    if activity < 0.12 {
        ("ecran-static", 0)
    } else if activity < 0.5 {
        ("mixt", 1)
    } else {
        ("miscare", 2)
    }
}

/// Rezolvă `Auto` și verifică disponibilitatea codecului cerut.
pub fn pick_codec(want: Codec, caps: &Caps) -> Result<Codec> {
    Ok(match want {
        Codec::Auto => {
            if caps.x265 {
                Codec::X265
            } else if caps.x264 {
                Codec::X264
            } else if caps.av1 {
                Codec::Av1
            } else {
                bail!("{}", tr!("FFmpeg nu are niciun codificator potrivit pentru comprimare (libx265, libx264 sau libsvtav1)"));
            }
        }
        Codec::X265 if caps.x265 => Codec::X265,
        Codec::X264 if caps.x264 => Codec::X264,
        Codec::Av1 if caps.av1 => Codec::Av1,
        Codec::Hw if caps.hw.is_some() => Codec::Hw,
        _ => bail!("{}", tr!("codificatorul cerut nu este disponibil în FFmpeg")),
    })
}

/// Alege codecul, profilul și parametrii. Funcție pură: se testează fără FFmpeg.
pub fn plan(a: &Analysis, o: &Options, caps: &Caps, passlog: &str) -> Result<Plan> {
    let codec = pick_codec(o.codec, caps)?;
    let (name, level) = profile(a.activity);
    let level = level as usize;
    let fps = a.fps.clamp(1.0, 120.0);
    let gop = (fps * 10.0).round() as u32;
    // Filtre: ecranele aproape statice scapă de cadrele duplicate (cadre variabile), clipurile cu cameră pot fi curățate de zgomot.
    let mut vf: Vec<String> = Vec::new();
    if a.activity < 0.5 {
        vf.push(s("mpdecimate=hi=640:lo=320:frac=0.33"));
    }
    if o.denoise {
        vf.push(s("hqdn3d=1.5:1.2:6:5"));
    }
    // dimensiuni pare, necesare pentru yuv420p
    vf.push(s("scale=trunc(iw/2)*2:trunc(ih/2)*2"));
    vf.push(s("format=yuv420p"));
    let mut common: Vec<String> = vec![s("-vf"), vf.join(",")];
    if a.activity < 0.5 {
        common.extend([s("-fps_mode"), s("vfr")]);
    }
    let audio_kbps = if a.has_audio { 96u32 } else { 0 };
    let video_kbps = match o.target_mib {
        Some(mib) if mib > 0 => {
            if a.duration <= 0.0 {
                bail!("{}", tr!("nu pot determina durata clipului"));
            }
            let total_kbps = (mib as f64 * 1024.0 * 1024.0 * 8.0 / a.duration / 1000.0) * 0.96;
            let v = total_kbps - audio_kbps as f64;
            if v < 60.0 {
                bail!("{}", tr!("dimensiunea țintă este prea mică pentru durata clipului"));
            }
            Some(v as u32)
        }
        _ => None,
    };

    let video_pass = |pass: Option<u8>| -> Vec<String> {
        let mut v = common.clone();
        match codec {
            Codec::X265 => {
                let crf = o.crf.unwrap_or([27, 25, 23][level]);
                let preset = ["slow", "slow", "medium"][level];
                let psy = ["1.0", "1.5", "2.0"][level];
                let mut params = format!("aq-mode=3:psy-rd={psy}:rc-lookahead=60:keyint={gop}:min-keyint=1:bframes=6:no-sao=0");
                if let Some(p) = pass {
                    params.push_str(&format!(":pass={p}:stats={passlog}"));
                }
                v.extend([s("-c:v"), s("libx265"), s("-preset"), s(preset), s("-tag:v"), s("hvc1")]);
                match video_kbps {
                    Some(k) => v.extend([s("-b:v"), format!("{k}k")]),
                    None => v.extend([s("-crf"), s(crf)]),
                }
                v.extend([s("-x265-params"), params]);
            }
            Codec::X264 => {
                let crf = o.crf.unwrap_or([23, 21, 19][level]);
                let tune = ["stillimage", "film", "film"][level];
                v.extend([s("-c:v"), s("libx264"), s("-preset"), s("slower"), s("-tune"), s(tune), s("-g"), s(gop), s("-bf"), s(5)]);
                match video_kbps {
                    Some(k) => v.extend([s("-b:v"), format!("{k}k")]),
                    None => v.extend([s("-crf"), s(crf)]),
                }
                if let Some(p) = pass {
                    v.extend([s("-pass"), s(p), s("-passlogfile"), s(passlog)]);
                }
            }
            Codec::Av1 => {
                let crf = o.crf.unwrap_or([36, 34, 31][level]);
                v.extend([s("-c:v"), s("libsvtav1"), s("-preset"), s(5), s("-g"), s(gop)]);
                match video_kbps {
                    Some(k) => v.extend([s("-b:v"), format!("{k}k")]),
                    None => v.extend([s("-crf"), s(crf)]),
                }
                v.extend([s("-svtav1-params"), s("tune=0:enable-overlays=1")]);
            }
            Codec::Hw => {
                let enc = caps.hw.unwrap_or("hevc_nvenc");
                v.extend([s("-c:v"), s(enc), s("-tag:v"), s("hvc1"), s("-g"), s(gop)]);
                let q = [30, 28, 26][level];
                match (enc, video_kbps) {
                    (_, Some(k)) => v.extend([s("-b:v"), format!("{k}k")]),
                    ("hevc_nvenc", None) => v.extend([s("-preset"), s("p6"), s("-rc"), s("vbr"), s("-cq"), s(q), s("-b:v"), s("0")]),
                    ("hevc_qsv", None) => v.extend([s("-global_quality"), s(q)]),
                    ("hevc_videotoolbox", None) => v.extend([s("-q:v"), s(70 - (q - 26) * 3)]),
                    _ => v.extend([s("-rc"), s("cqp"), s("-qp_i"), s(q), s("-qp_p"), s(q + 2)]),
                }
            }
            Codec::Auto => unreachable!(),
        }
        v
    };
    let audio = |pass1: bool| -> Vec<String> {
        if pass1 || !a.has_audio {
            vec![s("-an")]
        } else {
            vec![s("-c:a"), s("aac"), s("-b:a"), s(format!("{audio_kbps}k")), s("-ac"), s(2)]
        }
    };
    let two = video_kbps.is_some() && matches!(codec, Codec::X265 | Codec::X264);
    let passes = if two {
        let mut p1 = video_pass(Some(1));
        p1.extend(audio(true));
        let mut p2 = video_pass(Some(2));
        p2.extend(audio(false));
        p2.extend([s("-movflags"), s("+faststart")]);
        vec![p1, p2]
    } else {
        let mut p = video_pass(None);
        p.extend(audio(false));
        p.extend([s("-movflags"), s("+faststart")]);
        vec![p]
    };
    Ok(Plan { codec, profile: name, passes, video_kbps })
}

fn probe_text(ffmpeg: &Path, file: &Path) -> String {
    quiet_command(ffmpeg)
        .arg("-hide_banner")
        .arg("-i")
        .arg(crate::config::absolute(file))
        .stdin(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stderr).into_owned())
        .unwrap_or_default()
}

/// Analizează clipul: metadate + o trecere rapidă cu `mpdecimate` pe cel mult 10 minute, la 4 cadre/s.
pub fn analyze(ffmpeg: &Path, src: &Path) -> Result<Analysis> {
    let text = probe_text(ffmpeg, src);
    let (size, has_audio) = crate::post::parse_streams(&text);
    let Some((width, height)) = size else { bail!("{}", tr!("fișierul nu conține imagine video")) };
    let Some(duration) = parse_duration(&text) else { bail!("{}", tr!("nu pot determina durata clipului")) };
    let fps = parse_fps(&text).unwrap_or(30.0);
    let sample = duration.min(600.0);
    let out = quiet_command(ffmpeg)
        .args(["-hide_banner", "-nostats", "-t", &sample.to_string(), "-i"])
        .arg(crate::config::absolute(src))
        .args(["-an", "-vf", "fps=4,scale=320:-2,mpdecimate=hi=640:lo=320:frac=0.33,showinfo", "-f", "null", "-"])
        .stdin(Stdio::null())
        .output()?;
    let kept = count_kept(&String::from_utf8_lossy(&out.stderr)) as f64;
    let total = (sample * 4.0).max(1.0);
    Ok(Analysis { width, height, fps, duration, has_audio, activity: (kept / total).clamp(0.0, 1.0) })
}

pub fn detect_caps(ffmpeg: &Path) -> Caps {
    quiet_command(ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .stdin(Stdio::null())
        .output()
        .map(|o| parse_caps(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct Report {
    pub dst: PathBuf,
    pub codec: Codec,
    pub profile: &'static str,
    pub before: u64,
    pub after: u64,
    /// CRF folosit și scorul perceptual măsurat pe fragmente, când s-a cerut `score`.
    pub chosen: Option<crate::perceptual::Choice>,
}

fn run_pass(ffmpeg: &Path, input: &Path, args: &[String], out: &str, cwd: &Path) -> Result<()> {
    let o = quiet_command(ffmpeg)
        .current_dir(cwd)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(crate::config::absolute(input))
        .args(args)
        .arg(out)
        .stdin(Stdio::null())
        .output()?;
    if !o.status.success() {
        bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(())
}

/// Comprimă `src` într-un fișier nou, lângă el (`nume.compact.mp4`).
pub fn compact(ffmpeg: &Path, src: &Path, o: &Options) -> Result<Report> {
    match compact_once(ffmpeg, src, o) {
        // FFmpeg listează codificatoarele hardware chiar și fără placa potrivită: la eșec se trece pe software.
        Err(_) if o.codec == Codec::Hw => compact_once(ffmpeg, src, &Options { codec: Codec::Auto, ..o.clone() }),
        r => r,
    }
}

fn compact_once(ffmpeg: &Path, src: &Path, o: &Options) -> Result<Report> {
    let a = analyze(ffmpeg, src)?;
    let caps = detect_caps(ffmpeg);
    let mut o = o.clone();
    let mut chosen = None;
    if let Some(target) = o.score {
        if o.target_mib.is_none() {
            let codec = pick_codec(o.codec, &caps)?;
            let c = crate::perceptual::choose_crf(ffmpeg, src, &a, codec, target)?;
            o.crf = Some(c.crf);
            chosen = Some(c);
        }
    }
    let o = &o;
    // Statisticile celor două treceri stau într-un director privat, sub un nume relativ simplu: o cale Windows (`C:\...`)
    // ar rupe parametrul x265, care separă valorile cu „:”. Intrarea și ieșirea sunt căi absolute, deci schimbarea
    // directorului de lucru nu le atinge.
    let tmp = crate::PrivateDir::new("pass")?;
    let plan = plan(&a, o, &caps, "pass")?;
    let dst = crate::post::derived(src, "compact", "mp4");
    let last = plan.passes.len() - 1;
    let mut result = Ok(());
    for (i, args) in plan.passes.iter().enumerate() {
        let out = if i == last { dst.to_string_lossy().into_owned() } else { s(if cfg!(windows) { "NUL" } else { "/dev/null" }) };
        let mut full = args.clone();
        if i != last {
            full.extend([s("-f"), s("null")]);
        }
        if let Err(e) = run_pass(ffmpeg, src, &full, &out, tmp.path()) {
            result = Err(e);
            break;
        }
    }
    if let Err(e) = result {
        let _ = std::fs::remove_file(&dst);
        return Err(e);
    }
    let before = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
    let after = std::fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
    // O țintă mai mare decât originalul sau un clip deja foarte comprimat nu trebuie să producă un fișier mai mare.
    if after == 0 || (before > 0 && after >= before) {
        let _ = std::fs::remove_file(&dst);
        bail!("{}", tr!("rezultatul ar ieși mai mare decât originalul ({} → {} octeți); clipul e deja compact", before, after));
    }
    crate::config::restrict(&dst);
    Ok(Report { dst, codec: plan.codec, profile: plan.profile, before, after, chosen })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(activity: f64) -> Analysis {
        Analysis { width: 1920, height: 1080, fps: 30.0, duration: 120.0, has_audio: true, activity }
    }
    const ALL: Caps = Caps { x265: true, x264: true, av1: true, hw: Some("hevc_nvenc") };

    #[test]
    fn static_screen_gets_vfr_and_decimation_and_motion_does_not() {
        let st = plan(&clip(0.05), &Options::default(), &ALL, "log").unwrap();
        assert_eq!(st.profile, "ecran-static");
        assert!(st.passes[0].join(" ").contains("mpdecimate"));
        assert!(st.passes[0].join(" ").contains("-fps_mode vfr"));
        assert!(st.passes[0].join(" ").contains("-crf 27"));
        let mv = plan(&clip(0.9), &Options::default(), &ALL, "log").unwrap();
        assert_eq!(mv.profile, "miscare");
        assert!(!mv.passes[0].join(" ").contains("mpdecimate"));
        assert!(mv.passes[0].join(" ").contains("-crf 23"));
    }

    #[test]
    fn codec_falls_back_in_order_and_errors_when_none() {
        let only264 = Caps { x265: false, x264: true, av1: false, hw: None };
        assert_eq!(plan(&clip(0.3), &Options::default(), &only264, "l").unwrap().codec, Codec::X264);
        let none = Caps::default();
        assert!(plan(&clip(0.3), &Options::default(), &none, "l").is_err());
        let o = Options { codec: Codec::Av1, ..Options::default() };
        assert!(plan(&clip(0.3), &o, &only264, "l").is_err());
    }

    #[test]
    fn target_size_uses_two_passes_and_the_right_bitrate() {
        let o = Options { target_mib: Some(30), ..Options::default() };
        let p = plan(&clip(0.3), &o, &ALL, "pl").unwrap();
        assert_eq!(p.passes.len(), 2);
        // 30 MiB în 120 s ≈ 2097 kb/s total; ×0,96 − 96 audio ≈ 1916 kb/s video
        let k = p.video_kbps.unwrap();
        assert!((1900..1930).contains(&k), "{k}");
        assert!(p.passes[0].join(" ").contains("pass=1"));
        assert!(p.passes[0].contains(&"-an".to_string()));
        assert!(p.passes[1].join(" ").contains("pass=2"));
        assert!(p.passes[1].join(" ").contains("-c:a aac"));
    }

    #[test]
    fn unreasonably_small_targets_are_rejected() {
        let o = Options { target_mib: Some(1), ..Options::default() };
        let mut a = clip(0.3);
        a.duration = 3600.0;
        assert!(plan(&a, &o, &ALL, "l").is_err());
    }

    #[test]
    fn parsers_read_ffmpeg_output() {
        let t = "  Duration: 00:01:23.50, start: 0.000000, bitrate: 900 kb/s\n  Stream #0:0: Video: h264 (High), yuv420p, 1280x720, 25 fps, 25 tbr\n  Stream #0:1: Audio: aac, 44100 Hz";
        assert!((parse_duration(t).unwrap() - 83.5).abs() < 1e-9);
        assert_eq!(parse_fps(t), Some(25.0));
        assert_eq!(count_kept("[Parsed_showinfo_3 @ x] n:   0 pts\n[Parsed_showinfo_3 @ x] n:   1 pts\nnoise"), 2);
        assert!(parse_caps(" V..... libx265 HEVC").x265);
    }

    #[test]
    fn hardware_encoder_is_picked_from_the_list_and_needs_to_exist() {
        let caps = parse_caps(" V....D hevc_qsv Intel\n V....D hevc_nvenc NVIDIA");
        assert_eq!(caps.hw, Some("hevc_nvenc"));
        let o = Options { codec: Codec::Hw, ..Options::default() };
        let p = plan(&clip(0.3), &o, &ALL, "l").unwrap();
        assert!(p.passes[0].join(" ").contains("-c:v hevc_nvenc") && p.passes[0].join(" ").contains("-cq 28"));
        let no_hw = Caps { hw: None, ..ALL };
        assert!(plan(&clip(0.3), &o, &no_hw, "l").is_err());
        assert_eq!(Codec::parse("gpu"), Some(Codec::Hw));
    }

    #[test]
    fn codec_names_parse() {
        assert_eq!(Codec::parse("HEVC"), Some(Codec::X265));
        assert_eq!(Codec::parse("av1"), Some(Codec::Av1));
        assert_eq!(Codec::parse("nu"), None);
    }
}
