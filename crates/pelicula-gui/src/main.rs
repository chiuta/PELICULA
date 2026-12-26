// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Alexandru-Ionuț Chiuță (Alexio) și contribuitorii PELICULA
//! Interfața grafică PELICULA (Windows, macOS, Linux).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod editor;
mod theme;
mod trim;

use editor::{Editor, Tool};
use eframe::egui;
use pelicula_core::config::{AudioSource, Container, Corner, Encoder, Quality, Settings};
use pelicula_core::ffmpeg::{self, Mode, Rect, Target};
use pelicula_core::library::{Kind as ItemKind, Library};
use pelicula_core::recorder::{self, Kind, Recorder, Request, State};
use pelicula_core::tr;
use pelicula_core::{control, crypto, devices, i18n, post, screens, screenshot, share, update, upload, Os};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// `pelicula-gui --marker [--delay MS]`: captează ecranul și deschide markerul peste captura înghețată.
fn run_marker(args: &[String]) -> Result<(), String> {
    let settings = Settings::load();
    let delay = args.iter().position(|a| a == "--delay").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    std::thread::sleep(Duration::from_millis(delay.min(10_000)));
    let img = screenshot::capture(&settings, &Target::FullScreen, false).map_err(|e| e.to_string())?;
    let lang = settings.language.clone();
    let tr: pelicula_marker::app::Labels = Box::new(move |k| i18n::t_ui(&lang, k).to_string());
    pelicula_marker::app::run(img, tr, settings.output_dir.clone()).map_err(|e| e.to_string())
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--marker") {
        if let Err(e) = run_marker(&args) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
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
    /// Cereri venite de la scurtăturile globale.
    hot_start: bool,
    hot_shot: bool,
    low_disk: bool,
    /// Datele necesare evidențierii, lăsate de firul de supraveghere la oprire: (origine, pauze).
    capture_info: Option<((i32, i32), u32)>,
    /// Paza ferestrelor interzise: urmărește fereastra activă și pune înregistrarea în pauză.
    window_guard: Option<(pelicula_input::window::WindowWatcher, pelicula_input::window::Guard, Vec<String>)>,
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
    vault_pass: String,
    seif_on: bool,
    mark: Option<std::path::PathBuf>,
    tag_in: String,
    coll_in: String,
    trim_a: f64,
    trim_b: f64,
    pass_in: String,
    pass_in2: String,
    confirm_delete: Option<String>,
    trim_fast: bool,
    trim_editor: Option<trim::TrimEditor>,
    lib_stamp: Option<std::time::SystemTime>,
    lib_checked: Instant,
    blur_in: String,
    share_max_views: u32,
    share_no_download: bool,
    settings_dirty: Option<Instant>,
    stats: (Instant, std::collections::HashMap<String, share::Stats>),
    qr: Option<(String, egui::TextureHandle)>,
    _hotkeys: Option<global_hotkey::GlobalHotKeyManager>,
    logger: Option<(pelicula_input::EventLogger, u64)>,
    share_hours: u32,
    share_pass: String,
    store: share::Store,
    server: Option<share::Server>,
    open_link: Option<String>,
    job: Option<Receiver<Result<String, String>>>,
    /// Înregistrarea cu acoperire la sursă în curs (steagul de oprire).
    safe_stop: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// Verificarea de versiune pornită din Setări: răspunsul așteptat și ultimul rezultat.
    update_rx: Option<Receiver<Result<update::Outcome, String>>>,
    update_result: Option<Result<update::Outcome, String>>,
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

/// Adaugă DejaVu Sans ca font de rezervă: acoperă armeana și ebraica (idiș), pe care fontul implicit nu le are.
fn install_fallback_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("dejavu".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/DejaVuSans.ttf"))));
    for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(fam).or_default().push("dejavu".into());
    }
    ctx.set_fonts(fonts);
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        install_fallback_font(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx);
        let s = Settings::load();
        let shared = Arc::new(Mutex::new(Shared::default()));
        // Scurtături globale: merg și când fereastra este minimizată sau fără focus.
        let mut hotkeys = None;
        let mut hot_ids = [0u32; 3];
        if s.global_hotkeys {
            use global_hotkey::hotkey::{Code, HotKey, Modifiers};
            if let Ok(manager) = global_hotkey::GlobalHotKeyManager::new() {
                for (i, code) in [Code::F8, Code::F9, Code::F10].into_iter().enumerate() {
                    let hk = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
                    match manager.register(hk) {
                        Ok(()) => hot_ids[i] = hk.id(),
                        Err(e) => eprintln!("{}", tr!("PELICULA: scurtătura globală nu a putut fi înregistrată: {}", e)),
                    }
                }
                hotkeys = Some(manager);
            } else {
                eprintln!("{}", tr!("PELICULA: scurtăturile globale nu sunt disponibile în această sesiune"));
            }
        }
        spawn_watcher(shared.clone(), cc.egui_ctx.clone(), hot_ids);
        let ff = ffmpeg::locate(&s).ok();
        let monitors = screens::list_monitors(Os::current(), &s.display, ff.as_deref());
        let error = if ff.is_none() { i18n::t_ui(&s.language, "no_ffmpeg").to_string() } else { String::new() };
        App {
            tab: match std::env::var("PELICULA_TAB").as_deref() {
                Ok("capture") => Tab::Capture,
                Ok("library") => Tab::Library,
                Ok("share") => Tab::Share,
                Ok("settings") => Tab::Settings,
                _ => Tab::Record,
            },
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
            vault_pass: String::new(),
            seif_on: false,
            mark: None,
            tag_in: String::new(),
            coll_in: String::new(),
            trim_a: 0.0,
            trim_b: 5.0,
            pass_in: String::new(),
            pass_in2: String::new(),
            confirm_delete: None,
            trim_fast: false,
            trim_editor: None,
            lib_stamp: std::fs::metadata(Library::default_path()).and_then(|m| m.modified()).ok(),
            lib_checked: Instant::now(),
            blur_in: String::new(),
            share_max_views: 0,
            share_no_download: false,
            settings_dirty: None,
            stats: (Instant::now() - Duration::from_secs(60), Default::default()),
            qr: None,
            _hotkeys: hotkeys,
            logger: None,
            share_hours: 0,
            share_pass: String::new(),
            store: share::Store::open_default(),
            server: None,
            open_link: None,
            job: None,
            safe_stop: None,
            update_rx: None,
            update_result: None,
            s,
        }
    }

    fn t(&self, key: &'static str) -> &'static str {
        i18n::t_ui(&self.s.language, key)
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
                    // Jurnalul de clicuri/scurtături pornește odată cu captura (doar la înregistrarea în fișier).
                    if (self.s.highlight_clicks || self.s.highlight_keys) && req.kind == Kind::File {
                        let display = screens::effective_display(&self.s.display);
                        if let Ok(l) = pelicula_input::EventLogger::start(&display, pelicula_input::LogOptions { all_keys: false, track_moves: false }) {
                            self.logger = Some((l, rec.since_capture_start().as_millis() as u64));
                        }
                    }
                    g.window_guard = None;
                    if rec.can_pause() && self.s.deny_windows.iter().any(|r| !r.trim().is_empty()) {
                        if let Ok(w) = pelicula_input::window::WindowWatcher::connect(&screens::effective_display(&self.s.display)) {
                            g.window_guard = Some((w, pelicula_input::window::Guard::default(), self.s.deny_windows.clone()));
                        }
                    }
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
            let identity = if self.s.share_tls { Some(share::tls_identity().map_err(|e| e.to_string())?) } else { None };
            self.server =
                Some(share::Server::start_with(self.store.clone(), self.s.share_port, self.s.share_lan, identity.as_ref()).map_err(|e| e.to_string())?);
        }
        Ok(self.server.as_ref().map(|s| s.base_url()).unwrap_or_default())
    }

    /// La sfârșitul înregistrării: oprește jurnalul și arde clicurile/scurtăturile într-o copie a clipului.
    fn burn_highlights(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        let Some((logger, offset)) = self.logger.take() else { return };
        let (clicks, keys) = (self.s.highlight_clicks, self.s.highlight_keys);
        let events: Vec<pelicula_input::InputEvent> = logger
            .stop()
            .into_iter()
            .filter(|e| match e.kind {
                pelicula_input::InputKind::Click { .. } => clicks,
                pelicula_input::InputKind::Key { .. } => keys,
                pelicula_input::InputKind::Move { .. } => false,
            })
            .map(|mut e| {
                e.t_ms += offset;
                e
            })
            .collect();
        let info = self.shared.lock().ok().and_then(|mut g| g.capture_info.take());
        let Some((origin, pauses)) = info else { return };
        // Cu pauze, momentele nu mai corespund clipului: nu se arde nimic.
        if events.is_empty() || pauses > 0 {
            return;
        }
        let (s, video) = (self.s.clone(), path.to_path_buf());
        self.run_job(ctx, move || {
            let ff = ffmpeg::locate(&s)?;
            let (Some((w, h)), _) = post::probe_streams(&ff, &video) else { anyhow::bail!("{}", tr!("nu pot afla dimensiunea clipului")) };
            let script = pelicula_input::ass_overlay(&events, w, h, origin.0, origin.1, &pelicula_input::OverlayStyle::default());
            let ext = video.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_string();
            let out = post::derived(&video, "evidentiat", &ext);
            pelicula_input::burn(&ff, &video, &script, &out)?;
            pelicula_core::config::restrict(&out);
            finish_job(&s, out)
        });
    }

    fn show_qr(&mut self, ctx: &egui::Context, url: &str) {
        if let Ok(img) = pelicula_core::qr::to_image(url, 6) {
            self.qr = Some((url.to_string(), load_texture(ctx, "qr", &img)));
        }
    }

    fn share_item(&mut self, ctx: &egui::Context, path: &std::path::Path, opts: &share::LinkOptions) {
        let res = self.ensure_server().and_then(|base| {
            let link = self.store.create(path, opts).map_err(|e| e.to_string())?;
            Ok(share::link_url(&base, &link.token))
        });
        match res {
            Ok(url) => {
                self.show_qr(ctx, &url);
                if self.s.copy_link && copy_text(&url) {
                    self.ok(format!("{}: {url}", self.t("link_copied")));
                } else {
                    self.ok(url);
                }
            }
            Err(e) => self.fail(e),
        }
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        let (done, grab, hot_start, hot_shot, low_disk) = match self.shared.lock() {
            Ok(mut g) => (g.done.take(), g.grab.take(), std::mem::take(&mut g.hot_start), std::mem::take(&mut g.hot_shot), std::mem::take(&mut g.low_disk)),
            Err(_) => (None, None, false, false, false),
        };
        if hot_start && !self.is_recording() {
            self.tab = Tab::Record;
            self.request_start(Kind::File);
        }
        if hot_shot && !self.is_recording() {
            self.grab(ctx, Target::FullScreen, Duration::ZERO, None);
        }
        // Setările se scriu pe disc după o scurtă pauză, nu la fiecare tastă.
        if self.settings_dirty.map(|t| t.elapsed() > Duration::from_millis(600)).unwrap_or(false) {
            self.settings_dirty = None;
            if let Err(e) = self.s.save() {
                self.fail(e);
            }
        } else if self.settings_dirty.is_some() {
            ctx.request_repaint_after(Duration::from_millis(300));
        }
        if let Some(done) = done {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            match done {
                Ok(Some(path)) => {
                    self.burn_highlights(ctx, &path);
                    let dur = ffmpeg::locate(&self.s).ok().and_then(|f| ffmpeg::probe_duration(&f, &path));
                    match self.lib.add(&path, dur) {
                        Ok(id) => {
                            self.selected = Some(id);
                            self.tab = Tab::Library;
                            self.ok(format!("{}: {}", self.t("saved"), path.display()));
                            if self.s.auto_share {
                                self.share_item(ctx, &path, &share::LinkOptions::default());
                            }
                            if low_disk {
                                self.error = self.t("low_disk").to_string();
                            }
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
                self.safe_stop = None;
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
                AudioSource::Off => i18n::t_ui(lang, "off").to_string(),
                AudioSource::Default => i18n::t_ui(lang, "default_dev").to_string(),
                AudioSource::Device(n) => n.clone(),
            };
            egui::ComboBox::from_id_salt(id).selected_text(shown).width(260.0).show_ui(ui, |ui| {
                ui.selectable_value(src, AudioSource::Off, i18n::t_ui(lang, "off"));
                ui.selectable_value(src, AudioSource::Default, i18n::t_ui(lang, "default_dev"));
                for n in names {
                    ui.selectable_value(src, AudioSource::Device(n.clone()), n);
                }
            });
        });
    }

    fn record_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t_ui(&lang, k);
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
                theme::big_timer(ui, &fmt_secs(elapsed.as_secs()), label, color, state == State::Recording);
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
                let stop_label = if self.rec_kind == Kind::Replay { t("replay_save") } else { t("stop") };
                if theme::record_button(ui, true, stop_label).clicked() {
                    let _ = control::send(control::Command::Stop);
                }
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 260.0).max(0.0) / 2.0);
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

        theme::card(ui, |ui| {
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
        });
        ui.add_space(8.0);
        theme::card(ui, |ui| {
            Self::audio_row(ui, "mic", t("mic"), &lang, &mut self.s.mic, &self.devs.audio);
            Self::audio_row(ui, "sys", t("system_audio"), &lang, &mut self.s.system_audio, &self.devs.audio);
            if ui.small_button("↻").on_hover_text(t("device")).clicked() {
                if let Ok(ff) = ffmpeg::locate(&self.s) {
                    self.devs = devices::list(Os::current(), &ff);
                }
            }
            let before = self.s.clone();
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.s.mic_denoise, t("mic_denoise"));
                ui.checkbox(&mut self.s.separate_audio, t("separate_audio"));
                if Os::current() == Os::Linux && self.target_kind == TargetKind::Region {
                    ui.checkbox(&mut self.s.follow_mouse, t("follow_mouse"));
                    ui.checkbox(&mut self.s.show_region, t("show_region"));
                }
                ui.checkbox(&mut self.s.auto_share, t("auto_share"));
                if Os::current() == Os::Linux {
                    ui.checkbox(&mut self.s.highlight_clicks, t("highlight_clicks"));
                    ui.checkbox(&mut self.s.highlight_keys, t("highlight_keys"));
                }
            });
            if self.s != before {
                self.settings_dirty = Some(Instant::now());
            }
        });
        ui.add_space(14.0);
        let start_clicked = ui.vertical_centered(|ui| theme::record_button(ui, false, t("start")).clicked()).inner;
        if start_clicked {
            self.request_start(Kind::File);
        }
        ui.add_space(6.0);
        ui.vertical_centered(|ui| match self.safe_stop.clone() {
            Some(flag) => {
                if ui.button(t("safe_stop_btn")).clicked() {
                    flag.store(true, std::sync::atomic::Ordering::SeqCst);
                    self.safe_stop = None;
                }
            }
            None => {
                ui.checkbox(&mut self.seif_on, t("seif_check"));
                if self.seif_on {
                    ui.add(egui::TextEdit::singleline(&mut self.vault_pass).password(true).hint_text(t("seif_pass")));
                }
                if ui.button(t("safe_rec_btn")).clicked() && (!self.seif_on || !self.vault_pass.is_empty()) {
                    let vault_pass = if self.seif_on { Some(self.vault_pass.clone()) } else { None };
                    let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
                    self.safe_stop = Some(flag.clone());
                    let s = self.s.clone();
                    let ctx = ui.ctx().clone();
                    self.run_job(&ctx, move || {
                        let display = std::env::var("DISPLAY")
                            .map_err(|_| anyhow::anyhow!("{}", pelicula_core::tr!("lipsește afișajul X11 (--display sau $DISPLAY)")))?;
                        std::fs::create_dir_all(&s.output_dir)?;
                        let dst = s.output_dir.join(format!("ecran-acoperit-{}.mp4", chrono::Local::now().format("%Y%m%d-%H%M%S")));
                        let o = pelicula_core::redactlive::Options {
                            display,
                            origin: (0, 0),
                            size: None,
                            fps: 5,
                            seconds: 3600,
                            sample_every: 3,
                            langs: vec![],
                            vault: vault_pass.map(|pw| (pelicula_core::vault::path_for(&dst), pw)),
                        };
                        let r = pelicula_core::redactlive::record(&ffmpeg::locate(&s)?, &dst, &o, &flag)?;
                        finish_job(&s, r.dst)
                    });
                }
            }
        });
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
        let t = |k: &'static str| i18n::t_ui(&lang, k);
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("📷 {}", t("shot_now"))).clicked() {
                self.grab(ctx, Target::FullScreen, Duration::ZERO, None);
            }
            if ui.button(t("shot_delay")).clicked() {
                self.grab(ctx, Target::FullScreen, Duration::from_secs(3), None);
            }
            if ui.button(format!("🖍 {}", t("mk_open"))).clicked() {
                // procesul marker captează după ce fereastra principală s-a ascuns
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).args(["--marker", "--delay", "900"]).spawn();
                }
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
                (Tool::Redact, "t_redact"),
                (Tool::Spotlight, "t_spotlight"),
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
            for (key, a) in [("undo", 0), ("redo", 4), ("clear", 1), ("beautify", 5), ("save", 2), ("copy", 3), ("ocr", 6)] {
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
                Some(4) => ed.redo(ctx),
                Some(5) => ed.beautify(ctx, [30, 41, 59]),
                Some(6) => {
                    // Recunoaștere de text prin programul extern tesseract; rezultatul ajunge în clipboard.
                    let img = ed.rendered();
                    let want = if lang == "ro" { "ron" } else { "eng" };
                    let copied = t("ocr_copied");
                    self.run_job(ctx, move || {
                        let have = pelicula_extras::ocr_languages()?;
                        let mut langs: Vec<String> = [want, "eng"].iter().filter(|l| have.iter().any(|h| h == *l)).map(|l| l.to_string()).collect();
                        langs.dedup();
                        let text = pelicula_extras::ocr_image(&img, &langs)?;
                        copy_text(&text);
                        Ok(format!("{copied}: {}", text.chars().take(120).collect::<String>().replace('\n', " ")))
                    });
                }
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
        let t = |k: &'static str| i18n::t_ui(&lang, k);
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
                    let (found, _) = recorder::recover_orphans(&s)?;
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
                let _ = self.lib.edit(&id, |it| it.title = title);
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
                let _ = self.lib.edit(&id, |it| it.notes = notes);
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
                        if ui.button(format!("🎞 {}", t("trim_visual"))).clicked() {
                            match trim::TrimEditor::new(ctx, &self.s, &item.title, &path, item.kind == ItemKind::Video, item.duration_secs) {
                                Ok(ed) => self.trim_editor = Some(ed),
                                Err(e) => self.fail(e),
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if item.kind == ItemKind::Video && ui.button(t("gif")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, post::to_gif(&ffmpeg::locate(&s)?, &p, 12, 800)?));
                        }
                        if item.kind == ItemKind::Video && ui.button(t("silence_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || match post::remove_silence(&ffmpeg::locate(&s)?, &p, -35.0, 0.8)? {
                                Some((out, _)) => finish_job(&s, out),
                                None => Ok(tr!("nu am găsit pauze de scos").to_string()),
                            });
                        }
                        if item.kind == ItemKind::Video && ui.button(t("vertical_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, post::reframe(&ffmpeg::locate(&s)?, &p, "9:16")?));
                        }
                        if item.kind == ItemKind::Video && path.with_extension("evenimente.json").is_file() && ui.button(t("zoom_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let ev = pelicula_input::load(&p.with_extension("evenimente.json"))?;
                                let pick = |want_move: bool| -> Vec<pelicula_core::zoom::Click> {
                                    ev.iter()
                                        .filter_map(|e| match e.kind {
                                            pelicula_input::InputKind::Click { x, y, .. } if !want_move => {
                                                Some(pelicula_core::zoom::Click { t: e.t_ms as f64 / 1000.0, x: x as f64, y: y as f64 })
                                            }
                                            pelicula_input::InputKind::Move { x, y } if want_move => {
                                                Some(pelicula_core::zoom::Click { t: e.t_ms as f64 / 1000.0, x: x as f64, y: y as f64 })
                                            }
                                            _ => None,
                                        })
                                        .collect()
                                };
                                let (clicks, moves) = (pick(false), pick(true));
                                let r = pelicula_core::zoom::apply(&ffmpeg::locate(&s)?, &p, &clicks, &moves, &pelicula_core::zoom::Options::default())?;
                                finish_job(&s, r.dst)
                            });
                        }
                        if item.kind == ItemKind::Video && ui.button(t("chapters_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || match pelicula_core::chapters::apply(&ffmpeg::locate(&s)?, &p, 0.3, 20.0, 12)? {
                                Some(c) => finish_job(&s, c.dst),
                                None => anyhow::bail!("{}", pelicula_core::tr!("nu am găsit unde să împart clipul în capitole")),
                            });
                        }
                        if item.kind == ItemKind::Video && ui.button(t("guide_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                use pelicula_core::guide as g;
                                let ev = pelicula_input::load(&p.with_extension("evenimente.json"))?;
                                let (mut clicks, mut keys) = (Vec::new(), Vec::new());
                                for e in &ev {
                                    let t = e.t_ms as f64 / 1000.0;
                                    match &e.kind {
                                        pelicula_input::InputKind::Click { x, y, button } => {
                                            clicks.push(g::Click { t, x: f64::from(*x), y: f64::from(*y), button: *button })
                                        }
                                        pelicula_input::InputKind::Key { label } => keys.push(g::Key { t, label: label.clone() }),
                                        pelicula_input::InputKind::Move { .. } => {}
                                    }
                                }
                                let r = g::build(&ffmpeg::locate(&s)?, &p, &clicks, &keys, (0.0, 0.0), &[], g::Format::Html)?;
                                finish_job(&s, r.dst)
                            });
                        }
                        if item.kind == ItemKind::Video && ui.button(t("index_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                pelicula_core::search::build(&ffmpeg::locate(&s)?, &p, 5.0, &[])?;
                                finish_job(&s, pelicula_core::search::index_path(&p))
                            });
                        }
                        if item.kind == ItemKind::Video && ui.button(t("bundle_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let (clicks, keys) = guide_events(&p).unwrap_or_default();
                                let req =
                                    pelicula_core::bundle::Request { redact: false, origin: (0.0, 0.0), langs: vec![], language: String::new(), clicks, keys };
                                let m = pelicula_core::bundle::make(&s, &ffmpeg::locate(&s)?, &p, &req)?;
                                Ok(m.dir.display().to_string())
                            });
                        }
                        if item.kind == ItemKind::Video && ui.button(t("narrate_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let ff = ffmpeg::locate(&s)?;
                                let (clicks, keys) = guide_events(&p)?;
                                let texts = pelicula_core::guide::step_texts(&ff, &p, &clicks, &keys, (0.0, 0.0), &[])?;
                                let cues: Vec<_> = texts.into_iter().map(|(t, text)| pelicula_core::narrate::Cue { t, text }).collect();
                                let r = pelicula_core::narrate::narrate(&ff, &p, &cues, pelicula_core::msg::language())?;
                                finish_job(&s, r.dst)
                            });
                        }
                        if item.kind == ItemKind::Video && ui.button(t("ramp_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let actions: Vec<f64> = pelicula_input::load(&p.with_extension("evenimente.json"))
                                    .map(|ev| {
                                        ev.iter()
                                            .filter(|e| !matches!(e.kind, pelicula_input::InputKind::Move { .. }))
                                            .map(|e| e.t_ms as f64 / 1000.0)
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                let r = pelicula_core::ramp::run(&ffmpeg::locate(&s)?, &p, &actions, 2.0, 4.0)?;
                                match r.dst {
                                    Some(d) => finish_job(&s, d),
                                    None => anyhow::bail!("{}", pelicula_core::tr!("nu am găsit porțiuni nemișcate de accelerat")),
                                }
                            });
                        }
                        if ui.button(t("seal_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, pelicula_core::chain::seal(&p, pelicula_core::chain::DEFAULT_BLOCK)?));
                        }
                        if item.kind == ItemKind::Video && ui.button(t("describe_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let ff = ffmpeg::locate(&s)?;
                                let idx = pelicula_core::search::build(&ff, &p, 2.0, &[])?;
                                let cues = pelicula_core::describe::cues(&idx.frames, &[]);
                                if cues.is_empty() {
                                    anyhow::bail!("{}", pelicula_core::tr!("nu am găsit nimic de descris"));
                                }
                                let vtt = post::derived(&p, "descriere", "vtt");
                                let dur = pelicula_core::ffmpeg::probe_duration(&ff, &p).unwrap_or(0.0);
                                pelicula_core::config::write_atomic(&vtt, pelicula_core::describe::webvtt(&cues, dur).as_bytes())?;
                                finish_job(&s, vtt)
                            });
                        }
                        if item.kind == ItemKind::Video && ui.button(t("audit_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let r = pelicula_core::audit::audit(&ffmpeg::locate(&s)?, &p, 2.0, &[])?;
                                let mut out =
                                    pelicula_core::tr!("audit: {} cadre verificate, {} cu text citibil, {} găsiri", r.frames, r.readable, r.findings.len());
                                for f in &r.findings {
                                    out.push('\n');
                                    out.push_str(&pelicula_core::tr!("la {} s: {} ({})", f.t.round() as u64, f.kind, f.hint));
                                }
                                Ok(out)
                            });
                        }
                        if pelicula_core::chain::chain_path(&path).is_file() && ui.button(t("anchor_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, pelicula_core::anchor::anchor(&p, pelicula_core::anchor::DEFAULT_TSA)?));
                        }
                        if item.kind == ItemKind::Video && ui.button(t("dub_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let ff = ffmpeg::locate(&s)?;
                                let (clicks, keys) = guide_events(&p)?;
                                let steps = pelicula_core::guide::step_labels(&ff, &p, &clicks, &keys, (0.0, 0.0), &[])?;
                                let cur = pelicula_core::msg::language().to_string();
                                let langs: Vec<String> = if cur == "en" { vec![cur] } else { vec![cur, "en".into()] };
                                let r = pelicula_core::dub::pack(&ff, &p, &steps, &langs)?;
                                Ok(r.dir.display().to_string())
                            });
                        }
                        if item.kind == ItemKind::Video {
                            let steps_of = |s: &Settings, p: &std::path::Path| -> anyhow::Result<pelicula_core::guide::RenderedSet> {
                                let (c, k) = guide_events(p)?;
                                pelicula_core::guide::render_steps(&ffmpeg::locate(s)?, p, &c, &k, (0.0, 0.0), &[])
                            };
                            if ui.button(t("quiz_btn")).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || {
                                    let texts: Vec<String> = steps_of(&s, &p)?.rendered.into_iter().map(|r| r.text).collect();
                                    let qs = pelicula_core::quiz::questions(&texts);
                                    let dst = pelicula_core::post::derived(&p, "quiz", "html");
                                    let title = p.file_stem().and_then(|n| n.to_str()).unwrap_or("?").to_string();
                                    pelicula_core::config::write_atomic(&dst, pelicula_core::quiz::html(&title, &qs, false, None)?.as_bytes())?;
                                    finish_job(&s, dst)
                                });
                            }
                            if ui.button(t("hotspot_btn")).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || {
                                    let ff = ffmpeg::locate(&s)?;
                                    let (c, k) = guide_events(&p)?;
                                    let r = pelicula_core::guide::render_steps_marked(&ff, &p, &c, &k, (0.0, 0.0), &[], false)?;
                                    let (Some((w, h)), _) = pelicula_core::post::probe_streams(&ff, &p) else {
                                        anyhow::bail!("{}", tr!("nu pot afla dimensiunea clipului"))
                                    };
                                    let its = pelicula_core::hotspot::items(&r.steps, &r.rendered, (f64::from(w), f64::from(h)), (0.0, 0.0));
                                    let title = p.file_stem().and_then(|n| n.to_str()).unwrap_or("?").to_string();
                                    let dst = pelicula_core::post::derived(&p, "demo", "html");
                                    pelicula_core::config::write_atomic(&dst, pelicula_core::hotspot::html(&title, &its)?.as_bytes())?;
                                    finish_job(&s, dst)
                                });
                            }
                            if ui.button(t("fingerprint_btn")).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || {
                                    let dst = pelicula_core::fingerprint::make_default(&ffmpeg::locate(&s)?, &p, 1.0)?;
                                    finish_job(&s, dst)
                                });
                            }
                            if ui.button(t("scorm_btn")).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || {
                                    let r = steps_of(&s, &p)?;
                                    let title = p.file_stem().and_then(|n| n.to_str()).unwrap_or("?").to_string();
                                    let texts: Vec<String> = r.rendered.iter().map(|x| x.text.clone()).collect();
                                    let quiz = pelicula_core::quiz::html(&title, &pelicula_core::quiz::questions(&texts), true, Some("ghid.html"))?;
                                    let zip = pelicula_core::scorm::package(&title, &pelicula_core::guide::html(&title, &r.rendered), &quiz)?;
                                    let dst = pelicula_core::post::derived(&p, "scorm", "zip");
                                    pelicula_core::config::write_atomic(&dst, &zip)?;
                                    Ok(dst.display().to_string())
                                });
                            }
                            if ui.button(t("track_btn")).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || {
                                    let r = steps_of(&s, &p)?;
                                    let title = p.file_stem().and_then(|n| n.to_str()).unwrap_or("?").to_string();
                                    let dst = pelicula_core::post::derived(&p, "ghid-urmarit", "html");
                                    pelicula_core::config::write_atomic(&dst, pelicula_core::track::tracked_html(&title, &r.rendered).as_bytes())?;
                                    finish_job(&s, dst)
                                });
                            }
                            if ui.button(t("audiodesc_btn")).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || {
                                    let ff = ffmpeg::locate(&s)?;
                                    let (c, k) = guide_events(&p)?;
                                    let steps = pelicula_core::guide::step_labels(&ff, &p, &c, &k, (0.0, 0.0), &[])?;
                                    let (Some((w, h)), _) = pelicula_core::post::probe_streams(&ff, &p) else {
                                        anyhow::bail!("{}", pelicula_core::tr!("nu pot afla dimensiunea clipului"))
                                    };
                                    let cues = pelicula_core::audiodesc::cues(&steps, (f64::from(w), f64::from(h)));
                                    let txt = pelicula_core::post::derived(&p, "audiodescriere", "txt");
                                    let body: String = cues.iter().map(|c| format!("{:.1}\t{}\n", c.t, c.text)).collect();
                                    pelicula_core::config::write_atomic(&txt, body.as_bytes())?;
                                    let lang = pelicula_core::msg::language().to_string();
                                    let dst = pelicula_core::post::derived(&p, "audiodescriere", p.extension().and_then(|e| e.to_str()).unwrap_or("mp4"));
                                    match pelicula_core::narrate::narrate_to(&ff, &p, &cues, &lang, &dst) {
                                        Ok(r) => finish_job(&s, r.dst),
                                        Err(e) => Ok(format!(
                                            "{}\n{}",
                                            pelicula_core::tr!("fără voce: {}; textul audiodescrierii a fost scris oricum", e),
                                            txt.display()
                                        )),
                                    }
                                });
                            }
                            let rules = path.with_extension("reguli.txt");
                            if rules.is_file() && ui.button(t("policy_btn")).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || {
                                    let r = pelicula_core::policy::parse(&std::fs::read_to_string(&rules)?)?;
                                    let texts: Vec<String> = steps_of(&s, &p)?.rendered.into_iter().map(|x| x.text).collect();
                                    let v = pelicula_core::policy::check(&r, &texts);
                                    Ok(if v.is_empty() {
                                        pelicula_core::tr!("ghidul respectă politica ({} reguli, {} pași)", r.len(), texts.len())
                                    } else {
                                        v.join("\n")
                                    })
                                });
                            }
                            if ui.button(t("cosign_btn")).clicked() {
                                let p = path.clone();
                                self.run_job(ctx, move || {
                                    let key = pelicula_core::config::data_dir().join("cosemnare.cheie");
                                    if !key.exists() {
                                        pelicula_core::cosign::new_key(&key)?;
                                    }
                                    let name = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_else(|_| "semnatar".into());
                                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                                    Ok(pelicula_core::cosign::approve(&p, &pelicula_core::cosign::load_key(&key)?, &name, now)?.display().to_string())
                                });
                            }
                            if pelicula_core::cosign::path_for(&path).is_file() && ui.button(t("verify_cosign_btn")).clicked() {
                                let p = path.clone();
                                self.run_job(ctx, move || {
                                    let o = pelicula_core::cosign::check(&p, &[])?;
                                    let mut out: Vec<String> =
                                        o.valid.iter().map(|(n, k)| pelicula_core::tr!("aprobat de {} ({}…)", n, &k[..16.min(k.len())])).collect();
                                    if o.modified {
                                        out.push(pelicula_core::tr!("fișierul s-a schimbat după aprobări"));
                                    }
                                    Ok(out.join("\n"))
                                });
                            }
                            if let Some(old) = self.mark.clone().filter(|m| *m != path) {
                                if ui.button(t("heal_btn")).clicked() {
                                    let (s, p) = (self.s.clone(), path.clone());
                                    self.run_job(ctx, move || {
                                        use pelicula_core::heal::Pick;
                                        let (o, n) = (steps_of(&s, &old)?, steps_of(&s, &p)?);
                                        let from = pelicula_core::guide::diff(&o.steps, &n.steps)
                                            .iter()
                                            .find_map(|c| match c {
                                                pelicula_core::guide::Change::Removed(i, _) => Some(*i),
                                                _ => None,
                                            })
                                            .unwrap_or(0);
                                        let h = pelicula_core::heal::merge(&o.steps, &n.steps, from, None)?;
                                        let rendered: Vec<pelicula_core::guide::Rendered> = h
                                            .picks
                                            .iter()
                                            .map(|k| {
                                                let r = match k {
                                                    Pick::Old(i) => &o.rendered[*i],
                                                    Pick::New(j) => &n.rendered[*j],
                                                };
                                                pelicula_core::guide::Rendered { text: r.text.clone(), image: r.image.clone() }
                                            })
                                            .collect();
                                        let title = old.file_stem().and_then(|x| x.to_str()).unwrap_or("?").to_string();
                                        let dst = pelicula_core::post::derived(&old, "ghid-reparat", "html");
                                        pelicula_core::config::write_atomic(&dst, pelicula_core::guide::html(&title, &rendered).as_bytes())?;
                                        finish_job(&s, dst)
                                    });
                                }
                            }
                        }
                        if item.kind == ItemKind::Video && ui.button(t("mark_btn")).clicked() {
                            self.mark = Some(path.clone());
                        }
                        if let Some(base) = self.mark.clone().filter(|m| item.kind == ItemKind::Video && *m != path) {
                            if ui.button(t("diff_btn")).clicked() {
                                let (s, p, base) = (self.s.clone(), path.clone(), base.clone());
                                self.run_job(ctx, move || {
                                    use pelicula_core::guide::Change;
                                    let ff = ffmpeg::locate(&s)?;
                                    let load = |x: &std::path::Path| -> anyhow::Result<Vec<(pelicula_core::guide::Step, Option<String>)>> {
                                        let (c, k) = guide_events(x)?;
                                        pelicula_core::guide::step_labels(&ff, x, &c, &k, (0.0, 0.0), &[])
                                    };
                                    let d = pelicula_core::guide::diff(&load(&base)?, &load(&p)?);
                                    let mut out = Vec::new();
                                    for c in &d {
                                        match c {
                                            Change::Removed(i, t) => out.push(pelicula_core::tr!("- pasul {} din ghidul vechi a dispărut: {}", i + 1, t)),
                                            Change::Added(j, t) => out.push(pelicula_core::tr!("+ pasul {} din ghidul nou e în plus: {}", j + 1, t)),
                                            Change::Same(..) => {}
                                        }
                                    }
                                    Ok(if out.is_empty() { pelicula_core::tr!("ghidurile au aceiași pași") } else { out.join("\n") })
                                });
                            }
                            if ui.button(t("branch_btn")).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || {
                                    let ff = ffmpeg::locate(&s)?;
                                    let mut recs = Vec::new();
                                    for x in [&base, &p] {
                                        let (c, k) = guide_events(x)?;
                                        let r = pelicula_core::guide::render_steps(&ff, x, &c, &k, (0.0, 0.0), &[])?;
                                        recs.push(pelicula_core::branch::Recording {
                                            name: x.file_stem().and_then(|n| n.to_str()).unwrap_or("?").to_string(),
                                            steps: r.steps,
                                            rendered: r.rendered,
                                        });
                                    }
                                    let b = pelicula_core::branch::build(&pelicula_core::tr!("Ghid interactiv: {}", recs[0].name), &recs)?;
                                    let dst = post::derived(&base, "ghid-ramuri", "html");
                                    pelicula_core::config::write_atomic(&dst, b.html.as_bytes())?;
                                    finish_job(&s, dst)
                                });
                            }
                        }
                        if pelicula_core::anchor::reply_path(&path).is_file() && ui.button(t("verify_anchor_btn")).clicked() {
                            let p = path.clone();
                            self.run_job(ctx, move || {
                                let r = pelicula_core::anchor::check(&p, None)?;
                                Ok(pelicula_core::tr!(
                                    "amprenta se potrivește, ora din răspuns: {}; semnătura autorității NU s-a verificat (dați --ca)",
                                    r.time
                                ))
                            });
                        }
                        if pelicula_core::vault::path_for(&path).is_file() && !self.vault_pass.is_empty() && ui.button(t("restore_btn")).clicked() {
                            let (s, p, pw) = (self.s.clone(), path.clone(), self.vault_pass.clone());
                            self.run_job(ctx, move || {
                                let dst = post::derived(&p, "restaurat", "mp4");
                                pelicula_core::redactlive::restore(&ffmpeg::locate(&s)?, &p, &pelicula_core::vault::path_for(&p), &pw, &dst)?;
                                finish_job(&s, dst)
                            });
                        }
                        if ui.button(t("sign_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, pelicula_core::provenance::sign(&p, &[])?));
                        }
                        if item.kind == ItemKind::Video && ui.button(t("redact_btn")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, pelicula_core::redact::redact(&ffmpeg::locate(&s)?, &p, &[])?.dst));
                        }
                        if item.kind == ItemKind::Video && ui.button(t("compact")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || {
                                let r = pelicula_core::compact::compact(&ffmpeg::locate(&s)?, &p, &pelicula_core::compact::Options::default())?;
                                finish_job(&s, r.dst)
                            });
                        }
                        for ext in ["mp4", "webm"] {
                            if item.kind == ItemKind::Video && ui.button(ext.to_uppercase()).clicked() {
                                let (s, p) = (self.s.clone(), path.clone());
                                self.run_job(ctx, move || finish_job(&s, post::convert(&ffmpeg::locate(&s)?, &p, ext)?));
                            }
                        }
                        if ui.button(t("audio_fix")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, post::audio_fix(&ffmpeg::locate(&s)?, &p, true, true)?));
                        }
                        if item.kind == ItemKind::Video && ui.button(t("frame_video")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, post::frame(&ffmpeg::locate(&s)?, &p, 6, "1e293b")?));
                        }
                        if item.kind == ItemKind::Video && path.with_extension("vtt").is_file() && ui.button(t("burn_subs")).clicked() {
                            let (s, p) = (self.s.clone(), path.clone());
                            self.run_job(ctx, move || finish_job(&s, post::burn_subtitles(&ffmpeg::locate(&s)?, &p, &p.with_extension("vtt"))?));
                        }
                        if ui.button(t("transcribe")).clicked() {
                            let (s, p, l) = (self.s.clone(), path.clone(), lang.clone());
                            self.run_job(ctx, move || Ok(post::transcribe(&s, &ffmpeg::locate(&s)?, &p, &l)?.display().to_string()));
                        }
                    });
                }
                if item.kind == ItemKind::Video && !item.encrypted {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("blur_region"));
                        ui.add(egui::TextEdit::singleline(&mut self.blur_in).hint_text("100,50,400x120").desired_width(150.0));
                        if ui.button("OK").clicked() {
                            match parse_region(&self.blur_in) {
                                Some(r) => {
                                    let (s, p) = (self.s.clone(), path.clone());
                                    self.run_job(ctx, move || finish_job(&s, post::blur_region(&ffmpeg::locate(&s)?, &p, r)?));
                                }
                                None => self.fail("X,Y,LxH"),
                            }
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
                                anyhow::bail!("{}", tr!("{} există deja", dst.display()));
                            }
                            if enc {
                                crypto::decrypt_file(&p, &dst, &pass)?;
                            } else {
                                crypto::encrypt_file(&p, &dst, &pass)?;
                            }
                            std::fs::remove_file(&p)?;
                            pelicula_core::config::restrict(&dst);
                            Library::open_default().edit(&id2, |it| {
                                it.path = dst.clone();
                                it.encrypted = !enc;
                            })?;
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
                        ui.label(t("max_views"));
                        ui.add(egui::DragValue::new(&mut self.share_max_views).range(0..=100000));
                        ui.checkbox(&mut self.share_no_download, t("no_download"));
                        if ui.button(format!("🔗 {}", t("share"))).clicked() {
                            let opts = share::LinkOptions {
                                title: item.title.clone(),
                                expires_hours: self.share_hours,
                                password: std::mem::take(&mut self.share_pass),
                                max_views: self.share_max_views,
                                no_download: self.share_no_download,
                            };
                            self.share_item(ctx, &path, &opts);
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
        let t = |k: &'static str| i18n::t_ui(&lang, k);
        ui.horizontal(|ui| {
            if let Some(base) = self.server.as_ref().map(|s| s.base_url()) {
                ui.colored_label(egui::Color32::from_rgb(67, 160, 71), format!("⏺ {} {base}", t("server_running")));
                if let Some(fp) = self.server.as_ref().and_then(|s| s.fingerprint.clone()) {
                    ui.label(format!("{}: {}…", t("fingerprint"), &fp[..fp.len().min(29)])).on_hover_text(fp);
                }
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
        // Jurnalul se citește o dată la două secunde, nu la fiecare cadru și pentru fiecare link.
        if self.stats.0.elapsed() > Duration::from_secs(2) {
            self.stats = (Instant::now(), self.store.all_stats());
        }
        if links.is_empty() {
            ui.label(t("no_links"));
            return;
        }
        let base = self.server.as_ref().map(|s| s.base_url()).unwrap_or_else(|| format!("http://127.0.0.1:{}", self.s.share_port));
        let mut show_qr_for: Option<String> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for l in links.iter().rev() {
                let st = self.stats.1.get(&l.token).cloned().unwrap_or_default();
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
                        if ui.small_button(t("qr")).clicked() {
                            show_qr_for = Some(url.clone());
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
        if let Some(url) = show_qr_for {
            let ctx = ui.ctx().clone();
            self.show_qr(&ctx, &url);
        }
    }

    /// Verificarea manuală a versiunii: doar la apăsarea butonului se contactează `api.github.com`.
    fn update_check_ui(&mut self, ui: &mut egui::Ui) {
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t_ui(&lang, k);
        if let Some(Ok(result)) = self.update_rx.as_ref().map(Receiver::try_recv) {
            self.update_result = Some(result);
            self.update_rx = None;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.update_rx.is_none(), egui::Button::new(t("update_check"))).clicked() {
                let (tx, rx) = channel();
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = tx.send(update::check(pelicula_core::VERSION).map_err(|e| e.to_string()));
                    ctx.request_repaint();
                });
                self.update_rx = Some(rx);
                self.update_result = None;
            }
            ui.weak(update::HOST);
            ui.weak(t("update_note"));
        });
        if self.update_rx.is_some() {
            ui.label(t("update_checking"));
        }
        match &self.update_result {
            Some(Ok(update::Outcome::Latest)) => {
                ui.label(t("update_latest"));
            }
            Some(Ok(update::Outcome::Newer(version))) => {
                ui.label(t("update_newer"));
                ui.strong(version);
                ui.hyperlink(update::RELEASES_PAGE);
            }
            Some(Err(e)) => {
                let e = if i18n::is_rtl(&lang) { i18n::visual_rtl(e) } else { e.clone() };
                ui.colored_label(egui::Color32::from_rgb(229, 57, 53), e);
            }
            None => {}
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let lang = self.s.language.clone();
        let t = |k: &'static str| i18n::t_ui(&lang, k);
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
                ui.label(t("max_size"));
                ui.add(egui::DragValue::new(&mut self.s.max_size_mb).range(0..=1_000_000));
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
                ui.label(t("deny_windows"));
                // Textul brut se ține în memoria interfeței, ca virgula tastată să nu fie ștearsă la fiecare reafișare.
                let dw_id = egui::Id::new("deny_windows_text");
                let mut dw: String = ui.data_mut(|d| d.get_temp(dw_id)).unwrap_or_else(|| self.s.deny_windows.join(", "));
                if ui.add(egui::TextEdit::singleline(&mut dw).desired_width(420.0)).changed() {
                    ui.data_mut(|d| d.insert_temp(dw_id, dw.clone()));
                    self.s.deny_windows = dw.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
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
            ui.checkbox(&mut self.s.share_tls, t("https"));
            ui.checkbox(&mut self.s.share_log_ips, t("log_ips"));
            ui.checkbox(&mut self.s.global_hotkeys, t("hotkeys_global"));
            ui.checkbox(&mut self.s.pip.circle, t("pip_circle"));
            ui.checkbox(&mut self.s.screenshot_jpeg, "JPEG");
            ui.separator();
            self.update_check_ui(ui);
        });
        if self.s != before {
            self.settings_dirty = Some(Instant::now());
        }
    }
}

