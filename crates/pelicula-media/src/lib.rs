// SPDX-License-Identifier: Apache-2.0
//! Motor media propriu, îngust, în Rust pur și fără dependențe: operațiile pe cadre de care are nevoie PELICULA
//! (redimensionare, conversie RGBA → YUV 4:2:0, estompare, suprapunere), repartizate pe mai multe fire.
//! Nu este un înlocuitor pentru FFmpeg: nu citește și nu scrie containere sau codecuri; vezi `README` pentru limite și măsurători.

use std::thread;

/// Un cadru RGBA cu 8 biți pe canal, rânduri una după alta, fără umplutură.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Image {
    pub fn new(width: usize, height: usize) -> Image {
        Image { width, height, data: vec![0; width * height * 4] }
    }

    pub fn from_rgba(width: usize, height: usize, data: Vec<u8>) -> Option<Image> {
        (data.len() == width * height * 4).then_some(Image { width, height, data })
    }

    pub fn filled(width: usize, height: usize, rgba: [u8; 4]) -> Image {
        let mut im = Image::new(width, height);
        for px in im.data.chunks_exact_mut(4) {
            px.copy_from_slice(&rgba);
        }
        im
    }

    pub fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]
    }
}

/// Câte fire se folosesc: cele disponibile, dar nu mai multe decât rânduri de prelucrat.
fn workers(rows: usize) -> usize {
    thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(rows.max(1)).min(32)
}

/// Rulează `f(primul_rând, felie)` pe fâșii de rânduri ale lui `out` (fiecare cu `row_len` octeți), în paralel.
fn par_rows<F>(out: &mut [u8], row_len: usize, f: F)
where
    F: Fn(usize, &mut [u8]) + Sync,
{
    let rows = out.len().checked_div(row_len).unwrap_or(0);
    let n = workers(rows);
    if n <= 1 {
        f(0, out);
        return;
    }
    let per = rows.div_ceil(n);
    thread::scope(|s| {
        for (i, chunk) in out.chunks_mut(per * row_len).enumerate() {
            let f = &f;
            s.spawn(move || f(i * per, chunk));
        }
    });
}

/// Taps (început, ponderi în virgulă fixă 14 biți) pentru fiecare pixel de ieșire, cu nucleu triunghiular:
/// la micșorare suportul crește cu factorul, deci imaginea e mediată corect (fără aliere).
fn taps(src: usize, dst: usize) -> Vec<(usize, Vec<i32>)> {
    let scale = src as f64 / dst as f64;
    let support = scale.max(1.0);
    (0..dst)
        .map(|o| {
            let center = (o as f64 + 0.5) * scale;
            let lo = ((center - support).floor().max(0.0)) as usize;
            let hi = (((center + support).ceil()) as usize).min(src);
            let mut w: Vec<f64> = (lo..hi).map(|i| (1.0 - ((i as f64 + 0.5 - center) / support).abs()).max(0.0)).collect();
            let sum: f64 = w.iter().sum();
            if sum <= 0.0 {
                let i = (center as usize).min(src - 1);
                return (i, vec![1 << 14]);
            }
            for x in &mut w {
                *x /= sum;
            }
            let mut q: Vec<i32> = w.iter().map(|x| (x * 16384.0).round() as i32).collect();
            // corecția rotunjirii: ponderile însumează exact 1<<14
            let diff = 16384 - q.iter().sum::<i32>();
            if let Some(m) = q.iter_mut().max_by_key(|v| **v) {
                *m += diff;
            }
            (lo, q)
        })
        .collect()
}

/// Redimensionează cu nucleu triunghiular separabil (două treceri), pe mai multe fire.
pub fn resize(src: &Image, width: usize, height: usize) -> Image {
    if width == 0 || height == 0 || src.width == 0 || src.height == 0 {
        return Image::new(width, height);
    }
    if width == src.width && height == src.height {
        return src.clone();
    }
    let tx = taps(src.width, width);
    let ty = taps(src.height, height);
    // trecerea orizontală: fiecare rând-sursă devine un rând de `width` pixeli
    let mut mid = vec![0u8; width * src.height * 4];
    par_rows(&mut mid, width * 4, |y0, chunk| {
        for (r, row) in chunk.chunks_exact_mut(width * 4).enumerate() {
            let s = &src.data[(y0 + r) * src.width * 4..(y0 + r + 1) * src.width * 4];
            for (o, (start, w)) in tx.iter().enumerate() {
                let mut acc = [8192i32; 4];
                for (k, wk) in w.iter().enumerate() {
                    let p = &s[(start + k) * 4..(start + k) * 4 + 4];
                    for c in 0..4 {
                        acc[c] += i32::from(p[c]) * wk;
                    }
                }
                for c in 0..4 {
                    row[o * 4 + c] = (acc[c] >> 14).clamp(0, 255) as u8;
                }
            }
        }
    });
    // trecerea verticală
    let mut out = Image::new(width, height);
    par_rows(&mut out.data, width * 4, |y0, chunk| {
        for (r, row) in chunk.chunks_exact_mut(width * 4).enumerate() {
            let (start, w) = &ty[y0 + r];
            let mut acc = vec![8192i32; width * 4];
            for (k, wk) in w.iter().enumerate() {
                let line = &mid[(start + k) * width * 4..(start + k + 1) * width * 4];
                for (a, v) in acc.iter_mut().zip(line) {
                    *a += i32::from(*v) * wk;
                }
            }
            for (d, a) in row.iter_mut().zip(&acc) {
                *d = (a >> 14).clamp(0, 255) as u8;
            }
        }
    });
    out
}

