// SPDX-License-Identifier: Apache-2.0
//! Funcții pure pe pixeli: conversia din formatul serverului în RGBA, suprapunerea cursorului, decuparea regiunii.

use anyhow::{bail, Result};
#[allow(unused_imports)]
use pelicula_msg::tr;

/// Descrierea formatului în care serverul grafic livrează pixelii (ZPixmap la X11, DIB la Windows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelLayout {
    /// Biți pe pixel în memorie: 16, 24 sau 32.
    pub bits_per_pixel: u8,
    /// `true` dacă octetul cel mai semnificativ al pixelului vine primul (ordinea „MSBFirst” din protocolul X11).
    pub msb_first: bool,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
}

impl PixelLayout {
    /// Formatul obișnuit: 32 bpp, little-endian, octeți B, G, R, X.
    pub const BGRX: PixelLayout = PixelLayout { bits_per_pixel: 32, msb_first: false, red_mask: 0x00ff_0000, green_mask: 0x0000_ff00, blue_mask: 0x0000_00ff };
}

/// Extrage o componentă descrisă de `mask` și o aduce la 8 biți.
fn component(pixel: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let bits = (mask >> shift).count_ones().min(16);
    let max = (1u32 << bits) - 1;
    let v = (pixel & mask) >> shift;
    ((v.min(max) * 255 + max / 2) / max) as u8
}

/// Convertește o imagine brută (`stride` octeți pe linie) în RGBA opac.
pub fn convert_to_rgba(data: &[u8], width: u32, height: u32, stride: usize, layout: &PixelLayout) -> Result<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    let bytes = match layout.bits_per_pixel {
        16 => 2,
        24 => 3,
        32 => 4,
        n => bail!("{}", tr!("format de pixel nesuportat: {} biți pe pixel", n)),
    };
    if stride < w * bytes {
        bail!("{}", tr!("linie de imagine prea scurtă: {} octeți pentru {} pixeli a câte {} octeți", stride, w, bytes));
    }
    if h > 0 && data.len() < stride * (h - 1) + w * bytes {
        bail!("{}", tr!("date de imagine incomplete: {} octeți primiți, {} necesari", data.len(), stride * (h - 1) + w * bytes));
    }
    let mut out = vec![255u8; w * h * 4];
    let fast = *layout == PixelLayout::BGRX;
    for y in 0..h {
        let src = &data[y * stride..y * stride + w * bytes];
        let dst = &mut out[y * w * 4..(y + 1) * w * 4];
        if fast {
            for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
            }
            continue;
        }
        for (s, d) in src.chunks_exact(bytes).zip(dst.chunks_exact_mut(4)) {
            let mut pixel = 0u32;
            if layout.msb_first {
                for &b in s {
                    pixel = (pixel << 8) | b as u32;
                }
            } else {
                for &b in s.iter().rev() {
                    pixel = (pixel << 8) | b as u32;
                }
            }
            d[0] = component(pixel, layout.red_mask);
            d[1] = component(pixel, layout.green_mask);
            d[2] = component(pixel, layout.blue_mask);
        }
    }
    Ok(out)
}

/// Lungimea în octeți a unei linii ZPixmap: `width * bpp` biți, rotunjit în sus la `scanline_pad` biți.
pub fn zpixmap_stride(width: u32, bits_per_pixel: u8, scanline_pad: u8) -> usize {
    let pad = scanline_pad.max(8) as usize;
    (width as usize * bits_per_pixel as usize).div_ceil(pad) * pad / 8
}

