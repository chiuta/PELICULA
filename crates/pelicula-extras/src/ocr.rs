// SPDX-License-Identifier: Apache-2.0
//! Recunoașterea textului (OCR) din capturi, prin programul extern `tesseract`.
//!
//! Programul este opțional la rulare și nu este niciodată legat în executabil: îl pornim ca proces separat,
//! cu intrarea standard închisă, și citim textul de la ieșirea standard. Pe linia de comandă ajung numai calea
//! absolută a imaginii și coduri de limbă validate (litere ASCII, cifre, liniuță de subliniere).

use anyhow::{bail, Context, Result};
use image::RgbaImage;
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Variabila de mediu prin care se poate indica alt executabil `tesseract`.
pub const TESSERACT_ENV: &str = "PELICULA_TESSERACT";

/// Verifică un cod de limbă Tesseract (de exemplu `eng`, `ron`, `chi_sim`).
pub fn validate_language(code: &str) -> Result<()> {
    if code.is_empty() {
        bail!("{}", tr!("cod de limbă gol"));
    }
    if code.len() > 32 || !code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        bail!("{}", tr!("cod de limbă nevalid: „{}” (sunt permise doar litere ASCII, cifre și „_”)", code));
    }
    Ok(())
}

/// Extrage codurile de limbă din ieșirea comenzii `tesseract --list-langs` (rândul de titlu este ignorat).
pub fn parse_language_list(output: &str) -> Vec<String> {
    output.lines().map(str::trim).filter(|l| validate_language(l).is_ok()).map(str::to_string).collect()
}

/// Un executabil `tesseract` anume. [`Tesseract::default`] folosește `$PELICULA_TESSERACT` sau, în lipsă,
/// `tesseract` din `PATH`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tesseract {
    exe: PathBuf,
}

impl Default for Tesseract {
    fn default() -> Self {
        let exe = std::env::var_os(TESSERACT_ENV).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("tesseract"));
        Self { exe }
    }
}

impl Tesseract {
    /// Folosește executabilul indicat (util și la teste).
    pub fn with_exe(exe: impl Into<PathBuf>) -> Self {
        Self { exe: exe.into() }
    }

    pub fn exe(&self) -> &Path {
        &self.exe
    }

