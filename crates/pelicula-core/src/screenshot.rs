// SPDX-License-Identifier: Apache-2.0
//! Capturi de ecran (un singur cadru) și salvarea lor.

use crate::config::Settings;
use crate::ffmpeg::{self, Rect, Target};
use crate::tr;
use crate::{quiet_command, random_hex, screens, Os};
use anyhow::{anyhow, bail, Result};
use image::RgbaImage;
use std::path::Path;

/// Capturează un cadru din ținta dată.
/// Captură fără FFmpeg, prin motorul nativ (X11; pe Windows doar ca rezervă, neverificat).
fn native_capture(display: &str, target: &Target, cursor: bool) -> Result<RgbaImage> {
    let region = match target {
        Target::FullScreen => None,
        Target::Region(r) | Target::Monitor { rect: Some(r), .. } => Some((r.x, r.y, r.w, r.h)),
        _ => bail!("{}", tr!("ținta nu poate fi capturată nativ")),
    };
    let mut grabber = pelicula_native::Grabber::open(display)?;
    grabber.set_draw_cursor(cursor);
    let frame = grabber.grab(region)?;
    RgbaImage::from_raw(frame.width, frame.height, frame.rgba).ok_or_else(|| anyhow!("{}", tr!("cadru nativ invalid")))
}

pub fn capture(settings: &Settings, target: &Target, cursor: bool) -> Result<RgbaImage> {
    let os = Os::current();
    // Pe Linux/X11 captura se face nativ, fără FFmpeg; FFmpeg rămâne rezervă.
    // Pe celelalte sisteme ordinea este inversă (motorul nativ nu a fost încă rulat acolo).
    let native_display = screens::effective_display(&settings.display);
    let simple = matches!(target, Target::FullScreen | Target::Region(_) | Target::Monitor { rect: Some(_), .. });
    if os == Os::Linux && simple {
        if let Ok(img) = native_capture(&native_display, target, cursor) {
            return Ok(img);
        }
    }
    let ffmpeg_path = match ffmpeg::locate(settings) {
        Ok(p) => p,
        Err(e) => {
            return if simple {
                native_capture(&native_display, target, cursor).map_err(|n| anyhow!("{}", tr!("{} Captura nativă a eșuat și ea: {}", e, n)))
            } else {
                Err(e)
            };
        }
    };
    let display = screens::effective_display(&settings.display);
    let mut target = target.clone();
    if let Target::Monitor { index, rect: None } = &target {
        let mons = screens::list_monitors(os, &display, Some(&ffmpeg_path));
        let m = mons.iter().find(|m| m.index == *index).ok_or_else(|| anyhow!("{}", tr!("monitorul {} nu există", index + 1)))?;
        target = Target::Monitor { index: *index, rect: m.rect };
    }
    if os == Os::Linux {
        if let Target::Window(title) = &target {
            let r = screens::linux_window_rect(title, &display).ok_or_else(|| anyhow!("{}", tr!("nu am găsit fereastra „{}”", title)))?;
            target = Target::Region(r);
        }
    }
    let tmp = crate::config::private_tmp()?.join(format!("pelicula-{}.png", random_hex(6)));
    let mut cmd = quiet_command(&ffmpeg_path);
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
    cmd.args(ffmpeg::screen_input_args(os, &target, 30, cursor, &display, ffmpeg::GrabOpts::default())?);
    cmd.args(["-frames:v", "1", "-update", "1"]).arg(&tmp);
    let out = cmd.stdin(std::process::Stdio::null()).output()?;
    if !out.status.success() || !tmp.exists() {
        let _ = std::fs::remove_file(&tmp);
        bail!("{}", tr!("captura a eșuat: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let img = image::open(&tmp).map(|i| i.to_rgba8());
    let _ = std::fs::remove_file(&tmp);
    let mut img = img?;
    if os == Os::MacOs {
        if let Target::Region(r) = &target {
            img = crop(&img, *r);
        }
    }
    Ok(img)
}

/// Fotografie făcută cu camera (sau cu sursa folosită drept cameră), cu efectele din setări.
pub fn camera_photo(settings: &Settings) -> Result<RgbaImage> {
    let ffmpeg_path = ffmpeg::locate(settings)?;
    let tmp = crate::config::private_tmp()?.join(format!("pelicula-{}.png", random_hex(6)));
    let args = ffmpeg::build_photo_args(Os::current(), &settings.webcam_device, &settings.cam_size, settings.cam_fps, &settings.cam_effects, &tmp)?;
    let out = quiet_command(&ffmpeg_path).args(&args).stdin(std::process::Stdio::null()).output()?;
    if !out.status.success() || !tmp.exists() {
        let _ = std::fs::remove_file(&tmp);
        bail!("{}", tr!("fotografia a eșuat: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let img = image::open(&tmp).map(|i| i.to_rgba8());
    let _ = std::fs::remove_file(&tmp);
    Ok(img?)
}

/// Decupează o zonă, limitată la marginile imaginii.
pub fn crop(img: &RgbaImage, r: Rect) -> RgbaImage {
    let x = (r.x.max(0) as u32).min(img.width().saturating_sub(1));
    let y = (r.y.max(0) as u32).min(img.height().saturating_sub(1));
    let w = r.w.min(img.width() - x).max(1);
    let h = r.h.min(img.height() - y).max(1);
    image::imageops::crop_imm(img, x, y, w, h).to_image()
}

/// Salvează ca PNG sau JPEG, după extensie.
pub fn save(img: &RgbaImage, path: &Path) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    save_inner(img, path)?;
    crate::config::restrict(path);
    Ok(())
}

fn save_inner(img: &RgbaImage, path: &Path) -> Result<()> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "jpg" || ext == "jpeg" {
        image::DynamicImage::ImageRgba8(img.clone()).to_rgb8().save(path)?;
    } else {
        img.save(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_is_clamped() {
        let img = RgbaImage::new(100, 50);
        let c = crop(&img, Rect { x: 90, y: 40, w: 500, h: 500 });
        assert_eq!((c.width(), c.height()), (10, 10));
        let c = crop(&img, Rect { x: -5, y: -5, w: 20, h: 20 });
        assert_eq!((c.width(), c.height()), (20, 20));
    }
}
