// SPDX-License-Identifier: Apache-2.0
//! Măsurătoare: aceleași operații pe cadre 1920×1080, motorul propriu față de FFmpeg (dacă e instalat).
//! Rulați cu `cargo run --release -p pelicula-media --example bench`.
use pelicula_media::{resize, rgba_to_i420, Image};
use std::process::{Command, Stdio};
use std::time::Instant;

fn main() {
    let (w, h, frames) = (1920usize, 1080usize, 120usize);
    let mut im = Image::new(w, h);
    for (i, p) in im.data.chunks_exact_mut(4).enumerate() {
        p.copy_from_slice(&[(i % 251) as u8, ((i / w) % 241) as u8, (i % 239) as u8, 255]);
    }
    let t = Instant::now();
    for _ in 0..frames {
        std::hint::black_box(resize(&im, 1280, 720));
    }
    let ours_scale = t.elapsed().as_secs_f64();
    let t = Instant::now();
    for _ in 0..frames {
        std::hint::black_box(rgba_to_i420(&im));
    }
    let ours_yuv = t.elapsed().as_secs_f64();
    println!("propriu  scale 1080p→720p: {:.1} cadre/s", frames as f64 / ours_scale);
    println!("propriu  rgba→yuv420p   : {:.1} cadre/s", frames as f64 / ours_yuv);

    // FFmpeg: intrarea brută RGBA din conductă, aceleași operații, ieșire nulă. Include pornirea procesului.
    let raw = std::env::temp_dir().join("pelicula-bench.rgba");
    let one = &im.data;
    let mut all = Vec::with_capacity(one.len() * 8);
    for _ in 0..8 {
        all.extend_from_slice(one);
    }
    std::fs::write(&raw, &all).unwrap();
    for (name, vf) in [("scale 1080p→720p", "scale=1280:720:flags=bilinear"), ("rgba→yuv420p   ", "format=yuv420p")] {
        let n = 8 * 15; // cadre prin repetarea intrării
        let t = Instant::now();
        let st = Command::new("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-y", "-stream_loop", "14", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "1920x1080", "-i"])
            .arg(&raw)
            .args(["-vf", vf, "-f", "null", "-"])
            .stdin(Stdio::null())
            .status();
        match st {
            Ok(s) if s.success() => println!("ffmpeg   {name}: {:.1} cadre/s (cu {n} cadre, include pornirea)", n as f64 / t.elapsed().as_secs_f64()),
            _ => println!("ffmpeg   {name}: indisponibil"),
        }
    }
    let _ = std::fs::remove_file(raw);
}
