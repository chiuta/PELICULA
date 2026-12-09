// SPDX-License-Identifier: Apache-2.0
//! Adnotarea capturilor: săgeți, forme, evidențiere, pixelare (ascunderea
//! datelor sensibile), creion, text și pași numerotați. Rasterizor propriu.

use ab_glyph::{point, Font, FontVec, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub type P = [f32; 2];
pub type Color = [u8; 4];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    Arrow {
        a: P,
        b: P,
        color: Color,
        width: f32,
    },
    Line {
        a: P,
        b: P,
        color: Color,
        width: f32,
    },
    Rect {
        a: P,
        b: P,
        color: Color,
        width: f32,
    },
    Ellipse {
        a: P,
        b: P,
        color: Color,
        width: f32,
    },
    Highlight {
        a: P,
        b: P,
        color: Color,
    },
    Pixelate {
        a: P,
        b: P,
        block: u32,
    },
    /// Acoperire opacă. Spre deosebire de pixelare, nu lasă nimic de reconstituit:
    /// este unealta potrivită pentru parole, chei și date personale.
    Redact {
        a: P,
        b: P,
        color: Color,
    },
    /// Reflector: întunecă tot ce este în afara dreptunghiului.
    Spotlight {
        a: P,
        b: P,
    },
    Pen {
        points: Vec<P>,
        color: Color,
        width: f32,
    },
    Text {
        at: P,
        text: String,
        size: f32,
        color: Color,
    },
    Step {
        at: P,
        number: u32,
        radius: f32,
        color: Color,
    },
}

fn blend(img: &mut RgbaImage, x: i32, y: i32, c: Color, coverage: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 || coverage <= 0.0 {
        return;
    }
    let a = (c[3] as f32 / 255.0) * coverage.min(1.0);
    let px = img.get_pixel_mut(x as u32, y as u32);
    for (dst, src) in px.0.iter_mut().zip(c.iter()).take(3) {
        *dst = (*dst as f32 * (1.0 - a) + *src as f32 * a).round() as u8;
    }
    px.0[3] = (px.0[3] as f32 + (255.0 - px.0[3] as f32) * a).round() as u8;
}

fn dist_to_segment(p: P, a: P, b: P) -> f32 {
    let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
    let (wx, wy) = (p[0] - a[0], p[1] - a[1]);
    let len2 = vx * vx + vy * vy;
    let t = if len2 <= f32::EPSILON { 0.0 } else { ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0) };
    let (dx, dy) = (p[0] - (a[0] + t * vx), p[1] - (a[1] + t * vy));
    (dx * dx + dy * dy).sqrt()
}

/// Segment gros, cu capete rotunjite și margini netezite.
fn draw_segment(img: &mut RgbaImage, a: P, b: P, color: Color, width: f32) {
    let r = width.max(1.0) / 2.0;
    let x0 = (a[0].min(b[0]) - r - 1.0).floor() as i32;
    let x1 = (a[0].max(b[0]) + r + 1.0).ceil() as i32;
    let y0 = (a[1].min(b[1]) - r - 1.0).floor() as i32;
    let y1 = (a[1].max(b[1]) + r + 1.0).ceil() as i32;
    for y in y0.max(0)..=y1.min(img.height() as i32 - 1) {
        for x in x0.max(0)..=x1.min(img.width() as i32 - 1) {
            let d = dist_to_segment([x as f32 + 0.5, y as f32 + 0.5], a, b);
            blend(img, x, y, color, r + 0.5 - d);
        }
    }
}