/// „X,Y,LxH” → dreptunghi.
fn parse_region(s: &str) -> Option<Rect> {
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != 3 {
        return None;
    }
    let (w, h) = parts[2].split_once(['x', 'X'])?;
    let r = Rect { x: parts[0].trim().parse().ok()?, y: parts[1].trim().parse().ok()?, w: w.trim().parse().ok()?, h: h.trim().parse().ok()? };
    (r.w >= 4 && r.h >= 4).then_some(r)
}

/// Cheia de traducere a unui efect („fx_<cheie>”), ca text static.
fn fx_key(key: &str) -> &'static str {
    i18n::keys().iter().copied().find(|k| k.strip_prefix("fx_") == Some(key)).unwrap_or("effects")
}

fn guide_events(src: &std::path::Path) -> anyhow::Result<(Vec<pelicula_core::guide::Click>, Vec<pelicula_core::guide::Key>)> {
    let events = pelicula_input::load(&src.with_extension("evenimente.json"))?;
    let (mut clicks, mut keys) = (Vec::new(), Vec::new());
    for e in &events {
        let t = e.t_ms as f64 / 1000.0;
        match &e.kind {
            pelicula_input::InputKind::Click { x, y, button } => {
                clicks.push(pelicula_core::guide::Click { t, x: f64::from(*x), y: f64::from(*y), button: *button })
            }
            pelicula_input::InputKind::Key { label } => keys.push(pelicula_core::guide::Key { t, label: label.clone() }),
            pelicula_input::InputKind::Move { .. } => {}
        }
    }
    Ok((clicks, keys))
}

