// SPDX-License-Identifier: Apache-2.0
//! Ajutor pentru probe: deschide o fereastră cu titlul dat, îi dă focusul și o ține deschisă un număr de secunde.
//! Folosire: `focus_window :84 "Baza KeePass" 4`
#[cfg(all(unix, not(target_os = "macos")))]
fn main() {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, CreateWindowAux, InputFocus, PropMode, WindowClass};
    use x11rb::wrapper::ConnectionExt as _;
    let a: Vec<String> = std::env::args().collect();
    let (conn, screen) = x11rb::connect(Some(&a[1])).unwrap();
    let root = conn.setup().roots[screen].root;
    let win = conn.generate_id().unwrap();
    conn.create_window(x11rb::COPY_DEPTH_FROM_PARENT, win, root, 0, 0, 200, 100, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new()).unwrap();
    conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, a[2].as_bytes()).unwrap();
    conn.map_window(win).unwrap();
    conn.set_input_focus(InputFocus::PARENT, win, 0u32).unwrap();
    conn.flush().unwrap();
    std::thread::sleep(std::time::Duration::from_secs(a[3].parse().unwrap()));
}
#[cfg(not(all(unix, not(target_os = "macos"))))]
fn main() {}
