// SPDX-License-Identifier: Apache-2.0
//! Test de la un capăt la altul al suprapunerii: clip negru → evenimente sintetice → `burn` → pixeli verificați.
//! Are nevoie de FFmpeg cu libass și libx264 (`PELICULA_FFMPEG` sau /usr/local/bin/ffmpeg sau `ffmpeg` din PATH); fără el, testul este sărit cu un mesaj.

use pelicula_input::ass::{CLICK_SCALE_END, CLICK_SCALE_START, RING_INNER};
use pelicula_input::{ass_overlay, burn, InputEvent, OverlayStyle};
use std::path::{Path, PathBuf};
use std::process::Command;

const W: usize = 640;
const H: usize = 360;

fn find_ffmpeg() -> Option<PathBuf> {
    let candidates = [std::env::var_os("PELICULA_FFMPEG").map(PathBuf::from), Some("/usr/local/bin/ffmpeg".into()), Some("ffmpeg".into())];
    candidates.into_iter().flatten().find(|p| Command::new(p).arg("-version").output().map(|o| o.status.success()).unwrap_or(false))
}

fn run(ffmpeg: &Path, args: &[&str]) -> String {
    let o = Command::new(ffmpeg).args(["-hide_banner", "-nostdin", "-y"]).args(args).output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "ffmpeg {args:?} a eșuat: {err}");
    err
}

/// Cadrul cu numărul `n`, ca RGB24 brut.
fn frame(ffmpeg: &Path, video: &Path, n: u32, dir: &Path) -> Vec<u8> {
    let raw = dir.join(format!("f{n}.rgb"));
    let sel = format!("select=eq(n\\,{n})");
    run(
        ffmpeg,
        &["-loglevel", "error", "-i", video.to_str().unwrap(), "-vf", &sel, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb24", raw.to_str().unwrap()],
    );
    let data = std::fs::read(&raw).unwrap();
    assert_eq!(data.len(), W * H * 3, "cadrul {n} nu are mărimea așteptată");
    if let Some(keep) = std::env::var_os("PELICULA_TEST_KEEP_FRAMES") {
        let png = Path::new(&keep).join(format!("cadru-{n}.png"));
        let size = format!("{W}x{H}");
        run(
            ffmpeg,
            &["-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &size, "-i", raw.to_str().unwrap(), "-frames:v", "1", png.to_str().unwrap()],
        );
    }
    data
}

fn px(f: &[u8], x: i64, y: i64) -> [u8; 3] {
    let i = (y as usize * W + x as usize) * 3;
    [f[i], f[i + 1], f[i + 2]]
}

fn is_black(p: [u8; 3]) -> bool {
    p.iter().all(|&c| c < 10)
}

/// Câți pixeli luminoși (text) sunt într-un dreptunghi.
fn bright(f: &[u8], x0: i64, y0: i64, x1: i64, y1: i64) -> usize {
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| px(f, x, y).iter().all(|&c| c > 170)).count()
}

fn non_black(f: &[u8], x0: i64, y0: i64, x1: i64, y1: i64) -> usize {
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| !is_black(px(f, x, y))).count()
}

