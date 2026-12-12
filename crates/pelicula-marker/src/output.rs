// SPDX-License-Identifier: Apache-2.0
use anyhow::{anyhow, Result};
use image::RgbaImage;
use std::path::PathBuf;

pub fn stamp() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // zi civilă din secunde Unix (algoritmul lui Hinnant), fără dependențe
    let (days, secs) = ((t / 86400) as i64, t % 86400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}{m:02}{d:02}_{:02}{:02}{:02}", secs / 3600, secs % 3600 / 60, secs % 60)
}

pub fn save_png(img: &RgbaImage, dir: PathBuf) -> Result<PathBuf> {
    std::fs::create_dir_all(&dir)?;
    let mut p = dir.join(format!("marker_{}.png", stamp()));
    let mut k = 1;
    while p.exists() {
        p = dir.join(format!("marker_{}_{k}.png", stamp()));
        k += 1;
    }
    image::DynamicImage::ImageRgba8(img.clone()).to_rgb8().save(&p)?;
    Ok(p)
}

pub fn copy_to_clipboard(img: &RgbaImage) -> Result<()> {
    let mut cb = arboard::Clipboard::new().map_err(|e| anyhow!("{e}"))?;
    cb.set_image(arboard::ImageData { width: img.width() as usize, height: img.height() as usize, bytes: std::borrow::Cow::Borrowed(img.as_raw()) })
        .map_err(|e| anyhow!("{e}"))
}

/// Trimite imaginea la imprimanta implicită a sistemului (lp pe Linux/macOS, mspaint /pt pe Windows).
pub fn print(img: &RgbaImage) -> Result<()> {
    let tmp = std::env::temp_dir().join(format!("marker_print_{}.png", std::process::id()));
    image::DynamicImage::ImageRgba8(img.clone()).to_rgb8().save(&tmp)?;
    let st =
        if cfg!(windows) { std::process::Command::new("mspaint").arg("/pt").arg(&tmp).status() } else { std::process::Command::new("lp").arg(&tmp).status() };
    match st {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(anyhow!("tipărirea a eșuat ({s})")),
        Err(e) => Err(anyhow!("nu pot porni tipărirea: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_has_date_and_time_shape() {
        let s = stamp();
        assert_eq!(s.len(), 15);
        assert_eq!(&s[8..9], "_");
        assert!(s[..4].parse::<u32>().unwrap() >= 2024);
    }

    #[test]
    fn saving_twice_in_the_same_second_gives_two_files() {
        let d = std::env::temp_dir().join(format!("marker_t_{}", std::process::id()));
        let img = RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
        let a = save_png(&img, d.clone()).unwrap();
        let b = save_png(&img, d.clone()).unwrap();
        assert_ne!(a, b);
        assert!(image::open(&a).is_ok());
        let _ = std::fs::remove_dir_all(d);
    }
}
