// SPDX-License-Identifier: Apache-2.0
//! Teste pe un server X11 real (de regulă Xvfb). Sunt ignorate implicit; rulare:
//!
//! ```text
//! Xvfb :81 -screen 0 1280x720x24 -noreset &
//! PELICULA_TEST_DISPLAY=:81 cargo test -p pelicula-native --release -- --ignored
//! ```
//!
//! Cu `PELICULA_TEST_OUT=/un/dosar` fișierele rămân pe disc pentru verificare externă.
#![cfg(all(unix, not(target_os = "macos")))]

use pelicula_native::{grab, record, save_png, screen_size, Grabber};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, CreateWindowAux, WindowClass};
use x11rb::rust_connection::RustConnection;

fn display() -> String {
    std::env::var("PELICULA_TEST_DISPLAY").expect("setați PELICULA_TEST_DISPLAY (de exemplu :81)")
}

fn out_dir() -> (Option<tempfile::TempDir>, PathBuf) {
    match std::env::var_os("PELICULA_TEST_OUT") {
        Some(d) => {
            std::fs::create_dir_all(&d).unwrap();
            (None, PathBuf::from(d))
        }
        None => {
            let t = tempfile::tempdir().unwrap();
            let p = t.path().to_path_buf();
            (Some(t), p)
        }
    }
}

