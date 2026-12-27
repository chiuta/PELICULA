// SPDX-License-Identifier: Apache-2.0
//! Redactare la sursă: ecranul se captează ca flux brut direct în memorie, se analizează cu OCR, zonele cu date
//! sensibile se înnegresc și abia apoi cadrele se codifică într-un fișier. Cadrele nerepurtate nu ating niciodată
//! discul (nici imaginile trimise la OCR: ajung la tesseract prin stdin).
//!
//! Cum funcționează: cadrele așteaptă într-o memorie tampon până când există un eșantion OCR de după ele; zonele
//! sensibile ale cadrului sunt reuniunea zonelor din eșantionul dinainte și din cel de după (text care apare și dispare
//! între două eșantioane poate scăpa). Dacă OCR-ul rămâne în urmă și tamponul depășește limita, cadrele ies complet
//! negre (se alege siguranța, nu continuitatea).
//!
//! Limite, spuse deschis: reduce riscul, nu îl elimină. OCR-ul poate rata text (font mic, contrast mic, altă limbă),
//! euristicile cunosc doar e-mailuri, carduri, IBAN, chei și parole, iar între eșantioane (implicit ~0,5 s) text scurt
//! poate scăpa. Fără sunet. Doar Linux/X11. Clipul rezultat are o întârziere de câteva secunde față de ecran.

use crate::quiet_command;
use crate::redact::{parse_tsv, sensitive};
use crate::tr;
use anyhow::{anyhow, bail, Result};
use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Înnegrește dreptunghiurile într-un cadru rgb24.
pub fn blackout(frame: &mut [u8], w: usize, h: usize, rects: &[Rect]) {
    for r in rects {
        let (x0, y0) = (r.x.max(0) as usize, r.y.max(0) as usize);
        let (x1, y1) = ((r.x.saturating_add(r.w).max(0) as usize).min(w), (r.y.saturating_add(r.h).max(0) as usize).min(h));
        if x0 >= x1 {
            continue;
        }
        for y in y0..y1 {
            frame[(y * w + x0) * 3..(y * w + x1) * 3].fill(0);
        }
    }
}

/// Tamponul cu cadre și eșantioanele OCR; partea pură a conductei (testabilă fără FFmpeg sau tesseract).
pub struct Pipeline {
    w: usize,
    h: usize,
    cap: usize,
    frames: VecDeque<(u64, Vec<u8>)>,
    samples: BTreeMap<u64, Vec<Rect>>,
    keep: bool,
    crops: Vec<crate::vault::Crop>,
}

impl Pipeline {
    pub fn new(w: usize, h: usize, cap: usize) -> Pipeline {
        Pipeline { w, h, cap: cap.max(1), frames: VecDeque::new(), samples: BTreeMap::new(), keep: false, crops: Vec::new() }
    }

    /// Păstrează bucățile acoperite (pentru seif); se iau cu `take_crops`.
    pub fn keep_crops(&mut self) {
        self.keep = true;
    }

    pub fn take_crops(&mut self) -> Vec<crate::vault::Crop> {
        std::mem::take(&mut self.crops)
    }

    fn save_crop(&mut self, frame: u64, f: &[u8], r: &Rect) {
        let (x0, y0) = (r.x.max(0), r.y.max(0));
        let (x1, y1) = (r.x.saturating_add(r.w).min(self.w as i32), r.y.saturating_add(r.h).min(self.h as i32));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let (cw, ch) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let mut rgb = Vec::with_capacity(cw * ch * 3);
        for y in y0 as usize..y1 as usize {
            rgb.extend_from_slice(&f[(y * self.w + x0 as usize) * 3..(y * self.w + x0 as usize + cw) * 3]);
        }
        self.crops.push(crate::vault::Crop { frame, x: x0, y: y0, w: cw as i32, h: ch as i32, rgb });
    }

    pub fn push(&mut self, idx: u64, frame: Vec<u8>) {
        self.frames.push_back((idx, frame));
    }

    pub fn add_sample(&mut self, idx: u64, rects: Vec<Rect>) {
        self.samples.insert(idx, rects);
    }

    pub fn buffered(&self) -> usize {
        self.frames.len()
    }

