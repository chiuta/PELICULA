// SPDX-License-Identifier: Apache-2.0
//! Bucla de captură cu derulare și trimiterea rotiței mouse-ului pe X11 (extensia XTEST).

use crate::stitch::{frames_equivalent, stitch_with_report, StitchReport};
use anyhow::{bail, Context, Result};
use image::RgbaImage;
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::time::Duration;

/// Adevărat dacă două cadre arată același lucru (identice sau diferite doar printr-un zgomot îngust, de pildă
/// un cursor care clipește). Folosit pentru a recunoaște sfârșitul paginii.
pub fn same_view(a: &RgbaImage, b: &RgbaImage) -> bool {
    frames_equivalent(a, b)
}

/// Captură cu derulare: capturează, derulează, așteaptă `settle`, capturează din nou… cel mult `max_frames`
/// cadre. Se oprește mai devreme când două cadre consecutive arată la fel (sfârșitul paginii). Captura și
/// derularea propriu-zise sunt furnizate de apelant. Întoarce imaginea lipită și raportul lipirii.
pub fn capture_scrolling(
    mut grab: impl FnMut() -> Result<RgbaImage>,
    mut scroll: impl FnMut() -> Result<()>,
    max_frames: usize,
    settle: Duration,
) -> Result<(RgbaImage, StitchReport)> {
    if max_frames == 0 {
        bail!("{}", tr!("numărul maxim de cadre trebuie să fie cel puțin 1"));
    }
    let mut frames: Vec<RgbaImage> = Vec::new();
    loop {
        let frame = grab().with_context(|| tr!("captura cadrului {} a eșuat", frames.len() + 1).to_string())?;
        if let Some(prev) = frames.last() {
            if prev.dimensions() != frame.dimensions() {
                bail!(
                    "{}",
                    tr!(
                        "dimensiunea ecranului s-a schimbat în timpul capturii cu derulare ({}x{} -> {}x{})",
                        prev.width(),
                        prev.height(),
                        frame.width(),
                        frame.height()
                    )
                );
            }
            if same_view(prev, &frame) {
                break;
            }
        }
        frames.push(frame);
        if frames.len() >= max_frames {
            break;
        }
        scroll().with_context(|| tr!("derularea după cadrul {} a eșuat", frames.len()).to_string())?;
        if !settle.is_zero() {
            std::thread::sleep(settle);
        }
    }
    stitch_with_report(&frames)
}

#[cfg(target_os = "linux")]
fn x11_connect(display: &str) -> Result<(x11rb::rust_connection::RustConnection, u32)> {
    use x11rb::connection::Connection;
    let name = if display.is_empty() { None } else { Some(display) };
    // Un server fără niciun alt client (de pildă Xvfb) se poate reinițializa exact când ne conectăm: reîncercăm.
    let mut tries = 0;
    let (conn, screen) = loop {
        match x11rb::connect(name) {
            Ok(c) => break c,
            Err(_) if tries < 3 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(e) => return Err(e).with_context(|| tr!("nu mă pot conecta la serverul X „{}”", display).to_string()),
        }
    };
    let root = conn.setup().roots.get(screen).context(tr!("serverul X nu are ecranul cerut"))?.root;
    Ok((conn, root))
}

/// Mută indicatorul la (`x`, `y`) (coordonate față de fereastra-rădăcină) și trimite `clicks` pași de rotiță în
/// jos (butonul 5), prin extensia XTEST. `display` este de forma `":0"`; șirul gol înseamnă `$DISPLAY`.
#[cfg(target_os = "linux")]
pub fn x11_scroll(display: &str, x: i32, y: i32, clicks: u32) -> Result<()> {
    use x11rb::protocol::xproto::{BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, MOTION_NOTIFY_EVENT};
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::wrapper::ConnectionExt as _;
    const WHEEL_DOWN: u8 = 5;
    let (px, py) = match (i16::try_from(x), i16::try_from(y)) {
        (Ok(px), Ok(py)) if px >= 0 && py >= 0 => (px, py),
        _ => bail!("{}", tr!("coordonate în afara ecranului: ({}, {})", x, y)),
    };
    if clicks > 1000 {
        bail!("{}", tr!("prea mulți pași de rotiță: {} (maximum 1000)", clicks));
    }
    let (conn, root) = x11_connect(display)?;
    conn.xtest_get_version(2, 2).ok().and_then(|c| c.reply().ok()).context(tr!("serverul X nu oferă extensia XTEST, necesară pentru derulare"))?;
    conn.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, x11rb::CURRENT_TIME, root, px, py, 0)?.check().context(tr!("mutarea indicatorului a eșuat"))?;
    for _ in 0..clicks {
        conn.xtest_fake_input(BUTTON_PRESS_EVENT, WHEEL_DOWN, x11rb::CURRENT_TIME, root, 0, 0, 0)?.check().context(tr!("trimiterea rotiței a eșuat"))?;
        conn.xtest_fake_input(BUTTON_RELEASE_EVENT, WHEEL_DOWN, x11rb::CURRENT_TIME, root, 0, 0, 0)?.check().context(tr!("trimiterea rotiței a eșuat"))?;
    }
    conn.sync().context(tr!("sincronizarea cu serverul X a eșuat"))?;
    Ok(())
}