/// Conexiune ținută deschisă pe durata testului. Xvfb pornit fără `-noreset` se reinițializează când pleacă
/// ultimul client și refuză pentru o clipă conexiunile noi; de aceea reîncercăm și păstrăm un client viu.
fn keepalive() -> RustConnection {
    let d = display();
    for _ in 0..50 {
        if let Ok((conn, _)) = x11rb::connect(Some(&d)) {
            return conn;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("nu s-a putut deschide conexiunea X11 către {d}");
}

/// Deschide o fereastră fără decorații, plină cu o culoare, ca să existe pe ecran pixeli cunoscuți.
fn colored_window(x: i16, y: i16, w: u16, h: u16, rgb: u32) -> (RustConnection, u32) {
    let conn = keepalive();
    let screen = &conn.setup().roots[0];
    let win = conn.generate_id().unwrap();
    let aux = CreateWindowAux::new().background_pixel(rgb).override_redirect(1);
    conn.create_window(x11rb::COPY_DEPTH_FROM_PARENT, win, screen.root, x, y, w, h, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
    conn.map_window(win).unwrap();
    conn.clear_area(false, win, 0, 0, 0, 0).unwrap();
    conn.get_input_focus().unwrap().reply().unwrap(); // sincronizare cu serverul
    std::thread::sleep(Duration::from_millis(100));
    (conn, win)
}

fn px(f: &pelicula_native::Frame, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * f.width + x) * 4) as usize;
    f.rgba[i..i + 4].try_into().unwrap()
}

#[test]
#[ignore = "are nevoie de un server X11 (PELICULA_TEST_DISPLAY)"]
fn captura_completa_si_pe_regiune() {
    let _alive = keepalive();
    let d = display();
    let (_keep, dir) = out_dir();
    let (sw, sh) = screen_size(&d).unwrap();
    assert!(sw >= 640 && sh >= 480, "ecran de test prea mic: {sw}x{sh}");
    let (_conn, _win) = colored_window(300, 200, 200, 100, 0x00FF_8040);

    let full = grab(&d, None).unwrap();
    assert_eq!((full.width, full.height), (sw, sh));
    assert_eq!(full.rgba.len(), (sw * sh * 4) as usize);
    // culoarea ferestrei dovedește ordinea corectă a canalelor: R=FF, G=80, B=40
    assert_eq!(px(&full, 400, 250), [0xFF, 0x80, 0x40, 0xFF]);
    assert_eq!(px(&full, 300, 200), [0xFF, 0x80, 0x40, 0xFF]);
    assert_eq!(px(&full, 499, 299), [0xFF, 0x80, 0x40, 0xFF]);
    assert_ne!(px(&full, 299, 200), [0xFF, 0x80, 0x40, 0xFF]);
    assert_ne!(px(&full, 500, 250), [0xFF, 0x80, 0x40, 0xFF]);

    // regiune cu lățime impară, care taie colțul ferestrei
    let part = grab(&d, Some((290, 190, 321, 123))).unwrap();
    assert_eq!((part.width, part.height), (321, 123));
    assert_eq!(px(&part, 10, 10), [0xFF, 0x80, 0x40, 0xFF]);
    assert_ne!(px(&part, 9, 10), [0xFF, 0x80, 0x40, 0xFF]);
    for y in 0..123 {
        for x in 0..321 {
            assert_eq!(px(&part, x, y), px(&full, 290 + x, 190 + y), "regiunea diferă de captura completă la ({x},{y})");
        }
    }

    // regiune care iese din ecran: este decupată
    let edge = grab(&d, Some((sw as i32 - 50, -20, 400, 100))).unwrap();
    assert_eq!((edge.width, edge.height), (50, 80));
    assert!(grab(&d, Some((sw as i32, 0, 10, 10))).is_err());

    // captor reutilizabil, cu și fără cursor
    let mut g = Grabber::open(&d).unwrap();
    assert_eq!(g.size().unwrap(), (sw, sh));
    let a = g.grab(Some((300, 200, 64, 64))).unwrap();
    g.set_draw_cursor(true);
    let b = g.grab(Some((300, 200, 64, 64))).unwrap();
    assert_eq!((a.width, a.height, b.width, b.height), (64, 64, 64, 64));
    println!("XFixes disponibil: {}", g.cursor_available());

    let png = dir.join("captura.png");
    save_png(&full, &png).unwrap();
    let back = image::open(&png).unwrap().to_rgba8();
    assert_eq!((back.width(), back.height()), (sw, sh));
    assert_eq!(back.into_raw(), full.rgba);
}

#[test]
#[ignore = "are nevoie de un server X11 (PELICULA_TEST_DISPLAY)"]
fn inregistrare_de_doua_secunde() {
    let _alive = keepalive();
    let d = display();
    let (_keep, dir) = out_dir();
    let (_conn, _win) = colored_window(40, 40, 160, 120, 0x0020_C0FF);
    let out = dir.join("doua_secunde.avi");
    let t = Instant::now();
    let stats = record(&d, None, 10, Arc::new(AtomicBool::new(false)), Some(2), &out, 80).unwrap();
    let wall = t.elapsed().as_secs_f64();
    println!("statistici: {stats:?}; timp real {wall:.3} s; fișier {} octeți", std::fs::metadata(&out).unwrap().len());
    assert_eq!(stats.frames, 20);
    assert!((stats.duration_secs - 2.0).abs() < 1e-9);
    assert!(!stats.limit_reached);
    assert!((1.85..3.0).contains(&wall), "durata reală {wall}");
    // fișierul este deja încheiat: repararea găsește aceleași cadre și nu-l schimbă
    let before = std::fs::read(&out).unwrap();
    assert_eq!(pelicula_native::repair(&out).unwrap(), 20);
    assert_eq!(std::fs::read(&out).unwrap(), before);
}

#[test]
#[ignore = "are nevoie de un server X11 (PELICULA_TEST_DISPLAY)"]
fn oprire_prin_fanion_pe_o_regiune() {
    let _alive = keepalive();
    let d = display();
    let (_keep, dir) = out_dir();
    let out = dir.join("oprit.avi");
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    let h = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1000));
        s2.store(true, Ordering::Relaxed);
    });
    let stats = record(&d, Some((100, 100, 321, 241)), 15, stop, None, &out, 70).unwrap();
    h.join().unwrap();
    println!("statistici: {stats:?}");
    assert!((13..=17).contains(&stats.frames), "cadre: {}", stats.frames);
}
