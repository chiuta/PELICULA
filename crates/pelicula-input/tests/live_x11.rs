// SPDX-License-Identifier: Apache-2.0
//! Test pe un server X11 adevărat (de obicei Xvfb): injectează clicuri și taste cu extensia XTEST și verifică ce a notat jurnalizatorul.
//! Rulează numai dacă `PELICULA_TEST_DISPLAY` este setat (de exemplu `:83`); altfel este sărit cu un mesaj.
//! ATENȚIE: testul chiar apasă taste pe acel afișaj — folosiți un afișaj virtual, nu sesiunea de lucru.
#![cfg(all(unix, not(target_os = "macos")))]

use pelicula_input::{EventLogger, InputEvent, InputKind, LogOptions};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Testele injectează evenimente pe același afișaj: nu pot rula în paralel.
static DISPLAY_LOCK: Mutex<()> = Mutex::new(());
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

const KEY_PRESS: u8 = 2;
const KEY_RELEASE: u8 = 3;
const BUTTON_PRESS: u8 = 4;
const BUTTON_RELEASE: u8 = 5;
const MOTION: u8 = 6;

const XK_S: u32 = 0x73;
const XK_1: u32 = 0x31;
const XK_RETURN: u32 = 0xff0d;
const XK_ESCAPE: u32 = 0xff1b;
const XK_F5: u32 = 0xffc2;
const XK_SHIFT_L: u32 = 0xffe1;
const XK_CONTROL_L: u32 = 0xffe3;
const XK_ALT_L: u32 = 0xffe9;
const XK_LEFT: u32 = 0xff51;

struct Injector {
    conn: RustConnection,
    root: u32,
    min_keycode: u8,
    per: usize,
    syms: Vec<u32>,
}

impl Injector {
    fn new(display: &str) -> Injector {
        let (conn, screen) = RustConnection::connect(Some(display)).expect("conectare la afișajul de test");
        let root = conn.setup().roots[screen].root;
        let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
        let m = conn.get_keyboard_mapping(min, max - min + 1).unwrap().reply().unwrap();
        conn.xtest_get_version(2, 2).unwrap().reply().expect("extensia XTEST lipsește");
        Injector { conn, root, min_keycode: min, per: usize::from(m.keysyms_per_keycode), syms: m.keysyms }
    }

    fn keycode(&self, keysym: u32) -> u8 {
        let i = self.syms.chunks(self.per).position(|row| row[0] == keysym).unwrap_or_else(|| panic!("niciun keycode pentru keysym {keysym:#x}"));
        self.min_keycode + i as u8
    }

    fn fake(&self, type_: u8, detail: u8, x: i16, y: i16) {
        self.conn.xtest_fake_input(type_, detail, 0, self.root, x, y, 0).unwrap().check().unwrap();
    }

    /// Așteaptă ca serverul să fi procesat tot și ca jurnalizatorul să fi apucat să citească.
    fn settle(&self) {
        self.conn.get_input_focus().unwrap().reply().unwrap();
        std::thread::sleep(Duration::from_millis(120));
    }

    fn click(&self, x: i16, y: i16, button: u8) {
        self.fake(MOTION, 0, x, y);
        self.fake(BUTTON_PRESS, button, 0, 0);
        self.fake(BUTTON_RELEASE, button, 0, 0);
        self.settle();
    }

    /// Apasă tastele în ordine și le eliberează în ordine inversă (ultima este tasta propriu-zisă, restul modificatori).
    fn chord(&self, keysyms: &[u32]) {
        let codes: Vec<u8> = keysyms.iter().map(|&k| self.keycode(k)).collect();
        for &c in &codes {
            self.fake(KEY_PRESS, c, 0, 0);
        }
        for &c in codes.iter().rev() {
            self.fake(KEY_RELEASE, c, 0, 0);
        }
        self.settle();
    }
}

fn labels(ev: &[InputEvent]) -> Vec<String> {
    ev.iter()
        .map(|e| match &e.kind {
            InputKind::Click { x, y, button } => format!("click {x},{y} b{button}"),
            InputKind::Key { label } => format!("key {label}"),
            InputKind::Move { x, y } => format!("move {x},{y}"),
        })
        .collect()
}

