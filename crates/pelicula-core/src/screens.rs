// SPDX-License-Identifier: Apache-2.0
//! Enumerarea monitoarelor și a geometriei lor, prin utilitarele standard
//! ale fiecărei platforme.

use crate::ffmpeg::Rect;
use crate::{quiet_command, Os};

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    pub index: usize,
    pub name: String,
    pub rect: Option<Rect>,
    pub primary: bool,
}

/// Adevărat dacă sesiunea rulează pe Wayland (captura X11 nu vede ferestrele native).
pub fn is_wayland() -> bool {
    cfg!(target_os = "linux") && (std::env::var("XDG_SESSION_TYPE").map(|v| v == "wayland").unwrap_or(false) || std::env::var_os("WAYLAND_DISPLAY").is_some())
}

/// Afișajul X11 efectiv: setarea, apoi `DISPLAY`, apoi `:0.0`.
pub fn effective_display(setting: &str) -> String {
    if !setting.is_empty() {
        return setting.to_string();
    }
    std::env::var("DISPLAY").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| ":0.0".into())
}

fn parse_geometry(tok: &str) -> Option<Rect> {
    // LxH+X+Y
    let (size, rest) = tok.split_once('+')?;
    let (w, h) = size.split_once('x')?;
    let (x, y) = rest.split_once('+')?;
    Some(Rect { x: x.parse().ok()?, y: y.parse().ok()?, w: w.parse().ok()?, h: h.parse().ok()? })
}

/// Analizează ieșirea `xrandr --query`.
pub fn parse_xrandr(text: &str) -> Vec<Monitor> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let (Some(name), Some("connected")) = (it.next(), it.next()) else { continue };
        let rest: Vec<&str> = it.collect();
        let primary = rest.first() == Some(&"primary");
        if let Some(rect) = rest.iter().find_map(|t| parse_geometry(t)) {
            out.push(Monitor { index: out.len(), name: name.to_string(), rect: Some(rect), primary });
        }
    }
    out
}

/// Analizează linia „dimensions: LxH pixels” din `xdpyinfo`.
pub fn parse_xdpyinfo(text: &str) -> Option<Rect> {
    let line = text.lines().find(|l| l.trim_start().starts_with("dimensions:"))?;
    let tok = line.split_whitespace().nth(1)?;
    let (w, h) = tok.split_once('x')?;
    Some(Rect { x: 0, y: 0, w: w.parse().ok()?, h: h.parse().ok()? })
}

/// Analizează linii „nume|x|y|l|h|primar” produse de scriptul PowerShell.
pub fn parse_windows_screens(text: &str) -> Vec<Monitor> {
    let mut out = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.trim().split('|').collect();
        if f.len() != 6 {
            continue;
        }
        let (Ok(x), Ok(y), Ok(w), Ok(h)) = (f[1].parse(), f[2].parse(), f[3].parse(), f[4].parse()) else { continue };
        out.push(Monitor {
            index: out.len(),
            name: f[0].trim_start_matches("\\\\.\\").to_string(),
            rect: Some(Rect { x, y, w, h }),
            primary: f[5].eq_ignore_ascii_case("true"),
        });
    }
    out
}