    /// Cadrele gata de codificat, în ordine. `last` = nu mai vin cadre; ce a rămas se emite cu ultimul eșantion cunoscut.
    pub fn drain(&mut self, last: bool) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        while let Some((idx, _)) = self.frames.front() {
            let idx = *idx;
            let before = self.samples.range(..=idx).next_back().map(|(_, r)| r.clone());
            let after = self.samples.range(idx..).next().map(|(_, r)| r.clone());
            let ready = after.is_some() || last;
            let overflow = self.frames.len() > self.cap;
            if !ready && !overflow {
                break;
            }
            let (_, mut f) = self.frames.pop_front().unwrap();
            if after.is_none() && before.is_none() || (!ready && overflow && after.is_none()) {
                // nicio analiză care să acopere cadrul: ieșire complet neagră
                if self.keep {
                    self.save_crop(idx, &f.clone(), &Rect { x: 0, y: 0, w: self.w as i32, h: self.h as i32 });
                }
                f.fill(0);
            } else {
                let mut rects = before.unwrap_or_default();
                rects.extend(after.unwrap_or_default());
                if self.keep {
                    for r in &rects {
                        self.save_crop(idx, &f.clone(), r);
                    }
                }
                blackout(&mut f, self.w, self.h, &rects);
            }
            out.push(f);
        }
        // eșantioanele mai vechi decât primul cadru rămas nu mai trebuie, în afară de cel mai recent dintre ele
        if let Some((first, _)) = self.frames.front() {
            let keep_from = self.samples.range(..=*first).next_back().map(|(k, _)| *k).unwrap_or(0);
            self.samples = self.samples.split_off(&keep_from);
        }
        out
    }
}