#[test]
fn jurnalizatorul_vede_xtest_si_respecta_filtrul() {
    let Some(display) = std::env::var("PELICULA_TEST_DISPLAY").ok().filter(|d| !d.is_empty()) else {
        eprintln!("SĂRIT: PELICULA_TEST_DISPLAY nu este setat");
        return;
    };
    let _lock = DISPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let inj = Injector::new(&display);

    // 1. Nimic înainte de `start`.
    inj.chord(&[XK_RETURN]);
    inj.click(10, 10, 1);

    // 2. Opțiunile implicite: textul simplu nu se notează.
    let t0 = Instant::now();
    let logger = EventLogger::start(&display, LogOptions::default()).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    inj.click(300, 200, 1);
    inj.chord(&[XK_S]); // text: ascuns
    inj.chord(&[XK_SHIFT_L, XK_S]); // text cu Shift: ascuns
    inj.chord(&[XK_1]); // cifră: ascunsă
    inj.chord(&[XK_RETURN]);
    inj.click(640, 360, 3);
    inj.chord(&[XK_F5]);
    inj.chord(&[XK_CONTROL_L, XK_S]);
    inj.chord(&[XK_CONTROL_L, XK_SHIFT_L, XK_S]);
    inj.chord(&[XK_ALT_L, XK_LEFT]);
    inj.click(700, 400, 4); // rotița: nu e clic
    inj.chord(&[XK_S]); // după eliberarea lui Ctrl: iar ascuns
    inj.chord(&[XK_ESCAPE]);
    inj.click(1279, 719, 2);
    let events = logger.stop();
    let elapsed = t0.elapsed().as_millis() as u64;

    // 3. Nimic după `stop` (evenimentele acestea nu au unde să mai ajungă; verificăm și că nu strică nimic).
    inj.chord(&[XK_RETURN]);

    assert_eq!(
        labels(&events),
        ["click 300,200 b1", "key Enter", "click 640,360 b3", "key F5", "key Ctrl+S", "key Ctrl+Shift+S", "key Alt+←", "key Esc", "click 1279,719 b2"],
        "evenimente notate: {events:#?}"
    );
    assert!(events.windows(2).all(|w| w[0].t_ms <= w[1].t_ms), "timpii nu sunt crescători");
    assert!(events[0].t_ms >= 150 && events.last().unwrap().t_ms <= elapsed, "timpi neplauzibili: {events:#?} (scurs: {elapsed} ms)");

    // 4. Cu `all_keys` cerut explicit se notează și textul.
    let logger = EventLogger::start(&display, LogOptions { all_keys: true, ..LogOptions::default() }).unwrap();
    inj.chord(&[XK_S]);
    inj.chord(&[XK_SHIFT_L, XK_S]);
    inj.chord(&[XK_SHIFT_L, XK_1]);
    inj.chord(&[XK_RETURN]);
    let events = logger.stop();
    assert_eq!(labels(&events), ["key s", "key S", "key !", "key Enter"]);

    // 5. Un afișaj inexistent dă eroare, nu panică.
    assert!(EventLogger::start(":7919", LogOptions::default()).is_err());
}

#[test]
fn miscarea_indicatorului_se_noteaza_doar_la_cerere() {
    let Some(display) = std::env::var("PELICULA_TEST_DISPLAY").ok().filter(|d| !d.is_empty()) else {
        eprintln!("SĂRIT: PELICULA_TEST_DISPLAY nu este setat");
        return;
    };
    let _lock = DISPLAY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let inj = Injector::new(&display);
    // fără cerere: nicio mișcare notată
    let logger = EventLogger::start(&display, LogOptions::default()).unwrap();
    inj.fake(MOTION, 0, 100, 100);
    inj.settle();
    assert!(logger.stop().is_empty());
    // cu cerere: pozițiile apar, în ordine, fără dubluri
    let logger = EventLogger::start(&display, LogOptions { track_moves: true, ..LogOptions::default() }).unwrap();
    for (x, y) in [(200, 150), (400, 300), (400, 300), (800, 500)] {
        inj.fake(MOTION, 0, x, y);
        inj.settle();
    }
    let ev = logger.stop();
    let moves: Vec<String> = labels(&ev);
    assert_eq!(moves, ["move 200,150", "move 400,300", "move 800,500"], "{ev:#?}");
}
