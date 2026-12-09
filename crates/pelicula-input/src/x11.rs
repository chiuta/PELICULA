// SPDX-License-Identifier: Apache-2.0
//! Jurnalizator X11: evenimente brute XInput2 (RawKeyPress / RawButtonPress) selectate pe fereastra rădăcină.
//! Nu acaparează nimic (niciun „grab”) și nu modifică în niciun fel intrările celorlalte programe.
//! Sub Wayland vede doar ce trece prin XWayland.

use crate::keys::{self, KeyClass, ModKind, Mods};
use crate::{InputEvent, LogOptions};
use anyhow::{anyhow, bail, Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xinput::{self, ConnectionExt as _, XIEventMask};
use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask, Mapping, Window};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

/// XIAllMasterDevices din protocolul XInput2.
const ALL_MASTER_DEVICES: u16 = 1;
/// Bitul XIKeyRepeat din câmpul `flags` al evenimentelor de tastă.
const KEY_REPEAT: u32 = 1 << 16;

/// Jurnalizatorul de intrări. Notează numai între [`EventLogger::start`] și [`EventLogger::stop`].
#[derive(Debug)]
pub struct EventLogger {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Vec<InputEvent>>>,
}

/// Tabela de taste a serverului (keycode → simboluri).
struct Keymap {
    min_keycode: u8,
    per: usize,
    syms: Vec<u32>,
}

impl Keymap {
    fn load(conn: &RustConnection) -> Result<Keymap> {
        let setup = conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let r = conn.get_keyboard_mapping(min, max - min + 1)?.reply().context(tr!("Nu am putut citi tabela de taste X11"))?;
        Ok(Keymap { min_keycode: min, per: usize::from(r.keysyms_per_keycode), syms: r.keysyms })
    }

    fn row(&self, keycode: u32) -> &[u32] {
        let Some(i) = (keycode as usize).checked_sub(usize::from(self.min_keycode)) else { return &[] };
        self.syms.get(i * self.per..(i + 1) * self.per).unwrap_or(&[])
    }
}

struct State {
    conn: RustConnection,
    root: Window,
    keymap: Keymap,
    opts: LogOptions,
    t0: Instant,
    /// Tastele modificatoare ținute apăsate (keycode, fel), văzute de la pornire încoace.
    held: HashSet<(u32, ModKind)>,
    /// Modificatorii care erau deja apăsați la pornire (până la prima lor eliberare).
    initial: Mods,
    events: Vec<InputEvent>,
    last_move: Instant,
    last_pos: (i32, i32),
}

impl State {
    fn mods(&self) -> Mods {
        let has = |k: ModKind| self.held.iter().any(|&(_, m)| m == k);
        Mods {
            ctrl: self.initial.ctrl || has(ModKind::Ctrl),
            alt: self.initial.alt || has(ModKind::Alt),
            shift: self.initial.shift || has(ModKind::Shift),
            super_: self.initial.super_ || has(ModKind::Super),
        }
    }

    fn now_ms(&self) -> u64 {
        self.t0.elapsed().as_millis() as u64
    }

    fn on_key_press(&mut self, keycode: u32) {
        let row = self.keymap.row(keycode);
        let base = row.first().copied().unwrap_or(0);
        if let Some(kind) = keys::modifier_of(base) {
            self.held.insert((keycode, kind));
            return;
        }
        let class = keys::classify_keycode(row);
        let mods = self.mods();
        // Filtrul de confidențialitate: ce nu trece nu este păstrat nicăieri.
        if !keys::should_record(class, mods, self.opts.all_keys) {
            return;
        }
        // O tastă devenită „tipăribilă” doar din cauza altei coloane primește tot eticheta coloanei de bază.
        debug_assert!(class != KeyClass::Modifier);
        let shifted = row.get(1).copied().unwrap_or(0);
        if let Some(label) = keys::key_label(base, shifted, mods) {
            let t_ms = self.now_ms();
            self.events.push(InputEvent::key(t_ms, label));
        }
    }

    fn on_key_release(&mut self, keycode: u32) {
        let base = self.keymap.row(keycode).first().copied().unwrap_or(0);
        if let Some(kind) = keys::modifier_of(base) {
            self.held.remove(&(keycode, kind));
            match kind {
                ModKind::Ctrl => self.initial.ctrl = false,
                ModKind::Alt => self.initial.alt = false,
                ModKind::Shift => self.initial.shift = false,
                ModKind::Super => self.initial.super_ = false,
            }
        }
    }

    fn on_button_press(&mut self, button: u32) {
        // 4–7 sunt rotița (derulare), nu clicuri.
        if (4..=7).contains(&button) {
            return;
        }
        let t_ms = self.now_ms();
        let Ok(Ok(p)) = self.conn.query_pointer(self.root).map(|c| c.reply()) else { return };
        self.events.push(InputEvent::click(t_ms, i32::from(p.root_x), i32::from(p.root_y), button.min(255) as u8));
    }

