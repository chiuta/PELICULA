// SPDX-License-Identifier: Apache-2.0
use crate::geom::{Pt, Rect};
use image::{Rgba, RgbaImage};

/// Nivelurile de zoom ale întregului ecran.
pub const ZOOM_LEVELS: [f32; 6] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0];

/// Fereastra de vizualizare peste imaginea înghețată: nivel de zoom și centrul vizibil (în pixeli ai imaginii).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub level: usize,
    pub center: Pt,
    pub img_w: f32,
    pub img_h: f32,
}

impl View {
    pub fn new(img_w: u32, img_h: u32) -> View {
        View { level: 0, center: Pt::new(img_w as f32 / 2.0, img_h as f32 / 2.0), img_w: img_w as f32, img_h: img_h as f32 }
    }

    pub fn zoom(&self) -> f32 {
        ZOOM_LEVELS[self.level]
    }

    /// Partea imaginii vizibilă acum.
    pub fn visible(&self) -> Rect {
        let (w, h) = (self.img_w / self.zoom(), self.img_h / self.zoom());
        let x0 = (self.center.x - w / 2.0).clamp(0.0, self.img_w - w);
        let y0 = (self.center.y - h / 2.0).clamp(0.0, self.img_h - h);
        Rect { x0, y0, x1: x0 + w, y1: y0 + h }
    }

    fn recentre(&mut self) {
        let v = self.visible();
        self.center = Pt::new((v.x0 + v.x1) / 2.0, (v.y0 + v.y1) / 2.0);
    }

    /// Mărește un nivel, păstrând punctul din imagine de sub cursor (`focus`, în pixeli ai imaginii) pe loc.
    pub fn zoom_in(&mut self, focus: Pt) {
        self.step(focus, 1)
    }

    pub fn zoom_out(&mut self, focus: Pt) {
        self.step(focus, -1)
    }

    fn step(&mut self, focus: Pt, dir: i32) {
        let old = self.visible();
        let nl = (self.level as i32 + dir).clamp(0, ZOOM_LEVELS.len() as i32 - 1) as usize;
        if nl == self.level {
            return;
        }
        // poziția relativă a focarului în fereastra veche rămâne aceeași în cea nouă
        let (fx, fy) = ((focus.x - old.x0) / old.w().max(1.0), (focus.y - old.y0) / old.h().max(1.0));
        self.level = nl;
        let (w, h) = (self.img_w / self.zoom(), self.img_h / self.zoom());
        self.center = Pt::new(focus.x - fx * w + w / 2.0, focus.y - fy * h + h / 2.0);
        self.recentre();
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.center = Pt::new(self.center.x + dx, self.center.y + dy);
        self.recentre();
    }

    /// Punct de pe ecran (0..vw, 0..vh) -> punct din imagine.
    pub fn to_image(&self, p: Pt, vw: f32, vh: f32) -> Pt {
        let v = self.visible();
        Pt::new(v.x0 + p.x / vw * v.w(), v.y0 + p.y / vh * v.h())
    }
}

/// Lupa: decupează un cerc de rază `radius` în jurul lui `center` și îl mărește de `factor` ori (imagine pătrată
/// `2·radius`, în afara cercului transparent, cu un inel subțire).
pub fn magnify(src: &RgbaImage, center: Pt, radius: u32, factor: f32) -> RgbaImage {
    let r = radius.max(4);
    let d = 2 * r;
    let mut out = RgbaImage::from_pixel(d, d, Rgba([0, 0, 0, 0]));
    let f = factor.clamp(1.0, 16.0);
    let (sw, sh) = (src.width() as i64, src.height() as i64);
    for y in 0..d {
        for x in 0..d {
            let (dx, dy) = (x as f32 + 0.5 - r as f32, y as f32 + 0.5 - r as f32);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > r as f32 {
                continue;
            }
            if dist > r as f32 - 2.5 {
                out.put_pixel(x, y, Rgba([20, 20, 20, 255]));
                continue;
            }
            let sx = ((center.x + dx / f).floor() as i64).clamp(0, sw - 1);
            let sy = ((center.y + dy / f).floor() as i64).clamp(0, sh - 1);
            out.put_pixel(x, y, *src.get_pixel(sx as u32, sy as u32));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_levels_shrink_the_visible_area_and_stay_inside() {
        let mut v = View::new(1920, 1080);
        assert_eq!(v.visible().w(), 1920.0);
        v.zoom_in(Pt::new(100.0, 100.0));
        let r = v.visible();
        assert!((r.w() - 960.0).abs() < 0.01 && r.x0 >= 0.0 && r.y0 >= 0.0 && r.x1 <= 1920.0 && r.y1 <= 1080.0);
        for _ in 0..20 {
            v.zoom_in(Pt::new(1900.0, 1070.0));
        }
        assert_eq!(v.zoom(), 8.0);
        let r = v.visible();
        assert!(r.x1 <= 1920.0 + 0.01 && r.y1 <= 1080.0 + 0.01);
        for _ in 0..20 {
            v.zoom_out(Pt::new(0.0, 0.0));
        }
        assert_eq!(v.zoom(), 1.0);
    }

    #[test]
    fn the_point_under_the_cursor_stays_put_when_zooming() {
        let mut v = View::new(1000, 1000);
        let focus = Pt::new(300.0, 700.0);
        let (vw, vh) = (500.0, 500.0);
        let before = (focus.x / 1000.0 * vw, focus.y / 1000.0 * vh);
        v.zoom_in(focus);
        let r = v.visible();
        let after = ((focus.x - r.x0) / r.w() * vw, (focus.y - r.y0) / r.h() * vh);
        assert!((before.0 - after.0).abs() < 1.0 && (before.1 - after.1).abs() < 1.0, "{before:?} {after:?}");
        let back = v.to_image(Pt::new(after.0, after.1), vw, vh);
        assert!(back.dist(focus) < 2.0);
    }

    #[test]
    fn pan_is_clamped_to_the_image() {
        let mut v = View::new(800, 600);
        v.zoom_in(Pt::new(400.0, 300.0));
        v.pan(-10_000.0, -10_000.0);
        let r = v.visible();
        assert_eq!((r.x0, r.y0), (0.0, 0.0));
    }

    #[test]
    fn lens_magnifies_and_is_round() {
        let mut img = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 255]));
        img.put_pixel(50, 50, Rgba([255, 255, 255, 255]));
        let m = magnify(&img, Pt::new(50.5, 50.5), 20, 4.0);
        assert_eq!((m.width(), m.height()), (40, 40));
        assert_eq!(m.get_pixel(0, 0)[3], 0, "colțul e în afara cercului");
        // un pixel alb din sursă devine un bloc de ~4×4 în lupă
        let white = m.pixels().filter(|p| p.0 == [255, 255, 255, 255]).count();
        assert!((12..=20).contains(&white), "{white}");
        // extremele nu produc panică
        let _ = magnify(&img, Pt::new(-50.0, 500.0), 30, 100.0);
    }
}