/// Analizează lista de dispozitive AVFoundation pentru intrările „Capture screen N”.
pub fn parse_macos_screens(ffmpeg_stderr: &str) -> Vec<Monitor> {
    let mut out = Vec::new();
    for line in ffmpeg_stderr.lines() {
        if let Some(i) = line.find("Capture screen ") {
            let n: String = line[i + 15..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(index) = n.parse() {
                out.push(Monitor { index, name: format!("Ecran {}", index + 1), rect: None, primary: index == 0 });
            }
        }
    }
    out
}

pub fn list_monitors(os: Os, display: &str, ffmpeg: Option<&std::path::Path>) -> Vec<Monitor> {
    match os {
        Os::Linux => {
            let disp = effective_display(display);
            if let Ok(o) = quiet_command("xrandr").arg("--query").env("DISPLAY", &disp).output() {
                let m = parse_xrandr(&String::from_utf8_lossy(&o.stdout));
                if !m.is_empty() {
                    return m;
                }
            }
            if let Ok(o) = quiet_command("xdpyinfo").env("DISPLAY", &disp).output() {
                if let Some(rect) = parse_xdpyinfo(&String::from_utf8_lossy(&o.stdout)) {
                    return vec![Monitor { index: 0, name: disp, rect: Some(rect), primary: true }];
                }
            }
            Vec::new()
        }
        Os::Windows => {
            let script = "Add-Type -AssemblyName System.Windows.Forms; \
                [System.Windows.Forms.Screen]::AllScreens | ForEach-Object { \
                \"$($_.DeviceName)|$($_.Bounds.X)|$($_.Bounds.Y)|$($_.Bounds.Width)|$($_.Bounds.Height)|$($_.Primary)\" }";
            quiet_command("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .output()
                .map(|o| parse_windows_screens(&String::from_utf8_lossy(&o.stdout)))
                .unwrap_or_default()
        }
        Os::MacOs => ffmpeg
            .and_then(|f| quiet_command(f).args(["-hide_banner", "-f", "avfoundation", "-list_devices", "true", "-i", ""]).output().ok())
            .map(|o| parse_macos_screens(&String::from_utf8_lossy(&o.stderr)))
            .unwrap_or_default(),
    }
}

/// Dreptunghiul care cuprinde toate monitoarele cunoscute.
pub fn desktop_bounds(monitors: &[Monitor]) -> Option<Rect> {
    let rects: Vec<Rect> = monitors.iter().filter_map(|m| m.rect).collect();
    let x0 = rects.iter().map(|r| r.x).min()?;
    let y0 = rects.iter().map(|r| r.y).min()?;
    let x1 = rects.iter().map(|r| r.x + r.w as i32).max()?;
    let y1 = rects.iter().map(|r| r.y + r.h as i32).max()?;
    Some(Rect { x: x0, y: y0, w: (x1 - x0) as u32, h: (y1 - y0) as u32 })
}

/// Pe Linux, geometria unei ferestre după titlu, prin `xwininfo` (dacă există).
pub fn linux_window_rect(title: &str, display: &str) -> Option<Rect> {
    let o = quiet_command("xwininfo").args(["-name", title]).env("DISPLAY", effective_display(display)).output().ok()?;
    parse_xwininfo(&String::from_utf8_lossy(&o.stdout))
}

pub fn parse_xwininfo(text: &str) -> Option<Rect> {
    let get = |key: &str| -> Option<i64> { text.lines().find_map(|l| l.trim().strip_prefix(key)).and_then(|v| v.trim().parse().ok()) };
    Some(Rect { x: get("Absolute upper-left X:")? as i32, y: get("Absolute upper-left Y:")? as i32, w: get("Width:")? as u32, h: get("Height:")? as u32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xrandr() {
        let t = "Screen 0: minimum 8 x 8, current 4480 x 1440\n\
                 DP-1 connected primary 2560x1440+0+0 (normal left) 597mm x 336mm\n\
                 HDMI-1 connected 1920x1080+2560+0 (normal) 527mm x 296mm\n\
                 DP-2 disconnected (normal left inverted right x axis y axis)\n";
        let m = parse_xrandr(t);
        assert_eq!(m.len(), 2);
        assert!(m[0].primary && !m[1].primary);
        assert_eq!(m[1].rect, Some(Rect { x: 2560, y: 0, w: 1920, h: 1080 }));
        assert_eq!(desktop_bounds(&m), Some(Rect { x: 0, y: 0, w: 4480, h: 1440 }));
    }

    #[test]
    fn xdpyinfo_and_xwininfo() {
        assert_eq!(parse_xdpyinfo("  dimensions:    1280x720 pixels (339x191 mm)"), Some(Rect { x: 0, y: 0, w: 1280, h: 720 }));
        let w = "  Absolute upper-left X:  12\n  Absolute upper-left Y:  34\n  Width: 800\n  Height: 600\n";
        assert_eq!(parse_xwininfo(w), Some(Rect { x: 12, y: 34, w: 800, h: 600 }));
    }

    #[test]
    fn windows_and_macos() {
        let m = parse_windows_screens("\\\\.\\DISPLAY1|0|0|1920|1080|True\r\n\\\\.\\DISPLAY2|-1280|0|1280|1024|False\r\n");
        assert_eq!(m.len(), 2);
        assert_eq!(m[1].rect.unwrap().x, -1280);
        assert_eq!(m[0].name, "DISPLAY1");
        let mac = "[AVFoundation indev @ 0x1] [1] Capture screen 0\n[AVFoundation indev @ 0x1] [2] Capture screen 1\n";
        assert_eq!(parse_macos_screens(mac).len(), 2);
    }
}
