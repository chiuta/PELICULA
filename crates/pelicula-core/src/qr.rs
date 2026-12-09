// SPDX-License-Identifier: Apache-2.0
//! Cod QR pentru un link: de arătat pe ecran sau în terminal, ca să fie
//! deschis direct cu telefonul din aceeași rețea.

use crate::tr;
use anyhow::{anyhow, Result};
use image::{Rgba, RgbaImage};
use qrcode::{Color, QrCode};

/// Matricea codului: latura și modulele (adevărat = negru), fără margine.
pub fn matrix(text: &str) -> Result<(usize, Vec<bool>)> {
    let code = QrCode::new(text.as_bytes()).map_err(|e| anyhow!("{}", tr!("textul nu încape într-un cod QR: {}", e)))?;
    let width = code.width();
    Ok((width, code.to_colors().into_iter().map(|c| c == Color::Dark).collect()))
}

/// Imagine cu margine albă de 4 module (zona de liniște cerută de standard).
pub fn to_image(text: &str, scale: u32) -> Result<RgbaImage> {
    let (n, cells) = matrix(text)?;
    let scale = scale.clamp(1, 32);
    let side = (n as u32 + 8) * scale;
    let mut img = RgbaImage::from_pixel(side, side, Rgba([255, 255, 255, 255]));
    for (i, dark) in cells.iter().enumerate() {
        if *dark {
            let (cx, cy) = ((i % n) as u32 + 4, (i / n) as u32 + 4);
            for y in 0..scale {
                for x in 0..scale {
                    img.put_pixel(cx * scale + x, cy * scale + y, Rgba([0, 0, 0, 255]));
                }
            }
        }
    }
    Ok(img)
}

/// Pentru terminal: două rânduri de module pe o linie de text, cu semi-blocuri.
pub fn to_terminal(text: &str) -> Result<String> {
    let (n, cells) = matrix(text)?;
    let dark = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < n && (y as usize) < n && cells[y as usize * n + x as usize];
    let mut out = String::new();
    let mut y = -2isize;
    while y < n as isize + 2 {
        for x in -2..n as isize + 2 {
            // Fundal deschis: „plin” înseamnă modul alb.
            out.push(match (dark(x, y), dark(x, y + 1)) {
                (false, false) => '█',
                (false, true) => '▀',
                (true, false) => '▄',
                (true, true) => ' ',
            });
        }
        out.push('\n');
        y += 2;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_has_finder_patterns_quiet_zone_and_size() {
        let url = "http://192.168.1.20:7878/v/0123456789abcdef0123456789abcdef";
        let (n, cells) = matrix(url).unwrap();
        assert!(n >= 25 && cells.len() == n * n);
        // Colțurile de reper: pătrat negru 7×7 cu inel alb.
        for (ox, oy) in [(0, 0), (n - 7, 0), (0, n - 7)] {
            assert!(cells[oy * n + ox] && cells[(oy + 6) * n + ox + 6] && cells[(oy + 3) * n + ox + 3]);
            assert!(!cells[(oy + 1) * n + ox + 1]);
        }
        let img = to_image(url, 4).unwrap();
        assert_eq!(img.width(), (n as u32 + 8) * 4);
        assert_eq!(img.get_pixel(0, 0).0, [255, 255, 255, 255]);
        assert_eq!(img.get_pixel(16, 16).0, [0, 0, 0, 255]);
        assert_eq!(to_terminal(url).unwrap().lines().count(), (n + 4).div_ceil(2));
    }
}
