// SPDX-License-Identifier: Apache-2.0
//! Editorul vizual de tăiere: o bandă de cadre peste durata clipului, două
//! mânere (început și sfârșit) și previzualizarea cadrului de la mânerul mutat
//! ultimul. Calculele (timp ↔ coordonată, limite, lovirea mânerelor) sunt
//! funcții pure, testate; cadrele sunt extrase cu FFmpeg pe fire separate.

use eframe::egui;
use pelicula_core::config::{self, Settings};
use pelicula_core::tr;
use pelicula_core::{ffmpeg, i18n, quiet_command};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Câte cadre are banda.
pub const THUMBS: usize = 12;
/// Pasul câmpurilor numerice și al mânerelor, în secunde.
pub const STEP: f64 = 0.1;
/// Cea mai scurtă selecție acceptată, în secunde.
pub const MIN_LEN: f64 = 0.1;
/// Distanța (în puncte) de la care un mâner este considerat atins.
pub const GRAB: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Handle {
    Start,
    End,
}

/// Rotunjire la pasul de 0,1 s.
pub fn snap(t: f64) -> f64 {
    (t / STEP).round() * STEP
}

/// Momentul (secunde) → coordonata x pe o bandă care începe la `x0` și are lățimea `w`.
pub fn time_to_x(t: f64, duration: f64, x0: f32, w: f32) -> f32 {
    if duration <= 0.0 || w <= 0.0 {
        return x0;
    }
    x0 + ((t / duration).clamp(0.0, 1.0) as f32) * w
}

/// Coordonata x → momentul (secunde), limitat la clip și rotunjit la pas;
/// capătul din dreapta dă exact durata, chiar dacă nu este multiplu de pas.
pub fn x_to_time(x: f32, duration: f64, x0: f32, w: f32) -> f64 {
    if duration <= 0.0 || w <= 0.0 {
        return 0.0;
    }
    let k = ((x - x0) / w).clamp(0.0, 1.0) as f64;
    if k >= 1.0 {
        return duration;
    }
    snap(k * duration).clamp(0.0, duration)
}

/// Aduce selecția între limitele clipului și păstrează lungimea minimă.
/// Mânerul `moved` are întâietate: celălalt este împins doar dacă nu mai e loc.
pub fn clamp_selection(start: f64, end: f64, duration: f64, moved: Handle) -> (f64, f64) {
    let duration = duration.max(0.0);
    let min = MIN_LEN.min(duration);
    let fix = |v: f64| if v.is_finite() { v } else { 0.0 };
    let (mut a, mut b) = (fix(start).clamp(0.0, duration), fix(end).clamp(0.0, duration));
    match moved {
        Handle::Start => {
            a = a.min(duration - min);
            b = b.max(a + min);
        }
        Handle::End => {
            b = b.max(min);
            a = a.min(b - min);
        }
    }
    (a.max(0.0), b.min(duration))
}

/// Ce mâner este atins la coordonata `x` (mânerele sunt la `xs` și `xe`).
/// Când amândouă sunt în rază, câștigă cel mai apropiat; la egalitate decide
/// partea în care se află cursorul.
pub fn hit_test(x: f32, xs: f32, xe: f32, radius: f32) -> Option<Handle> {
    let (ds, de) = ((x - xs).abs(), (x - xe).abs());
    match (ds <= radius, de <= radius) {
        (false, false) => None,
        (true, false) => Some(Handle::Start),
        (false, true) => Some(Handle::End),
        (true, true) => Some(nearest(x, xs, xe)),
    }
}

/// Mânerul cel mai apropiat de `x` (pentru un clic pe bandă, departe de mânere).
pub fn nearest(x: f32, xs: f32, xe: f32) -> Handle {
    let (ds, de) = ((x - xs).abs(), (x - xe).abs());
    if ds < de || (ds == de && x < (xs + xe) / 2.0) {
        Handle::Start
    } else {
        Handle::End
    }
}

