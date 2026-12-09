// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Alexandru-Ionuț Chiuță (Alexio) și contribuitorii PELICULA
//! Interfața grafică PELICULA (Windows, macOS, Linux).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod editor;

use editor::{Editor, Tool};
use eframe::egui;
use pelicula_core::config::{AudioSource, Container, Corner, Encoder, Quality, Settings};
use pelicula_core::ffmpeg::{self, Mode, Rect, Target};
use pelicula_core::library::{Kind as ItemKind, Library};
use pelicula_core::recorder::{self, Kind, Recorder, Request, State};
use pelicula_core::{control, crypto, devices, i18n, post, screens, screenshot, share, upload, Os};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1040.0, 700.0]).with_min_inner_size([760.0, 480.0]).with_title("PELICULA"),
        ..Default::default()
    };
    eframe::run_native("PELICULA", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Record,
    Capture,
    Library,
    Share,
    Settings,
    About,
}

#[derive(PartialEq, Clone, Copy)]
enum TargetKind {
    Full,
    Monitor,
    Region,
    Window,
}

#[derive(Clone, Copy, PartialEq)]
enum Purpose {
    RecordRegion,
    ShotRegion,
}

/// Starea împărțită între interfață și firul care supraveghează înregistrarea.
#[derive(Default)]
struct Shared {
    rec: Option<Recorder>,
    live: Option<(State, Duration, bool)>,
    done: Option<Result<Option<PathBuf>, String>>,
    netcam_url: Option<String>,
    grab: Option<(Result<image::RgbaImage, String>, Option<Purpose>)>,
}

struct Picker {
    image: image::RgbaImage,
    tex: egui::TextureHandle,
    start: Option<egui::Pos2>,
    purpose: Purpose,
}

struct App {
    s: Settings,
    tab: Tab,
    mode: Mode,
    target_kind: TargetKind,
    monitor_idx: usize,
    region: Option<Rect>,
    window_title: String,
    monitors: Vec<screens::Monitor>,
    devs: devices::Devices,
    stream_url: String,
    countdown: Option<(Instant, Request)>,
    rec_kind: Kind,
    shared: Arc<Mutex<Shared>>,
    status: String,
    error: String,
    picker: Option<Picker>,
    editor: Option<Editor>,
    tool: Tool,
    color: [u8; 3],
    width: f32,
    text_input: String,
    lib: Library,
    query: String,
    selected: Option<String>,
    tag_in: String,
    coll_in: String,
    trim_a: f64,
    trim_b: f64,
    pass_in: String,
    pass_in2: String,
    confirm_delete: Option<String>,
    trim_fast: bool,
    lib_stamp: Option<std::time::SystemTime>,
    lib_checked: Instant,
    share_hours: u32,
    share_pass: String,
    store: share::Store,
    server: Option<share::Server>,
    open_link: Option<String>,
    job: Option<Receiver<Result<String, String>>>,
}

fn load_texture(ctx: &egui::Context, name: &str, img: &image::RgbaImage) -> egui::TextureHandle {
    // Un desktop cu mai multe monitoare poate depăși latura maximă a unei texturi:
    // pentru afișare se folosește o copie micșorată (decuparea rămâne pe original).
    let max = ctx.input(|i| i.max_texture_side).min(8192) as u32;
    let small;
    let img = if img.width() > max || img.height() > max {
        let k = (max as f32 / img.width() as f32).min(max as f32 / img.height() as f32);
        small = image::imageops::resize(
            img,
            ((img.width() as f32 * k) as u32).max(1),
            ((img.height() as f32 * k) as u32).max(1),
            image::imageops::FilterType::Triangle,
        );
        &small
    } else {
        img
    };
    let color = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
}