/// Intersectează regiunea cerută `(x, y, lățime, înălțime)` cu ecranul; `None` înseamnă tot ecranul.
pub fn clamp_region(region: Option<(i32, i32, u32, u32)>, screen_w: u32, screen_h: u32) -> Result<(u32, u32, u32, u32)> {
    if screen_w == 0 || screen_h == 0 {
        bail!("{}", tr!("ecranul are dimensiune zero"));
    }
    let Some((x, y, w, h)) = region else {
        return Ok((0, 0, screen_w, screen_h));
    };
    let x0 = (x as i64).clamp(0, screen_w as i64);
    let y0 = (y as i64).clamp(0, screen_h as i64);
    let x1 = (x as i64 + w as i64).clamp(0, screen_w as i64);
    let y1 = (y as i64 + h as i64).clamp(0, screen_h as i64);
    if x1 <= x0 || y1 <= y0 {
        bail!("{}", tr!("regiunea {}x{}+{}+{} nu se intersectează cu ecranul de {}x{}", w, h, x, y, screen_w, screen_h));
    }
    Ok((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
}

/// Suprapune un cursor ARGB cu alfa premultiplicat (formatul XFixes: un `u32` pe pixel, A în octetul superior)
/// peste o imagine RGBA. `(dest_x, dest_y)` este colțul stânga-sus al cursorului în coordonatele imaginii
/// și poate fi negativ sau în afara ei; partea care nu încape este ignorată.
#[allow(clippy::too_many_arguments)]
pub fn blend_cursor(rgba: &mut [u8], width: u32, height: u32, cursor: &[u32], cursor_w: u32, cursor_h: u32, dest_x: i32, dest_y: i32) {
    if cursor.len() < cursor_w as usize * cursor_h as usize || rgba.len() < width as usize * height as usize * 4 {
        return;
    }
    for cy in 0..cursor_h as i64 {
        let y = dest_y as i64 + cy;
        if y < 0 || y >= height as i64 {
            continue;
        }
        for cx in 0..cursor_w as i64 {
            let x = dest_x as i64 + cx;
            if x < 0 || x >= width as i64 {
                continue;
            }
            let p = cursor[(cy * cursor_w as i64 + cx) as usize];
            let a = p >> 24;
            if a == 0 {
                continue;
            }
            let src = [(p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff];
            let i = (y as usize * width as usize + x as usize) * 4;
            for c in 0..3 {
                let v = src[c] + (rgba[i + c] as u32 * (255 - a) + 127) / 255;
                rgba[i + c] = v.min(255) as u8;
            }
            rgba[i + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bgrx_devine_rgba() {
        let data = [0x40, 0x80, 0xff, 0x00, 1, 2, 3, 0x7f];
        let out = convert_to_rgba(&data, 2, 1, 8, &PixelLayout::BGRX).unwrap();
        assert_eq!(out, [0xff, 0x80, 0x40, 255, 3, 2, 1, 255]);
    }

    #[test]
    fn ordine_msb_si_masti_inversate() {
        // 32 bpp, MSBFirst, aceleași măști: octeții sosesc X, R, G, B.
        let l = PixelLayout { msb_first: true, ..PixelLayout::BGRX };
        assert_eq!(convert_to_rgba(&[0, 10, 20, 30], 1, 1, 4, &l).unwrap(), [10, 20, 30, 255]);
        // măști RGB inversate (roșu în octetul de jos), LSBFirst: octeții sosesc R, G, B, X.
        let l = PixelLayout { bits_per_pixel: 32, msb_first: false, red_mask: 0xff, green_mask: 0xff00, blue_mask: 0xff0000 };
        assert_eq!(convert_to_rgba(&[10, 20, 30, 0], 1, 1, 4, &l).unwrap(), [10, 20, 30, 255]);
    }

    #[test]
    fn format_24_bpp_cu_umplutura_de_linie() {
        let l = PixelLayout { bits_per_pixel: 24, ..PixelLayout::BGRX };
        assert_eq!(zpixmap_stride(1, 24, 32), 4);
        assert_eq!(zpixmap_stride(3, 24, 32), 12);
        assert_eq!(zpixmap_stride(5, 32, 32), 20);
        // două linii a câte un pixel, fiecare urmată de un octet de umplutură
        let data = [3, 2, 1, 0xEE, 6, 5, 4, 0xEE];
        assert_eq!(convert_to_rgba(&data, 1, 2, 4, &l).unwrap(), [1, 2, 3, 255, 4, 5, 6, 255]);
        let msb = PixelLayout { msb_first: true, ..l };
        assert_eq!(convert_to_rgba(&[1, 2, 3, 0], 1, 1, 4, &msb).unwrap(), [1, 2, 3, 255]);
    }

    #[test]
    fn format_16_bpp_rgb565() {
        let l = PixelLayout { bits_per_pixel: 16, msb_first: false, red_mask: 0xf800, green_mask: 0x07e0, blue_mask: 0x001f };
        assert_eq!(convert_to_rgba(&[0xff, 0xff, 0x00, 0xf8], 2, 1, 4, &l).unwrap(), [255, 255, 255, 255, 255, 0, 0, 255]);
    }

    #[test]
    fn date_prea_scurte_sau_format_necunoscut() {
        assert!(convert_to_rgba(&[0; 7], 2, 1, 8, &PixelLayout::BGRX).is_err());
        assert!(convert_to_rgba(&[0; 8], 2, 1, 4, &PixelLayout::BGRX).is_err());
        let l = PixelLayout { bits_per_pixel: 8, ..PixelLayout::BGRX };
        assert!(convert_to_rgba(&[0; 8], 2, 1, 8, &l).is_err());
    }

    #[test]
    fn decuparea_regiunii() {
        assert_eq!(clamp_region(None, 1280, 720).unwrap(), (0, 0, 1280, 720));
        assert_eq!(clamp_region(Some((10, 20, 100, 50)), 1280, 720).unwrap(), (10, 20, 100, 50));
        assert_eq!(clamp_region(Some((-10, -20, 100, 50)), 1280, 720).unwrap(), (0, 0, 90, 30));
        assert_eq!(clamp_region(Some((1200, 700, 500, 500)), 1280, 720).unwrap(), (1200, 700, 80, 20));
        assert_eq!(clamp_region(Some((i32::MIN, 0, u32::MAX, 5)), 1280, 720).unwrap(), (0, 0, 1280, 5));
        assert!(clamp_region(Some((1280, 0, 10, 10)), 1280, 720).is_err());
        assert!(clamp_region(Some((-10, 0, 10, 10)), 1280, 720).is_err());
        assert!(clamp_region(Some((0, 0, 0, 10)), 1280, 720).is_err());
        assert!(clamp_region(None, 0, 720).is_err());
    }

    #[test]
    fn cursorul_se_amesteca_premultiplicat() {
        // imagine 2x2 gri 100
        let mut img = vec![100u8; 16];
        // cursor 2x1: opac roșu; pe jumătate transparent alb premultiplicat (a=128, rgb=128)
        let cur = [0xffff_0000u32, 0x8080_8080];
        blend_cursor(&mut img, 2, 2, &cur, 2, 1, 0, 0);
        assert_eq!(&img[0..4], [255, 0, 0, 255]);
        // 128 + 100*127/255 = 128 + 50 = 178
        assert_eq!(&img[4..8], [178, 178, 178, 255]);
        assert_eq!(&img[8..16], [100; 8]);
    }

    #[test]
    fn cursorul_partial_in_afara_imaginii() {
        let mut img = vec![0u8; 16];
        let cur = [0xff00_00ffu32; 4];
        blend_cursor(&mut img, 2, 2, &cur, 2, 2, 1, 1);
        assert_eq!(&img[0..12], [0; 12]);
        assert_eq!(&img[12..16], [0, 0, 255, 255]);
        let mut img2 = vec![0u8; 16];
        blend_cursor(&mut img2, 2, 2, &cur, 2, 2, -1, -1);
        assert_eq!(&img2[0..4], [0, 0, 255, 255]);
        assert_eq!(&img2[4..16], [0; 12]);
        // complet în afară sau cursor trunchiat: nimic nu se schimbă, nimic nu intră în panică
        blend_cursor(&mut img2, 2, 2, &cur, 2, 2, 50, -50);
        blend_cursor(&mut img2, 2, 2, &cur[..1], 2, 2, 0, 0);
        assert_eq!(&img2[4..16], [0; 12]);
    }
}