/// Momentele cadrelor din bandă: mijlocul fiecăreia dintre cele `n` felii egale.
pub fn thumb_times(duration: f64, n: usize) -> Vec<f64> {
    if duration <= 0.0 || n == 0 {
        return Vec::new();
    }
    (0..n).map(|i| (i as f64 + 0.5) * duration / n as f64).collect()
}

/// Momentul la care se caută cadrul de previzualizare: chiar la sfârșitul
/// clipului nu mai există niciun cadru, așa că se dă puțin înapoi.
pub fn preview_time(t: f64, duration: f64) -> f64 {
    t.clamp(0.0, (duration - 0.05).max(0.0))
}

/// „m:ss.z” pentru etichete.
pub fn fmt_time(t: f64) -> String {
    let tenths = (t.max(0.0) * 10.0).round() as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// Extrage un singur cadru, micșorat la lățimea dată, într-un fișier PNG.
fn extract_frame(ffmpeg: &Path, src: &Path, at: f64, width: u32, dst: &Path) -> anyhow::Result<image::RgbaImage> {
    let out = quiet_command(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &format!("{at:.3}"), "-i"])
        .arg(config::absolute(src))
        .args(["-frames:v", "1", "-an", "-vf", &format!("scale={width}:-2"), "-update", "1"])
        .arg(dst)
        .stdin(Stdio::null())
        .output()?;
    let img = image::open(dst).map(|i| i.to_rgba8());
    // Fișierul temporar nu mai este necesar după ce a ajuns în memorie.
    let _ = std::fs::remove_file(dst);
    match img {
        Ok(img) if out.status.success() => Ok(img),
        _ => anyhow::bail!("{}", tr!("FFmpeg: {}", String::from_utf8_lossy(&out.stderr).trim())),
    }
}

enum Msg {
    Duration(Option<f64>),
    Thumb(usize, image::RgbaImage),
    Preview(image::RgbaImage),
    PreviewFailed,
}

/// Adaugă intervalul la montaj: segmentele care se suprapun sau se ating (sub 0,05 s) se unesc, iar lista rămâne cronologică.
pub fn add_segment(list: &mut Vec<(f64, f64)>, start: f64, end: f64) {
    if !(start.is_finite() && end.is_finite() && end > start) {
        return;
    }
    let (mut s, mut e) = (start, end);
    list.retain(|&(a, b)| {
        if a <= e + 0.05 && s <= b + 0.05 {
            s = s.min(a);
            e = e.max(b);
            false
        } else {
            true
        }
    });
    list.push((s, e));
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
}

/// Ce a cerut utilizatorul în cadrul curent.
pub enum Action {
    None,
    Close,
    Cut {
        src: PathBuf,
        start: f64,
        end: f64,
        fast: bool,
    },
    /// Montaj: păstrează doar segmentele date (în ordine cronologică) și le lipește.
    Montage {
        src: PathBuf,
        keep: Vec<(f64, f64)>,
    },
}

pub struct TrimEditor {
    title: String,
    src: PathBuf,
    video: bool,
    settings: Settings,
    /// Durata clipului; `None` cât timp este măsurată pe firul de lucru.
    duration: Option<f64>,
    probe_failed: bool,
    start: f64,
    end: f64,
    last: Handle,
    /// Segmentele păstrate în montaj, sortate și fără suprapuneri.
    segments: Vec<(f64, f64)>,
    dragging: Option<Handle>,
    dir: PathBuf,
    cancel: Arc<AtomicBool>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    thumbs: Vec<Option<egui::TextureHandle>>,
    preview: Option<egui::TextureHandle>,
    /// Momentul cadrului afișat (sau cerut) în previzualizare.
    preview_at: Option<f64>,
    preview_busy: bool,
}

