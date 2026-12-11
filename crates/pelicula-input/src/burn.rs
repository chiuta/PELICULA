// SPDX-License-Identifier: Apache-2.0
//! „Arderea” scriptului ASS peste video cu FFmpeg (filtrul `ass`, care cere un FFmpeg construit cu libass).

use anyhow::{bail, Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Numele fix al scriptului în directorul temporar. Fiind simplu (litere și un punct), nu cere nicio protejare în șirul de filtre.
pub const SCRIPT_NAME: &str = "overlay.ass";

/// Argumentele FFmpeg. `video` și `out` trebuie să fie căi absolute, fiindcă FFmpeg rulează cu directorul temporar ca director de lucru.
/// `pad` rotunjește în sus dimensiunile impare (cerință a yuv420p); pentru dimensiuni pare nu schimbă nimic.
pub fn burn_args(video: &Path, out: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = ["-hide_banner", "-nostdin", "-loglevel", "error", "-y", "-i"].iter().map(OsString::from).collect();
    a.push(video.into());
    a.extend(["-vf".into(), format!("ass={SCRIPT_NAME},pad=ceil(iw/2)*2:ceil(ih/2)*2").into()]);
    a.extend(
        ["-map", "0:v:0", "-map", "0:a?", "-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p", "-c:a", "copy"]
            .iter()
            .map(OsString::from),
    );
    a.push(out.into());
    a
}

/// Un nume de program fără director („ffmpeg”) rămâne așa, ca să fie căutat în PATH; orice altceva devine cale absolută.
fn resolve_program(ffmpeg: &Path) -> Result<PathBuf> {
    if ffmpeg.components().count() <= 1 && !ffmpeg.is_absolute() {
        Ok(ffmpeg.to_path_buf())
    } else {
        std::path::absolute(ffmpeg).with_context(|| tr!("Cale FFmpeg nevalidă: {}", ffmpeg.display()).to_string())
    }
}

/// Suprapune scriptul ASS peste `video` și scrie rezultatul în `out`.
/// Video-ul este recodat (libx264, yuv420p, CRF 20); sunetul, dacă există, este copiat neschimbat.
/// Scriptul este scris într-un director temporar privat (0700), șters la sfârșit — și la reușită, și la eroare.
pub fn burn(ffmpeg: &Path, video: &Path, ass_script: &str, out: &Path) -> Result<()> {
    let video_abs = std::path::absolute(video).with_context(|| tr!("Cale video nevalidă: {}", video.display()).to_string())?;
    let out_abs = std::path::absolute(out).with_context(|| tr!("Cale de ieșire nevalidă: {}", out.display()).to_string())?;
    if !video_abs.is_file() {
        bail!("{}", tr!("Fișierul video nu există: {}", video_abs.display()));
    }
    if video_abs == out_abs || matches!((video_abs.canonicalize(), out_abs.canonicalize()), (Ok(a), Ok(b)) if a == b) {
        bail!("{}", tr!("Fișierul de ieșire trebuie să fie diferit de cel de intrare: {}", out_abs.display()));
    }
    let program = resolve_program(ffmpeg)?;

    // tempfile creează directorul cu drepturi 0700 pe Unix și îl șterge la ieșirea din funcție.
    let dir = tempfile::Builder::new().prefix("pelicula-input-").tempdir().context(tr!("Nu am putut crea directorul temporar pentru suprapunere"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).context(tr!("Nu am putut restrânge drepturile directorului temporar"))?;
    }
    std::fs::write(dir.path().join(SCRIPT_NAME), ass_script).context(tr!("Nu am putut scrie scriptul ASS temporar"))?;

    let result = Command::new(&program)
        .args(burn_args(&video_abs, &out_abs))
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output();
    let closed = dir.close();
    let output = result.with_context(|| tr!("Nu am putut porni FFmpeg ({})", program.display()).to_string())?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = err.lines().rev().take(6).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        bail!("{}", tr!("FFmpeg nu a reușit să suprapună clicurile și tastele ({}): {}", output.status, tail.join(" | ")));
    }
    closed.context(tr!("Nu am putut șterge directorul temporar al suprapunerii"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argumentele_nu_contin_cai_in_filtru() {
        let a = burn_args(Path::new("/tmp/ciudat: [nume]', x=1.mp4"), Path::new("/tmp/ieșire;.mp4"));
        let a: Vec<String> = a.iter().map(|s| s.to_string_lossy().into_owned()).collect();
        let vf = &a[a.iter().position(|s| s == "-vf").unwrap() + 1];
        assert_eq!(vf, "ass=overlay.ass,pad=ceil(iw/2)*2:ceil(ih/2)*2");
        assert_eq!(a[a.iter().position(|s| s == "-i").unwrap() + 1], "/tmp/ciudat: [nume]', x=1.mp4");
        assert_eq!(a.last().unwrap(), "/tmp/ieșire;.mp4");
        let joined = a.join(" ");
        for needle in ["-map 0:v:0 -map 0:a?", "-c:v libx264", "-crf 20", "-pix_fmt yuv420p", "-c:a copy", "-nostdin"] {
            assert!(joined.contains(needle), "lipsește {needle}");
        }
    }

    #[test]
    fn programul_simplu_ramane_pentru_path() {
        assert_eq!(resolve_program(Path::new("ffmpeg")).unwrap(), Path::new("ffmpeg"));
        assert!(resolve_program(Path::new("bin/ffmpeg")).unwrap().is_absolute());
        // pe Windows `/usr/bin/…` nu e absolută (lipsește litera de unitate)
        let abs = std::env::temp_dir().join("ffmpeg");
        assert_eq!(resolve_program(&abs).unwrap(), abs);
    }

    #[test]
    fn erori_clare_fara_ffmpeg() {
        let d = tempfile::tempdir().unwrap();
        let v = d.path().join("v.mp4");
        assert!(burn(Path::new("ffmpeg"), &v, "", &d.path().join("o.mp4")).unwrap_err().to_string().contains("nu există"));
        std::fs::write(&v, b"x").unwrap();
        assert!(burn(Path::new("ffmpeg"), &v, "", &v).unwrap_err().to_string().contains("diferit"));
        let e = burn(&d.path().join("nu-exista-ffmpeg"), &v, "", &d.path().join("o.mp4")).unwrap_err();
        assert!(e.to_string().contains("Nu am putut porni FFmpeg"));
    }
}
