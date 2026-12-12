// SPDX-License-Identifier: Apache-2.0
use crate::doc::{Color, Document, Item, Kind};
use crate::geom::{Pt, Rect};
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use image::RgbaImage;
use tiny_skia::{BlendMode, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

fn paint(c: Color, blend: BlendMode) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.r, c.g, c.b, c.a);
    p.anti_alias = true;
    p.blend_mode = blend;
    p
}

fn stroke(width: f32, cap: LineCap) -> Stroke {
    Stroke { width: width.max(0.5), line_cap: cap, line_join: LineJoin::Round, ..Stroke::default() }
}

fn font() -> Option<FontRef<'static>> {
    FontRef::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).ok()
}

/// Traseu neted prin mijloacele segmentelor (curbe pătratice), ca un marker adevărat.
fn smooth_path(pts: &[Pt]) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    match pts.len() {
        0 => return None,
        1 => {
            pb.move_to(pts[0].x, pts[0].y);
            pb.line_to(pts[0].x + 0.01, pts[0].y);
        }
        2 => {
            pb.move_to(pts[0].x, pts[0].y);
            pb.line_to(pts[1].x, pts[1].y);
        }
        n => {
            pb.move_to(pts[0].x, pts[0].y);
            for i in 1..n - 1 {
                let (m, c) = (Pt::new((pts[i].x + pts[i + 1].x) / 2.0, (pts[i].y + pts[i + 1].y) / 2.0), pts[i]);
                pb.quad_to(c.x, c.y, m.x, m.y);
            }
            pb.line_to(pts[n - 1].x, pts[n - 1].y);
        }
    }
    pb.finish()
}

fn draw_item(px: &mut Pixmap, it: &Item) {
    let st = it.style;
    let tf = Transform::identity();
    match it.kind {
        Kind::Pen => {
            if let Some(path) = smooth_path(&it.pts) {
                px.stroke_path(&path, &paint(st.color, BlendMode::SourceOver), &stroke(st.width, LineCap::Round), tf, None);
            }
        }
        Kind::Highlighter => {
            if let Some(path) = smooth_path(&it.pts) {
                // lat, translucid, cu „înmulțire”: textul de dedesubt rămâne lizibil, ca la un marker fluorescent
                let c = if st.color.a == 255 { st.color.with_alpha(120) } else { st.color };
                let sw = stroke(st.width * 3.0, LineCap::Butt);
                px.stroke_path(&path, &paint(c, BlendMode::Multiply), &sw, tf, None);
                // un strat ușor peste, ca să se vadă și pe fundal închis (înmulțirea cu negru nu schimbă nimic)
                px.stroke_path(&path, &paint(c.with_alpha(45), BlendMode::SourceOver), &sw, tf, None);
            }
        }
        Kind::Line | Kind::Arrow => {
            if it.pts.len() < 2 {
                return;
            }
            let (a, b) = (it.pts[0], it.pts[1]);
            let mut pb = PathBuilder::new();
            pb.move_to(a.x, a.y);
            pb.line_to(b.x, b.y);
            if it.kind == Kind::Arrow && a.dist(b) > 1.0 {
                let ang = (a.y - b.y).atan2(a.x - b.x);
                let len = (st.width * 4.0).max(14.0).min(a.dist(b));
                for s in [-0.5f32, 0.5] {
                    pb.move_to(b.x, b.y);
                    pb.line_to(b.x + len * (ang + s).cos(), b.y + len * (ang + s).sin());
                }
            }
            if let Some(path) = pb.finish() {
                px.stroke_path(&path, &paint(st.color, BlendMode::SourceOver), &stroke(st.width, LineCap::Round), tf, None);
            }
        }
        Kind::Rect | Kind::Ellipse => {
            if it.pts.len() < 2 {
                return;
            }
            let r = Rect::from_points(it.pts[0], it.pts[1]);
            let Some(tr) = tiny_skia::Rect::from_ltrb(r.x0, r.y0, r.x1.max(r.x0 + 0.1), r.y1.max(r.y0 + 0.1)) else { return };
            let path = if it.kind == Kind::Rect { Some(PathBuilder::from_rect(tr)) } else { PathBuilder::from_oval(tr) };
            let Some(path) = path else { return };
            if it.filled {
                px.fill_path(&path, &paint(st.color.with_alpha(70), BlendMode::SourceOver), FillRule::Winding, tf, None);
            }
            px.stroke_path(&path, &paint(st.color, BlendMode::SourceOver), &stroke(st.width, LineCap::Round), tf, None);
        }
        Kind::Check => {
            if it.pts.len() < 2 {
                return;
            }
            let r = Rect::from_points(it.pts[0], it.pts[1]);
            let (w, h) = (r.w().max(8.0), r.h().max(8.0));
            let mut pb = PathBuilder::new();
            pb.move_to(r.x0 + 0.06 * w, r.y0 + 0.55 * h);
            pb.line_to(r.x0 + 0.36 * w, r.y0 + 0.92 * h);
            pb.line_to(r.x0 + 0.96 * w, r.y0 + 0.08 * h);
            if let Some(path) = pb.finish() {
                px.stroke_path(&path, &paint(st.color, BlendMode::SourceOver), &stroke(st.width, LineCap::Round), tf, None);
            }
        }
        Kind::Text => draw_text(px, it),
    }
}