/// Zonele sensibile dintr-un cadru rgb24, prin tesseract (imaginea ajunge pe stdin, nu pe disc).
pub fn detect(tess: &Path, lang: &str, w: u32, h: u32, rgb: &[u8]) -> Result<Vec<Rect>> {
    let img = image::RgbImage::from_raw(w, h, rgb.to_vec()).ok_or_else(|| anyhow!("{}", tr!("cadru de dimensiune greșită")))?;
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)?;
    let mut c = own_group(&mut quiet_command(tess))
        .args(["stdin", "stdout", "-l", lang, "--psm", "11", "tsv"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut si = c.stdin.take().ok_or_else(|| anyhow!("stdin"))?;
    let t = std::thread::spawn(move || si.write_all(&png));
    let o = c.wait_with_output()?;
    let _ = t.join();
    if !o.status.success() {
        bail!("{}", tr!("tesseract a eșuat"));
    }
    let words = parse_tsv(&String::from_utf8_lossy(&o.stdout));
    let pad = 6;
    Ok(sensitive(&words).into_iter().map(|k| Rect { x: words[k].x - pad, y: words[k].y - pad, w: words[k].w + 2 * pad, h: words[k].h + 2 * pad }).collect())
}

/// Alt grup de procese pe Unix: Ctrl+C din terminal ajunge doar la PELICULA, care oprește ordonat copiii.
fn own_group(c: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(c, 0);
    c
}

pub struct Options {
    pub display: String,
    pub origin: (u32, u32),
    /// `None` = întreg ecranul (dimensiunea se află dintr-un cadru).
    pub size: Option<(u32, u32)>,
    pub fps: u32,
    pub seconds: u32,
    /// Un eșantion OCR la atâtea cadre.
    pub sample_every: u64,
    pub langs: Vec<String>,
    /// Seif criptat cu zonele acoperite (cale, parolă); `None` = acoperire definitivă.
    pub vault: Option<(PathBuf, String)>,
}

pub struct Report {
    pub dst: PathBuf,
    pub frames: u64,
    pub zones: u64,
    pub blacked_frames: u64,
    pub vault: Option<PathBuf>,
}

fn screen_size(ffmpeg: &Path, display: &str) -> Result<(u32, u32)> {
    let tmp = crate::PrivateDir::new("rl-size")?;
    let png = tmp.path().join("s.png");
    let o = quiet_command(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "x11grab", "-i", display, "-frames:v", "1"])
        .arg(&png)
        .stdin(Stdio::null())
        .output()?;
    if !o.status.success() {
        bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    let (w, h) = image::image_dimensions(&png)?;
    Ok((w, h))
}

/// Înregistrează cu redactare la sursă. `stop` oprește mai devreme.
pub fn record(ffmpeg: &Path, dst: &Path, o: &Options, stop: &std::sync::atomic::AtomicBool) -> Result<Report> {
    use std::sync::atomic::Ordering;
    let Some(tess) = crate::redact::which_tesseract() else {
        bail!("{}", tr!("tesseract nu este instalat; fără el nu se poate acoperi nimic, deci nu înregistrez"));
    };
    if o.fps == 0 || o.fps > 30 {
        bail!("{}", tr!("fps trebuie să fie între 1 și 30"));
    }
    let (w, h) = match o.size {
        Some((w, h)) => (w & !1, h & !1),
        None => {
            let (w, h) = screen_size(ffmpeg, &o.display)?;
            (w & !1, h & !1)
        }
    };
    let lang = if o.langs.is_empty() { "eng".to_string() } else { o.langs.join("+") };
    let size = format!("{w}x{h}");
    let mut grab = own_group(&mut quiet_command(ffmpeg))
        .args(["-hide_banner", "-loglevel", "error", "-f", "x11grab", "-draw_mouse", "0", "-framerate", &o.fps.to_string(), "-video_size", &size, "-i"])
        .arg(format!("{}+{},{}", o.display, o.origin.0, o.origin.1))
        .args(["-t", &o.seconds.to_string(), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let mut enc = own_group(&mut quiet_command(ffmpeg))
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-video_size",
            &size,
            "-framerate",
            &o.fps.to_string(),
            "-i",
            "-",
        ])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "22", "-pix_fmt", "yuv420p"])
        .arg(dst)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()?;
    let mut grab_out = grab.stdout.take().ok_or_else(|| anyhow!("stdout"))?;
    let mut enc_in = enc.stdin.take().ok_or_else(|| anyhow!("stdin"))?;

    // OCR într-un fir separat: primește mereu cel mai recent cadru eșantion, restul se sar
    let (job_tx, job_rx) = std::sync::mpsc::sync_channel::<(u64, Vec<u8>)>(1);
    let (res_tx, res_rx) = std::sync::mpsc::channel::<(u64, Vec<Rect>)>();
    let worker = std::thread::spawn(move || {
        while let Ok((idx, frame)) = job_rx.recv() {
            // la o eroare OCR cadrul se acoperă integral (siguranța): se întoarce un dreptunghi cât tot cadrul
            let r = detect(&tess, &lang, w, h, &frame).unwrap_or_else(|_| vec![Rect { x: 0, y: 0, w: w as i32, h: h as i32 }]);
            if res_tx.send((idx, r)).is_err() {
                break;
            }
        }
    });

    let fsize = (w * h * 3) as usize;
    let cap = (o.fps as usize * 12).max(8);
    let mut pipe = Pipeline::new(w as usize, h as usize, cap);
    let mut vault = match &o.vault {
        Some((p, pass)) => {
            pipe.keep_crops();
            Some(crate::vault::Writer::create(p, pass, w, h, o.fps)?)
        }
        None => None,
    };
    let (mut idx, mut zones, mut written, mut blacked) = (0u64, 0u64, 0u64, 0u64);
    let mut last_frame: Option<(u64, Vec<u8>)> = None;
    let write_all = |frames: Vec<Vec<u8>>, written: &mut u64, blacked: &mut u64, enc_in: &mut std::process::ChildStdin| -> Result<()> {
        for f in frames {
            if f.iter().all(|b| *b == 0) {
                *blacked += 1;
            }
            enc_in.write_all(&f)?;
            *written += 1;
        }
        Ok(())
    };
    // o eroare de scriere nu are voie să sară peste închiderea seifului: se reține și se iese din buclă
    let mut failed: Option<anyhow::Error> = None;
    loop {
        if stop.load(Ordering::SeqCst) {
            let _ = grab.kill();
            break;
        }
        let mut buf = vec![0u8; fsize];
        if grab_out.read_exact(&mut buf).is_err() {
            break;
        }
        if idx % o.sample_every.max(1) == 0 {
            // dacă OCR-ul e ocupat, eșantionul se sare (coada are loc pentru un singur cadru)
            let _ = job_tx.try_send((idx, buf.clone()));
        }
        last_frame = Some((idx, buf.clone()));
        pipe.push(idx, buf);
        while let Ok((i, r)) = res_rx.try_recv() {
            zones += r.len() as u64;
            pipe.add_sample(i, r);
        }
        let out = pipe.drain(false);
        if let Err(e) = write_all(out, &mut written, &mut blacked, &mut enc_in) {
            failed = Some(e);
        }
        if let Some(v) = vault.as_mut() {
            for c in pipe.take_crops() {
                if let Err(e) = v.add(&c) {
                    failed = Some(e);
                }
            }
        }
        if failed.is_some() {
            let _ = grab.kill();
            break;
        }
        idx += 1;
    }
    // ultimul cadru trebuie analizat, altfel coada tamponului ar ieși neagră sau neacoperită
    if let Some((i, f)) = last_frame {
        let _ = job_tx.send((i, f));
    }
    drop(job_tx);
    let _ = worker.join();
    while let Ok((i, r)) = res_rx.try_recv() {
        zones += r.len() as u64;
        pipe.add_sample(i, r);
    }
    let out = pipe.drain(true);
    if failed.is_none() {
        failed = write_all(out, &mut written, &mut blacked, &mut enc_in).err();
    }
    if let Some(v) = vault.as_mut() {
        for c in pipe.take_crops() {
            if let Err(e) = v.add(&c) {
                failed = Some(e);
            }
        }
    }
    drop(enc_in);
    let _ = grab.wait();
    let st = enc.wait()?;
    if written == 0 {
        let _ = std::fs::remove_file(dst);
        bail!("{}", tr!("codificarea a eșuat sau nu s-a captat niciun cadru"));
    }
    crate::config::restrict(dst);
    let vault = match vault {
        Some(v) => Some(v.finish()?),
        None => None,
    };
    if failed.is_some() || !st.success() {
        let why = failed.map(|e| e.to_string()).unwrap_or_else(|| st.to_string());
        eprintln!("{}", tr!("FFmpeg: {}", why));
    }
    Ok(Report { dst: dst.to_path_buf(), frames: written, zones, blacked_frames: blacked, vault })
}