fn finish_job(s: &Settings, path: PathBuf) -> anyhow::Result<String> {
    let dur = ffmpeg::locate(s).ok().and_then(|f| ffmpeg::probe_duration(&f, &path));
    Library::open_default().add(&path, dur)?;
    Ok(path.display().to_string())
}

/// Firul care supraveghează înregistrarea: aplică comenzile (din interfață
/// sau din `pelicula stop|toggle|cancel`) și finalizează fișierul chiar dacă
/// fereastra este minimizată.
fn spawn_watcher(shared: Arc<Mutex<Shared>>, ctx: egui::Context, hot_ids: [u32; 3]) {
    let mut ticks = 0u32;
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(150));
        ticks = ticks.wrapping_add(1);
        let Ok(mut g) = shared.lock() else { return };
        // Scurtăturile globale: Ctrl+Alt+F8 captură, F9 pornește/oprește, F10 pauză.
        while let Ok(ev) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
            if std::env::var_os("PELICULA_DEBUG").is_some() {
                eprintln!("hotkey {:?} ids {:?}", ev, hot_ids);
            }
            if ev.state != global_hotkey::HotKeyState::Pressed || ev.id == 0 {
                continue;
            }
            let live = g.rec.is_some();
            if ev.id == hot_ids[1] {
                if live {
                    let _ = control::send(control::Command::Stop);
                } else {
                    g.hot_start = true;
                }
            } else if ev.id == hot_ids[2] && live {
                let _ = control::send(control::Command::Toggle);
            } else if ev.id == hot_ids[0] && !live {
                g.hot_shot = true;
            }
            ctx.request_repaint();
        }
        let Some(rec) = g.rec.as_mut() else { continue };
        let mut finish = rec.poll() == State::Finished;
        if ticks.is_multiple_of(30) && rec.low_disk() {
            // Disc aproape plin: se oprește acum, cât mai este loc pentru finalizare.
            finish = true;
            g.low_disk = true;
        }
        let Some(rec) = g.rec.as_mut() else { continue };
        let mut cancel = false;
        let mut err = None;
        let paused_now = rec.state() == State::Paused;
        let action = match g.window_guard.as_mut() {
            Some((w, guard, deny)) if cfg!(all(unix, not(target_os = "macos"))) || ticks.is_multiple_of(7) => {
                let blocked = w.active().is_some_and(|i| pelicula_input::window::matches(deny, &i));
                guard.decide(blocked, paused_now)
            }
            _ => None,
        };
        let Some(rec) = g.rec.as_mut() else { continue };
        match action {
            Some(pelicula_input::window::Action::Pause) => err = rec.pause().err(),
            Some(pelicula_input::window::Action::Resume) => err = rec.resume().err(),
            None => {}
        }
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
            eprintln!("{}", tr!("PELICULA: {}", e));
        }
        if finish || cancel {
            let rec = g.rec.take().expect("verificat");
            g.capture_info = Some((rec.capture_origin(), rec.pauses()));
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
        pelicula_core::msg::set_language(&self.s.language);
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
        let t = |k: &'static str| i18n::t_ui(&lang, k);
        let recording_now = self.shared.lock().map(|g| g.rec.is_some()).unwrap_or(false);
        egui::TopBottomPanel::top("tabs").frame(egui::Frame::new().fill(theme::PANEL)).show(ctx, |ui| {
            theme::header(ui, recording_now);
            ui.add_space(6.0);
            let items: Vec<(Tab, String)> = [
                (Tab::Record, "tab_record"),
                (Tab::Capture, "tab_capture"),
                (Tab::Library, "tab_library"),
                (Tab::Share, "tab_share"),
                (Tab::Settings, "tab_settings"),
                (Tab::About, "tab_about"),
            ]
            .into_iter()
            .map(|(tab, key)| (tab, t(key).to_string()))
            .collect();
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                theme::tabs(ui, &mut self.tab, &items);
            });
            ui.add_space(8.0);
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
        if let Some((url, tex)) = self.qr.clone() {
            let mut open = true;
            egui::Window::new(t("qr")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.image((tex.id(), egui::vec2(260.0, 260.0)));
                ui.monospace(&url);
                if ui.button(t("copy_link")).clicked() {
                    copy_text(&url);
                }
            });
            if !open {
                self.qr = None;
            }
        }
        // Editorul vizual de tăiere, deschis din bibliotecă.
        if let Some(ed) = self.trim_editor.as_mut() {
            match ed.ui(ctx, &lang, self.job.is_some()) {
                trim::Action::None => {}
                trim::Action::Close => self.trim_editor = None,
                trim::Action::Montage { src, keep } => {
                    self.trim_editor = None;
                    let s = self.s.clone();
                    self.run_job(ctx, move || finish_job(&s, post::cut(&ffmpeg::locate(&s)?, &src, &keep)?));
                }
                trim::Action::Cut { src, start, end, fast } => {
                    self.trim_editor = None;
                    let s = self.s.clone();
                    self.run_job(ctx, move || finish_job(&s, post::trim(&ffmpeg::locate(&s)?, &src, start, end, fast)?));
                }
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Record => egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.record_ui(ui, ctx)).inner,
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
        if self.settings_dirty.take().is_some() {
            let _ = self.s.save();
        }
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
