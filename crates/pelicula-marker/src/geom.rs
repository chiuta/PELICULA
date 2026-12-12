// SPDX-License-Identifier: Apache-2.0
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub fn new(x: f32, y: f32) -> Pt {
        Pt { x, y }
    }
    pub fn dist(self, o: Pt) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
}

/// Dreptunghi normalizat (x0<=x1, y0<=y1).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    pub fn from_points(a: Pt, b: Pt) -> Rect {
        Rect { x0: a.x.min(b.x), y0: a.y.min(b.y), x1: a.x.max(b.x), y1: a.y.max(b.y) }
    }
    pub fn w(&self) -> f32 {
        self.x1 - self.x0
    }
    pub fn h(&self) -> f32 {
        self.y1 - self.y0
    }
    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.x0 && p.x <= self.x1 && p.y >= self.y0 && p.y <= self.y1
    }
    pub fn inflate(&self, d: f32) -> Rect {
        Rect { x0: self.x0 - d, y0: self.y0 - d, x1: self.x1 + d, y1: self.y1 + d }
    }
}

/// Distanța de la punctul `p` la segmentul `a`–`b`.
pub fn dist_to_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    if l2 <= f32::EPSILON {
        return p.dist(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0);
    p.dist(Pt::new(a.x + t * dx, a.y + t * dy))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn segment_distance() {
        let (a, b) = (Pt::new(0.0, 0.0), Pt::new(10.0, 0.0));
        assert!((dist_to_segment(Pt::new(5.0, 3.0), a, b) - 3.0).abs() < 1e-4);
        assert!((dist_to_segment(Pt::new(-4.0, 3.0), a, b) - 5.0).abs() < 1e-4);
        assert!((dist_to_segment(Pt::new(1.0, 1.0), a, a) - 2f32.sqrt()).abs() < 1e-4);
    }
    #[test]
    fn rect_normalises() {
        let r = Rect::from_points(Pt::new(9.0, 2.0), Pt::new(1.0, 8.0));
        assert_eq!((r.x0, r.y0, r.x1, r.y1), (1.0, 2.0, 9.0, 8.0));
        assert!(r.contains(Pt::new(5.0, 5.0)) && !r.contains(Pt::new(0.0, 5.0)));
    }
}

/// Cu Shift: aliniază `b` față de `a` la multipli de 45° (pentru linii și săgeți).
pub fn snap45(a: Pt, b: Pt) -> Pt {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-3 {
        return b;
    }
    let step = std::f32::consts::FRAC_PI_4;
    let ang = (dy.atan2(dx) / step).round() * step;
    Pt::new(a.x + len * ang.cos(), a.y + len * ang.sin())
}

/// Cu Shift: face din dreptunghiul `a`–`b` un pătrat (pentru dreptunghi, elipsă → cerc, bifă).
pub fn square(a: Pt, b: Pt) -> Pt {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let s = dx.abs().max(dy.abs());
    Pt::new(a.x + s * if dx < 0.0 { -1.0 } else { 1.0 }, a.y + s * if dy < 0.0 { -1.0 } else { 1.0 })
}

#[cfg(test)]
mod snap_tests {
    use super::*;
    #[test]
    fn snapping() {
        let a = Pt::new(0.0, 0.0);
        let s = snap45(a, Pt::new(100.0, 8.0));
        assert!(s.y.abs() < 1e-3 && s.x > 99.0);
        let d = snap45(a, Pt::new(50.0, 60.0));
        assert!((d.x - d.y).abs() < 1e-3);
        let q = square(a, Pt::new(-30.0, 10.0));
        assert_eq!((q.x, q.y), (-30.0, 30.0));
    }
}