fn draw_polyline(img: &mut RgbaImage, pts: &[P], color: Color, width: f32) {
    // Costul crește cu pixelii × punctele: punctele aproape suprapuse se elimină și numărul se plafonează
    // (un fișier cu milioane de puncte nu mai ține procesul minute în șir).
    let mut slim: Vec<P> = Vec::new();
    for p in pts {
        if !(p[0].is_finite() && p[1].is_finite()) {
            continue;
        }
        if slim.last().is_none_or(|l| (l[0] - p[0]).hypot(l[1] - p[1]) >= 0.5) {
            slim.push(*p);
        }
    }
    const MAX_PEN_POINTS: usize = 20_000;
    let step = slim.len().div_ceil(MAX_PEN_POINTS).max(1);
    let pts: Vec<P> = slim.iter().step_by(step).copied().collect();
    let pts = &pts[..];
    // Stratul se compune o singură dată, ca suprapunerile să nu dubleze opacitatea.
    if pts.is_empty() {
        return;
    }
    let r = width.max(1.0) / 2.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in pts {
        x0 = x0.min(p[0]);
        y0 = y0.min(p[1]);
        x1 = x1.max(p[0]);
        y1 = y1.max(p[1]);
    }
    let bx0 = ((x0 - r - 1.0).floor() as i32).max(0);
    let by0 = ((y0 - r - 1.0).floor() as i32).max(0);
    let bx1 = ((x1 + r + 1.0).ceil() as i32).min(img.width() as i32 - 1);
    let by1 = ((y1 + r + 1.0).ceil() as i32).min(img.height() as i32 - 1);
    if pts.len() == 1 {
        draw_segment(img, pts[0], pts[0], color, width);
        return;
    }
    for y in by0..=by1 {
        for x in bx0..=bx1 {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let mut best = f32::MAX;
            for w in pts.windows(2) {
                // Respingere rapidă pe caseta segmentului.
                if p[0] < w[0][0].min(w[1][0]) - r - 1.0
                    || p[0] > w[0][0].max(w[1][0]) + r + 1.0
                    || p[1] < w[0][1].min(w[1][1]) - r - 1.0
                    || p[1] > w[0][1].max(w[1][1]) + r + 1.0
                {
                    continue;
                }
                best = best.min(dist_to_segment(p, w[0], w[1]));
            }
            blend(img, x, y, color, r + 0.5 - best);
        }
    }
}

fn fill_triangle(img: &mut RgbaImage, t: [P; 3], color: Color) {
    let edge = |a: P, b: P, p: P| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let x0 = t.iter().map(|p| p[0]).fold(f32::MAX, f32::min).floor() as i32;
    let x1 = t.iter().map(|p| p[0]).fold(f32::MIN, f32::max).ceil() as i32;
    let y0 = t.iter().map(|p| p[1]).fold(f32::MAX, f32::min).floor() as i32;
    let y1 = t.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            // Supraeșantionare 2×2 pentru margini netede.
            let mut hit = 0;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let p = [x as f32 + ox, y as f32 + oy];
                let (e0, e1, e2) = (edge(t[0], t[1], p), edge(t[1], t[2], p), edge(t[2], t[0], p));
                if (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0) {
                    hit += 1;
                }
            }
            blend(img, x, y, color, hit as f32 / 4.0);
        }
    }
}

fn fill_circle(img: &mut RgbaImage, c: P, r: f32, color: Color) {
    // Intervalele se taie la imagine: o rază uriașă dintr-un fișier de adnotări nu mai blochează procesul.
    let (w, h) = (img.width() as i32, img.height() as i32);
    let (y0, y1) = (((c[1] - r - 1.0).floor() as i32).max(0), ((c[1] + r + 1.0).ceil() as i32).min(h - 1));
    let (x0, x1) = (((c[0] - r - 1.0).floor() as i32).max(0), ((c[0] + r + 1.0).ceil() as i32).min(w - 1));
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = ((x as f32 + 0.5 - c[0]).powi(2) + (y as f32 + 0.5 - c[1]).powi(2)).sqrt();
            blend(img, x, y, color, r + 0.5 - d);
        }
    }
}

fn norm_rect(a: P, b: P, img: &RgbaImage) -> (u32, u32, u32, u32) {
    let x0 = a[0].min(b[0]).max(0.0).round() as u32;
    let y0 = a[1].min(b[1]).max(0.0).round() as u32;
    let x1 = (a[0].max(b[0]).round().max(0.0) as u32).min(img.width());
    let y1 = (a[1].max(b[1]).round().max(0.0) as u32).min(img.height());
    (x0.min(x1), y0.min(y1), x1, y1)
}