fn fmt_secs(s: u64) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn copy_text(text: &str) -> bool {
    // Clipboardul este ținut în viață cât rulează aplicația.
    static CLIP: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);
    let Ok(mut guard) = CLIP.lock() else { return false };
    if guard.is_none() {
        *guard = arboard::Clipboard::new().ok();
    }
    guard.as_mut().map(|c| c.set_text(text.to_string()).is_ok()).unwrap_or(false)
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let s = Settings::load();
        let shared = Arc::new(Mutex::new(Shared::default()));
        spawn_watcher(shared.clone(), cc.egui_ctx.clone());
        let ff = ffmpeg::locate(&s).ok();
        let monitors = screens::list_monitors(Os::current(), &s.display, ff.as_deref());
        let error = if ff.is_none() { i18n::t(&s.language, "no_ffmpeg").to_string() } else { String::new() };
        App {
            tab: Tab::Record,
            mode: Mode::Screen,
            target_kind: TargetKind::Full,
            monitor_idx: 0,
            region: None,
            window_title: String::new(),
            monitors,
            devs: devices::Devices::default(),
            stream_url: String::new(),
            countdown: None,
            rec_kind: Kind::File,
            shared,
            status: String::new(),
            error,
            picker: None,
            editor: None,
            tool: Tool::Arrow,
            color: [229, 57, 53],
            width: 5.0,
            text_input: String::new(),
            lib: Library::open_default(),
            query: String::new(),
            selected: None,
            tag_in: String::new(),
            coll_in: String::new(),
            trim_a: 0.0,
            trim_b: 5.0,
            pass_in: String::new(),
            pass_in2: String::new(),
            confirm_delete: None,
            trim_fast: false,
            lib_stamp: std::fs::metadata(Library::default_path()).and_then(|m| m.modified()).ok(),
            lib_checked: Instant::now(),
            share_hours: 0,
            share_pass: String::new(),
            store: share::Store::open_default(),
            server: None,
            open_link: None,
            job: None,
            s,
        }
    }

    fn t(&self, key: &'static str) -> &'static str {
        i18n::t(&self.s.language, key)
    }

    fn fail(&mut self, e: impl std::fmt::Display) {
        self.error = e.to_string();
        self.status.clear();
    }

    fn ok(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.error.clear();
    }

    fn target(&self) -> Result<Target, String> {
        Ok(match self.target_kind {
            TargetKind::Full => Target::FullScreen,
            TargetKind::Monitor => Target::Monitor { index: self.monitor_idx, rect: None },
            TargetKind::Region => Target::Region(self.region.ok_or_else(|| self.t("pick_region").to_string())?),
            TargetKind::Window => {
                if self.window_title.trim().is_empty() {
                    return Err(self.t("window_title").to_string());
                }
                Target::Window(self.window_title.trim().to_string())
            }
        })
    }

    fn is_recording(&self) -> bool {
        self.countdown.is_some() || self.shared.lock().map(|g| g.rec.is_some()).unwrap_or(false)
    }

    fn request_start(&mut self, kind: Kind) {
        if self.is_recording() {
            return;
        }
        let target = match self.target() {
            Ok(t) => t,
            Err(e) => return self.fail(e),
        };
        let req = Request { mode: self.mode, target, kind };
        // Validare înainte de numărătoarea inversă.
        if let Err(e) = recorder::prepare(&self.s, &req) {
            return self.fail(e);
        }
        self.error.clear();
        self.countdown = Some((Instant::now() + Duration::from_secs(self.s.countdown_secs as u64), req));
    }

    fn start_now(&mut self, ctx: &egui::Context, req: Request) {
        let result = recorder::prepare(&self.s, &req).and_then(Recorder::start);
        match result {
            Ok(rec) => {
                self.rec_kind = req.kind.clone();
                let _ = control::announce("gui");
                if let Ok(mut g) = self.shared.lock() {
                    g.live = Some((State::Recording, Duration::ZERO, rec.can_pause()));
                    g.netcam_url = rec.netcam_url();
                    g.rec = Some(rec);
                    g.done = None;
                }
                self.status.clear();
                let to_file = matches!(req.kind, Kind::File | Kind::Replay);
                if self.s.minimize_on_record && self.mode != Mode::AudioOnly && to_file {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            Err(e) => self.fail(e),
        }
    }

    /// Captură făcută pe un fir separat, cu fereastra minimizată.
    fn grab(&mut self, ctx: &egui::Context, target: Target, delay: Duration, purpose: Option<Purpose>) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        let (settings, shared, ctx2) = (self.s.clone(), self.shared.clone(), ctx.clone());
        std::thread::spawn(move || {
            std::thread::sleep(delay + Duration::from_millis(450));
            let res = screenshot::capture(&settings, &target, settings.show_cursor && purpose.is_none()).map_err(|e| e.to_string());
            if let Ok(mut g) = shared.lock() {
                g.grab = Some((res, purpose));
            }
            ctx2.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx2.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx2.request_repaint();
        });
    }

    fn run_job(&mut self, ctx: &egui::Context, f: impl FnOnce() -> anyhow::Result<String> + Send + 'static) {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f().map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
        self.job = Some(rx);
    }

    fn ensure_server(&mut self) -> Result<String, String> {
        if self.server.is_none() {
            self.server = Some(share::Server::start(self.store.clone(), self.s.share_port, self.s.share_lan).map_err(|e| e.to_string())?);
        }
        Ok(self.server.as_ref().map(|s| s.base_url()).unwrap_or_default())
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        let (done, grab) = match self.shared.lock() {
            Ok(mut g) => (g.done.take(), g.grab.take()),
            Err(_) => (None, None),
        };
        if let Some(done) = done {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            match done {
                Ok(Some(path)) => {
                    let dur = ffmpeg::locate(&self.s).ok().and_then(|f| ffmpeg::probe_duration(&f, &path));
                    match self.lib.add(&path, dur) {
                        Ok(id) => {
                            self.selected = Some(id);
                            self.tab = Tab::Library;
                            self.ok(format!("{}: {}", self.t("saved"), path.display()));
                        }
                        Err(e) => self.fail(e),
                    }
                }
                Ok(None) => self.ok(self.t("ready")),
                Err(e) => self.fail(e),
            }
        }
        if let Some((res, purpose)) = grab {
            match (res, purpose) {
                (Ok(img), None) => {
                    self.editor = Some(Editor::new(ctx, img));
                    self.tab = Tab::Capture;
                    self.error.clear();
                }
                (Ok(img), Some(purpose)) => {
                    let tex = load_texture(ctx, "picker", &img);
                    self.picker = Some(Picker { image: img, tex, start: None, purpose });
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                }
                (Err(e), _) => self.fail(e),
            }
        }
        if let Some(rx) = &self.job {
            if let Ok(res) = rx.try_recv() {
                self.job = None;
                self.lib = Library::open_default();
                match res {
                    Ok(msg) => self.ok(msg),
                    Err(e) => self.fail(e),
                }
            }
        }
        if let Some((at, _)) = &self.countdown {
            if Instant::now() >= *at {
                let (_, req) = self.countdown.take().expect("verificat");
                self.start_now(ctx, req);
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    fn picker_ui(&mut self, ctx: &egui::Context) {
        let hint = self.t("drag_hint");
        let mut finished: Option<Option<Rect>> = None;
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let Some(p) = self.picker.as_mut() else { return };
            let avail = ui.available_rect_before_wrap();
            let (iw, ih) = (p.image.width() as f32, p.image.height() as f32);
            let scale = (avail.width() / iw).min(avail.height() / ih);
            let rect = egui::Rect::from_min_size(avail.min, egui::vec2(iw * scale, ih * scale));
            let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
            let painter = ui.painter_at(avail);
            painter.image(p.tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::from_gray(150));
            painter.text(rect.center_top() + egui::vec2(0.0, 24.0), egui::Align2::CENTER_TOP, hint, egui::FontId::proportional(22.0), egui::Color32::WHITE);
            if resp.drag_started() {
                p.start = resp.interact_pointer_pos();
            }
            if let (Some(a), Some(b)) = (p.start, resp.interact_pointer_pos()) {
                let sel = egui::Rect::from_two_pos(a, b).intersect(rect);
                let uv = egui::Rect::from_min_max(
                    egui::pos2((sel.min.x - rect.min.x) / rect.width(), (sel.min.y - rect.min.y) / rect.height()),
                    egui::pos2((sel.max.x - rect.min.x) / rect.width(), (sel.max.y - rect.min.y) / rect.height()),
                );
                painter.image(p.tex.id(), sel, uv, egui::Color32::WHITE);
                let stroke = egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(229, 57, 53));
                for (m, n) in [
                    (sel.left_top(), sel.right_top()),
                    (sel.right_top(), sel.right_bottom()),
                    (sel.right_bottom(), sel.left_bottom()),
                    (sel.left_bottom(), sel.left_top()),
                ] {
                    painter.line_segment([m, n], stroke);
                }
                let (w, h) = ((sel.width() / scale).round() as u32, (sel.height() / scale).round() as u32);
                painter.text(
                    sel.left_top() + egui::vec2(4.0, 4.0),
                    egui::Align2::LEFT_TOP,
                    format!("{w} × {h}"),
                    egui::FontId::monospace(14.0),
                    egui::Color32::WHITE,
                );
                if resp.drag_stopped() {
                    finished = Some((w >= 8 && h >= 8).then(|| Rect {
                        x: ((sel.min.x - rect.min.x) / scale).round() as i32,
                        y: ((sel.min.y - rect.min.y) / scale).round() as i32,
                        w,
                        h,
                    }));
                    p.start = None;
                }
            }
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            finished = Some(None);
        }
        if let Some(result) = finished {
            let p = self.picker.take().expect("selector activ");
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            if let Some(r) = result {
                match p.purpose {
                    Purpose::RecordRegion => {
                        // Pe Windows desktopul virtual poate începe la coordonate negative.
                        let origin =
                            if Os::current() == Os::Windows { screens::desktop_bounds(&self.monitors).map(|b| (b.x, b.y)).unwrap_or((0, 0)) } else { (0, 0) };
                        self.region = Some(Rect { x: r.x + origin.0, y: r.y + origin.1, ..r });
                        self.target_kind = TargetKind::Region;
                    }
                    Purpose::ShotRegion => {
                        self.editor = Some(Editor::new(ctx, screenshot::crop(&p.image, r)));
                        self.tab = Tab::Capture;
                    }
                }
            }
        }
    }

    fn audio_row(ui: &mut egui::Ui, id: &str, label: &str, lang: &str, src: &mut AudioSource, names: &[String]) {
        ui.horizontal(|ui| {
            ui.label(label);
            let shown = match src {
                AudioSource::Off => i18n::t(lang, "off").to_string(),
                AudioSource::Default => i18n::t(lang, "default_dev").to_string(),
                AudioSource::Device(n) => n.clone(),
            };
            egui::ComboBox::from_id_salt(id).selected_text(shown).width(260.0).show_ui(ui, |ui| {
                ui.selectable_value(src, AudioSource::Off, i18n::t(lang, "off"));
                ui.selectable_value(src, AudioSource::Default, i18n::t(lang, "default_dev"));
                for n in names {
                    ui.selectable_value(src, AudioSource::Device(n.clone()), n);
                }
            });
        });
    }

    fn record_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t(&lang, k);
        let live = self.shared.lock().ok().and_then(|g| g.live);
        if let Some((at, _)) = &self.countdown {
            let left = at.saturating_duration_since(Instant::now()).as_secs() + 1;
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.label(egui::RichText::new(left.to_string()).size(160.0).strong());
                if ui.button(t("cancel")).clicked() {
                    self.countdown = None;
                }
            });
            return;
        }
        if let Some((state, elapsed, can_pause)) = live {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                let live_kind = matches!(self.rec_kind, Kind::Stream(_) | Kind::VirtualCam | Kind::NetCam);
                let (label, color) = if state == State::Paused {
                    (t("paused"), egui::Color32::from_rgb(251, 192, 45))
                } else if live_kind {
                    (t("live"), egui::Color32::from_rgb(67, 160, 71))
                } else {
                    (t("recording"), egui::Color32::from_rgb(229, 57, 53))
                };
                ui.label(egui::RichText::new(format!("⏺ {label}")).size(26.0).color(color));
                ui.label(egui::RichText::new(fmt_secs(elapsed.as_secs())).size(72.0).monospace());
                if let Some(url) = self.shared.lock().ok().and_then(|g| g.netcam_url.clone()) {
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() - 360.0).max(0.0) / 2.0);
                        ui.monospace(&url);
                        if ui.small_button(t("copy_link")).clicked() {
                            copy_text(&url);
                        }
                    });
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 420.0).max(0.0) / 2.0);
                    let stop_label = if self.rec_kind == Kind::Replay { t("replay_save") } else { t("stop") };
                    if ui.add(egui::Button::new(egui::RichText::new(format!("■ {stop_label}")).size(18.0))).clicked() {
                        let _ = control::send(control::Command::Stop);
                    }
                    if can_pause {
                        let pl = if state == State::Paused { t("resume") } else { t("pause") };
                        if ui.add(egui::Button::new(egui::RichText::new(pl).size(18.0))).clicked() {
                            let _ = control::send(control::Command::Toggle);
                        }
                    }
                    if ui.add(egui::Button::new(egui::RichText::new(t("cancel")).size(18.0))).clicked() {
                        let _ = control::send(control::Command::Cancel);
                    }
                });
            });
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }

        ui.heading(t("mode"));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.mode, Mode::Screen, t("mode_screen"));
            ui.selectable_value(&mut self.mode, Mode::ScreenAndCam, t("mode_screen_cam"));
            ui.selectable_value(&mut self.mode, Mode::CamOnly, t("mode_cam"));
            ui.selectable_value(&mut self.mode, Mode::AudioOnly, t("mode_audio"));
        });
        if matches!(self.mode, Mode::Screen | Mode::ScreenAndCam) {
            ui.add_space(8.0);
            ui.heading(t("target"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.target_kind, TargetKind::Full, t("full_screen"));
                if !self.monitors.is_empty() {
                    ui.selectable_value(&mut self.target_kind, TargetKind::Monitor, t("monitor"));
                }
                ui.selectable_value(&mut self.target_kind, TargetKind::Region, t("region"));
                if Os::current() != Os::MacOs {
                    ui.selectable_value(&mut self.target_kind, TargetKind::Window, t("window"));
                }
            });
            match self.target_kind {
                TargetKind::Monitor => {
                    ui.horizontal(|ui| {
                        for m in &self.monitors {
                            let geo = m.rect.map(|r| format!(" {}×{}", r.w, r.h)).unwrap_or_default();
                            ui.selectable_value(&mut self.monitor_idx, m.index, format!("{} · {}{}", m.index + 1, m.name, geo));
                        }
                    });
                }
                TargetKind::Region => {
                    ui.horizontal(|ui| {
                        if ui.button(t("pick_region")).clicked() {
                            self.grab(ctx, Target::FullScreen, Duration::ZERO, Some(Purpose::RecordRegion));
                        }
                        if let Some(r) = self.region {
                            ui.monospace(format!("{}×{} @ {},{}", r.w, r.h, r.x, r.y));
                        }
                    });
                }
                TargetKind::Window => {
                    ui.horizontal(|ui| {
                        ui.label(t("window_title"));
                        ui.text_edit_singleline(&mut self.window_title);
                    });
                }
                TargetKind::Full => {}
            }
        }
        ui.add_space(8.0);
        Self::audio_row(ui, "mic", t("mic"), &lang, &mut self.s.mic, &self.devs.audio);
        Self::audio_row(ui, "sys", t("system_audio"), &lang, &mut self.s.system_audio, &self.devs.audio);
        if ui.small_button("↻").on_hover_text(t("device")).clicked() {
            if let Ok(ff) = ffmpeg::locate(&self.s) {
                self.devs = devices::list(Os::current(), &ff);
            }
        }
        ui.add_space(14.0);
        if ui.add(egui::Button::new(egui::RichText::new(format!("⏺ {}", t("start"))).size(22.0)).min_size(egui::vec2(320.0, 48.0))).clicked() {
            self.request_start(Kind::File);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(t("replay_start")).clicked() {
                self.request_start(Kind::Replay);
            }
            ui.label(format!("({} s)", self.s.replay_seconds));
        });
        ui.horizontal(|ui| {
            ui.label(t("stream_url"));
            ui.add(egui::TextEdit::singleline(&mut self.stream_url).hint_text("rtmp://…").desired_width(300.0));
            if ui.button(t("stream")).clicked() {
                let url = self.stream_url.trim().to_string();
                self.request_start(Kind::Stream(url));
            }
        });
        ui.horizontal(|ui| {
            if ui.button(format!("{} ({})", t("net_cam"), self.s.netcam_port)).clicked() {
                self.request_start(Kind::NetCam);
            }
            if Os::current() == Os::Linux && ui.button(format!("{} ({})", t("virtual_cam"), self.s.virtual_cam_device)).clicked() {
                self.request_start(Kind::VirtualCam);
            }
        });
        if matches!(self.mode, Mode::ScreenAndCam | Mode::CamOnly) {
            ui.add_space(8.0);
            ui.label(t("effects"));
            ui.horizontal_wrapped(|ui| {
                for (key, _) in pelicula_core::effects::CATALOG {
                    let name: &'static str = fx_key(key);
                    let mut on = self.s.cam_effects.iter().any(|e| e == key);
                    if ui.toggle_value(&mut on, t(name)).changed() {
                        self.s.cam_effects.retain(|e| e != key);
                        if on {
                            self.s.cam_effects.push(key.to_string());
                        }
                        let _ = self.s.save();
                    }
                }
            });
            if ui.checkbox(&mut self.s.pip.circle, t("pip_circle")).changed() {
                let _ = self.s.save();
            }
        }
        ui.add_space(10.0);
        ui.weak(t("shortcuts"));
    }

    fn capture_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t(&lang, k);
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("📷 {}", t("shot_now"))).clicked() {
                self.grab(ctx, Target::FullScreen, Duration::ZERO, None);
            }
            if ui.button(t("shot_delay")).clicked() {
                self.grab(ctx, Target::FullScreen, Duration::from_secs(3), None);
            }
            if ui.button(t("shot_region")).clicked() {
                self.grab(ctx, Target::FullScreen, Duration::ZERO, Some(Purpose::ShotRegion));
            }
            if ui.button(t("cam_photo")).clicked() {
                let (settings, shared, ctx2) = (self.s.clone(), self.shared.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let res = screenshot::camera_photo(&settings).map_err(|e| e.to_string());
                    if let Ok(mut g) = shared.lock() {
                        g.grab = Some((res, None));
                    }
                    ctx2.request_repaint();
                });
            }
        });
        ui.separator();
        if self.editor.is_none() {
            ui.label(t("no_image"));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (tool, key) in [
                (Tool::Arrow, "t_arrow"),
                (Tool::Line, "t_line"),
                (Tool::Rect, "t_rect"),
                (Tool::Ellipse, "t_ellipse"),
                (Tool::Highlight, "t_highlight"),
                (Tool::Pixelate, "t_blur"),
                (Tool::Pen, "t_pen"),
                (Tool::Text, "t_text"),
                (Tool::Step, "t_step"),
            ] {
                ui.selectable_value(&mut self.tool, tool, t(key));
            }
        });
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(t("color"));
            ui.color_edit_button_srgb(&mut self.color);
            ui.label(t("thickness"));
            ui.add(egui::Slider::new(&mut self.width, 1.0..=24.0));
            if self.tool == Tool::Text {
                ui.add(egui::TextEdit::singleline(&mut self.text_input).hint_text(t("t_text")).desired_width(220.0));
            }
            ui.separator();
            for (key, a) in [("undo", 0), ("clear", 1), ("save", 2), ("copy", 3)] {
                if ui.button(t(key)).clicked() {
                    action = Some(a);
                }
            }
        });
        let (tool, color, width, text) = (self.tool, self.color, self.width, self.text_input.clone());
        if let Some(ed) = self.editor.as_mut() {
            egui::ScrollArea::both().show(ui, |ui| ed.ui(ui, ctx, tool, color, width, &text));
            match action {
                Some(0) => ed.undo(ctx),
                Some(1) => ed.clear(ctx),
                Some(2) => {
                    let ext = if self.s.screenshot_jpeg { "jpg" } else { "png" };
                    let res = self.s.new_output_path("captura", ext).and_then(|p| {
                        screenshot::save(&ed.rendered(), &p)?;
                        Ok(p)
                    });
                    match res {
                        Ok(p) => match self.lib.add(&p, None) {
                            Ok(id) => {
                                self.selected = Some(id);
                                self.ok(format!("{}: {}", t("saved"), p.display()));
                            }
                            Err(e) => self.fail(e),
                        },
                        Err(e) => self.fail(e),
                    }
                }
                Some(3) => {
                    let img = ed.rendered();
                    let data =
                        arboard::ImageData { width: img.width() as usize, height: img.height() as usize, bytes: std::borrow::Cow::Owned(img.into_raw()) };
                    static CLIP: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);
                    let ok = CLIP.lock().ok().map(|mut g| {
                        if g.is_none() {
                            *g = arboard::Clipboard::new().ok();
                        }
                        g.as_mut().map(|c| c.set_image(data).is_ok()).unwrap_or(false)
                    });
                    if ok == Some(true) {
                        self.ok(t("copy"));
                    }
                }
                _ => {}
            }
        }
    }

    fn library_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t(&lang, k);
        // Indexul poate fi schimbat de linia de comandă: se reîncarcă atunci când fișierul s-a modificat.
        if self.lib_checked.elapsed() > Duration::from_secs(1) {
            self.lib_checked = Instant::now();
            let stamp = std::fs::metadata(Library::default_path()).and_then(|m| m.modified()).ok();
            if stamp != self.lib_stamp {
                self.lib_stamp = stamp;
                self.lib = Library::open_default();
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        ui.horizontal(|ui| {
            if ui.small_button(t("recover")).clicked() {
                let s = self.s.clone();
                self.run_job(ctx, move || {
                    let found = recorder::recover_orphans(&s)?;
                    for p in &found {
                        let dur = ffmpeg::locate(&s).ok().and_then(|f| ffmpeg::probe_duration(&f, p));
                        Library::open_default().add(p, dur)?;
                    }
                    Ok(format!("{}", found.len()))
                });
            }
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text(t("search")).desired_width(320.0));
            for tag in self.lib.all_tags() {
                if ui.small_button(format!("#{tag}")).clicked() {
                    self.query = format!("#{tag}");
                }
            }
            for c in self.lib.all_collections() {
                if ui.small_button(format!("[{c}]")).clicked() {
                    self.query = c;
                }
            }
        });
        ui.separator();
        if self.lib.items.is_empty() {
            ui.label(t("empty_library"));
            return;
        }
        let rows: Vec<(String, String)> = self
            .lib
            .search(&self.query)
            .iter()
            .map(|it| {
                let icon = match it.kind {
                    ItemKind::Video => "🎬",
                    ItemKind::Image => "🖼",
                    ItemKind::Audio => "🎵",
                    ItemKind::Gif => "🎞",
                    ItemKind::Other => "📄",
                };
                let dur = it.duration_secs.map(|d| format!("  {}", fmt_secs(d as u64))).unwrap_or_default();
                let lock = if it.encrypted { " 🔒" } else { "" };
                (it.id.clone(), format!("{icon} {}{dur}{lock}\n     {}", it.title, it.created.format("%Y-%m-%d %H:%M")))
            })
            .collect();
        egui::SidePanel::left("lib_list").resizable(true).default_width(330.0).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (id, label) in rows {
                    if ui.selectable_label(self.selected.as_deref() == Some(id.as_str()), label).clicked() {
                        self.selected = Some(id);
                    }
                }
            });
        });
        let Some(item) = self.selected.as_ref().and_then(|id| self.lib.find(id).ok()).cloned() else { return };
        let id = item.id.clone();
        let path = item.path.clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut title = item.title.clone();
            if ui.add(egui::TextEdit::singleline(&mut title).font(egui::TextStyle::Heading).desired_width(f32::INFINITY)).changed() {
                if let Ok(it) = self.lib.find_mut(&id) {
                    it.title = title;
                }
                let _ = self.lib.save();
            }
            ui.weak(path.display().to_string());
            ui.horizontal_wrapped(|ui| {
                if ui.button(t("open")).clicked() {
                    let _ = open::that(&path);
                }
                if ui.button(t("folder")).clicked() {
                    if let Some(dir) = path.parent() {
                        let _ = open::that(dir);
                    }
                }
                // Ștergerea fișierului este definitivă: se cere o a doua apăsare.
                let armed = self.confirm_delete.as_deref() == Some(id.as_str());
                let label =
                    if armed { egui::RichText::new(t("confirm_delete")).color(egui::Color32::from_rgb(229, 57, 53)) } else { egui::RichText::new(t("delete")) };
                if ui.button(label).clicked() {
                    if armed {
                        self.confirm_delete = None;
                        match self.lib.remove(&id, true) {
                            Ok(_) => self.selected = None,
                            Err(e) => self.fail(e),
                        }
                    } else {
                        self.confirm_delete = Some(id.clone());
                    }
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(t("tags"));
                for tag in &item.tags {
                    if ui.small_button(format!("#{tag} ✕")).clicked() {
                        let _ = self.lib.tag(&id, tag, false);
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.tag_in).desired_width(110.0));
                if ui.small_button(t("add")).clicked() && !self.tag_in.trim().is_empty() {
                    let _ = self.lib.tag(&id, &self.tag_in, true);
                    self.tag_in.clear();
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(t("collections"));
                for c in &item.collections {
                    if ui.small_button(format!("{c} ✕")).clicked() {
                        let _ = self.lib.collect(&id, c, false);
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.coll_in).desired_width(110.0));
                if ui.small_button(t("add")).clicked() && !self.coll_in.trim().is_empty() {
                    let _ = self.lib.collect(&id, &self.coll_in, true);
                    self.coll_in.clear();
                }
            });
            let mut notes = item.notes.clone();
            if ui.add(egui::TextEdit::multiline(&mut notes).desired_rows(2).desired_width(f32::INFINITY)).changed() {
                if let Ok(it) = self.lib.find_mut(&id) {
                    it.notes = notes;
                }
                let _ = self.lib.save();
            }
            ui.separator();
            let busy = self.job.is_some();
            if busy {
                ui.spinner();
            }
            let media = matches!(item.kind, ItemKind::Video | ItemKind::Audio) && !item.encrypted;
            ui.add_enabled_ui(!busy, |ui| {
                if media {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("from_s"));
                        ui.add(egui::DragValue::new(&mut self.trim_a).speed(0.1).range(0.0..=86400.0));
                        ui.label(t("to_s"));
                        ui.add(egui::DragValue::new(&mut self.trim_b).speed(0.1).range(0.0..=86400.0));
                        if ui.button(format!("✂ {}", t("trim"))).clicked() {
                            let (s, p, a, b, fast) = (self.s.clone(), path.clone(), self.trim_a, self.trim_b, self.trim_fast);
                            self.run_job(ctx, move || finish_job(&s, post::trim(&ffmpeg::locate(&s)?, &p, a, b, fast)?));
                        }
                        let mut precise = !self.trim_fast;
                        if ui.checkbox(&mut precise, t("precise")).changed() {
                            self.trim_fast = !precise;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if item.kind == ItemKind::Video && ui.button(t("gif")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, post::to_gif(&ffmpeg::locate(&s)?, &p, 12, 800)?));
                        }
                        for ext in ["mp4", "webm"] {
                            if item.kind == ItemKind::Video && ui.button(ext.to_uppercase()).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || finish_job(&s, post::convert(&ffmpeg::locate(&s)?, &p, ext)?));
                            }
                        }
                        if ui.button(t("transcribe")).clicked() {
                            let (s, p, l) = (self.s.clone(), path.clone(), lang.clone());
                            self.run_job(ctx, move || Ok(post::transcribe(&s, &ffmpeg::locate(&s)?, &p, &l)?.display().to_string()));
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("password"));
                    ui.add(egui::TextEdit::singleline(&mut self.pass_in).password(true).desired_width(140.0));
                    if !item.encrypted {
                        ui.label(t("password_again"));
                        ui.add(egui::TextEdit::singleline(&mut self.pass_in2).password(true).desired_width(140.0));
                    }
                    let label = if item.encrypted { t("decrypt") } else { t("encrypt") };
                    let clicked = ui.button(format!("🔒 {label}")).clicked() && !self.pass_in.is_empty();
                    if clicked && !item.encrypted && self.pass_in != self.pass_in2 {
                        // O greșeală de tastare ar face fișierul irecuperabil.
                        self.fail(t("password_mismatch"));
                    } else if clicked {
                        self.pass_in2.clear();
                        let (p, pass, enc, id2) = (path.clone(), std::mem::take(&mut self.pass_in), item.encrypted, id.clone());
                        self.run_job(ctx, move || {
                            let name = p.to_string_lossy().into_owned();
                            let dst = if enc {
                                PathBuf::from(name.strip_suffix(".pelicula").map(String::from).unwrap_or(format!("{name}.decriptat")))
                            } else {
                                PathBuf::from(format!("{name}.pelicula"))
                            };
                            if dst.exists() {
                                anyhow::bail!("{} există deja", dst.display());
                            }
                            if enc {
                                crypto::decrypt_file(&p, &dst, &pass)?;
                            } else {
                                crypto::encrypt_file(&p, &dst, &pass)?;
                            }
                            std::fs::remove_file(&p)?;
                            let mut lib = Library::open_default();
                            let it = lib.find_mut(&id2)?;
                            it.path = dst.clone();
                            it.encrypted = !enc;
                            lib.save()?;
                            Ok(dst.display().to_string())
                        });
                    }
                });
                if !item.encrypted {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("expires_hours"));
                        ui.add(egui::DragValue::new(&mut self.share_hours).range(0..=8760));
                        ui.label(t("password"));
                        ui.add(egui::TextEdit::singleline(&mut self.share_pass).password(true).desired_width(120.0));
                        if ui.button(format!("🔗 {}", t("share"))).clicked() {
                            let res = self.ensure_server().and_then(|base| {
                                let link = self.store.create(&path, &item.title, self.share_hours, &self.share_pass).map_err(|e| e.to_string())?;
                                Ok(share::link_url(&base, &link.token))
                            });
                            match res {
                                Ok(url) => {
                                    self.share_pass.clear();
                                    if self.s.copy_link && copy_text(&url) {
                                        self.ok(format!("{}: {url}", t("link_copied")));
                                    } else {
                                        self.ok(url);
                                    }
                                }
                                Err(e) => self.fail(e),
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if !self.s.webdav.url.is_empty() && ui.button(t("upload_webdav")).clicked() {
                            let (cfg, p) = (self.s.webdav.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let url = upload::webdav_put(&cfg, &p)?;
                                copy_text(&url);
                                Ok(url)
                            });
                        }
                        if !self.s.uploader.url.is_empty() && ui.button(t("upload_custom")).clicked() {
                            let (cfg, p) = (self.s.uploader.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let url = upload::custom_post(&cfg, &p)?;
                                copy_text(&url);
                                Ok(url)
                            });
                        }
                    });
                }
            });
        });
    }

    fn share_ui(&mut self, ui: &mut egui::Ui) {
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t(&lang, k);
        ui.horizontal(|ui| {
            if let Some(base) = self.server.as_ref().map(|s| s.base_url()) {
                ui.colored_label(egui::Color32::from_rgb(67, 160, 71), format!("⏺ {} {base}", t("server_running")));
                if ui.button(t("server_stop")).clicked() {
                    if let Some(s) = self.server.take() {
                        s.stop();
                    }
                }
            } else {
                ui.label(t("server_off"));
                if ui.button(t("server_start")).clicked() {
                    if let Err(e) = self.ensure_server() {
                        self.fail(e);
                    }
                }
            }
        });
        ui.separator();
        let links = self.store.links();
        if links.is_empty() {
            ui.label(t("no_links"));
            return;
        }
        let base = self.server.as_ref().map(|s| s.base_url()).unwrap_or_else(|| format!("http://127.0.0.1:{}", self.s.share_port));
        egui::ScrollArea::vertical().show(ui, |ui| {
            for l in links.iter().rev() {
                let st = self.store.stats(&l.token);
                let url = share::link_url(&base, &l.token);
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&l.title);
                    if l.password_hash.is_some() {
                        ui.label("🔒");
                    }
                    if !l.is_active() {
                        ui.weak(format!("({})", t("revoked")));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{}: {} · {}: {} · {}: {}",
                        t("views"),
                        st.views,
                        t("visitors"),
                        st.visitors,
                        t("watch_time"),
                        fmt_secs(st.total_seconds)
                    ));
                    if l.is_active() {
                        if ui.small_button(t("copy_link")).clicked() && copy_text(&url) {
                            self.status = t("link_copied").to_string();
                        }
                        if ui.small_button(t("copy_embed")).clicked() {
                            copy_text(&share::embed_code(&base, &l.token));
                        }
                        if ui.small_button(t("revoke")).clicked() {
                            let _ = self.store.revoke(&l.token);
                        }
                    }
                    let open = self.open_link.as_deref() == Some(l.token.as_str());
                    if st.views > 0 && ui.small_button(if open { "▲" } else { "▼" }).clicked() {
                        self.open_link = if open { None } else { Some(l.token.clone()) };
                    }
                });
                if self.open_link.as_deref() == Some(l.token.as_str()) {
                    for v in self.store.views(&l.token) {
                        ui.monospace(format!(
                            "   {}  {:<15}  {}  {}",
                            v.at.format("%Y-%m-%d %H:%M"),
                            v.ip,
                            fmt_secs(v.seconds as u64),
                            v.agent.chars().take(60).collect::<String>()
                        ));
                    }
                }
                ui.separator();
            }
        });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t(&lang, k);
        let before = self.s.clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("settings").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                ui.label(t("language"));
                egui::ComboBox::from_id_salt("lang").selected_text(i18n::LANGS.iter().find(|(c, _)| *c == lang).map(|(_, n)| *n).unwrap_or("Română")).show_ui(
                    ui,
                    |ui| {
                        for (code, name) in i18n::LANGS {
                            ui.selectable_value(&mut self.s.language, code.to_string(), name);
                        }
                    },
                );
                ui.end_row();
                ui.label(t("output_dir"));
                let mut dir = self.s.output_dir.display().to_string();
                if ui.add(egui::TextEdit::singleline(&mut dir).desired_width(420.0)).changed() {
                    self.s.output_dir = PathBuf::from(dir);
                }
                ui.end_row();
                ui.label(t("fps"));
                ui.add(egui::DragValue::new(&mut self.s.fps).range(1..=120));
                ui.end_row();
                ui.label(t("quality"));
                ui.horizontal(|ui| {
                    for (q, k) in [(Quality::Low, "q_low"), (Quality::Medium, "q_medium"), (Quality::High, "q_high"), (Quality::Lossless, "q_lossless")] {
                        ui.selectable_value(&mut self.s.quality, q, t(k));
                    }
                });
                ui.end_row();
                ui.label(t("container"));
                ui.horizontal(|ui| {
                    for (c, n) in [(Container::Mp4, "MP4"), (Container::Mkv, "MKV"), (Container::Webm, "WebM")] {
                        ui.selectable_value(&mut self.s.container, c, n);
                    }
                });
                ui.end_row();
                ui.label(t("encoder"));
                ui.horizontal(|ui| {
                    for (e, n) in [
                        (Encoder::Auto, "Auto"),
                        (Encoder::X264, "x264"),
                        (Encoder::Nvenc, "NVENC"),
                        (Encoder::Qsv, "QSV"),
                        (Encoder::VideoToolbox, "VideoToolbox"),
                        (Encoder::Mpeg4, "MPEG-4"),
                    ] {
                        ui.selectable_value(&mut self.s.encoder, e, n);
                    }
                });
                ui.end_row();
                ui.label(t("countdown"));
                ui.add(egui::DragValue::new(&mut self.s.countdown_secs).range(0..=30));
                ui.end_row();
                ui.label(t("max_duration"));
                ui.add(egui::DragValue::new(&mut self.s.max_duration_secs).range(0..=86400));
                ui.end_row();
                ui.label(t("replay_secs"));
                ui.add(egui::DragValue::new(&mut self.s.replay_seconds).range(5..=600));
                ui.end_row();
                ui.label(t("webcam"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.s.webcam_device).hint_text(t("cam_source_hint")).desired_width(340.0));
                    for v in self.devs.video.clone() {
                        if ui.small_button(&v).clicked() {
                            self.s.webcam_device = v;
                        }
                    }
                });
                ui.end_row();
                ui.label(t("cam_size"));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.s.cam_size).hint_text("1280x720").desired_width(110.0));
                    ui.label(t("fps"));
                    ui.add(egui::DragValue::new(&mut self.s.cam_fps).range(0..=240));
                });
                ui.end_row();
                ui.label(t("virtual_cam"));
                ui.add(egui::TextEdit::singleline(&mut self.s.virtual_cam_device).desired_width(160.0));
                ui.end_row();
                ui.label(t("net_cam"));
                ui.add(egui::DragValue::new(&mut self.s.netcam_port).range(1024..=65535));
                ui.end_row();
                ui.label(t("pip_size"));
                ui.add(egui::Slider::new(&mut self.s.pip.width_percent, 5..=60));
                ui.end_row();
                ui.label(t("pip_corner"));
                ui.horizontal(|ui| {
                    for (c, n) in [(Corner::TopLeft, "↖"), (Corner::TopRight, "↗"), (Corner::BottomLeft, "↙"), (Corner::BottomRight, "↘")] {
                        ui.selectable_value(&mut self.s.pip.corner, c, n);
                    }
                });
                ui.end_row();
                ui.label(t("port"));
                ui.add(egui::DragValue::new(&mut self.s.share_port).range(1024..=65535));
                ui.end_row();
                ui.label(t("ffmpeg_path"));
                let mut ff = self.s.ffmpeg_path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut ff).desired_width(420.0)).changed() {
                    self.s.ffmpeg_path = (!ff.trim().is_empty()).then(|| PathBuf::from(ff.trim()));
                }
                ui.end_row();
                ui.label("whisper-cli");
                let mut wb = self.s.whisper_bin.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut wb).desired_width(420.0)).changed() {
                    self.s.whisper_bin = (!wb.trim().is_empty()).then(|| PathBuf::from(wb.trim()));
                }
                ui.end_row();
                ui.label("Whisper model (.bin)");
                let mut wm = self.s.whisper_model.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut wm).desired_width(420.0)).changed() {
                    self.s.whisper_model = (!wm.trim().is_empty()).then(|| PathBuf::from(wm.trim()));
                }
                ui.end_row();
                ui.label("WebDAV URL");
                ui.add(
                    egui::TextEdit::singleline(&mut self.s.webdav.url)
                        .hint_text("https://nor.exemplu.ro/remote.php/dav/files/eu/PELICULA")
                        .desired_width(420.0),
                );
                ui.end_row();
                ui.label("WebDAV user");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.s.webdav.user).desired_width(160.0));
                    ui.label(t("password"));
                    ui.add(egui::TextEdit::singleline(&mut self.s.webdav.password).password(true).desired_width(160.0));
                });
                ui.end_row();
                ui.label("POST URL");
                ui.add(egui::TextEdit::singleline(&mut self.s.uploader.url).desired_width(420.0));
                ui.end_row();
                ui.label("POST field / JSON key");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.s.uploader.field).hint_text("file").desired_width(120.0));
                    ui.add(egui::TextEdit::singleline(&mut self.s.uploader.json_key).hint_text("data.url").desired_width(160.0));
                });
                ui.end_row();
            });
            ui.checkbox(&mut self.s.show_cursor, t("cursor"));
            ui.checkbox(&mut self.s.minimize_on_record, t("minimize"));
            ui.checkbox(&mut self.s.copy_link, t("auto_copy"));
            ui.checkbox(&mut self.s.share_lan, t("lan"));
            ui.checkbox(&mut self.s.share_log_ips, t("log_ips"));
            ui.checkbox(&mut self.s.pip.circle, t("pip_circle"));
            ui.checkbox(&mut self.s.screenshot_jpeg, "JPEG");
        });
        if self.s != before {
            if let Err(e) = self.s.save() {
                self.fail(e);
            }
        }
    }
}

