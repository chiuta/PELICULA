// SPDX-License-Identifier: Apache-2.0
use crate::geom::{dist_to_segment, Pt, Rect};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }
    pub const RED: Color = Color::rgb(230, 30, 30);
    pub const ORANGE: Color = Color::rgb(245, 140, 20);
    pub const YELLOW: Color = Color::rgb(255, 225, 20);
    pub const GREEN: Color = Color::rgb(30, 170, 60);
    pub const BLUE: Color = Color::rgb(30, 90, 230);
    pub const PURPLE: Color = Color::rgb(140, 50, 200);
    pub const BLACK: Color = Color::rgb(10, 10, 10);
    pub const WHITE: Color = Color::rgb(250, 250, 250);
    /// Paleta de pe bară.
    pub const PALETTE: [Color; 8] = [Color::RED, Color::ORANGE, Color::YELLOW, Color::GREEN, Color::BLUE, Color::PURPLE, Color::BLACK, Color::WHITE];
    /// Cu transparența schimbată.
    pub fn with_alpha(self, a: u8) -> Color {
        Color { a, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub color: Color,
    /// Grosimea liniei în pixeli (pentru text: mărimea literei = max(14, 5 × grosime)).
    pub width: f32,
}

impl Default for Style {
    fn default() -> Style {
        Style { color: Color::RED, width: 4.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Pen,
    Highlighter,
    Line,
    Arrow,
    Rect,
    Ellipse,
    Check,
    Text,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub kind: Kind,
    /// Pen/Highlighter: traseul; Line/Arrow/Rect/Ellipse/Check: două colțuri/capete; Text: un singur punct (colțul stânga-sus).
    pub pts: Vec<Pt>,
    pub style: Style,
    #[serde(default)]
    pub text: String,
    /// Doar pentru Rect/Ellipse: umplere translucidă.
    #[serde(default)]
    pub filled: bool,
}

impl Item {
    pub fn text_size(&self) -> f32 {
        (self.style.width * 5.0).max(14.0)
    }

    /// Dreptunghiul care cuprinde elementul (fără grosime).
    pub fn bounds(&self) -> Rect {
        let mut it = self.pts.iter();
        let Some(f) = it.next() else { return Rect::default() };
        let mut r = Rect::from_points(*f, *f);
        for p in it {
            r.x0 = r.x0.min(p.x);
            r.y0 = r.y0.min(p.y);
            r.x1 = r.x1.max(p.x);
            r.y1 = r.y1.max(p.y);
        }
        if self.kind == Kind::Text {
            let s = self.text_size();
            let lines: Vec<&str> = self.text.split('\n').collect();
            let wmax = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
            r.x1 = r.x0 + wmax * s * 0.55;
            r.y1 = r.y0 + lines.len() as f32 * s * 1.25;
        }
        r
    }

    /// Atinge `p` elementul (cu toleranța `tol` + jumătate din grosime)?
    pub fn hit(&self, p: Pt, tol: f32) -> bool {
        let reach = tol + self.style.width / 2.0;
        match self.kind {
            Kind::Pen | Kind::Highlighter => {
                let w = if self.kind == Kind::Highlighter { self.style.width * 1.5 } else { 0.0 };
                match self.pts.len() {
                    0 => false,
                    1 => p.dist(self.pts[0]) <= reach + w,
                    _ => self.pts.windows(2).any(|s| dist_to_segment(p, s[0], s[1]) <= reach + w),
                }
            }
            Kind::Line | Kind::Arrow => self.pts.len() >= 2 && dist_to_segment(p, self.pts[0], self.pts[1]) <= reach,
            Kind::Rect => {
                if self.pts.len() < 2 {
                    return false;
                }
                let r = Rect::from_points(self.pts[0], self.pts[1]);
                if self.filled && r.contains(p) {
                    return true;
                }
                let (a, b, c, d) = (Pt::new(r.x0, r.y0), Pt::new(r.x1, r.y0), Pt::new(r.x1, r.y1), Pt::new(r.x0, r.y1));
                [(a, b), (b, c), (c, d), (d, a)].iter().any(|(s, e)| dist_to_segment(p, *s, *e) <= reach)
            }
            Kind::Ellipse => {
                if self.pts.len() < 2 {
                    return false;
                }
                let r = Rect::from_points(self.pts[0], self.pts[1]);
                let (cx, cy, rx, ry) = ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0, (r.w() / 2.0).max(0.5), (r.h() / 2.0).max(0.5));
                let n = (((p.x - cx) / rx).powi(2) + ((p.y - cy) / ry).powi(2)).sqrt();
                if self.filled && n <= 1.0 {
                    return true;
                }
                // distanță aproximativă față de contur, în pixeli
                (n - 1.0).abs() * rx.min(ry) <= reach
            }
            Kind::Check | Kind::Text => self.bounds().inflate(tol).contains(p),
        }
    }
}

/// Documentul: dimensiunea capturii și adnotările, cu anulare și refacere.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub items: Vec<Item>,
    #[serde(skip)]
    redo: Vec<Item>,
}

impl Document {
    pub fn new(width: u32, height: u32) -> Document {
        Document { width, height, items: Vec::new(), redo: Vec::new() }
    }

    pub fn add(&mut self, item: Item) {
        self.items.push(item);
        self.redo.clear();
    }

    /// „Rückgängig”: scoate doar ultima adnotare.
    pub fn undo(&mut self) -> bool {
        match self.items.pop() {
            Some(i) => {
                self.redo.push(i);
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(i) => {
                self.items.push(i);
                true
            }
            None => false,
        }
    }

    /// „Coșul”: șterge toate adnotările sesiunii; se poate anula dintr-o singură mișcare cu `redo_all`.
    pub fn clear(&mut self) {
        let mut all = std::mem::take(&mut self.items);
        all.reverse();
        self.redo = all;
    }

    /// Radiera: scoate elementul cel mai de sus atins de `p`.
    pub fn erase_at(&mut self, p: Pt, tol: f32) -> bool {
        match self.items.iter().rposition(|i| i.hit(p, tol)) {
            Some(ix) => {
                let it = self.items.remove(ix);
                self.redo.clear();
                self.redo.push(it);
                true
            }
            None => false,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> anyhow::Result<Document> {
        let mut d: Document = serde_json::from_str(s)?;
        // limite împotriva fișierelor stricate sau ostile
        anyhow::ensure!(d.width > 0 && d.height > 0 && d.width <= 32768 && d.height <= 32768, "dimensiune nevalidă");
        anyhow::ensure!(d.items.len() <= 100_000, "prea multe elemente");
        for i in &mut d.items {
            anyhow::ensure!(i.pts.len() <= 1_000_000, "traseu prea lung");
            i.style.width = i.style.width.clamp(0.5, 200.0);
            i.pts.retain(|p| p.x.is_finite() && p.y.is_finite());
        }
        Ok(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (f32, f32), b: (f32, f32)) -> Item {
        Item { kind: Kind::Line, pts: vec![Pt::new(a.0, a.1), Pt::new(b.0, b.1)], style: Style::default(), text: String::new(), filled: false }
    }

    #[test]
    fn undo_removes_only_the_last_item_and_redo_restores_it() {
        let mut d = Document::new(100, 100);
        d.add(line((0.0, 0.0), (10.0, 10.0)));
        d.add(line((0.0, 5.0), (10.0, 5.0)));
        assert!(d.undo());
        assert_eq!(d.items.len(), 1);
        assert!(d.redo());
        assert_eq!(d.items.len(), 2);
        d.undo();
        d.add(line((1.0, 1.0), (2.0, 2.0)));
        assert!(!d.redo(), "o adnotare nouă golește refacerea");
    }

    #[test]
    fn clear_wipes_everything_and_can_be_taken_back_in_order() {
        let mut d = Document::new(100, 100);
        d.add(line((0.0, 0.0), (1.0, 1.0)));
        d.add(line((2.0, 2.0), (3.0, 3.0)));
        let before = d.items.clone();
        d.clear();
        assert!(d.items.is_empty());
        while d.redo() {}
        assert_eq!(d.items, before);
    }

    #[test]
    fn eraser_takes_the_topmost_hit() {
        let mut d = Document::new(100, 100);
        d.add(line((0.0, 50.0), (100.0, 50.0)));
        d.add(line((50.0, 0.0), (50.0, 100.0)));
        assert!(d.erase_at(Pt::new(50.0, 50.0), 3.0));
        assert_eq!(d.items.len(), 1);
        assert_eq!(d.items[0].pts[0], Pt::new(0.0, 50.0), "a rămas linia de dedesubt");
        assert!(!d.erase_at(Pt::new(10.0, 10.0), 3.0));
    }

    #[test]
    fn hollow_rect_is_hit_on_its_border_not_inside() {
        let r = Item { kind: Kind::Rect, pts: vec![Pt::new(10.0, 10.0), Pt::new(90.0, 90.0)], style: Style::default(), text: String::new(), filled: false };
        assert!(r.hit(Pt::new(10.0, 50.0), 2.0) && !r.hit(Pt::new(50.0, 50.0), 2.0));
        let f = Item { filled: true, ..r };
        assert!(f.hit(Pt::new(50.0, 50.0), 2.0));
    }

    #[test]
    fn ellipse_hit_on_outline() {
        let e = Item { kind: Kind::Ellipse, pts: vec![Pt::new(0.0, 0.0), Pt::new(100.0, 60.0)], style: Style::default(), text: String::new(), filled: false };
        assert!(e.hit(Pt::new(100.0, 30.0), 2.0) && !e.hit(Pt::new(50.0, 30.0), 2.0));
    }

    #[test]
    fn json_round_trip_and_hostile_input() {
        let mut d = Document::new(640, 480);
        d.add(line((0.0, 0.0), (5.0, 5.0)));
        let back = Document::from_json(&d.to_json()).unwrap();
        assert_eq!(back.items, d.items);
        assert!(Document::from_json(r#"{"width":0,"height":5,"items":[]}"#).is_err());
        assert!(Document::from_json(r#"{"width":99999,"height":5,"items":[]}"#).is_err());
        assert!(Document::from_json("nu e json").is_err());
    }
}
