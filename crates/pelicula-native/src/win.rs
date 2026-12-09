// SPDX-License-Identifier: Apache-2.0
//! Captură pe Windows prin GDI (GetDC / BitBlt / GetDIBits), după documentația publică Win32.
//! Acoperă monitorul principal; cursorul se desenează cu DrawIconEx.

use crate::pixel::{clamp_region, convert_to_rgba, PixelLayout};
use crate::Frame;
use anyhow::{bail, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DrawIconEx, GetCursorInfo, GetIconInfo, GetSystemMetrics, CURSORINFO, CURSOR_SHOWING, DI_NORMAL, ICONINFO, SM_CXSCREEN, SM_CYSCREEN,
};

/// Captor reutilizabil. Pe Windows nu există o conexiune de păstrat; structura ține doar opțiunile.
pub struct Grabber {
    draw_cursor: bool,
}

impl Grabber {
    /// `display` este ignorat pe Windows.
    pub fn open(_display: &str) -> Result<Self> {
        Ok(Self { draw_cursor: false })
    }

    pub fn set_draw_cursor(&mut self, on: bool) {
        self.draw_cursor = on;
    }

    pub fn cursor_available(&self) -> bool {
        true
    }

    /// Dimensiunea monitorului principal.
    pub fn size(&self) -> Result<(u32, u32)> {
        // SAFETY: GetSystemMetrics nu are precondiții.
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        if w <= 0 || h <= 0 {
            bail!("{}", tr!("Windows nu a raportat dimensiunea ecranului"));
        }
        Ok((w as u32, h as u32))
    }

    pub fn grab(&self, region: Option<(i32, i32, u32, u32)>) -> Result<Frame> {
        let (sw, sh) = self.size()?;
        let (x, y, w, h) = clamp_region(region, sw, sh)?;
        let mut buf = vec![0u8; w as usize * h as usize * 4];
        // SAFETY: toate mânerele GDI sunt verificate înainte de folosire și eliberate pe toate căile;
        // `buf` are exact w*h*4 octeți, cât scrie GetDIBits pentru un DIB de 32 bpp cu `h` linii.
        let ok = unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                bail!("{}", tr!("nu s-a putut obține contextul grafic al ecranului (GetDC)"));
            }
            let mem = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, w as i32, h as i32);
            let mut ok = !mem.is_null() && !bmp.is_null();
            if ok {
                let old = SelectObject(mem, bmp);
                ok = BitBlt(mem, 0, 0, w as i32, h as i32, screen, x as i32, y as i32, SRCCOPY | CAPTUREBLT) != 0;
                if ok && self.draw_cursor {
                    draw_cursor(mem, x as i32, y as i32);
                }
                // bitmapul nu trebuie să fie selectat într-un context când este citit cu GetDIBits
                SelectObject(mem, old);
                if ok {
                    let mut info: BITMAPINFO = std::mem::zeroed();
                    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                    info.bmiHeader.biWidth = w as i32;
                    info.bmiHeader.biHeight = -(h as i32); // negativ: liniile vin de sus în jos
                    info.bmiHeader.biPlanes = 1;
                    info.bmiHeader.biBitCount = 32;
                    info.bmiHeader.biCompression = BI_RGB;
                    ok = GetDIBits(mem, bmp, 0, h, buf.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS) == h as i32;
                }
            }
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            if !mem.is_null() {
                DeleteDC(mem);
            }
            ReleaseDC(null_mut(), screen);
            ok
        };
        if !ok {
            bail!("{}", tr!("captura ecranului prin GDI a eșuat (BitBlt/GetDIBits)"));
        }
        // DIB de 32 bpp cu BI_RGB: octeți B, G, R, X
        let rgba = convert_to_rgba(&buf, w, h, w as usize * 4, &PixelLayout::BGRX)?;
        Ok(Frame { width: w, height: h, rgba })
    }
}

/// Desenează cursorul curent în `dc`, ale cărui coordonate (0,0) corespund punctului `(origin_x, origin_y)` de pe ecran.
///
/// # Safety
/// `dc` trebuie să fie un context grafic valid.
unsafe fn draw_cursor(dc: windows_sys::Win32::Graphics::Gdi::HDC, origin_x: i32, origin_y: i32) {
    let mut ci: CURSORINFO = std::mem::zeroed();
    ci.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
    if GetCursorInfo(&mut ci) == 0 || ci.flags & CURSOR_SHOWING == 0 || ci.hCursor.is_null() {
        return;
    }
    let mut ii: ICONINFO = std::mem::zeroed();
    let (mut hot_x, mut hot_y) = (0, 0);
    if GetIconInfo(ci.hCursor, &mut ii) != 0 {
        hot_x = ii.xHotspot as i32;
        hot_y = ii.yHotspot as i32;
        // GetIconInfo creează copii ale bitmapurilor, care trebuie șterse
        if !ii.hbmMask.is_null() {
            DeleteObject(ii.hbmMask);
        }
        if !ii.hbmColor.is_null() {
            DeleteObject(ii.hbmColor);
        }
    }
    DrawIconEx(dc, ci.ptScreenPos.x - hot_x - origin_x, ci.ptScreenPos.y - hot_y - origin_y, ci.hCursor, 0, 0, 0, null_mut(), DI_NORMAL);
}