/// Cheia de traducere a unui efect („fx_<cheie>”), ca text static.
fn fx_key(key: &str) -> &'static str {
    i18n::TABLE.iter().map(|(k, _)| *k).find(|k| k.strip_prefix("fx_") == Some(key)).unwrap_or("effects")
}

fn finish_job(s: &Settings, path: PathBuf) -> anyhow::Result<String> {
    let dur = ffmpeg::locate(s).ok().and_then(|f| ffmpeg::probe_duration(&f, &path));
    Library::open_default().add(&path, dur)?;
    Ok(path.display().to_string())
}

/// Firul care supraveghează înregistrarea: aplică comenzile (din interfață
/// sau din `pelicula stop|toggle|cancel`) și finalizează fișierul chiar dacă
/// fereastra este minimizată.
fn spawn_watcher(shared: Arc<Mutex<Shared>>, ctx: egui::Context) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(150));
        let Ok(mut g) = shared.lock() else { return };
        let Some(rec) = g.rec.as_mut() else { continue };
        let mut finish = rec.poll() == State::Finished;
        let mut cancel = false;
        let mut err = None;
        match control::take() {
            Some(control::Command::Stop) => finish = true,
            Some(control::Command::Cancel) => cancel = true,
            Some(control::Command::Pause) => err = rec.pause().err(),
            Some(control::Command::Resume) => err = rec.resume().err(),
            Some(control::Command::Toggle) => err = if rec.state() == State::Paused { rec.resume().err() } else { rec.pause().err() },
            None => {}
        }
        if let Some(e) = err {
            finish = true;
            eprintln!("PELICULA: {e}");
        }
        if finish || cancel {
            let rec = g.rec.take().expect("verificat");
            g.live = None;
            g.netcam_url = None;
            drop(g);
            control::clear();
            let result = if cancel {
                rec.cancel();
                Ok(None)
            } else {
                rec.stop().map_err(|e| e.to_string())
            };
            if let Ok(mut g) = shared.lock() {
                g.done = Some(result);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.request_repaint();
        } else {
            g.live = Some((rec.state(), rec.elapsed(), rec.can_pause()));
        }
    });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background(ctx);
        if self.picker.is_some() {
            self.picker_ui(ctx);
            return;
        }
        let typing = ctx.wants_keyboard_input();
        let (f8, f9, f10) = ctx.input(|i| (i.key_pressed(egui::Key::F8), i.key_pressed(egui::Key::F9), i.key_pressed(egui::Key::F10)));
        if !typing || f8 || f9 || f10 {
            let live = self.shared.lock().map(|g| g.rec.is_some()).unwrap_or(false);
            if f9 {
                if live {
                    let _ = control::send(control::Command::Stop);
                } else {
                    self.tab = Tab::Record;
                    self.request_start(Kind::File);
                }
            }
            if f10 && live {
                let _ = control::send(control::Command::Toggle);
            }
            if f8 && !live {
                self.grab(ctx, Target::FullScreen, Duration::ZERO, None);
            }
        }
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t(&lang, k);
        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("PELICULA");
                ui.separator();
                for (tab, key) in [
                    (Tab::Record, "tab_record"),
                    (Tab::Capture, "tab_capture"),
                    (Tab::Library, "tab_library"),
                    (Tab::Share, "tab_share"),
                    (Tab::Settings, "tab_settings"),
                    (Tab::About, "tab_about"),
                ] {
                    ui.selectable_value(&mut self.tab, tab, t(key));
                }
            });
            ui.add_space(4.0);
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if !self.error.is_empty() {
                    ui.colored_label(egui::Color32::from_rgb(229, 57, 53), format!("⚠ {}", self.error));
                    if ui.small_button("✕").clicked() {
                        self.error.clear();
                    }
                } else if !self.status.is_empty() {
                    ui.label(&self.status);
                } else {
                    ui.weak(t("ready"));
                }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Record => self.record_ui(ui, ctx),
            Tab::Capture => self.capture_ui(ui, ctx),
            Tab::Library => self.library_ui(ui, ctx),
            Tab::Share => self.share_ui(ui),
            Tab::Settings => self.settings_ui(ui),
            Tab::About => {
                ui.heading(format!("PELICULA {}", pelicula_core::VERSION));
                ui.label(t("about_text"));
                ui.add_space(8.0);
                ui.label("Apache-2.0 · © 2026 Alexandru-Ionuț Chiuță (Alexio)");
                ui.hyperlink("https://github.com/chiuta/PELICULA");
                ui.add_space(8.0);
                ui.weak(t("shortcuts"));
                ui.weak("FFmpeg: ffmpeg.org (proces extern, licența lui proprie)");
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Ok(mut g) = self.shared.lock() {
            if let Some(rec) = g.rec.take() {
                control::clear();
                if let Ok(Some(path)) = rec.stop() {
                    let _ = Library::open_default().add(&path, None);
                }
            }
        }
    }
}