fn draw_text(px: &mut Pixmap, it: &Item) {
    let (Some(font), Some(origin)) = (font(), it.pts.first()) else { return };
    let size = it.text_size();
    let sf = font.as_scaled(PxScale::from(size));
    let (pw, ph) = (px.width() as i32, px.height() as i32);
    let c = it.style.color;
    let data = px.data_mut();
    for (ln, line) in it.text.split('\n').enumerate() {
        let mut x = origin.x;
        let base = origin.y + sf.ascent() + ln as f32 * size * 1.25;
        let mut prev = None;
        for ch in line.chars() {
            let id = font.glyph_id(ch);
            if let Some(p) = prev {
                x += sf.kern(p, id);
            }
            let g = id.with_scale_and_position(PxScale::from(size), point(x, base));
            x += sf.h_advance(id);
            prev = Some(id);
            let Some(og) = font.outline_glyph(g) else { continue };
            let bb = og.px_bounds();
            og.draw(|gx, gy, cov| {
                let (tx, ty) = (bb.min.x as i32 + gx as i32, bb.min.y as i32 + gy as i32);
                if tx < 0 || ty < 0 || tx >= pw || ty >= ph || cov <= 0.0 {
                    return;
                }
                let a = cov * c.a as f32 / 255.0;
                let i = ((ty * pw + tx) * 4) as usize;
                // pixmap premultiplicat
                for (k, v) in [c.r, c.g, c.b].iter().enumerate() {
                    let dst = data[i + k] as f32;
                    data[i + k] = (*v as f32 * a + dst * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
                }
                let da = data[i + 3] as f32;
                data[i + 3] = (255.0 * a + da * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
            });
        }
    }
}

/// Pune adnotările peste captură. `base` poate fi de orice dimensiune; coordonatele documentului sunt în pixeli ai capturii.
pub fn render(base: &RgbaImage, doc: &Document) -> RgbaImage {
    let (w, h) = (base.width().max(1), base.height().max(1));
    let Some(mut px) = Pixmap::new(w, h) else { return base.clone() };
    // captura e opacă: premultiplicatul coincide cu valorile directe
    for (d, s) in px.data_mut().chunks_exact_mut(4).zip(base.pixels()) {
        let a = s[3] as u32;
        d[0] = (s[0] as u32 * a / 255) as u8;
        d[1] = (s[1] as u32 * a / 255) as u8;
        d[2] = (s[2] as u32 * a / 255) as u8;
        d[3] = s[3];
    }
    for it in &doc.items {
        draw_item(&mut px, it);
    }
    let mut out = RgbaImage::new(w, h);
    for (d, s) in out.pixels_mut().zip(px.data().chunks_exact(4)) {
        let a = s[3] as u32;
        let un = |v: u8| (v as u32 * 255).checked_div(a).unwrap_or(0).min(255) as u8;
        *d = image::Rgba([un(s[0]), un(s[1]), un(s[2]), s[3]]);
    }
    out
}

/// Ca `render`, dar codifică direct PNG.
pub fn render_to_png(base: &RgbaImage, doc: &Document) -> anyhow::Result<Vec<u8>> {
    let img = render(base, doc);
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Style;
    use image::Rgba;

    fn white(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]))
    }

    fn item(kind: Kind, pts: &[(f32, f32)], color: Color, width: f32) -> Item {
        Item { kind, pts: pts.iter().map(|p| Pt::new(p.0, p.1)).collect(), style: Style { color, width }, text: String::new(), filled: false }
    }

    #[test]
    fn empty_document_leaves_the_capture_untouched() {
        let base = white(40, 30);
        assert_eq!(render(&base, &Document::new(40, 30)), base);
    }

    #[test]
    fn pen_line_paints_its_colour_and_nothing_far_away() {
        let mut d = Document::new(100, 100);
        d.add(item(Kind::Pen, &[(10.0, 50.0), (50.0, 50.0), (90.0, 50.0)], Color::BLUE, 6.0));
        let out = render(&white(100, 100), &d);
        assert_eq!(out.get_pixel(50, 50).0, [Color::BLUE.r, Color::BLUE.g, Color::BLUE.b, 255]);
        assert_eq!(out.get_pixel(50, 10).0, [255, 255, 255, 255]);
    }

    #[test]
    fn highlighter_keeps_dark_text_visible() {
        let mut base = white(100, 40);
        for x in 20..80 {
            base.put_pixel(x, 20, Rgba([0, 0, 0, 255]));
        }
        let mut d = Document::new(100, 40);
        d.add(item(Kind::Highlighter, &[(10.0, 20.0), (90.0, 20.0)], Color::YELLOW, 4.0));
        let out = render(&base, &d);
        assert!(out.get_pixel(50, 20).0[..3].iter().all(|c| *c < 90), "textul negru rămâne lizibil: {:?}", out.get_pixel(50, 20));
        let p = out.get_pixel(50, 25).0;
        assert!(p[0] > 200 && p[1] > 180 && p[2] < 160, "fundalul alb devine galben: {p:?}");
        let mut dark = RgbaImage::from_pixel(100, 40, Rgba([0, 0, 0, 255]));
        dark.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        let o = render(&dark, &d);
        assert!(o.get_pixel(50, 25)[0] > 0, "se vede și pe fundal negru");
    }

    #[test]
    fn rect_outline_is_hollow_and_filled_rect_tints_inside() {
        let mut d = Document::new(100, 100);
        d.add(item(Kind::Rect, &[(20.0, 20.0), (80.0, 80.0)], Color::RED, 4.0));
        let out = render(&white(100, 100), &d);
        assert_eq!(out.get_pixel(50, 50).0, [255, 255, 255, 255]);
        assert_eq!(out.get_pixel(20, 50).0[0], Color::RED.r);
        let mut d2 = Document::new(100, 100);
        let mut r = item(Kind::Rect, &[(20.0, 20.0), (80.0, 80.0)], Color::RED, 4.0);
        r.filled = true;
        d2.add(r);
        let out2 = render(&white(100, 100), &d2);
        assert!(out2.get_pixel(50, 50)[1] < 255);
    }

    #[test]
    fn arrow_has_a_head_and_check_draws_a_tick() {
        let mut d = Document::new(120, 120);
        d.add(item(Kind::Arrow, &[(10.0, 60.0), (100.0, 60.0)], Color::GREEN, 4.0));
        let out = render(&white(120, 120), &d);
        // pe vârf, în afara axei, există culoare (ramurile capului)
        let head: u32 = (45..60).map(|y| (out.get_pixel(92, y).0 != [255, 255, 255, 255]) as u32).sum();
        assert!(head > 0, "capul săgeții lipsește");
        let mut c = Document::new(60, 60);
        c.add(item(Kind::Check, &[(10.0, 10.0), (50.0, 50.0)], Color::GREEN, 5.0));
        let o = render(&white(60, 60), &c);
        assert_ne!(o.get_pixel(20, 40).0, [255, 255, 255, 255]);
    }

    #[test]
    fn ellipse_touches_its_axes_but_not_the_corner() {
        let mut d = Document::new(100, 100);
        d.add(item(Kind::Ellipse, &[(10.0, 10.0), (90.0, 90.0)], Color::PURPLE, 4.0));
        let out = render(&white(100, 100), &d);
        assert_ne!(out.get_pixel(50, 10).0, [255, 255, 255, 255]);
        assert_eq!(out.get_pixel(12, 12).0, [255, 255, 255, 255]);
    }

    #[test]
    fn text_is_rendered_including_diacritics_and_multiple_lines() {
        let mut d = Document::new(300, 120);
        let mut t = item(Kind::Text, &[(10.0, 10.0)], Color::BLACK, 6.0);
        t.text = "Șțăîâ\nAl doilea rând".into();
        d.add(t);
        let out = render(&white(300, 120), &d);
        let dark = |y0: u32, y1: u32| out.enumerate_pixels().filter(|(_, y, p)| *y >= y0 && *y < y1 && p[0] < 128).count();
        assert!(dark(10, 45) > 50, "prima linie");
        assert!(dark(48, 90) > 80, "a doua linie");
    }

    #[test]
    fn png_export_decodes_back_with_the_same_size() {
        let png = render_to_png(&white(33, 21), &Document::new(33, 21)).unwrap();
        let im = image::load_from_memory(&png).unwrap();
        assert_eq!((im.width(), im.height()), (33, 21));
    }

    #[test]
    fn items_outside_the_picture_do_not_panic() {
        let mut d = Document::new(50, 50);
        d.add(item(Kind::Pen, &[(-1e6, -1e6), (1e6, 1e6)], Color::RED, 100.0));
        d.add(item(Kind::Rect, &[(f32::MAX, 0.0), (0.0, f32::MAX)], Color::RED, 3.0));
        let mut t = item(Kind::Text, &[(-100.0, -100.0)], Color::RED, 3.0);
        t.text = "x".into();
        d.add(t);
        let _ = render(&white(50, 50), &d);
    }
}