    fn run(&self, args: &[&std::ffi::OsStr]) -> Result<Output> {
        Command::new(&self.exe).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).output().with_context(|| {
            format!("programul tesseract nu a putut fi pornit („{}”); instalează Tesseract OCR pentru a folosi recunoașterea textului", self.exe.display())
        })
    }

    /// Adevărat dacă programul poate fi pornit și răspunde la `--version`.
    pub fn available(&self) -> bool {
        self.run(&["--version".as_ref()]).map(|o| o.status.success()).unwrap_or(false)
    }

    /// Limbile instalate (`tesseract --list-langs`).
    pub fn languages(&self) -> Result<Vec<String>> {
        let out = self.run(&["--list-langs".as_ref()])?;
        if !out.status.success() {
            bail!("{}", tr!("tesseract --list-langs a eșuat: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        // Versiunile vechi scriu lista la ieșirea de erori.
        let mut langs = parse_language_list(&String::from_utf8_lossy(&out.stdout));
        if langs.is_empty() {
            langs = parse_language_list(&String::from_utf8_lossy(&out.stderr));
        }
        Ok(langs)
    }

    /// Citește textul din fișierul-imagine `image`, cu limbile `langs` (listă goală = limba implicită a
    /// programului, de regulă `eng`). Întoarce textul UTF-8 fără spații la capete.
    pub fn ocr(&self, image: &Path, langs: &[String]) -> Result<String> {
        for l in langs {
            validate_language(l)?;
        }
        let abs = std::path::absolute(image).with_context(|| tr!("cale nevalidă: {}", image.display()).to_string())?;
        if !abs.is_file() {
            bail!("{}", tr!("imaginea nu există: {}", abs.display()));
        }
        if !langs.is_empty() {
            let installed = self.languages()?;
            if let Some(missing) = langs.iter().find(|l| !installed.contains(l)) {
                bail!("{}", tr!("limba „{}” nu este instalată pentru tesseract (limbi instalate: {})", missing, installed.join(", ")));
            }
        }
        let joined = langs.join("+");
        let mut args: Vec<&std::ffi::OsStr> = vec![abs.as_os_str(), "stdout".as_ref()];
        if !langs.is_empty() {
            args.push("-l".as_ref());
            args.push(joined.as_ref());
        }
        let out = self.run(&args)?;
        if !out.status.success() {
            bail!("{}", tr!("tesseract a eșuat: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        let text = String::from_utf8(out.stdout).context(tr!("tesseract a întors text care nu este UTF-8"))?;
        if !text.trim().is_empty() {
            return Ok(text.trim().to_string());
        }
        // Analiza automată a paginii nu găsește nimic pe capturile de interfață (text rar, fără
        // paragrafe): se mai încearcă o dată tratând imaginea ca un singur bloc de text.
        args.push("--psm".as_ref());
        args.push("6".as_ref());
        let out = self.run(&args)?;
        if !out.status.success() {
            return Ok(String::new());
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// Citește textul dintr-o imagine aflată în memorie: o scrie ca PNG într-un fișier temporar privat
    /// (drepturi 0600 pe Unix), șters la sfârșit indiferent de rezultat.
    pub fn ocr_image(&self, image: &RgbaImage, langs: &[String]) -> Result<String> {
        for l in langs {
            validate_language(l)?;
        }
        let tmp = tempfile::Builder::new().prefix("pelicula-ocr-").suffix(".png").tempfile().context(tr!("nu pot crea fișierul temporar pentru OCR"))?;
        // Capturile de interfață au text mic, adesea deschis pe fond închis: se pregătesc înainte de recunoaștere.
        prepare_for_ocr(image).save_with_format(tmp.path(), image::ImageFormat::Png).context(tr!("nu pot scrie imaginea temporară pentru OCR"))?;
        let text = self.ocr(tmp.path(), langs);
        tmp.close().context(tr!("nu pot șterge fișierul temporar pentru OCR"))?;
        text
    }
}

/// Pregătește o captură pentru recunoaștere: tonuri de gri, inversare dacă fondul este
/// închis (motoarele OCR așteaptă text închis pe fond deschis) și mărire când textul este mic.
pub fn prepare_for_ocr(image: &RgbaImage) -> RgbaImage {
    let mut gray = image::DynamicImage::ImageRgba8(image.clone()).to_luma8();
    let total: u64 = gray.pixels().map(|p| p.0[0] as u64).sum();
    let mean = total / (gray.width() as u64 * gray.height() as u64).max(1);
    if mean < 128 {
        for p in gray.pixels_mut() {
            p.0[0] = 255 - p.0[0];
        }
    }
    // Sub ~2000 px lățime textul de interfață are 10–14 px înălțime: se dublează.
    let scale = if gray.width() <= 2000 { 2 } else { 1 };
    let resized =
        if scale > 1 { image::imageops::resize(&gray, gray.width() * scale, gray.height() * scale, image::imageops::FilterType::CatmullRom) } else { gray };
    image::DynamicImage::ImageLuma8(binarize_local(&resized)).to_rgba8()
}

/// Binarizare adaptivă: un pixel devine negru dacă este vizibil mai închis decât media
/// vecinătății lui. Spre deosebire de un prag global, nu este păcălită de interfețele cu
/// mai multe nuanțe de fond (panouri, bare, zone goale).
fn binarize_local(gray: &image::GrayImage) -> image::GrayImage {
    let (w, h) = (gray.width() as usize, gray.height() as usize);
    let src = gray.as_raw();
    // Imagine integrală, pentru media oricărei ferestre în timp constant.
    let mut integral = vec![0u64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0u64;
        for x in 0..w {
            row += src[y * w + x] as u64;
            integral[(y + 1) * (w + 1) + x + 1] = integral[y * (w + 1) + x + 1] + row;
        }
    }
    let radius = 20usize;
    let mut out = image::GrayImage::new(w as u32, h as u32);
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(radius), (y + radius + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(radius), (x + radius + 1).min(w));
            let sum = integral[y1 * (w + 1) + x1] + integral[y0 * (w + 1) + x0] - integral[y0 * (w + 1) + x1] - integral[y1 * (w + 1) + x0];
            let mean = sum / ((x1 - x0) * (y1 - y0)) as u64;
            let dark = (src[y * w + x] as u64) + 14 < mean;
            out.put_pixel(x as u32, y as u32, image::Luma([if dark { 0 } else { 255 }]));
        }
    }
    out
}

/// Adevărat dacă programul `tesseract` este instalat și poate fi pornit.
pub fn ocr_available() -> bool {
    Tesseract::default().available()
}

/// Limbile instalate pentru `tesseract`.
pub fn ocr_languages() -> Result<Vec<String>> {
    Tesseract::default().languages()
}

/// Citește textul dintr-un fișier-imagine. Vezi [`Tesseract::ocr`].
pub fn ocr(image: &Path, langs: &[String]) -> Result<String> {
    Tesseract::default().ocr(image, langs)
}

/// Citește textul dintr-o imagine aflată în memorie. Vezi [`Tesseract::ocr_image`].
pub fn ocr_image(image: &RgbaImage, langs: &[String]) -> Result<String> {
    Tesseract::default().ocr_image(image, langs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    use image::Rgba;

    /// Desenează rânduri de text negru pe alb cu un font al sistemului; `None` dacă nu există niciun font potrivit.
    fn render_text(lines: &[&str], px: f32) -> Option<RgbaImage> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let families = [
            fontdb::Family::Name("DejaVu Sans"),
            fontdb::Family::Name("Liberation Sans"),
            fontdb::Family::Name("Open Sans"),
            fontdb::Family::Name("Noto Sans"),
            fontdb::Family::SansSerif,
        ];
        let id = db.query(&fontdb::Query { families: &families, ..Default::default() })?;
        db.with_face_data(id, |data, index| {
            let font = FontRef::try_from_slice_and_index(data, index).ok()?;
            let sf = font.as_scaled(PxScale::from(px));
            let margin = px as u32;
            let line_h = (sf.height() + sf.line_gap()).ceil().max(px) * 1.3;
            let width = lines.iter().map(|l| l.chars().map(|c| sf.h_advance(font.glyph_id(c))).sum::<f32>()).fold(0.0f32, f32::max).ceil() as u32 + 2 * margin;
            let height = (line_h * lines.len() as f32).ceil() as u32 + 2 * margin;
            let mut img = RgbaImage::from_pixel(width, height, Rgba([255, 255, 255, 255]));
            for (i, line) in lines.iter().enumerate() {
                let mut x = margin as f32;
                let baseline = margin as f32 + line_h * i as f32 + sf.ascent();
                for c in line.chars() {
                    let gid = font.glyph_id(c);
                    if gid.0 == 0 && !c.is_whitespace() {
                        return None; // fontul nu are glifa
                    }
                    let glyph = gid.with_scale_and_position(PxScale::from(px), ab_glyph::point(x, baseline));
                    x += sf.h_advance(gid);
                    if let Some(outline) = font.outline_glyph(glyph) {
                        let bounds = outline.px_bounds();
                        outline.draw(|gx, gy, cov| {
                            let (ix, iy) = (bounds.min.x as i32 + gx as i32, bounds.min.y as i32 + gy as i32);
                            if ix >= 0 && iy >= 0 && (ix as u32) < width && (iy as u32) < height {
                                let p = img.get_pixel_mut(ix as u32, iy as u32);
                                let v = (p[0] as f32 * (1.0 - cov.clamp(0.0, 1.0))) as u8;
                                *p = Rgba([v, v, v, 255]);
                            }
                        });
                    }
                }
            }
            Some(img)
        })?
    }

    fn real() -> Option<Tesseract> {
        let t = Tesseract::default();
        if t.available() {
            Some(t)
        } else {
            eprintln!("SĂRIT: tesseract nu este instalat");
            None
        }
    }

    #[test]
    fn validarea_codurilor_de_limba() {
        for ok in ["eng", "ron", "chi_sim", "jpn_vert", "deu2"] {
            assert!(validate_language(ok).is_ok(), "{ok}");
        }
        for bad in ["", "eng+ron", "-l", "en g", "../x", "eng;rm", "script/Latin", "română", "--psm", &"a".repeat(33)] {
            assert!(validate_language(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn analiza_listei_de_limbi() {
        let out = "List of available languages in \"/usr/share/tesseract-ocr/5/tessdata/\" (3):\neng\nosd\r\n  ron  \n\n";
        assert_eq!(parse_language_list(out), ["eng", "osd", "ron"]);
        assert!(parse_language_list("").is_empty());
    }

    #[test]
    fn executabil_inexistent() {
        let t = Tesseract::with_exe("/nu/exista/tesseract-fals");
        assert!(!t.available());
        let e = format!("{:#}", t.languages().unwrap_err());
        assert!(e.contains("tesseract nu a putut fi pornit"), "{e}");
        let img = RgbaImage::from_pixel(20, 20, Rgba([255, 255, 255, 255]));
        let e = format!("{:#}", t.ocr_image(&img, &["eng".to_string()]).unwrap_err());
        assert!(e.contains("tesseract nu a putut fi pornit"), "{e}");
    }

    #[test]
    fn limba_nevalida_nu_ajunge_la_program() {
        // Executabilul nu există, dar eroarea trebuie să fie cea de validare, apărută înainte de orice pornire.
        let t = Tesseract::with_exe("/nu/exista/tesseract-fals");
        let e = t.ocr(Path::new("/tmp/x.png"), &["eng".into(), "x; rm -rf".into()]).unwrap_err().to_string();
        assert!(e.contains("cod de limbă nevalid"), "{e}");
    }

    #[test]
    fn limbile_instalate_contin_engleza() {
        let Some(t) = real() else { return };
        let langs = t.languages().unwrap();
        eprintln!("limbi tesseract instalate: {langs:?}");
        assert!(langs.iter().any(|l| l == "eng"));
        assert!(ocr_available());
    }

    #[test]
    fn limba_neinstalata_este_numita() {
        let Some(t) = real() else { return };
        let img = RgbaImage::from_pixel(50, 50, Rgba([255, 255, 255, 255]));
        let e = t.ocr_image(&img, &["eng".into(), "zzq".into()]).unwrap_err().to_string();
        assert!(e.contains("„zzq” nu este instalată"), "{e}");
    }

    #[test]
    fn imagine_inexistenta() {
        let Some(t) = real() else { return };
        let e = t.ocr(Path::new("nu-exista-pelicula.png"), &[]).unwrap_err().to_string();
        assert!(e.contains("imaginea nu există"), "{e}");
    }

    #[test]
    fn citeste_text_englezesc() {
        let Some(t) = real() else { return };
        let Some(img) = render_text(&["PELICULA screen recorder", "Hello world 2026"], 64.0) else {
            eprintln!("SĂRIT: niciun font de sistem potrivit");
            return;
        };
        let text = t.ocr_image(&img, &["eng".to_string()]).unwrap();
        eprintln!("OCR eng: {text:?}");
        for w in ["PELICULA", "screen", "recorder", "Hello", "world", "2026"] {
            assert!(text.contains(w), "lipsește „{w}” din {text:?}");
        }
        // Aceeași imagine prin fișier, cu cale relativă și limba implicită.
        let rel = PathBuf::from(format!("pelicula-ocr-test-{}.png", std::process::id()));
        img.save(&rel).unwrap();
        let read = t.ocr(&rel, &[]);
        std::fs::remove_file(&rel).unwrap();
        assert!(read.unwrap().contains("PELICULA"));
    }

    #[test]
    fn citeste_text_romanesc_daca_exista_ron() {
        let Some(t) = real() else { return };
        if !t.languages().unwrap().iter().any(|l| l == "ron") {
            eprintln!("SĂRIT: datele de limbă „ron” nu sunt instalate");
            return;
        }
        let Some(img) = render_text(&["Înregistrare și captură", "țară știință mâine"], 64.0) else {
            eprintln!("SĂRIT: niciun font de sistem cu diacritice");
            return;
        };
        let text = t.ocr_image(&img, &["ron".to_string(), "eng".to_string()]).unwrap();
        eprintln!("OCR ron: {text:?}");
        for w in ["Înregistrare", "captură", "țară", "știință", "mâine"] {
            assert!(text.contains(w), "lipsește „{w}” din {text:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn fisierul_temporar_este_privat_si_sters() {
        use std::os::unix::fs::PermissionsExt;
        // Un „tesseract” fals care consemnează calea primită și drepturile fișierului.
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let exe = dir.path().join("fals.sh");
        std::fs::write(&exe, format!("#!/bin/sh\nif [ \"$1\" = --list-langs ]; then echo eng; exit 0; fi\necho \"$1\" > '{0}'\n{{ stat -c %a \"$1\" 2>/dev/null || stat -f %Lp \"$1\"; }} >> '{0}'\necho \"$@\" >> '{0}'\necho '  text citit  '\n", log.display())).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let img = RgbaImage::from_pixel(8, 8, Rgba([255, 255, 255, 255]));
        let text = Tesseract::with_exe(&exe).ocr_image(&img, &["eng".to_string()]).unwrap();
        assert_eq!(text, "text citit");
        let logged = std::fs::read_to_string(&log).unwrap();
        let mut lines = logged.lines();
        let path = lines.next().unwrap();
        assert!(Path::new(path).is_absolute(), "{path}");
        assert_eq!(lines.next().unwrap(), "600");
        assert!(lines.next().unwrap().ends_with(" stdout -l eng"));
        assert!(!Path::new(path).exists(), "fișierul temporar nu a fost șters");
    }

    #[test]
    fn pregatirea_inverseaza_fondul_inchis_si_mareste() {
        let dark = RgbaImage::from_pixel(100, 40, Rgba([20, 20, 20, 255]));
        let out = prepare_for_ocr(&dark);
        assert_eq!((out.width(), out.height()), (200, 80));
        assert!(out.get_pixel(10, 10).0[0] > 200, "fondul închis devine deschis");
        let light = RgbaImage::from_pixel(100, 40, Rgba([240, 240, 240, 255]));
        assert!(prepare_for_ocr(&light).get_pixel(10, 10).0[0] > 200, "fondul deschis rămâne deschis");
    }
}
