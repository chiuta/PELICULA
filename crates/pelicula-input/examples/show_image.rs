// SPDX-License-Identifier: Apache-2.0
//! Unealtă de probă: arată o imagine brută BGRA (lățime, înălțime) într-o fereastră X11 care o redesenează la fiecare
//! expunere, ca un clic să nu o șteargă. Folosită doar de testele cu Xvfb.
//! `cargo run --example show_image -- :85 800 600 imagine.bgra`
#[cfg(all(unix, not(target_os = "macos")))]
fn main() {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::*;
    use x11rb::protocol::Event;
    let a: Vec<String> = std::env::args().collect();
    let (display, w, h, file) = (&a[1], a[2].parse::<u16>().unwrap(), a[3].parse::<u16>().unwrap(), &a[4]);
    let data = std::fs::read(file).unwrap();
    let (conn, screen) = x11rb::rust_connection::RustConnection::connect(Some(display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let depth = conn.setup().roots[screen].root_depth;
    let win = conn.generate_id().unwrap();
    conn.create_window(
        depth,
        win,
        root,
        0,
        0,
        w,
        h,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(EventMask::EXPOSURE).override_redirect(1),
    )
    .unwrap();
    conn.map_window(win).unwrap();
    let gc = conn.generate_id().unwrap();
    conn.create_gc(gc, win, &CreateGCAux::new()).unwrap();
    conn.flush().unwrap();
    loop {
        if let Ok(Event::Expose(_)) = conn.wait_for_event() {
            conn.put_image(ImageFormat::Z_PIXMAP, win, gc, w, h, 0, 0, 0, depth, &data).unwrap();
            conn.flush().unwrap();
        }
    }
}
#[cfg(not(all(unix, not(target_os = "macos"))))]
fn main() {}