/// Cadru YUV 4:2:0 planar (Y, apoi U, apoi V), dimensiuni pare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct I420 {
    pub width: usize,
    pub height: usize,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

/// RGBA → I420, BT.709, domeniu limitat (16–235), pe mai multe fire. Lățimea și înălțimea trebuie să fie pare.
pub fn rgba_to_i420(src: &Image) -> Option<I420> {
    let (w, h) = (src.width, src.height);
    if w == 0 || h == 0 || w % 2 != 0 || h % 2 != 0 {
        return None;
    }
    let mut y = vec![0u8; w * h];
    par_rows(&mut y, w, |y0, chunk| {
        for (r, row) in chunk.chunks_exact_mut(w).enumerate() {
            let s = &src.data[(y0 + r) * w * 4..(y0 + r + 1) * w * 4];
            for (d, p) in row.iter_mut().zip(s.chunks_exact(4)) {
                *d = (((11966 * i32::from(p[0]) + 40254 * i32::from(p[1]) + 4064 * i32::from(p[2]) + 32768) >> 16) + 16) as u8;
            }
        }
    });
    let (cw, ch) = (w / 2, h / 2);
    let mut uv = vec![0u8; cw * ch * 2];
    // U și V pe câte un rând de croma, intercalate pe rând (u apoi v) ca să se poată paraleliza o singură dată
    par_rows(&mut uv, cw * 2, |y0, chunk| {
        for (r, row) in chunk.chunks_exact_mut(cw * 2).enumerate() {
            let cy = y0 + r;
            let (ru, rv) = row.split_at_mut(cw);
            let top = &src.data[(cy * 2) * w * 4..(cy * 2 + 1) * w * 4];
            let bot = &src.data[(cy * 2 + 1) * w * 4..(cy * 2 + 2) * w * 4];
            for (((u, v), t), b) in ru.iter_mut().zip(rv.iter_mut()).zip(top.chunks_exact(8)).zip(bot.chunks_exact(8)) {
                let r4 = (i32::from(t[0]) + i32::from(t[4]) + i32::from(b[0]) + i32::from(b[4]) + 2) >> 2;
                let g4 = (i32::from(t[1]) + i32::from(t[5]) + i32::from(b[1]) + i32::from(b[5]) + 2) >> 2;
                let b4 = (i32::from(t[2]) + i32::from(t[6]) + i32::from(b[2]) + i32::from(b[6]) + 2) >> 2;
                *u = (((-6596 * r4 - 22188 * g4 + 28784 * b4 + 32768) >> 16) + 128).clamp(0, 255) as u8;
                *v = (((28784 * r4 - 26145 * g4 - 2639 * b4 + 32768) >> 16) + 128).clamp(0, 255) as u8;
            }
        }
    });
    let mut u = Vec::with_capacity(cw * ch);
    let mut v = Vec::with_capacity(cw * ch);
    for row in uv.chunks_exact(cw * 2) {
        u.extend_from_slice(&row[..cw]);
        v.extend_from_slice(&row[cw..]);
    }
    Some(I420 { width: w, height: h, y, u, v })
}

/// Estompare cu pătrat (box blur) de rază `r` pe zona (x, y, w, h), două treceri separabile cu sumă glisantă; marginea se repetă.
pub fn box_blur(img: &mut Image, x: usize, y: usize, w: usize, h: usize, r: usize) {
    let (x1, y1) = ((x + w).min(img.width), (y + h).min(img.height));
    if x >= x1 || y >= y1 || r == 0 {
        return;
    }
    let (rw, rh) = (x1 - x, y1 - y);
    let stride = img.width * 4;
    let blur_line = |get: &dyn Fn(usize) -> [u8; 4], set: &mut dyn FnMut(usize, [u8; 4]), n: usize| {
        let win = (2 * r + 1) as i32;
        let at = |i: i64| get(i.clamp(0, n as i64 - 1) as usize);
        let mut acc = [0i32; 4];
        for k in -(r as i64)..=(r as i64) {
            let p = at(k);
            for c in 0..4 {
                acc[c] += i32::from(p[c]);
            }
        }
        for i in 0..n {
            set(i, [(acc[0] / win) as u8, (acc[1] / win) as u8, (acc[2] / win) as u8, (acc[3] / win) as u8]);
            let (add, sub) = (at(i as i64 + r as i64 + 1), at(i as i64 - r as i64));
            for c in 0..4 {
                acc[c] += i32::from(add[c]) - i32::from(sub[c]);
            }
        }
    };
    // orizontal
    for row in y..y1 {
        let base = row * stride + x * 4;
        let line: Vec<[u8; 4]> =
            (0..rw).map(|i| [img.data[base + i * 4], img.data[base + i * 4 + 1], img.data[base + i * 4 + 2], img.data[base + i * 4 + 3]]).collect();
        let data = &mut img.data;
        blur_line(&|i| line[i], &mut |i, p| data[base + i * 4..base + i * 4 + 4].copy_from_slice(&p), rw);
    }
    // vertical
    for col in x..x1 {
        let line: Vec<[u8; 4]> = (0..rh).map(|j| img.pixel(col, y + j)).collect();
        let data = &mut img.data;
        blur_line(&|i| line[i], &mut |j, p| data[((y + j) * img.width + col) * 4..((y + j) * img.width + col) * 4 + 4].copy_from_slice(&p), rh);
    }
}