/// Readuce în clip zonele din seif. Cadrul `n` al clipului se potrivește cu zonele marcate `n`; clipul se recodifică
/// (x264), deci imaginea readusă nu e identică bit cu bit cu originalul.
pub fn restore(ffmpeg: &Path, clip: &Path, vault_path: &Path, pass: &str, dst: &Path) -> Result<u64> {
    let mut rd = crate::vault::Reader::open(vault_path, pass)?;
    let (w, h, fps) = (rd.w as usize, rd.h as usize, rd.fps.max(1));
    if let (Some((cw, ch)), _) = crate::post::probe_streams(ffmpeg, clip) {
        if cw as usize != w || ch as usize != h {
            bail!("{}", tr!("clipul nu are dimensiunea seifului ({}x{} față de {}x{})", cw, ch, w, h));
        }
    }
    let size = format!("{w}x{h}");
    let mut dec = quiet_command(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(crate::config::absolute(clip))
        .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let mut enc = quiet_command(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-video_size",
            &size,
            "-framerate",
            &fps.to_string(),
            "-i",
            "-",
        ])
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p"])
        .arg(dst)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()?;
    let mut src = dec.stdout.take().ok_or_else(|| anyhow!("stdout"))?;
    let mut sink = enc.stdin.take().ok_or_else(|| anyhow!("stdin"))?;
    let mut pending = rd.next_crop()?;
    let (mut n, mut pasted) = (0u64, 0u64);
    let mut buf = vec![0u8; w * h * 3];
    while src.read_exact(&mut buf).is_ok() {
        while let Some(c) = pending.as_ref().filter(|c| c.frame <= n) {
            if c.frame == n {
                crate::vault::paste(&mut buf, w, h, c);
                pasted += 1;
            }
            pending = rd.next_crop()?;
        }
        sink.write_all(&buf)?;
        n += 1;
    }
    drop(sink);
    let _ = dec.wait();
    if !enc.wait()?.success() || n == 0 {
        let _ = std::fs::remove_file(dst);
        bail!("{}", tr!("codificarea a eșuat sau nu s-a captat niciun cadru"));
    }
    crate::config::restrict(dst);
    Ok(pasted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(v: u8) -> Vec<u8> {
        vec![v; 4 * 4 * 3]
    }

    #[test]
    fn kept_crops_hold_the_original_pixels() {
        let mut p = Pipeline::new(4, 2, 100);
        p.keep_crops();
        let f: Vec<u8> = (0..24).map(|i| i as u8 + 1).collect();
        p.push(0, f.clone());
        p.add_sample(0, vec![Rect { x: 1, y: 0, w: 2, h: 1 }]);
        let out = p.drain(true);
        assert!(out[0][3..9].iter().all(|b| *b == 0));
        let crops = p.take_crops();
        assert!(!crops.is_empty() && crops.iter().all(|c| c.frame == 0 && c.rgb == f[3..9]));
        // fără keep_crops nu se păstrează nimic
        let mut q = Pipeline::new(4, 2, 100);
        q.push(0, f);
        q.add_sample(0, vec![Rect { x: 1, y: 0, w: 2, h: 1 }]);
        q.drain(true);
        assert!(q.take_crops().is_empty());
    }

    #[test]
    fn extreme_rects_do_not_overflow() {
        let mut f = vec![7u8; 4 * 4 * 3];
        blackout(&mut f, 4, 4, &[Rect { x: i32::MAX, y: 0, w: i32::MAX, h: 2 }, Rect { x: 2, y: i32::MIN, w: i32::MAX, h: i32::MAX }]);
        assert!(f[..3].iter().all(|b| *b == 7));
    }

    #[test]
    fn blackout_clips_to_frame() {
        let mut f = frame(255);
        blackout(&mut f, 4, 4, &[Rect { x: 2, y: 2, w: 10, h: 10 }, Rect { x: -5, y: 0, w: 6, h: 1 }]);
        let px = |x: usize, y: usize| f[(y * 4 + x) * 3];
        assert_eq!((px(2, 2), px(3, 3), px(1, 1), px(0, 0), px(1, 0), px(2, 0)), (0, 0, 255, 0, 255, 255));
    }

    #[test]
    fn frames_wait_for_a_later_sample_then_use_both_neighbours() {
        let mut p = Pipeline::new(4, 4, 100);
        for i in 0..3 {
            p.push(i, frame(255));
        }
        p.add_sample(0, vec![]);
        // cadrul 0 are eșantion (≥ lui), deci iese; 1 și 2 așteaptă un eșantion de după ele
        assert_eq!(p.drain(false).len(), 1);
        assert_eq!(p.buffered(), 2);
        p.add_sample(2, vec![Rect { x: 0, y: 0, w: 2, h: 2 }]);
        let out = p.drain(false);
        assert_eq!(out.len(), 2);
        // cadrul 1 e între eșantioanele 0 (nimic) și 2 (colț): se acoperă reuniunea, deci colțul e negru
        assert_eq!(out[0][0], 0);
        assert_eq!(out[0][(3 * 4 + 3) * 3], 255);
    }

    #[test]
    fn overflow_without_analysis_blacks_the_whole_frame() {
        let mut p = Pipeline::new(4, 4, 2);
        for i in 0..5 {
            p.push(i, frame(200));
        }
        let out = p.drain(false);
        assert_eq!(out.len(), 3);
        assert!(out.iter().all(|f| f.iter().all(|b| *b == 0)));
        assert_eq!(p.buffered(), 2);
    }

    #[test]
    fn finishing_flushes_with_last_known_sample() {
        let mut p = Pipeline::new(4, 4, 100);
        p.push(0, frame(9));
        p.add_sample(0, vec![]);
        p.push(1, frame(9));
        let out = p.drain(true);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|f| f.iter().all(|b| *b == 9)));
    }

    #[test]
    fn detect_finds_an_email_with_real_tesseract() {
        let Some(tess) = crate::redact::which_tesseract() else { return };
        let Ok(ff) = crate::ffmpeg::locate(&crate::config::Settings::default()) else { return };
        let d = crate::PrivateDir::new("rl-test").unwrap();
        let png = d.path().join("e.png");
        let ok = quiet_command(&ff)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "color=c=white:s=640x200",
                "-vf",
                "drawtext=text='contact secret.person@example.com acum':x=20:y=80:fontsize=32:fontcolor=black",
                "-frames:v",
                "1",
            ])
            .arg(&png)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok);
        let img = image::open(&png).unwrap().to_rgb8();
        let r = detect(&tess, "eng", 640, 200, img.as_raw()).unwrap();
        assert!(!r.is_empty(), "adresa de e-mail trebuia găsită");
        let mut raw = img.into_raw();
        blackout(&mut raw, 640, 200, &r);
        let black = raw.chunks(3).filter(|p| p == &[0, 0, 0]).count();
        assert!(black > 500);
    }
}