impl TrimEditor {
    pub fn new(ctx: &egui::Context, settings: &Settings, title: &str, src: &Path, video: bool, duration: Option<f64>) -> anyhow::Result<TrimEditor> {
        let ff = ffmpeg::locate(settings)?;
        let dir = config::private_tmp()?.join(format!("trim-{}", pelicula_core::random_hex(4)));
        std::fs::create_dir_all(&dir)?;
        let duration = duration.filter(|d| d.is_finite() && *d > 0.0);
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let (tx, cancel, ctx, dir, src) = (tx.clone(), cancel.clone(), ctx.clone(), dir.clone(), src.to_path_buf());
            std::thread::spawn(move || {
                // Durata din bibliotecă poate lipsi: atunci se măsoară aici.
                let dur = match duration {
                    Some(d) => Some(d),
                    None => {
                        let d = ffmpeg::probe_duration(&ff, &src).filter(|d| d.is_finite() && *d > 0.0);
                        let _ = tx.send(Msg::Duration(d));
                        ctx.request_repaint();
                        d
                    }
                };
                if let (Some(dur), true) = (dur, video) {
                    for (i, at) in thumb_times(dur, THUMBS).into_iter().enumerate() {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        if let Ok(img) = extract_frame(&ff, &src, at, 160, &dir.join(format!("c{i:02}.png"))) {
                            if tx.send(Msg::Thumb(i, img)).is_err() {
                                break;
                            }
                            ctx.request_repaint();
                        }
                    }
                }
                if cancel.load(Ordering::Relaxed) {
                    // Editorul s-a închis între timp: nu rămâne nimic în urmă.
                    let _ = std::fs::remove_dir_all(&dir);
                }
            });
        }
        Ok(TrimEditor {
            title: title.to_string(),
            src: src.to_path_buf(),
            video,
            settings: settings.clone(),
            duration,
            probe_failed: false,
            start: 0.0,
            end: duration.unwrap_or(0.0),
            last: Handle::Start,
            segments: Vec::new(),
            dragging: None,
            dir,
            cancel,
            tx,
            rx,
            thumbs: vec![None; THUMBS],
            preview: None,
            preview_at: None,
            preview_busy: false,
        })
    }

    fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Duration(Some(d)) => {
                    self.duration = Some(d);
                    self.end = d;
                }
                Msg::Duration(None) => self.probe_failed = true,
                Msg::Thumb(i, img) => {
                    if let Some(slot) = self.thumbs.get_mut(i) {
                        *slot = Some(crate::load_texture(ctx, &format!("trim-c{i}"), &img));
                    }
                }
                Msg::Preview(img) => {
                    self.preview = Some(crate::load_texture(ctx, "trim-preview", &img));
                    self.preview_busy = false;
                }
                Msg::PreviewFailed => self.preview_busy = false,
            }
        }
    }

    /// Cere cadrul de la mânerul mutat ultimul, dar numai după ce butonul
    /// mouse-ului a fost eliberat și cât timp nu e deja o extragere în curs.
    fn maybe_preview(&mut self, ctx: &egui::Context) {
        let Some(dur) = self.duration else { return };
        if !self.video || self.preview_busy || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let at = preview_time(if self.last == Handle::Start { self.start } else { self.end }, dur);
        if self.preview_at == Some(at) {
            return;
        }
        let Ok(ff) = ffmpeg::locate(&self.settings) else { return };
        self.preview_at = Some(at);
        self.preview_busy = true;
        let (tx, ctx, src) = (self.tx.clone(), ctx.clone(), self.src.clone());
        let dst = self.dir.join(format!("p-{}.png", pelicula_core::random_hex(4)));
        std::thread::spawn(move || {
            let _ = tx.send(extract_frame(&ff, &src, at, 480, &dst).map(Msg::Preview).unwrap_or(Msg::PreviewFailed));
            ctx.request_repaint();
        });
    }

    /// Banda de cadre cu zona exclusă umbrită și cele două mânere.
    fn timeline(&mut self, ui: &mut egui::Ui, dur: f64) {
        let width = ui.available_width();
        let (outer, resp) = ui.allocate_exact_size(egui::vec2(width, 86.0), egui::Sense::click_and_drag());
        // Margini laterale, ca mânerele de la capete să rămână ușor de prins.
        let strip = egui::Rect::from_min_max(egui::pos2(outer.min.x + GRAB, outer.min.y + 4.0), egui::pos2(outer.max.x - GRAB, outer.max.y - 18.0));
        let (x0, w) = (strip.min.x, strip.width());
        let painter = ui.painter_at(outer);
        painter.rect_filled(strip, 3.0, egui::Color32::from_gray(38));
        if self.video {
            let cell = w / THUMBS as f32;
            for (i, tex) in self.thumbs.iter().enumerate() {
                let r = egui::Rect::from_min_size(egui::pos2(x0 + i as f32 * cell, strip.min.y), egui::vec2(cell, strip.height()));
                let Some(tex) = tex else { continue };
                // Cadrul umple celula: se decupează din mijloc ce nu încape.
                let [tw, th] = tex.size();
                let (ta, ca) = (tw as f32 / th.max(1) as f32, r.width() / r.height());
                let uv = if ta > ca {
                    let k = ca / ta;
                    egui::Rect::from_min_max(egui::pos2(0.5 - k / 2.0, 0.0), egui::pos2(0.5 + k / 2.0, 1.0))
                } else {
                    let k = ta / ca;
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.5 - k / 2.0), egui::pos2(1.0, 0.5 + k / 2.0))
                };
                painter.image(tex.id(), r, uv, egui::Color32::WHITE);
            }
        } else {
            // Sunet: o bară simplă.
            let bar = egui::Rect::from_min_max(egui::pos2(x0, strip.center().y - 9.0), egui::pos2(strip.max.x, strip.center().y + 9.0));
            painter.rect_filled(bar, 4.0, egui::Color32::from_rgb(69, 90, 100));
        }

        let (mut xs, mut xe) = (time_to_x(self.start, dur, x0, w), time_to_x(self.end, dur, x0, w));
        if resp.drag_started() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                self.dragging = Some(hit_test(pos.x, xs, xe, GRAB).unwrap_or_else(|| nearest(pos.x, xs, xe)));
            }
        }
        if let (Some(h), Some(pos)) = (self.dragging, resp.interact_pointer_pos()) {
            if resp.dragged() || resp.clicked() {
                let t = x_to_time(pos.x, dur, x0, w);
                let (a, b) = match h {
                    Handle::Start => (t, self.end),
                    Handle::End => (self.start, t),
                };
                (self.start, self.end) = clamp_selection(a, b, dur, h);
                self.last = h;
                (xs, xe) = (time_to_x(self.start, dur, x0, w), time_to_x(self.end, dur, x0, w));
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            self.dragging = None;
        }

        let shade = egui::Color32::from_black_alpha(170);
        painter.rect_filled(egui::Rect::from_min_max(strip.min, egui::pos2(xs, strip.max.y)), 0.0, shade);
        painter.rect_filled(egui::Rect::from_min_max(egui::pos2(xe, strip.min.y), strip.max), 0.0, shade);
        let accent = egui::Color32::from_rgb(255, 193, 7);
        painter.line_segment([egui::pos2(xs, strip.min.y), egui::pos2(xe, strip.min.y)], egui::Stroke::new(2.0_f32, accent));
        painter.line_segment([egui::pos2(xs, strip.max.y), egui::pos2(xe, strip.max.y)], egui::Stroke::new(2.0_f32, accent));
        for (h, x) in [(Handle::Start, xs), (Handle::End, xe)] {
            let active = self.dragging == Some(h) || (self.dragging.is_none() && self.last == h);
            let color = if active { egui::Color32::WHITE } else { accent };
            // Mânerul: o bară verticală cu o „ureche” spre exteriorul selecției.
            let side = if h == Handle::Start { -1.0 } else { 1.0 };
            let bar = egui::Rect::from_min_max(egui::pos2(x.min(x + side * 8.0), outer.min.y), egui::pos2(x.max(x + side * 8.0), strip.max.y + 4.0));
            painter.rect_filled(bar, 3.0, color);
            let mid = bar.center();
            painter.line_segment([egui::pos2(mid.x, mid.y - 8.0), egui::pos2(mid.x, mid.y + 8.0)], egui::Stroke::new(1.5_f32, egui::Color32::from_gray(40)));
            let align = if h == Handle::Start { egui::Align2::LEFT_TOP } else { egui::Align2::RIGHT_TOP };
            let t = if h == Handle::Start { self.start } else { self.end };
            painter.text(
                egui::pos2(x.clamp(strip.min.x, strip.max.x), strip.max.y + 5.0),
                align,
                fmt_time(t),
                egui::FontId::monospace(11.0),
                ui.visuals().text_color(),
            );
        }
        if resp.hovered() || self.dragging.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
    }

    /// Desenează fereastra editorului; `busy` dezactivează tăierea cât rulează altă prelucrare.
    pub fn ui(&mut self, ctx: &egui::Context, lang: &str, busy: bool) -> Action {
        let t = |k: &'static str| i18n::t_ui(lang, k);
        self.poll(ctx);
        let mut action = Action::None;
        let mut open = true;
        egui::Window::new(format!("✂ {}", t("trim_visual")))
            .id(egui::Id::new("trim_editor"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(760.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_width(760.0_f32.min(ctx.screen_rect().width() - 40.0));
                ui.strong(&self.title);
                let Some(dur) = self.duration else {
                    if self.probe_failed {
                        ui.colored_label(egui::Color32::from_rgb(229, 57, 53), t("trim_no_duration"));
                    } else {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(t("trim_loading"));
                        });
                    }
                    if ui.button(t("trim_close")).clicked() {
                        action = Action::Close;
                    }
                    return;
                };
                if self.video {
                    // Previzualizarea cadrului de la mânerul mutat ultimul.
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 230.0), egui::Sense::hover());
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(rect, 4.0, egui::Color32::from_gray(24));
                    if let Some(tex) = &self.preview {
                        let [tw, th] = tex.size();
                        let k = (rect.width() / tw as f32).min(rect.height() / th.max(1) as f32);
                        let r = egui::Rect::from_center_size(rect.center(), egui::vec2(tw as f32 * k, th as f32 * k));
                        painter.image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                    }
                    let which = if self.last == Handle::Start { t("from_s") } else { t("to_s") };
                    let at = if self.last == Handle::Start { self.start } else { self.end };
                    let mut label = format!("{which} {}", fmt_time(at));
                    if self.preview_busy || self.preview.is_none() {
                        label = format!("{label} · {}", t("trim_loading"));
                    }
                    painter.text(rect.left_top() + egui::vec2(8.0, 6.0), egui::Align2::LEFT_TOP, label, egui::FontId::proportional(13.0), egui::Color32::WHITE);
                }
                self.timeline(ui, dur);
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("from_s"));
                    let (mut a, mut b) = (self.start, self.end);
                    if ui.add(egui::DragValue::new(&mut a).speed(STEP).range(0.0..=dur).fixed_decimals(1)).changed() {
                        (self.start, self.end) = clamp_selection(snap(a), self.end, dur, Handle::Start);
                        self.last = Handle::Start;
                    }
                    ui.label(t("to_s"));
                    if ui.add(egui::DragValue::new(&mut b).speed(STEP).range(0.0..=dur).fixed_decimals(1)).changed() {
                        // Valoarea maximă este durata exactă, nu rotunjirea ei.
                        let b = if b >= dur { dur } else { snap(b) };
                        (self.start, self.end) = clamp_selection(self.start, b, dur, Handle::End);
                        self.last = Handle::End;
                    }
                    ui.separator();
                    ui.label(format!("{}: {:.1} s / {:.1} s", t("trim_selected"), self.end - self.start, dur));
                });
                ui.add_space(4.0);
                if !self.segments.is_empty() {
                    ui.separator();
                    ui.strong(t("trim_segments"));
                    let mut remove = None;
                    ui.horizontal_wrapped(|ui| {
                        for (i, (a, b)) in self.segments.iter().enumerate() {
                            if ui.button(format!("{} – {}  ✕", fmt_time(*a), fmt_time(*b))).clicked() {
                                remove = Some(i);
                            }
                        }
                    });
                    if let Some(i) = remove {
                        self.segments.remove(i);
                    }
                    let total: f64 = self.segments.iter().map(|(a, b)| b - a).sum();
                    if ui.add_enabled(!busy && !self.segments.is_empty(), egui::Button::new(format!("🎬 {} ({:.1} s)", t("trim_montage"), total))).clicked() {
                        action = Action::Montage { src: self.src.clone(), keep: self.segments.clone() };
                    }
                    ui.separator();
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(!busy && self.end > self.start, |ui| {
                        for (key, fast) in [("trim_exact", false), ("trim_quick", true)] {
                            if ui.button(format!("✂ {}", t(key))).clicked() {
                                action = Action::Cut { src: self.src.clone(), start: self.start, end: self.end, fast };
                            }
                        }
                    });
                    if ui.add_enabled(!busy && self.end > self.start, egui::Button::new(format!("＋ {}", t("trim_add")))).clicked() {
                        add_segment(&mut self.segments, self.start, self.end);
                    }
                    if busy {
                        ui.spinner();
                    }
                    if ui.button(t("trim_close")).clicked() {
                        action = Action::Close;
                    }
                });
            });
        self.maybe_preview(ctx);
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            action = Action::Close;
        }
        action
    }
}