    /// Notează poziția indicatorului la cel mult 50 ms, doar dacă s-a mișcat.
    fn sample_move(&mut self) {
        if !self.opts.track_moves || self.last_move.elapsed() < Duration::from_millis(50) {
            return;
        }
        self.last_move = Instant::now();
        let t_ms = self.now_ms();
        if let Ok(Ok(p)) = self.conn.query_pointer(self.root).map(|c| c.reply()) {
            let pos = (i32::from(p.root_x), i32::from(p.root_y));
            if pos != self.last_pos {
                self.last_pos = pos;
                self.events.push(InputEvent::mv(t_ms, pos.0, pos.1));
            }
        }
    }

    fn handle(&mut self, ev: Event) {
        match ev {
            Event::XinputRawKeyPress(e) => {
                // repetarea automată a unei taste ținute apăsate nu este o apăsare nouă
                if u32::from(e.flags) & KEY_REPEAT == 0 {
                    self.on_key_press(e.detail);
                }
            }
            Event::XinputRawKeyRelease(e) => self.on_key_release(e.detail),
            Event::XinputRawButtonPress(e) => self.on_button_press(e.detail),
            Event::MappingNotify(e) if e.request != Mapping::POINTER => {
                if let Ok(k) = Keymap::load(&self.conn) {
                    self.keymap = k;
                }
            }
            _ => {}
        }
    }
}

impl EventLogger {
    /// Pornește jurnalizarea pe afișajul X11 dat (de exemplu `":0"`). Timpii evenimentelor sunt relativi la acest moment.
    pub fn start(display: &str, opts: LogOptions) -> Result<EventLogger> {
        let (conn, screen) = RustConnection::connect(Some(display)).with_context(|| tr!("Nu m-am putut conecta la afișajul X11 „{}”", display).to_string())?;
        let root = conn.setup().roots.get(screen).ok_or_else(|| anyhow!("{}", tr!("Afișajul X11 „{}” nu are ecranul {}", display, screen)))?.root;

        // XInput 2.1: evenimentele brute ajung la noi și cât timp alt program ține un „grab” (meniuri deschise etc.).
        let ver = conn
            .xinput_xi_query_version(2, 1)
            .map_err(anyhow::Error::from)
            .and_then(|c| c.reply().map_err(anyhow::Error::from))
            .context(tr!("Serverul X11 nu are extensia XInput2, necesară pentru evidențierea clicurilor și a tastelor"))?;
        if ver.major_version < 2 {
            bail!("{}", tr!("Serverul X11 are XInput {}.{}, dar este nevoie de cel puțin 2.0", ver.major_version, ver.minor_version));
        }
        let keymap = Keymap::load(&conn)?;
        let mask = xinput::EventMask {
            deviceid: ALL_MASTER_DEVICES,
            mask: vec![XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE | XIEventMask::RAW_BUTTON_PRESS],
        };
        conn.xinput_xi_select_events(root, &[mask])?.check().context(tr!("Nu am putut cere evenimentele brute XInput2"))?;
        // Modificatorii deja apăsați (de pildă Ctrl ținut de la scurtătura care a pornit înregistrarea).
        let m = conn.query_pointer(root)?.reply().context(tr!("Nu am putut citi starea indicatorului"))?.mask;
        let initial = Mods {
            ctrl: m.contains(KeyButMask::CONTROL),
            alt: m.contains(KeyButMask::MOD1),
            shift: m.contains(KeyButMask::SHIFT),
            super_: m.contains(KeyButMask::MOD4),
        };

        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let mut st = State {
            conn,
            root,
            keymap,
            opts,
            t0: Instant::now(),
            held: HashSet::new(),
            initial,
            events: Vec::new(),
            last_move: Instant::now(),
            last_pos: (i32::MIN, i32::MIN),
        };
        let thread = std::thread::Builder::new()
            .name("pelicula-input".into())
            .spawn(move || {
                // Oprirea este verificată înaintea fiecărui eveniment: după `stop` nu se mai notează nimic,
                // iar conexiunea se închide la ieșirea din fir.
                while !stop_thread.load(Ordering::SeqCst) {
                    st.sample_move();
                    match st.conn.poll_for_event() {
                        Ok(Some(ev)) => st.handle(ev),
                        Ok(None) => std::thread::sleep(Duration::from_millis(3)),
                        Err(_) => break,
                    }
                }
                st.events
            })
            .context(tr!("Nu am putut porni firul de jurnalizare"))?;
        Ok(EventLogger { stop, thread: Some(thread) })
    }

    /// Oprește jurnalizarea și întoarce evenimentele notate, în ordine cronologică.
    pub fn stop(mut self) -> Vec<InputEvent> {
        self.stop.store(true, Ordering::SeqCst);
        self.thread.take().and_then(|t| t.join().ok()).unwrap_or_default()
    }
}

impl Drop for EventLogger {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
