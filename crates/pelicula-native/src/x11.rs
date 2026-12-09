// SPDX-License-Identifier: Apache-2.0
//! Captură X11 prin protocolul de bază (GetImage/ZPixmap pe fereastra rădăcină), cu biblioteca pur-Rust `x11rb`.
//! Cursorul se obține, opțional, prin extensia XFixes (GetCursorImage).

use crate::pixel::{blend_cursor, clamp_region, convert_to_rgba, zpixmap_stride, PixelLayout};
use crate::Frame;
use anyhow::{anyhow, bail, Context, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use x11rb::connection::Connection;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat, ImageOrder, Window};
use x11rb::rust_connection::RustConnection;

/// Conexiune păstrată deschisă pentru capturi repetate.
pub struct Grabber {
    conn: RustConnection,
    root: Window,
    root_depth: u8,
    msb_first: bool,
    masks: (u32, u32, u32),
    /// (adâncime, biți pe pixel, aliniere de linie) pentru fiecare format ZPixmap al serverului.
    formats: Vec<(u8, u8, u8)>,
    has_xfixes: bool,
    draw_cursor: bool,
}

impl Grabber {
    /// Deschide conexiunea. `display` este de forma `:0` sau `gazdă:0.0`; șirul gol înseamnă variabila `DISPLAY`.
    pub fn open(display: &str) -> Result<Self> {
        let name = if display.is_empty() { None } else { Some(display) };
        let shown = if display.is_empty() { "$DISPLAY" } else { display };
        // portul TCP al unui afișaj este 6000 + număr; valorile mai mari nu pot exista (și ar depăși u16 în bibliotecă)
        if display_number(display).is_some_and(|n| n > 59_535) {
            bail!("{}", tr!("nume de afișaj X11 nevalid: {}", display));
        }
        let (conn, screen_num) = x11rb::connect(name).with_context(|| tr!("nu s-a putut deschide conexiunea X11 către {}", shown).to_string())?;
        let setup = conn.setup();
        let screen = setup.roots.get(screen_num).ok_or_else(|| anyhow!("{}", tr!("serverul X11 nu are ecranul {}", screen_num)))?;
        let visual = screen
            .allowed_depths
            .iter()
            .flat_map(|d| d.visuals.iter())
            .find(|v| v.visual_id == screen.root_visual)
            .ok_or_else(|| anyhow!("{}", tr!("serverul X11 nu descrie formatul de culoare al ferestrei rădăcină")))?;
        let masks = (visual.red_mask, visual.green_mask, visual.blue_mask);
        let formats = setup.pixmap_formats.iter().map(|f| (f.depth, f.bits_per_pixel, f.scanline_pad)).collect();
        let msb_first = setup.image_byte_order == ImageOrder::MSB_FIRST;
        let (root, root_depth) = (screen.root, screen.root_depth);
        // XFixes ≥ 1 ajunge pentru GetCursorImage; lipsa extensiei nu este o eroare
        let has_xfixes = conn.xfixes_query_version(4, 0).ok().and_then(|c| c.reply().ok()).is_some();
        Ok(Self { conn, root, root_depth, msb_first, masks, formats, has_xfixes, draw_cursor: false })
    }

    /// Activează sau dezactivează desenarea cursorului în cadre (implicit: dezactivată).
    /// Dacă serverul nu are XFixes, cadrele rămân fără cursor.
    pub fn set_draw_cursor(&mut self, on: bool) {
        self.draw_cursor = on;
    }

    /// `true` dacă serverul poate furniza imaginea cursorului.
    pub fn cursor_available(&self) -> bool {
        self.has_xfixes
    }

    /// Dimensiunea curentă a ecranului (a ferestrei rădăcină).
    pub fn size(&self) -> Result<(u32, u32)> {
        let g =
            self.conn.get_geometry(self.root).context(tr!("cererea X11 GetGeometry a eșuat"))?.reply().context(tr!("serverul X11 a refuzat GetGeometry"))?;
        Ok((g.width as u32, g.height as u32))
    }

    /// Capturează tot ecranul sau regiunea `(x, y, lățime, înălțime)`, decupată la marginile ecranului.
    pub fn grab(&self, region: Option<(i32, i32, u32, u32)>) -> Result<Frame> {
        let (sw, sh) = self.size()?;
        let (x, y, w, h) = clamp_region(region, sw, sh)?;
        let img = self
            .conn
            .get_image(ImageFormat::Z_PIXMAP, self.root, x as i16, y as i16, w as u16, h as u16, u32::MAX)
            .context(tr!("cererea X11 GetImage a eșuat"))?
            .reply()
            .context(tr!("serverul X11 a refuzat captura (GetImage)"))?;
        let depth = if img.depth != 0 { img.depth } else { self.root_depth };
        let Some(&(_, bpp, pad)) = self.formats.iter().find(|f| f.0 == depth) else {
            bail!("{}", tr!("serverul X11 nu a anunțat un format de imagine pentru adâncimea {}", depth));
        };
        let layout = PixelLayout { bits_per_pixel: bpp, msb_first: self.msb_first, red_mask: self.masks.0, green_mask: self.masks.1, blue_mask: self.masks.2 };
        let mut rgba = convert_to_rgba(&img.data, w, h, zpixmap_stride(w, bpp, pad), &layout)?;
        if self.draw_cursor && self.has_xfixes {
            // cursorul este opțional: o eroare aici nu strică captura
            if let Some(c) = self.conn.xfixes_get_cursor_image().ok().and_then(|c| c.reply().ok()) {
                let dx = c.x as i32 - c.xhot as i32 - x as i32;
                let dy = c.y as i32 - c.yhot as i32 - y as i32;
                blend_cursor(&mut rgba, w, h, &c.cursor_image, c.width as u32, c.height as u32, dx, dy);
            }
        }
        Ok(Frame { width: w, height: h, rgba })
    }
}

/// Numărul afișajului dintr-un nume de forma `gazdă:număr.ecran`; `None` dacă nu se poate citi.
fn display_number(display: &str) -> Option<u64> {
    let after = &display[display.rfind(':')? + 1..];
    after.split('.').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numarul_afisajului() {
        assert_eq!(display_number(":0"), Some(0));
        assert_eq!(display_number(":81.0"), Some(81));
        assert_eq!(display_number("gazda:12.1"), Some(12));
        assert_eq!(display_number("unix:/tmp/x"), None);
        assert_eq!(display_number(""), None);
        assert!(Grabber::open(":70000").is_err());
        assert!(Grabber::open(":99999999999999999999999").is_err());
    }
}