impl Drop for TrimEditor {
    /// La închidere, cadrele temporare dispar; firul de lucru se oprește singur.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn segments_merge_sort_and_ignore_bad_input() {
        let mut v = Vec::new();
        super::add_segment(&mut v, 10.0, 12.0);
        super::add_segment(&mut v, 1.0, 3.0);
        super::add_segment(&mut v, 2.5, 4.0);
        super::add_segment(&mut v, 4.02, 5.0);
        super::add_segment(&mut v, 7.0, 7.0);
        super::add_segment(&mut v, f64::NAN, 9.0);
        assert_eq!(v, vec![(1.0, 5.0), (10.0, 12.0)]);
        super::add_segment(&mut v, 0.0, 20.0);
        assert_eq!(v, vec![(0.0, 20.0)]);
    }

    use super::*;

    #[test]
    fn time_and_x_map_both_ways() {
        assert_eq!(time_to_x(0.0, 10.0, 20.0, 400.0), 20.0);
        assert_eq!(time_to_x(5.0, 10.0, 20.0, 400.0), 220.0);
        assert_eq!(time_to_x(99.0, 10.0, 20.0, 400.0), 420.0);
        assert_eq!(time_to_x(3.0, 0.0, 20.0, 400.0), 20.0);
        assert!((x_to_time(220.0, 10.0, 20.0, 400.0) - 5.0).abs() < 1e-9);
        assert_eq!(x_to_time(-50.0, 10.0, 20.0, 400.0), 0.0);
        // Capătul din dreapta dă durata exactă, nu rotunjirea ei.
        assert_eq!(x_to_time(999.0, 6.03, 20.0, 400.0), 6.03);
        assert_eq!(x_to_time(100.0, 0.0, 20.0, 400.0), 0.0);
        // Rezultatul este pe pasul de 0,1 s.
        let t = x_to_time(133.0, 10.0, 20.0, 400.0);
        assert!((t * 10.0 - (t * 10.0).round()).abs() < 1e-9, "{t}");
        for i in 0..=100 {
            let t = i as f64 * 0.1;
            assert!((x_to_time(time_to_x(t, 10.0, 0.0, 1000.0), 10.0, 0.0, 1000.0) - t).abs() < 1e-6);
        }
    }

    #[test]
    fn selection_is_clamped_and_keeps_a_minimum_length() {
        assert_eq!(clamp_selection(-3.0, 4.0, 10.0, Handle::Start), (0.0, 4.0));
        assert_eq!(clamp_selection(2.0, 40.0, 10.0, Handle::End), (2.0, 10.0));
        // Începutul trecut peste sfârșit împinge sfârșitul.
        let (a, b) = clamp_selection(7.0, 5.0, 10.0, Handle::Start);
        assert_eq!(a, 7.0);
        assert!((b - 7.1).abs() < 1e-9);
        // Sfârșitul tras înaintea începutului împinge începutul.
        let (a, b) = clamp_selection(5.0, 3.0, 10.0, Handle::End);
        assert_eq!(b, 3.0);
        assert!((a - 2.9).abs() < 1e-9);
        // La capete nu se iese din clip.
        let (a, b) = clamp_selection(10.0, 10.0, 10.0, Handle::Start);
        assert!((a - 9.9).abs() < 1e-9 && b == 10.0);
        let (a, b) = clamp_selection(0.0, 0.0, 10.0, Handle::End);
        assert!(a == 0.0 && (b - 0.1).abs() < 1e-9);
        // Un clip mai scurt decât minimul se ia întreg.
        assert_eq!(clamp_selection(0.03, 0.01, 0.05, Handle::Start), (0.0, 0.05));
        assert_eq!(clamp_selection(f64::NAN, 4.0, 10.0, Handle::Start), (0.0, 4.0));
        for h in [Handle::Start, Handle::End] {
            for (a, b) in [(0.0, 10.0), (9.95, 9.96), (-1.0, -2.0), (50.0, 60.0), (4.0, 4.0)] {
                let (x, y) = clamp_selection(a, b, 10.0, h);
                assert!(x >= 0.0 && y <= 10.0 && y - x >= MIN_LEN - 1e-9, "{a} {b} → {x} {y}");
            }
        }
    }

    #[test]
    fn handles_are_hit_within_the_radius() {
        assert_eq!(hit_test(100.0, 100.0, 300.0, 12.0), Some(Handle::Start));
        assert_eq!(hit_test(111.0, 100.0, 300.0, 12.0), Some(Handle::Start));
        assert_eq!(hit_test(113.0, 100.0, 300.0, 12.0), None);
        assert_eq!(hit_test(290.0, 100.0, 300.0, 12.0), Some(Handle::End));
        assert_eq!(hit_test(200.0, 100.0, 300.0, 12.0), None);
        // Mânere apropiate: câștigă cel mai apropiat, iar la mijloc partea cursorului.
        assert_eq!(hit_test(101.0, 100.0, 106.0, 12.0), Some(Handle::Start));
        assert_eq!(hit_test(105.0, 100.0, 106.0, 12.0), Some(Handle::End));
        assert_eq!(hit_test(95.0, 100.0, 100.0, 12.0), Some(Handle::Start));
        assert_eq!(hit_test(105.0, 100.0, 100.0, 12.0), Some(Handle::End));
        assert_eq!(nearest(150.0, 100.0, 300.0), Handle::Start);
        assert_eq!(nearest(250.0, 100.0, 300.0), Handle::End);
    }

    #[test]
    fn thumbnails_are_spread_inside_the_clip() {
        let ts = thumb_times(12.0, 12);
        assert_eq!(ts.len(), 12);
        assert_eq!(ts[0], 0.5);
        assert_eq!(ts[11], 11.5);
        assert!(ts.windows(2).all(|w| w[1] > w[0]));
        assert!(thumb_times(0.4, THUMBS).iter().all(|t| *t > 0.0 && *t < 0.4));
        assert!(thumb_times(0.0, 12).is_empty());
        assert!(thumb_times(5.0, 0).is_empty());
    }

    #[test]
    fn snapping_preview_time_and_labels() {
        assert!((snap(1.26) - 1.3).abs() < 1e-9);
        assert!((snap(1.24) - 1.2).abs() < 1e-9);
        assert_eq!(preview_time(6.0, 6.0), 5.95);
        assert_eq!(preview_time(2.0, 6.0), 2.0);
        assert_eq!(preview_time(1.0, 0.02), 0.0);
        assert_eq!(fmt_time(0.0), "0:00.0");
        assert_eq!(fmt_time(75.34), "1:15.3");
        assert_eq!(fmt_time(59.96), "1:00.0");
    }
}
