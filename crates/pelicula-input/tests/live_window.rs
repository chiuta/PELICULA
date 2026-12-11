// SPDX-License-Identifier: Apache-2.0
//! Test pe un server X11 adevărat: creează o fereastră cu titlu și clasă, îi dă focusul și verifică ce vede paza.
//! Rulează numai dacă `PELICULA_TEST_DISPLAY` este setat (de exemplu `:84`).
#![cfg(all(unix, not(target_os = "macos")))]

use pelicula_input::window::{matches, WindowWatcher};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, CreateWindowAux, InputFocus, PropMode, WindowClass};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::COPY_DEPTH_FROM_PARENT;

#[test]
fn watcher_sees_the_focused_window_title_and_class() {
    let Ok(display) = std::env::var("PELICULA_TEST_DISPLAY") else {
        eprintln!("PELICULA_TEST_DISPLAY lipsește: test sărit");
        return;
    };
    let (conn, screen) = RustConnection::connect(Some(&display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let win = conn.generate_id().unwrap();
    conn.create_window(COPY_DEPTH_FROM_PARENT, win, root, 0, 0, 200, 100, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new()).unwrap();
    let utf8 = conn.intern_atom(false, b"UTF8_STRING").unwrap().reply().unwrap().atom;
    let net_name = conn.intern_atom(false, b"_NET_WM_NAME").unwrap().reply().unwrap().atom;
    conn.change_property8(PropMode::REPLACE, win, net_name, utf8, "Baza de parole — KeePassXC".as_bytes()).unwrap();
    conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"keepassxc\0KeePassXC\0").unwrap();
    conn.map_window(win).unwrap();
    conn.set_input_focus(InputFocus::PARENT, win, 0u32).unwrap();
    conn.flush().unwrap();
    conn.get_input_focus().unwrap().reply().unwrap();

    let watcher = WindowWatcher::connect(&display).unwrap();
    let info = watcher.active().expect("fereastra cu focus");
    assert_eq!(info.title, "Baza de parole — KeePassXC");
    assert!(info.class.contains("KeePassXC"), "{info:?}");
    assert!(matches(&["keepass".to_string()], &info));
    assert!(!matches(&["firefox".to_string()], &info));
}