fn pixelate(img: &mut RgbaImage, a: P, b: P, block: u32) {
    let (x0, y0, x1, y1) = norm_rect(a, b, img);
    let block = block.max(2);
    let mut by = y0;
    while by < y1 {
        let mut bx = x0;
        while bx < x1 {
            let (ex, ey) = ((bx + block).min(x1), (by + block).min(y1));
            let mut sum = [0u64; 4];
            let mut n = 0u64;
            for y in by..ey {
                for x in bx..ex {
                    let p = img.get_pixel(x, y).0;
                    for i in 0..4 {
                        sum[i] += p[i] as u64;
                    }
                    n += 1;
                }
            }
            let mean = |v: u64| v.checked_div(n).map(|m| m as u8);
            if let (Some(r), Some(g), Some(b), Some(a)) = (mean(sum[0]), mean(sum[1]), mean(sum[2]), mean(sum[3])) {
                let avg = Rgba([r, g, b, a]);
                for y in by..ey {
                    for x in bx..ex {
                        img.put_pixel(x, y, avg);
                    }
                }
            }
            bx += block;
        }
        by += block;
    }
}

/// Fontul sistemului (sans-serif, aldin), încărcat o singură dată.
fn system_font() -> Option<&'static FontVec> {
    static FONT: OnceLock<Option<FontVec>> = OnceLock::new();
    FONT.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let families = [
            fontdb::Family::Name("DejaVu Sans"),
            fontdb::Family::Name("Liberation Sans"),
            fontdb::Family::Name("Noto Sans"),
            fontdb::Family::Name("Segoe UI"),
            fontdb::Family::Name("Helvetica Neue"),
            fontdb::Family::Name("Arial"),
            fontdb::Family::SansSerif,
        ];
        let id = db.query(&fontdb::Query { families: &families, weight: fontdb::Weight::BOLD, ..Default::default() })?;
        db.with_face_data(id, |data, index| FontVec::try_from_vec_and_index(data.to_vec(), index).ok())?
    })
    .as_ref()
}

/// Lățimea textului în pixeli (0 dacă nu există niciun font).
pub fn text_width(text: &str, size: f32) -> f32 {
    system_font()
        .map(|f| {
            let sf = f.as_scaled(PxScale::from(size));
            text.chars().map(|c| sf.h_advance(sf.glyph_id(c))).sum()
        })
        .unwrap_or(0.0)
}

fn draw_text(img: &mut RgbaImage, at: P, text: &str, size: f32, color: Color) {
    let Some(font) = system_font() else { return };
    // Mărimea se limitează la de două ori latura imaginii (cel mult 4096 px): fără alocări uriașe.
    let cap = (img.width().max(img.height()) as f32 * 2.0).clamp(64.0, 4096.0);
    let scale = PxScale::from(if size.is_finite() { size.clamp(6.0, cap) } else { 6.0 });
    let sf = font.as_scaled(scale);
    let mut y = at[1] + sf.ascent();
    for line in text.lines() {
        let mut x = at[0];
        for ch in line.chars() {
            let id = sf.glyph_id(ch);
            let glyph = id.with_scale_and_position(scale, point(x, y));
            x += sf.h_advance(id);
            if let Some(outline) = font.outline_glyph(glyph) {
                let b = outline.px_bounds();
                outline.draw(|gx, gy, cov| {
                    blend(img, b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, color, cov);
                });
            }
        }
        y += sf.height() + sf.line_gap();
    }
}

fn contrast(c: Color) -> Color {
    let lum = 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32;
    if lum > 150.0 {
        [0, 0, 0, 255]
    } else {
        [255, 255, 255, 255]
    }
}