#[test]
fn suprapunerea_ajunge_in_pixeli() {
    let Some(ffmpeg) = find_ffmpeg() else {
        eprintln!("SĂRIT: nu am găsit FFmpeg (setați PELICULA_FFMPEG)");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    // nume de fișiere intenționat „urâte”: nu trebuie să conteze, fiindcă nu ajung niciodată în șirul de filtre
    let dir = tmp.path().join("dosar cu spații, [paranteze] și 'apostrof'");
    std::fs::create_dir(&dir).unwrap();
    let clip = dir.join("clip: negru; x=1,y=2 %d.mp4");
    let out = dir.join("ieșire [1]: 'final'.mp4");
    let size = format!("color=c=black:s={W}x{H}:r=30");
    run(
        &ffmpeg,
        &[
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            &size,
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100",
            "-t",
            "3",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            clip.to_str().unwrap(),
        ],
    );

    // Regiunea capturată începe la (100, 50) pe ecran; clicul de la (300, 200) cade deci la (200, 150) în video.
    let style = OverlayStyle::default();
    let (cx, cy) = (200i64, 150i64);
    let events = vec![
        InputEvent::click(1000, 300, 200, 1),
        InputEvent::click(1000, 50, 20, 1), // în afara regiunii: nu trebuie să apară nicăieri
        InputEvent::key(1500, "Ctrl+S"),
        InputEvent::key(2400, "{\\p1}m 0 0 l 640 0 640 360 0 360{\\p0}"), // încercare de injecție: ar umple tot cadrul
    ];
    let script = ass_overlay(&events, W as u32, H as u32, 100, 50, &style);

    let before: Vec<_> = std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .filter(|n| n.to_string_lossy().starts_with("pelicula-input-"))
        .collect();
    burn(&ffmpeg, &clip, &script, &out).unwrap();
    let after: Vec<_> = std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .filter(|n| n.to_string_lossy().starts_with("pelicula-input-"))
        .collect();
    assert!(after.iter().all(|n| before.contains(n)), "directorul temporar nu a fost șters: {after:?}");

    // Ieșirea: H.264 yuv420p, cu sunetul copiat (tot AAC).
    let info = Command::new(&ffmpeg).args(["-hide_banner", "-i"]).arg(&out).output().unwrap();
    let info = String::from_utf8_lossy(&info.stderr).into_owned();
    assert!(info.contains("Video: h264") && info.contains("yuv420p") && info.contains("640x360"), "{info}");
    assert!(info.contains("Audio: aac"), "{info}");

    // Cadrul 20 (0,667 s): încă nimic.
    let f = frame(&ffmpeg, &out, 20, tmp.path());
    assert_eq!(non_black(&f, 0, 0, W as i64, H as i64), 0, "cadrul 20 ar trebui să fie complet negru");

    // Cadrul 34 (1,133 s): inelul clicului, la 133 ms din 500.
    let f = frame(&ffmpeg, &out, 34, tmp.path());
    let dt = 34.0 * 1000.0 / 30.0 - 1000.0;
    let scale = (CLICK_SCALE_START + (CLICK_SCALE_END - CLICK_SCALE_START) * dt / style.click_ms as f64) / 100.0;
    let outer = f64::from(style.click_radius) * scale;
    let mid = (outer * (1.0 + RING_INNER) / 2.0).round() as i64;
    let far = outer.ceil() as i64 + 5;
    let ring = style.color_left;
    for (dx, dy) in [(mid, 0), (-mid, 0), (0, mid), (0, -mid)] {
        let p = px(&f, cx + dx, cy + dy);
        let close = p.iter().zip(ring).all(|(&a, b)| (i32::from(a) - i32::from(b)).abs() <= 45);
        assert!(close, "pixelul ({}, {}) = {p:?}, așteptam culoarea inelului {ring:?}", cx + dx, cy + dy);
    }
    assert!(is_black(px(&f, cx, cy)), "centrul inelului ar trebui să fie gol: {:?}", px(&f, cx, cy));
    for (dx, dy) in [(far, 0), (-far, 0), (0, far), (0, -far)] {
        assert!(is_black(px(&f, cx + dx, cy + dy)), "în afara inelului ar trebui să fie negru");
    }
    // nimic în afara pătratului inelului (deci nici clicul din afara regiunii, nici eticheta încă)
    let total = non_black(&f, 0, 0, W as i64, H as i64);
    let inside = non_black(&f, cx - far, cy - far, cx + far, cy + far);
    assert!(inside > 200 && total == inside, "pixeli nenegri: {total} în total, {inside} în jurul clicului");

    // Cadrul 50 (1,667 s): eticheta „Ctrl+S” jos pe centru; clicul a dispărut.
    let f = frame(&ffmpeg, &out, 50, tmp.path());
    let label_px = non_black(&f, 250, 300, 390, 336);
    let text_px = bright(&f, 250, 300, 390, 336);
    assert!(label_px > 1500, "zona etichetei este neagră ({label_px} pixeli nenegri)");
    assert!(text_px > 100, "textul etichetei lipsește ({text_px} pixeli luminoși)");
    assert_eq!(non_black(&f, 0, 0, W as i64, 290), 0, "deasupra etichetei ar trebui să fie negru");

    // Cadrul 78 (2,6 s): eticheta cu încercarea de injecție este afișată ca text, jos; desenul 640×360 NU a fost executat.
    let f = frame(&ffmpeg, &out, 78, tmp.path());
    assert_eq!(non_black(&f, 0, 0, W as i64, 290), 0, "injecția ASS a desenat peste cadru");
    assert!(bright(&f, 0, 300, W as i64, 336) > 100, "eticheta cu acolade ar trebui afișată ca text");
}
