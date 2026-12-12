// SPDX-License-Identifier: Apache-2.0
//! Fereastra markerului: captura înghețată pe tot ecranul, bară de unelte, taste rapide, lupă, zoom, salvare, clipboard și tipărire.
use std::path::PathBuf;

use crate::output;
use crate::{magnify, render, snap45, square, Color, Document, Item, Kind, Pt, Style, View};
use eframe::egui::{self, Color32, Key, Modifiers, Pos2, Rect as ERect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use image::RgbaImage;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Draw(Kind),
    Eraser,
}

const TOOLS: [(Tool, &str); 9] = [
    (Tool::Draw(Kind::Pen), "mk_pen"),
    (Tool::Draw(Kind::Highlighter), "mk_hl"),
    (Tool::Draw(Kind::Line), "mk_line"),
    (Tool::Draw(Kind::Arrow), "mk_arrow"),
    (Tool::Draw(Kind::Rect), "mk_rect"),
    (Tool::Draw(Kind::Ellipse), "mk_ellipse"),
    (Tool::Draw(Kind::Check), "mk_check"),
    (Tool::Draw(Kind::Text), "mk_text"),
    (Tool::Eraser, "mk_eraser"),
];

pub type Labels = Box<dyn Fn(&'static str) -> String>;

struct App {
    tr: Labels,
    save_dir: PathBuf,
    base: RgbaImage,
    doc: Document,
    tool: Tool,
    style: Style,
    filled: bool,
    view: View,
    current: Option<Item>,
    typing: Option<(Pt, String)>,
    tex: Option<TextureHandle>,
    lens_tex: Option<TextureHandle>,
    dirty: bool,
    lens: bool,
    bar: bool,
    status: Option<(String, std::time::Instant)>,
    last_cursor: Option<Pt>,
}

impl App {
    fn new(base: RgbaImage, tr: Labels, save_dir: PathBuf) -> App {
        let (w, h) = (base.width(), base.height());
        App {
            tr,
            save_dir,
            base,
            doc: Document::new(w, h),
            tool: Tool::Draw(Kind::Pen),
            style: Style::default(),
            filled: false,
            view: View::new(w, h),
            current: None,
            typing: None,
            tex: None,
            lens_tex: None,
            dirty: true,
            lens: false,
            bar: true,
            status: None,
            last_cursor: None,
        }
    }

    fn say(&mut self, s: String) {
        self.status = Some((s, std::time::Instant::now()));
    }

    fn flat(&self) -> RgbaImage {
        render(&self.base, &self.doc)
    }

    fn commit_text(&mut self) {
        if let Some((p, t)) = self.typing.take() {
            if !t.trim().is_empty() {
                self.doc.add(Item { kind: Kind::Text, pts: vec![p], style: self.style, text: t, filled: false });
                self.dirty = true;
            }
        }
    }

    fn refresh_texture(&mut self, ctx: &egui::Context) {
        let mut tmp;
        let doc = if let Some(c) = &self.current {
            tmp = self.doc.clone();
            tmp.items.push(c.clone());
            &tmp
        } else {
            &self.doc
        };
        let img = render(&self.base, doc);
        let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
        match &mut self.tex {
            Some(t) => t.set(ci, TextureOptions::LINEAR),
            None => self.tex = Some(ctx.load_texture("marcator", ci, TextureOptions::LINEAR)),
        }
        self.dirty = false;
    }

    fn do_save(&mut self) {
        let img = self.flat();
        match output::save_png(&img, self.save_dir.clone()) {
            Ok(p) => self.say(format!("{} {}", (self.tr)("mk_saved"), p.display())),
            Err(e) => self.say(format!("{}: {e}", (self.tr)("mk_error"))),
        }
    }

    fn do_copy(&mut self) {
        let img = self.flat();
        match output::copy_to_clipboard(&img) {
            Ok(()) => self.say((self.tr)("mk_copied")),
            Err(e) => self.say(format!("{}: {e}", (self.tr)("mk_error"))),
        }
    }

    fn do_print(&mut self) {
        let img = self.flat();
        match output::print(&img) {
            Ok(()) => self.say((self.tr)("mk_printing")),
            Err(e) => self.say(format!("{}: {e}", (self.tr)("mk_error"))),
        }
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::Area::new("bar".into()).anchor(egui::Align2::CENTER_TOP, [0.0, 8.0]).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (t, key) in TOOLS {
                        if ui.selectable_label(self.tool == t, (self.tr)(key)).clicked() {
                            self.commit_text();
                            self.tool = t;
                        }
                    }
                    ui.separator();
                    for c in Color::PALETTE {
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                        ui.painter().rect_filled(r, 4.0, Color32::from_rgb(c.r, c.g, c.b));
                        if self.style.color == c {
                            ui.painter().rect_stroke(r.expand(2.0), 4.0, Stroke::new(2.0_f32, Color32::WHITE), egui::StrokeKind::Outside);
                        }
                        if resp.clicked() {
                            self.style.color = c;
                        }
                    }
                    ui.separator();
                    ui.add(egui::Slider::new(&mut self.style.width, 1.0..=40.0).text((self.tr)("mk_width")));
                    ui.checkbox(&mut self.filled, (self.tr)("mk_fill"));
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button((self.tr)("mk_undo")).clicked() {
                        self.commit_text();
                        self.doc.undo();
                        self.dirty = true;
                    }
                    if ui.button((self.tr)("mk_redo")).clicked() {
                        self.doc.redo();
                        self.dirty = true;
                    }
                    if ui.button((self.tr)("mk_trash")).clicked() {
                        self.typing = None;
                        self.doc.clear();
                        self.dirty = true;
                    }
                    ui.separator();
                    if ui.button("−").clicked() {
                        let f = self.focus();
                        self.view.zoom_out(f);
                    }
                    ui.label(format!("{}×", self.view.zoom()));
                    if ui.button("+").clicked() {
                        let f = self.focus();
                        self.view.zoom_in(f);
                    }
                    ui.toggle_value(&mut self.lens, (self.tr)("mk_lens"));
                    ui.separator();
                    if ui.button((self.tr)("mk_copy")).clicked() {
                        self.do_copy();
                    }
                    if ui.button((self.tr)("mk_save")).clicked() {
                        self.do_save();
                    }
                    if ui.button((self.tr)("mk_print")).clicked() {
                        self.do_print();
                    }
                    ui.separator();
                    if ui.button((self.tr)("mk_close")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        });
    }

    fn focus(&self) -> Pt {
        self.last_cursor.unwrap_or(self.view.center)
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let typing = self.typing.is_some();
        let mut close = false;
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::Z) {
                self.doc.undo();
                self.dirty = true;
            }
            if i.consume_key(Modifiers::COMMAND, Key::Y) || i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
                self.doc.redo();
                self.dirty = true;
            }
            if i.consume_key(Modifiers::COMMAND, Key::S) {
                self.do_save();
            }
            if i.consume_key(Modifiers::COMMAND, Key::C) && !typing {
                self.do_copy();
            }
            if i.consume_key(Modifiers::COMMAND, Key::P) {
                self.do_print();
            }
            if i.consume_key(Modifiers::NONE, Key::F9) {
                self.bar = !self.bar;
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                if typing {
                    self.typing = None;
                } else {
                    close = true;
                }
            }
            if !typing {
                for (key, tool) in [
                    (Key::P, Tool::Draw(Kind::Pen)),
                    (Key::H, Tool::Draw(Kind::Highlighter)),
                    (Key::L, Tool::Draw(Kind::Line)),
                    (Key::A, Tool::Draw(Kind::Arrow)),
                    (Key::R, Tool::Draw(Kind::Rect)),
                    (Key::E, Tool::Draw(Kind::Ellipse)),
                    (Key::K, Tool::Draw(Kind::Check)),
                    (Key::T, Tool::Draw(Kind::Text)),
                    (Key::X, Tool::Eraser),
                ] {
                    if i.consume_key(Modifiers::NONE, key) {
                        self.tool = tool;
                    }
                }
                if i.consume_key(Modifiers::NONE, Key::M) {
                    self.lens = !self.lens;
                }
                if i.consume_key(Modifiers::NONE, Key::Delete) {
                    self.doc.clear();
                    self.dirty = true;
                }
                if i.consume_key(Modifiers::NONE, Key::Plus) || i.consume_key(Modifiers::NONE, Key::Equals) {
                    let f = self.focus();
                    self.view.zoom_in(f);
                }
                if i.consume_key(Modifiers::NONE, Key::Minus) {
                    let f = self.focus();
                    self.view.zoom_out(f);
                }
                for (n, c) in Color::PALETTE.iter().enumerate() {
                    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8];
                    if i.consume_key(Modifiers::NONE, keys[n]) {
                        self.style.color = *c;
                    }
                }
            }
        });
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.keys(ctx);
        if self.dirty || self.tex.is_none() {
            self.refresh_texture(ctx);
        }
        let mut redraw = false;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ctx, |ui| {
            let avail = ui.available_rect_before_wrap();
            let (iw, ih) = (self.base.width() as f32, self.base.height() as f32);
            let s = (avail.width() / iw).min(avail.height() / ih);
            let disp = ERect::from_center_size(avail.center(), Vec2::new(iw * s, ih * s));
            let resp = ui.allocate_rect(disp, Sense::click_and_drag());
            let vis = self.view.visible();
            let uv = ERect::from_min_max(Pos2::new(vis.x0 / iw, vis.y0 / ih), Pos2::new(vis.x1 / iw, vis.y1 / ih));
            if let Some(t) = &self.tex {
                ui.painter().image(t.id(), disp, uv, Color32::WHITE);
            }
            let to_img = |p: Pos2, v: &View| v.to_image(Pt::new(p.x - disp.min.x, p.y - disp.min.y), disp.width(), disp.height());
            let hover = resp.hover_pos();
            if let Some(h) = hover {
                self.last_cursor = Some(to_img(h, &self.view));
            }
            // roata: zoom (cu cursorul ca focar)
            let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 && hover.is_some() {
                let f = self.focus();
                if scroll > 0.0 {
                    self.view.zoom_in(f);
                } else {
                    self.view.zoom_out(f);
                }
            }
            // clic dreapta sau mijloc + tragere: mută imaginea mărită
            if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) {
                let d = resp.drag_delta();
                let z = self.view.zoom();
                self.view.pan(-d.x / s / z, -d.y / s / z);
            }
            let shift = ctx.input(|i| i.modifiers.shift);
            if resp.drag_started_by(egui::PointerButton::Primary) {
                self.commit_text();
                if let (Some(p), Tool::Draw(k)) = (resp.interact_pointer_pos(), self.tool) {
                    if k != Kind::Text {
                        let p = to_img(p, &self.view);
                        let st = self.style;
                        self.current = Some(Item {
                            kind: k,
                            pts: vec![p],
                            style: st,
                            text: String::new(),
                            filled: self.filled && matches!(k, Kind::Rect | Kind::Ellipse),
                        });
                    }
                }
            }
            if resp.dragged_by(egui::PointerButton::Primary) {
                if let Some(p) = resp.interact_pointer_pos().map(|p| to_img(p, &self.view)) {
                    match (self.tool, self.current.as_mut()) {
                        (Tool::Eraser, _) => {
                            if self.doc.erase_at(p, 6.0 / self.view.zoom()) {
                                self.dirty = true;
                            }
                        }
                        (_, Some(c)) => {
                            let a = c.pts[0];
                            match c.kind {
                                Kind::Pen | Kind::Highlighter => {
                                    if c.pts.last().is_none_or(|l| l.dist(p) > 1.5) {
                                        c.pts.push(p);
                                        redraw = true;
                                    }
                                }
                                Kind::Line | Kind::Arrow => {
                                    c.pts.truncate(1);
                                    c.pts.push(if shift { snap45(a, p) } else { p });
                                    redraw = true;
                                }
                                _ => {
                                    c.pts.truncate(1);
                                    c.pts.push(if shift { square(a, p) } else { p });
                                    redraw = true;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            if resp.drag_stopped() {
                if let Some(c) = self.current.take() {
                    if c.pts.len() >= 2 || matches!(c.kind, Kind::Pen | Kind::Highlighter) {
                        self.doc.add(c);
                    }
                    self.dirty = true;
                }
            }
            if resp.clicked_by(egui::PointerButton::Primary) {
                if let Some(p) = resp.interact_pointer_pos().map(|p| to_img(p, &self.view)) {
                    match self.tool {
                        Tool::Draw(Kind::Text) => {
                            self.commit_text();
                            self.typing = Some((p, String::new()));
                        }
                        Tool::Eraser => {
                            if self.doc.erase_at(p, 6.0 / self.view.zoom()) {
                                self.dirty = true;
                            }
                        }
                        Tool::Draw(Kind::Pen | Kind::Highlighter) => {
                            // un singur clic = un punct
                            let st = self.style;
                            self.doc.add(Item {
                                kind: if self.tool == Tool::Draw(Kind::Pen) { Kind::Pen } else { Kind::Highlighter },
                                pts: vec![p],
                                style: st,
                                text: String::new(),
                                filled: false,
                            });
                            self.dirty = true;
                        }
                        _ => {}
                    }
                }
            }
            if redraw {
                self.dirty = true;
            }
            // lupa
            if self.lens {
                if let (Some(h), Some(c)) = (hover, self.last_cursor) {
                    let r = 110u32;
                    let m = magnify(&self.base, c, r, 2.5);
                    let ci = egui::ColorImage::from_rgba_unmultiplied([m.width() as usize, m.height() as usize], m.as_raw());
                    match &mut self.lens_tex {
                        Some(t) => t.set(ci, TextureOptions::LINEAR),
                        None => self.lens_tex = Some(ctx.load_texture("mk_lens", ci, TextureOptions::LINEAR)),
                    }
                    if let Some(t) = &self.lens_tex {
                        let rr = ERect::from_center_size(h + Vec2::new(140.0, -140.0), Vec2::splat(2.0 * r as f32));
                        ui.painter().image(t.id(), rr, ERect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                }
            }
            // câmp de text deasupra imaginii
            if let Some((p, _)) = self.typing.clone() {
                let v = self.view.visible();
                let sp = Pos2::new(disp.min.x + (p.x - v.x0) / v.w() * disp.width(), disp.min.y + (p.y - v.y0) / v.h() * disp.height());
                let mut done = false;
                egui::Area::new("txt".into()).fixed_pos(sp).order(egui::Order::Foreground).show(ctx, |ui| {
                    if let Some((_, t)) = self.typing.as_mut() {
                        let r = ui.add(egui::TextEdit::multiline(t).desired_width(320.0).desired_rows(1).hint_text((self.tr)("mk_type")));
                        r.request_focus();
                        let enter = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
                        if enter {
                            // Enter confirmă (Shift+Enter = rând nou); scoate newline-ul adăugat de câmp
                            while t.ends_with('\n') {
                                t.pop();
                            }
                            done = true;
                        }
                    }
                });
                if done {
                    self.commit_text();
                }
            }
        });
        if self.dirty {
            ctx.request_repaint();
        }
        if self.bar {
            self.toolbar(ctx);
        }
        if let Some((s, t)) = &self.status {
            if t.elapsed().as_secs() < 4 {
                egui::Area::new("st".into()).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -12.0]).show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(s);
                    });
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            } else {
                self.status = None;
            }
        }
    }
}

/// Deschide fereastra markerului peste `base` (captura înghețată). `tr` primește chei `mk_*`; `save_dir` e dosarul pentru PNG.
pub fn run(base: RgbaImage, tr: Labels, save_dir: PathBuf) -> anyhow::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_fullscreen(true).with_decorations(false).with_title("PELICULA · Marker"),
        ..Default::default()
    };
    eframe::run_native("PELICULA Marker", opts, Box::new(move |_| Ok(Box::new(App::new(base, tr, save_dir))))).map_err(|e| anyhow::anyhow!("{e}"))
}