fn draw_shape(img: &mut RgbaImage, s: &Shape) {
    match s {
        Shape::Line { a, b, color, width } => draw_segment(img, *a, *b, *color, *width),
        Shape::Arrow { a, b, color, width } => {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1.0 {
                return;
            }
            let (ux, uy) = (dx / len, dy / len);
            let head = (width * 4.5).max(12.0).min(len);
            let base = [b[0] - ux * head, b[1] - uy * head];
            let half = head * 0.5;
            draw_segment(img, *a, [base[0] + ux, base[1] + uy], *color, *width);
            fill_triangle(img, [*b, [base[0] - uy * half, base[1] + ux * half], [base[0] + uy * half, base[1] - ux * half]], *color);
        }
        Shape::Rect { a, b, color, width } => {
            draw_polyline(img, &[*a, [b[0], a[1]], *b, [a[0], b[1]], *a], *color, *width);
        }
        Shape::Ellipse { a, b, color, width } => {
            let (cx, cy) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
            let (rx, ry) = ((b[0] - a[0]).abs() / 2.0, (b[1] - a[1]).abs() / 2.0);
            let n = 96;
            let pts: Vec<P> = (0..=n)
                .map(|i| {
                    let t = i as f32 / n as f32 * std::f32::consts::TAU;
                    [cx + rx * t.cos(), cy + ry * t.sin()]
                })
                .collect();
            draw_polyline(img, &pts, *color, *width);
        }
        Shape::Highlight { a, b, color } => {
            let (x0, y0, x1, y1) = norm_rect(*a, *b, img);
            for y in y0..y1 {
                for x in x0..x1 {
                    blend(img, x as i32, y as i32, *color, 1.0);
                }
            }
        }
        Shape::Pixelate { a, b, block } => pixelate(img, *a, *b, *block),
        Shape::Redact { a, b, color } => {
            let (x0, y0, x1, y1) = norm_rect(*a, *b, img);
            for y in y0..y1 {
                for x in x0..x1 {
                    img.put_pixel(x, y, Rgba([color[0], color[1], color[2], 255]));
                }
            }
        }
        Shape::Spotlight { a, b } => {
            let (x0, y0, x1, y1) = norm_rect(*a, *b, img);
            for y in 0..img.height() {
                for x in 0..img.width() {
                    if x < x0 || x >= x1 || y < y0 || y >= y1 {
                        blend(img, x as i32, y as i32, [0, 0, 0, 150], 1.0);
                    }
                }
            }
        }
        Shape::Pen { points, color, width } => draw_polyline(img, points, *color, *width),
        Shape::Text { at, text, size, color } => draw_text(img, *at, text, *size, *color),
        Shape::Step { at, number, radius, color } => {
            fill_circle(img, *at, *radius, *color);
            let label = number.to_string();
            let size = radius.clamp(0.0, 4096.0) * 1.25;
            let w = text_width(&label, size);
            draw_text(img, [at[0] - w / 2.0, at[1] - size * 0.6], &label, size, contrast(*color));
        }
    }
}

/// Distanța cu semn până la un dreptunghi rotunjit centrat în origine.
fn rounded_rect_distance(px: f32, py: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
    let (qx, qy) = (px.abs() - (half_w - radius), py.abs() - (half_h - radius));
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius
}

