// SPDX-License-Identifier: Apache-2.0
//! Redă un clic pe un afișaj X11 (extensia XTEST), pentru `pelicula guide --check --replay`.
//! Doar Linux/X11; în rest întoarce o eroare clară.

use anyhow::Result;

#[cfg(all(unix, not(target_os = "macos")))]
pub fn click(display: &str, x: i32, y: i32, button: u8) -> Result<()> {
    use anyhow::Context;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt as _;
    use x11rb::protocol::xtest::ConnectionExt as _;
    let d = (!display.is_empty()).then_some(display);
    let (conn, screen) = x11rb::rust_connection::RustConnection::connect(d).context("conectare la afișajul X11")?;
    let root = conn.setup().roots[screen].root;
    let (x, y) = (x.clamp(0, i16::MAX as i32) as i16, y.clamp(0, i16::MAX as i32) as i16);
    conn.xtest_fake_input(6, 0, 0, root, x, y, 0)?; // MotionNotify
    conn.xtest_fake_input(4, button, 0, root, 0, 0, 0)?;
    conn.xtest_fake_input(5, button, 0, root, 0, 0, 0)?;
    conn.flush()?;
    conn.get_input_focus()?.reply()?;
    Ok(())
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
pub fn click(_display: &str, _x: i32, _y: i32, _button: u8) -> Result<()> {
    anyhow::bail!("redarea clicurilor merge doar pe Linux/X11")
}
