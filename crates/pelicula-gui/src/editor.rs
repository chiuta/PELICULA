// SPDX-License-Identifier: Apache-2.0
//! Editorul de adnotări: formele confirmate sunt rasterizate de nucleu
//! (exact ca la salvare), iar forma în curs de desenare este previzualizată.

use eframe::egui;
use pelicula_core::annotate::{self, Shape, P};

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Arrow,
    Line,
    Rect,
    Ellipse,
    Highlight,
    Pixelate,
    Redact,
    Spotlight,
    Pen,
    Text,
    Step,
}

pub struct Editor {
    base: image::RgbaImage,
    shapes: Vec<Shape>,
    undone: Vec<Shape>,
    tex: egui::TextureHandle,
    drag_from: Option<P>,
    pen: Vec<P>,
}

impl Editor {
    pub fn new(ctx: &egui::Context, base: image::RgbaImage) -> Editor {
        let tex = crate::load_texture(ctx, "editor", &base);
        Editor { base, shapes: Vec::new(), undone: Vec::new(), tex, drag_from: None, pen: Vec::new() }
    }

    pub fn rendered(&self) -> image::RgbaImage {
        annotate::render(&self.base, &self.shapes)
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.tex = crate::load_texture(ctx, "editor", &self.rendered());
    }

    pub fn undo(&mut self, ctx: &egui::Context) {
        if let Some(s) = self.shapes.pop() {
            self.undone.push(s);
            self.refresh(ctx);
        }
    }

    pub fn redo(&mut self, ctx: &egui::Context) {
        if let Some(s) = self.undone.pop() {
            self.shapes.push(s);
            self.refresh(ctx);
        }
    }

    /// Așază captura (cu adnotările ei) pe un fundal, cu colțuri rotunjite și umbră.
    pub fn beautify(&mut self, ctx: &egui::Context, background: [u8; 3]) {
        let pad = (self.base.width().max(self.base.height()) / 22).clamp(16, 96);
        self.base = annotate::beautify(&self.rendered(), pad, pad / 3, background, true);
        self.shapes.clear();
        self.undone.clear();
        self.refresh(ctx);
    }

    fn push(&mut self, ctx: &egui::Context, s: Shape) {
        self.shapes.push(s);
        self.undone.clear();
        self.refresh(ctx);
    }

    pub fn clear(&mut self, ctx: &egui::Context) {
        if !self.shapes.is_empty() {
            self.shapes.clear();
            self.refresh(ctx);
        }
    }

    fn next_step(&self) -> u32 {
        self.shapes.iter().filter(|s| matches!(s, Shape::Step { .. })).count() as u32 + 1
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tool: Tool, rgb: [u8; 3], width: f32, text: &str) {
        let (iw, ih) = (self.base.width() as f32, self.base.height() as f32);
        let avail = ui.available_size();
        let scale = (avail.x / iw).min(avail.y.max(240.0) / ih).clamp(0.05, 1.0);
        let (resp, painter) = ui.allocate_painter(egui::vec2(iw * scale, ih * scale), egui::Sense::click_and_drag());
        let rect = resp.rect;
        painter.image(self.tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        let to_img = |p: egui::Pos2| -> P { [((p.x - rect.min.x) / scale).clamp(0.0, iw), ((p.y - rect.min.y) / scale).clamp(0.0, ih)] };
        let to_screen = |p: P| egui::pos2(rect.min.x + p[0] * scale, rect.min.y + p[1] * scale);
        let color = [rgb[0], rgb[1], rgb[2], 255];
        let stroke = egui::Stroke::new((width * scale).max(1.0), egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        let pos = resp.interact_pointer_pos();

        // Unelte „dintr-un clic”.
        if matches!(tool, Tool::Text | Tool::Step) {
            if resp.clicked() {
                if let Some(p) = pos {
                    let at = to_img(p);
                    let shape = match tool {
                        Tool::Step => Some(Shape::Step { at, number: self.next_step(), radius: (width * 3.0).max(14.0), color }),
                        _ if !text.trim().is_empty() => Some(Shape::Text { at, text: text.to_string(), size: (width * 5.0).max(14.0), color }),
                        _ => None,
                    };
                    if let Some(s) = shape {
                        self.push(ctx, s);
                    }
                }
            }
            return;
        }

        if resp.drag_started() {
            if let Some(p) = pos {
                self.drag_from = Some(to_img(p));
                self.pen = vec![to_img(p)];
            }
        }
        if let (Some(a), Some(p)) = (self.drag_from, pos) {
            let b = to_img(p);
            if tool == Tool::Pen && resp.dragged() && self.pen.last().map(|l| (l[0] - b[0]).abs() + (l[1] - b[1]).abs() > 1.5).unwrap_or(true) {
                self.pen.push(b);
            }
            // Previzualizare.
            let (sa, sb) = (to_screen(a), to_screen(b));
            match tool {
                Tool::Arrow | Tool::Line => {
                    painter.line_segment([sa, sb], stroke);
                }
                Tool::Pen => {
                    let pts: Vec<egui::Pos2> = self.pen.iter().map(|p| to_screen(*p)).collect();
                    painter.add(egui::Shape::line(pts, stroke));
                }
                _ => {
                    let r = egui::Rect::from_two_pos(sa, sb);
                    let thin = if matches!(tool, Tool::Highlight | Tool::Pixelate | Tool::Redact | Tool::Spotlight) {
                        egui::Stroke::new(1.5_f32, egui::Color32::WHITE)
                    } else {
                        stroke
                    };
                    if tool == Tool::Ellipse {
                        let n = 64;
                        let pts: Vec<egui::Pos2> = (0..=n)
                            .map(|i| {
                                let t = i as f32 / n as f32 * std::f32::consts::TAU;
                                egui::pos2(r.center().x + r.width() / 2.0 * t.cos(), r.center().y + r.height() / 2.0 * t.sin())
                            })
                            .collect();
                        painter.add(egui::Shape::line(pts, thin));
                    } else {
                        for (m, n) in [
                            (r.left_top(), r.right_top()),
                            (r.right_top(), r.right_bottom()),
                            (r.right_bottom(), r.left_bottom()),
                            (r.left_bottom(), r.left_top()),
                        ] {
                            painter.line_segment([m, n], thin);
                        }
                    }
                }
            }
            if resp.drag_stopped() {
                let moved = (a[0] - b[0]).abs() + (a[1] - b[1]).abs() > 3.0;
                let shape = match tool {
                    Tool::Arrow => Some(Shape::Arrow { a, b, color, width }),
                    Tool::Line => Some(Shape::Line { a, b, color, width }),
                    Tool::Rect => Some(Shape::Rect { a, b, color, width }),
                    Tool::Ellipse => Some(Shape::Ellipse { a, b, color, width }),
                    Tool::Highlight => Some(Shape::Highlight { a, b, color: [rgb[0], rgb[1], rgb[2], 110] }),
                    Tool::Pixelate => Some(Shape::Pixelate { a, b, block: (width * 2.5).max(6.0) as u32 }),
                    Tool::Redact => Some(Shape::Redact { a, b, color: [0, 0, 0, 255] }),
                    Tool::Spotlight => Some(Shape::Spotlight { a, b }),
                    Tool::Pen => Some(Shape::Pen { points: std::mem::take(&mut self.pen), color, width }),
                    _ => None,
                };
                self.drag_from = None;
                if let (true, Some(s)) = (moved, shape) {
                    self.push(ctx, s);
                }
            }
        } else if !resp.dragged() {
            self.drag_from = None;
        }
    }
}