/// „Înfrumusețare”: imaginea este așezată pe un fundal colorat, cu margine,
/// colțuri rotunjite și umbră — bună pentru prezentări și documentație.
pub fn beautify(src: &RgbaImage, padding: u32, radius: u32, background: [u8; 3], shadow: bool) -> RgbaImage {
    let pad = padding.min(2000);
    let (w, h) = (src.width(), src.height());
    let mut out = RgbaImage::from_pixel(w + 2 * pad, h + 2 * pad, Rgba([background[0], background[1], background[2], 255]));
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let r = (radius as f32).min(hw).min(hh);
    let (cx, cy) = (pad as f32 + hw, pad as f32 + hh);
    if shadow && pad > 0 {
        let spread = (pad as f32 * 0.6).max(1.0);
        let drop = pad as f32 * 0.18;
        for y in 0..out.height() {
            for x in 0..out.width() {
                let d = rounded_rect_distance(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy - drop, hw, hh, r);
                if d < spread {
                    let k = (1.0 - d.max(0.0) / spread).powi(2) * 0.45;
                    blend(&mut out, x as i32, y as i32, [0, 0, 0, 255], k);
                }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let d = rounded_rect_distance(x as f32 + 0.5 - hw, y as f32 + 0.5 - hh, hw, hh, r);
            let cover = (0.5 - d).clamp(0.0, 1.0);
            if cover > 0.0 {
                let p = src.get_pixel(x, y).0;
                blend(&mut out, (x + pad) as i32, (y + pad) as i32, p, cover);
            }
        }
    }
    out
}

/// Aplică adnotările pe o copie a imaginii.
pub fn render(base: &RgbaImage, shapes: &[Shape]) -> RgbaImage {
    let mut img = base.clone();
    for s in shapes {
        draw_shape(&mut img, s);
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]))
    }

    #[test]
    fn line_and_arrow_paint_inside_and_never_panic_outside() {
        let red = [255, 0, 0, 255];
        let img = render(
            &white(100, 100),
            &[
                Shape::Line { a: [10.0, 50.0], b: [90.0, 50.0], color: red, width: 4.0 },
                Shape::Arrow { a: [-50.0, -50.0], b: [500.0, 500.0], color: red, width: 6.0 },
                Shape::Ellipse { a: [-20.0, -20.0], b: [300.0, 300.0], color: red, width: 3.0 },
                Shape::Step { at: [99.0, 99.0], number: 12, radius: 14.0, color: red },
            ],
        );
        assert_eq!(img.get_pixel(50, 50).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(50, 20).0, [255, 255, 255, 255]);
    }

    #[test]
    fn highlight_blends_and_pixelate_averages() {
        let mut base = white(40, 40);
        for y in 0..40 {
            for x in 0..20 {
                base.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        let img = render(&base, &[Shape::Highlight { a: [30.0, 0.0], b: [40.0, 10.0], color: [255, 255, 0, 128] }]);
        let p = img.get_pixel(35, 5).0;
        assert!(p[0] == 255 && p[1] == 255 && p[2] < 140 && p[2] > 110);
        let img = render(&base, &[Shape::Pixelate { a: [0.0, 0.0], b: [40.0, 40.0], block: 40 }]);
        let p = img.get_pixel(3, 3).0;
        assert!(p[0] > 120 && p[0] < 135, "{p:?}");
        assert_eq!(img.get_pixel(39, 39).0, p);
    }

    #[test]
    fn redact_is_opaque_spotlight_dims_outside_and_beautify_frames() {
        let img = render(
            &white(40, 40),
            &[Shape::Redact { a: [0.0, 0.0], b: [10.0, 10.0], color: [0, 0, 0, 10] }, Shape::Spotlight { a: [20.0, 20.0], b: [30.0, 30.0] }],
        );
        assert_eq!(img.get_pixel(5, 5).0, [0, 0, 0, 255], "acoperirea ignoră transparența cerută");
        assert_eq!(img.get_pixel(25, 25).0, [255, 255, 255, 255]);
        assert!(img.get_pixel(35, 35).0[0] < 130);

        let framed = beautify(&white(100, 60), 20, 12, [30, 41, 59], true);
        assert_eq!((framed.width(), framed.height()), (140, 100));
        assert_eq!(framed.get_pixel(70, 50).0, [255, 255, 255, 255], "centrul rămâne imaginea");
        assert_eq!(framed.get_pixel(0, 0).0, [30, 41, 59, 255], "colțul pânzei este fundalul");
        assert_ne!(framed.get_pixel(20, 20).0, [255, 255, 255, 255], "colțul imaginii este rotunjit");
        assert!(framed.get_pixel(70, 88).0[0] < 30, "sub imagine cade umbra");
    }

    #[test]
    fn hostile_sizes_are_bounded() {
        // Regresie (audit): `radius`/`size` uriașe blocau procesul sau cereau gigaocteți.
        let base = white(100, 80);
        let t = std::time::Instant::now();
        let shapes = [
            Shape::Step { at: [5.0, 5.0], number: u32::MAX, radius: 1e9, color: [1, 2, 3, 255] },
            Shape::Text { at: [0.0, 0.0], text: "A".repeat(2000), size: 1e9, color: [0, 0, 0, 255] },
            Shape::Text { at: [0.0, 0.0], text: "x".into(), size: f32::INFINITY, color: [0, 0, 0, 255] },
            Shape::Arrow { a: [-1e30, 1e30], b: [0.0, 0.0], color: [255, 0, 0, 255], width: 1e9 },
        ];
        let out = render(&base, &shapes);
        assert_eq!((out.width(), out.height()), (100, 80));
        assert!(t.elapsed().as_secs() < 20, "durată: {:?}", t.elapsed());
        // Penă cu milioane de puncte: se termină repede.
        let t = std::time::Instant::now();
        let pen = Shape::Pen { points: (0..2_000_000).map(|i| [(i % 100) as f32, (i % 80) as f32]).collect(), color: [0, 0, 0, 255], width: 3.0 };
        let _ = render(&base, &[pen]);
        assert!(t.elapsed().as_secs() < 10, "pen: {:?}", t.elapsed());
    }

    #[test]
    fn shapes_serialize() {
        let s = Shape::Text { at: [1.0, 2.0], text: "Aici — ăîâșț".into(), size: 20.0, color: [0, 0, 0, 255] };
        let j = serde_json::to_string(&s).unwrap();
        assert!(j.contains("\"kind\":\"text\""));
        assert_eq!(serde_json::from_str::<Shape>(&j).unwrap(), s);
    }
}