/// Suprapune `top` (cu transparență) peste `dst` începând de la (x, y); părțile din afară se ignoră.
pub fn overlay(dst: &mut Image, top: &Image, x: i64, y: i64) {
    for ty in 0..top.height {
        let dy = y + ty as i64;
        if dy < 0 || dy >= dst.height as i64 {
            continue;
        }
        for tx in 0..top.width {
            let dx = x + tx as i64;
            if dx < 0 || dx >= dst.width as i64 {
                continue;
            }
            let s = top.pixel(tx, ty);
            let a = u32::from(s[3]);
            if a == 0 {
                continue;
            }
            let i = (dy as usize * dst.width + dx as usize) * 4;
            for (c, sc) in s.iter().take(3).enumerate() {
                let d = u32::from(dst.data[i + c]);
                dst.data[i + c] = ((u32::from(*sc) * a + d * (255 - a) + 127) / 255) as u8;
            }
            dst.data[i + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: usize, h: usize) -> Image {
        let mut im = Image::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                im.data[i..i + 4].copy_from_slice(&[(x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, 128, 255]);
            }
        }
        im
    }

    #[test]
    fn resize_keeps_flat_color_and_size() {
        let im = Image::filled(64, 48, [10, 200, 90, 255]);
        let r = resize(&im, 17, 9);
        assert_eq!((r.width, r.height), (17, 9));
        assert!(r.data.chunks_exact(4).all(|p| p == [10, 200, 90, 255]));
    }

    #[test]
    fn downscale_averages_a_checkerboard_instead_of_aliasing() {
        let mut im = Image::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let v = if (x + y) % 2 == 0 { 255 } else { 0 };
                im.data[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let r = resize(&im, 8, 8);
        assert!(r.data.chunks_exact(4).all(|p| (120..=136).contains(&p[0])), "gri mediu, nu alb/negru");
    }

    #[test]
    fn upscale_of_a_gradient_stays_monotonic() {
        let r = resize(&gradient(16, 4), 64, 8);
        let row: Vec<u8> = (0..64).map(|x| r.pixel(x, 3)[0]).collect();
        assert!(row.windows(2).all(|w| w[0] <= w[1] + 1));
    }

    #[test]
    fn i420_matches_bt709_limited_range_for_primaries() {
        let one = |c: [u8; 4]| rgba_to_i420(&Image::filled(2, 2, c)).unwrap();
        let white = one([255, 255, 255, 255]);
        assert_eq!((white.y[0], white.u[0], white.v[0]), (235, 128, 128));
        let black = one([0, 0, 0, 255]);
        assert_eq!((black.y[0], black.u[0], black.v[0]), (16, 128, 128));
        let red = one([255, 0, 0, 255]);
        assert!((i32::from(red.y[0]) - 63).abs() <= 1 && (i32::from(red.v[0]) - 240).abs() <= 1, "{:?}", (red.y[0], red.u[0], red.v[0]));
        assert!(rgba_to_i420(&Image::new(3, 2)).is_none());
    }

    #[test]
    fn box_blur_smooths_an_edge_but_leaves_outside_alone() {
        let mut im = Image::new(20, 10);
        for y in 0..10 {
            for x in 0..20 {
                let v = if x < 10 { 0 } else { 255 };
                im.data[(y * 20 + x) * 4..(y * 20 + x) * 4 + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let before = im.clone();
        box_blur(&mut im, 5, 2, 10, 6, 2);
        let mid = im.pixel(9, 4)[0];
        assert!(mid > 20 && mid < 235, "muchia s-a înmuiat: {mid}");
        assert_eq!(im.pixel(0, 0), before.pixel(0, 0));
        assert_eq!(im.pixel(19, 9), before.pixel(19, 9));
    }

    #[test]
    fn overlay_blends_and_clips() {
        let mut d = Image::filled(4, 4, [0, 0, 0, 255]);
        let t = Image::filled(2, 2, [255, 255, 255, 128]);
        overlay(&mut d, &t, 3, 3);
        assert_eq!(d.pixel(3, 3)[0], 128);
        assert_eq!(d.pixel(0, 0)[0], 0);
        overlay(&mut d, &t, -5, -5);
    }
}