/// Poziția curentă a indicatorului față de fereastra-rădăcină.
#[cfg(target_os = "linux")]
pub fn x11_pointer(display: &str) -> Result<(i32, i32)> {
    use x11rb::protocol::xproto::ConnectionExt as _;
    let (conn, root) = x11_connect(display)?;
    let r = conn.query_pointer(root)?.reply().context(tr!("interogarea indicatorului a eșuat"))?;
    Ok((r.root_x as i32, r.root_y as i32))
}

/// Derularea prin XTEST există deocamdată doar pe Linux/X11.
#[cfg(not(target_os = "linux"))]
pub fn x11_scroll(_display: &str, _x: i32, _y: i32, _clicks: u32) -> Result<()> {
    bail!("{}", tr!("derularea automată este nesuportată încă pe acest sistem (doar Linux/X11)"))
}

/// Poziția indicatorului se poate citi deocamdată doar pe Linux/X11.
#[cfg(not(target_os = "linux"))]
pub fn x11_pointer(_display: &str) -> Result<(i32, i32)> {
    bail!("{}", tr!("citirea poziției indicatorului este nesuportată încă pe acest sistem (doar Linux/X11)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stitch::tests::{frame_at, random_image};
    use crate::PairShift;
    use std::cell::Cell;

    fn empty(w: u32) -> RgbaImage {
        RgbaImage::new(w, 0)
    }

    #[test]
    fn bucla_se_opreste_la_sfarsitul_paginii() {
        let page = random_image(160, 700, 31);
        let pos = Cell::new(0u32);
        let (grabs, scrolls) = (Cell::new(0), Cell::new(0));
        let grab = || {
            grabs.set(grabs.get() + 1);
            Ok(frame_at(&page, &empty(160), &empty(160), pos.get(), 200))
        };
        let scroll = || {
            scrolls.set(scrolls.get() + 1);
            pos.set((pos.get() + 120).min(500)); // pagina nu se mai derulează după 500
            Ok(())
        };
        let (out, rep) = capture_scrolling(grab, scroll, 50, Duration::ZERO).unwrap();
        assert!(out == page);
        // pozițiile 0,120,240,360,480,500 și încă o captură identică, care oprește bucla
        assert_eq!((grabs.get(), scrolls.get()), (7, 6));
        assert_eq!(rep.frames, 6);
        assert_eq!(*rep.shifts.last().unwrap(), PairShift::Shift(20));
    }

    #[test]
    fn bucla_respecta_numarul_maxim_de_cadre() {
        let page = random_image(160, 2000, 32);
        let pos = Cell::new(0u32);
        let scrolls = Cell::new(0);
        let (out, rep) = capture_scrolling(
            || Ok(frame_at(&page, &empty(160), &empty(160), pos.get(), 200)),
            || {
                scrolls.set(scrolls.get() + 1);
                pos.set(pos.get() + 100);
                Ok(())
            },
            4,
            Duration::from_millis(1),
        )
        .unwrap();
        assert_eq!(rep.frames, 4);
        assert_eq!(scrolls.get(), 3);
        assert_eq!(out.height(), 500);
    }

    #[test]
    fn erorile_sunt_propagate() {
        assert!(capture_scrolling(|| Ok(RgbaImage::new(4, 4)), || Ok(()), 0, Duration::ZERO).is_err());
        let e = capture_scrolling(|| bail!("fără ecran"), || Ok(()), 3, Duration::ZERO).map(|_| ()).unwrap_err();
        assert!(format!("{e:#}").contains("captura cadrului 1"), "{e:#}");
        let e = capture_scrolling(|| Ok(random_image(8, 8, 1)), || bail!("fără rotiță"), 3, Duration::ZERO).map(|_| ()).unwrap_err();
        assert!(format!("{e:#}").contains("derularea după cadrul 1"), "{e:#}");
    }

    #[test]
    fn vedere_identica_cu_zgomot_ingust() {
        let a = random_image(200, 100, 33);
        let mut b = a.clone();
        for y in 40..60 {
            b.put_pixel(50, y, image::Rgba([0, 0, 0, 255])); // „cursor” care clipește
        }
        assert!(same_view(&a, &a));
        assert!(same_view(&a, &b));
        assert!(!same_view(&a, &random_image(200, 100, 34)));
        assert!(!same_view(&a, &random_image(200, 101, 33)));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn x11_coordonate_invalide() {
        assert!(x11_scroll(":85", -1, 5, 1).is_err());
        assert!(x11_scroll(":85", 5, 70_000, 1).is_err());
        assert!(x11_scroll(":85", 5, 5, 5000).is_err());
    }

    /// Necesită un server X cu XTEST; implicit `:85` (Xvfb), sau cel din `PELICULA_TEST_DISPLAY`.
    /// Dacă serverul nu există, testul este sărit cu un mesaj.
    #[cfg(target_os = "linux")]
    #[test]
    fn x11_scroll_muta_indicatorul() {
        let display = std::env::var("PELICULA_TEST_DISPLAY").unwrap_or_else(|_| ":85".to_string());
        // Conexiune ținută deschisă pe durata testului, ca Xvfb să nu se reinițializeze între apeluri.
        let Ok(_keep_alive) = x11_connect(&display) else {
            eprintln!("SĂRIT: nu există server X la {display}");
            return;
        };
        x11_scroll(&display, 321, 123, 3).unwrap();
        assert_eq!(x11_pointer(&display).unwrap(), (321, 123));
        x11_scroll(&display, 40, 77, 0).unwrap();
        assert_eq!(x11_pointer(&display).unwrap(), (40, 77));
    }
}
