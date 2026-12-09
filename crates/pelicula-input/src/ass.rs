// SPDX-License-Identifier: Apache-2.0
//! Generarea scriptului ASS (Advanced SubStation Alpha) care desenează clicurile și etichetele de taste.
//! Funcții pure: primesc evenimente, întorc text.

use crate::{InputEvent, InputKind};
use std::fmt::Write;

/// Scara (în procente) a inelului la începutul și la sfârșitul animației unui clic.
pub const CLICK_SCALE_START: f64 = 60.0;
pub const CLICK_SCALE_END: f64 = 130.0;
/// Raza interioară a inelului, ca fracție din cea exterioară.
pub const RING_INNER: f64 = 0.7;
/// Lungimea maximă (în caractere) a unei etichete de tastă.
pub const MAX_LABEL_CHARS: usize = 32;

/// Aspectul suprapunerii. Culorile sunt `[R, G, B]`.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayStyle {
    /// Raza exterioară a inelului la scara 100 %, în pixeli video.
    pub click_radius: u32,
    /// Durata animației unui clic.
    pub click_ms: u64,
    /// `true`: disc plin; `false`: inel.
    pub click_filled: bool,
    pub color_left: [u8; 3],
    pub color_middle: [u8; 3],
    pub color_right: [u8; 3],
    pub color_other: [u8; 3],
    /// Cât rămâne pe ecran o etichetă de tastă după ultima apăsare din grup.
    pub key_ms: u64,
    /// Două taste apăsate la cel mult atâtea milisecunde una de alta ajung pe aceeași linie.
    pub key_merge_gap_ms: u64,
    /// Numărul maxim de etichete pe o linie.
    pub key_max_merged: usize,
    pub key_font: String,
    /// Mărimea fontului în pixeli video; `0` = automat (înălțimea / 18).
    pub key_font_size: u32,
    /// Distanța de la marginea de jos; `0` = automat (înălțimea / 14).
    pub key_margin_bottom: u32,
    pub key_text_color: [u8; 3],
    pub key_box_color: [u8; 3],
    /// Opacitatea fundalului etichetei (0 = invizibil, 255 = opac).
    pub key_box_opacity: u8,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        OverlayStyle {
            click_radius: 24,
            click_ms: 500,
            click_filled: false,
            color_left: [255, 214, 10],
            color_middle: [48, 209, 88],
            color_right: [10, 132, 255],
            color_other: [210, 210, 210],
            key_ms: 1200,
            key_merge_gap_ms: 500,
            key_max_merged: 6,
            key_font: "DejaVu Sans".to_string(),
            key_font_size: 0,
            key_margin_bottom: 0,
            key_text_color: [255, 255, 255],
            key_box_color: [24, 24, 28],
            key_box_opacity: 215,
        }
    }
}

impl OverlayStyle {
    /// Culoarea inelului pentru un buton (1 = stânga, 2 = mijloc, 3 = dreapta).
    pub fn button_color(&self, button: u8) -> [u8; 3] {
        match button {
            1 => self.color_left,
            2 => self.color_middle,
            3 => self.color_right,
            _ => self.color_other,
        }
    }
}

/// Timp ASS: `H:MM:SS.cc` (sutimi de secundă, trunchiat).
pub fn ass_time(ms: u64) -> String {
    let cs = ms / 10;
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, (cs / 6000) % 60, (cs / 100) % 60, cs % 100)
}

/// Culoare ASS `&HBBGGRR&` (ordinea octeților este inversă față de RGB).
pub fn ass_color(rgb: [u8; 3]) -> String {
    format!("&H{:02X}{:02X}{:02X}&", rgb[2], rgb[1], rgb[0])
}

/// Face un text inofensiv pentru câmpul `Text` al unei linii ASS: după această funcție rezultatul nu mai conține
/// niciun `{`, `}` sau `\` ASCII și niciun caracter de control, deci nu poate deschide un bloc de comenzi (`{\...}`)
/// și nici nu poate forma `\N`, `\n`, `\h`. Acoladele și bara inversă devin variantele lor Unicode „fullwidth”,
/// care arată la fel, dar nu au niciun înțeles pentru ASS. Textul este și scurtat la [`MAX_LABEL_CHARS`].
pub fn escape_ass_text(s: &str) -> String {
    s.chars()
        .take(MAX_LABEL_CHARS)
        .map(|c| match c {
            '{' => '｛',
            '}' => '｝',
            '\\' => '＼',
            // separatorii de linie/paragraf Unicode sunt tratați tot ca sfârșit de linie
            '\u{2028}' | '\u{2029}' | '\u{feff}' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect()
}

/// O linie de etichete de taste, gata de afișat între `start_ms` și `end_ms`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyLine {
    pub start_ms: u64,
    pub end_ms: u64,
    /// Etichetele (deja făcute inofensive), despărțite prin două spații.
    pub text: String,
    /// Adevărat pentru ultima stare a unui grup (cea care se stinge treptat).
    pub last: bool,
}

/// Grupează tastele apăsate repede una după alta. Un grup crește pe măsură ce se apasă tastele:
/// pentru `Ctrl+C` la 1,0 s și `Ctrl+V` la 1,3 s rezultă „Ctrl+C” între 1,0–1,3 s și „Ctrl+C  Ctrl+V” între 1,3–2,5 s.
/// Liniile nu se suprapun niciodată în timp: un grup este tăiat când începe următorul.
pub fn merge_keys(events: &[InputEvent], style: &OverlayStyle) -> Vec<KeyLine> {
    let mut keys: Vec<(u64, String)> = events
        .iter()
        .filter_map(|e| match &e.kind {
            InputKind::Key { label } => Some((e.t_ms, escape_ass_text(label).trim().to_string())),
            _ => None,
        })
        .filter(|(_, l)| !l.is_empty())
        .collect();
    keys.sort_by_key(|k| k.0);

    let max = style.key_max_merged.max(1);
    let mut groups: Vec<Vec<(u64, String)>> = Vec::new();
    for k in keys {
        match groups.last_mut() {
            Some(g) if g.len() < max && k.0.saturating_sub(g.last().map_or(0, |l| l.0)) <= style.key_merge_gap_ms => g.push(k),
            _ => groups.push(vec![k]),
        }
    }

    let mut out = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        let next_group_start = groups.get(gi + 1).map(|n| n[0].0);
        let mut text = String::new();
        for (i, (t, label)) in g.iter().enumerate() {
            if !text.is_empty() {
                text.push_str("  ");
            }
            text.push_str(label);
            let last = i + 1 == g.len();
            let mut end = if last { t + style.key_ms } else { g[i + 1].0 };
            if let Some(n) = next_group_start {
                end = end.min(n);
            }
            // stările care ar dura sub o sutime de secundă nu se mai scriu (ASS nu le poate reprezenta)
            if end / 10 > t / 10 {
                out.push(KeyLine { start_ms: *t, end_ms: end, text: text.clone(), last });
            }
        }
    }
    out
}

fn circle(out: &mut String, c: i64, r: i64, clockwise: bool) {
    let k = (r as f64 * 0.5523).round() as i64;
    let s = if clockwise { 1 } else { -1 };
    let _ = write!(out, "m {} {} b ", c + r, c);
    // patru arce Bézier; `s` alege sensul (jos-întâi sau sus-întâi)
    let _ = write!(out, "{} {} {} {} {} {} ", c + r, c + s * k, c + k, c + s * r, c, c + s * r);
    let _ = write!(out, "{} {} {} {} {} {} ", c - k, c + s * r, c - r, c + s * k, c - r, c);
    let _ = write!(out, "{} {} {} {} {} {} ", c - r, c - s * k, c - k, c - s * r, c, c - s * r);
    let _ = write!(out, "{} {} {} {} {} {}", c + k, c - s * r, c + r, c - s * k, c + r, c);
}

/// Desenul vectorial al unui clic, în coordonate pozitive `[0, 2R]`: cerc exterior și, pentru inel, un cerc interior în sens opus (gaură).
pub fn click_shape(radius: u32, filled: bool) -> String {
    let r = i64::from(radius.max(2));
    let mut s = String::new();
    circle(&mut s, r, r, true);
    if !filled {
        s.push(' ');
        circle(&mut s, r, (r as f64 * RING_INNER).round() as i64, false);
    }
    s
}

/// Dreptunghi cu colțuri rotunjite `w`×`h`, raza `r`, cu originea în colțul stânga-sus.
pub fn rounded_rect(w: u32, h: u32, r: u32) -> String {
    let (w, h) = (i64::from(w.max(2)), i64::from(h.max(2)));
    let r = i64::from(r).min(w / 2).min(h / 2);
    let k = r - (r as f64 * 0.5523).round() as i64;
    format!(
        "m {r} 0 l {a} 0 b {b} 0 {w} {k} {w} {r} l {w} {c} b {w} {d} {b} {h} {a} {h} l {r} {h} b {k} {h} 0 {d} 0 {c} l 0 {r} b 0 {k} {k} 0 {r} 0",
        a = w - r,
        b = w - k,
        c = h - r,
        d = h - k,
    )
}

/// Lățimea aproximativă a unui text îngroșat, în pixeli, pentru dimensionarea fundalului (nu avem metrici de font aici, așa că estimăm generos).
fn text_width(s: &str, font_size: u32) -> f64 {
    let units: f64 = s
        .chars()
        .map(|c| match c {
            ' ' => 0.36,
            'i' | 'l' | 'j' | '.' | ',' | '\'' | '!' | '|' | ':' | ';' => 0.38,
            'm' | 'w' | 'M' | 'W' | '+' | '←' | '→' | '↑' | '↓' | '−' => 0.92,
            c if (c as u32) >= 0x2e80 => 1.05,
            c if c.is_uppercase() || c.is_ascii_digit() => 0.76,
            _ => 0.68,
        })
        .sum();
    units * f64::from(font_size)
}

/// Produce scriptul ASS pentru un video de `video_w`×`video_h` care arată regiunea de ecran cu originea în (`origin_x`, `origin_y`).
/// - fiecare clic: inel (sau disc) desenat vectorial la poziția clicului, care crește și se stinge în `click_ms`; clicurile din afara imaginii sunt ignorate;
/// - fiecare tastă: etichetă cu fundal rotunjit, jos pe centru, vezi [`merge_keys`].
pub fn ass_overlay(events: &[InputEvent], video_w: u32, video_h: u32, origin_x: i32, origin_y: i32, style: &OverlayStyle) -> String {
    let font_size = if style.key_font_size > 0 { style.key_font_size } else { (video_h / 18).max(14) };
    let margin = if style.key_margin_bottom > 0 { style.key_margin_bottom } else { (video_h / 14).max(8) };
    // numele fontului stă într-un câmp despărțit prin virgule
    let font: String = escape_ass_text(&style.key_font).replace(',', " ");
    let font = if font.trim().is_empty() { "Sans".to_string() } else { font.trim().to_string() };

    let mut s = String::new();
    s.push_str("[Script Info]\n; Generat de PELICULA (pelicula-input)\nScriptType: v4.00+\n");
    let _ = writeln!(s, "PlayResX: {video_w}\nPlayResY: {video_h}");
    s.push_str("WrapStyle: 2\nScaledBorderAndShadow: yes\nYCbCr Matrix: None\n\n[V4+ Styles]\n");
    s.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    s.push_str("Style: Shape,Sans,20,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,5,0,0,0,1\n");
    let tc = style.key_text_color;
    let _ = writeln!(
        s,
        "Style: Key,{font},{font_size},&H00{:02X}{:02X}{:02X},&H00FFFFFF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,0,0,5,0,0,0,1",
        tc[2], tc[1], tc[0]
    );
    s.push_str("\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");

    // Etichetele de taste: fundal pe stratul 0, text pe stratul 1.
    let box_h = (f64::from(font_size) * 1.7).round() as u32;
    let cx = video_w / 2;
    let cy = i64::from(video_h) - i64::from(margin) - i64::from(box_h / 2);
    let box_alpha = 255 - style.key_box_opacity;
    for line in merge_keys(events, style) {
        let (a, b) = (ass_time(line.start_ms), ass_time(line.end_ms));
        let fade = if line.last { format!("\\fad(0,{})", (line.end_ms - line.start_ms).min(200)) } else { String::new() };
        let want_w = (text_width(&line.text, font_size) + f64::from(font_size) * 1.2).round() as u32;
        let box_w = want_w.min(video_w.saturating_sub(8)).max(box_h);
        let _ = writeln!(
            s,
            "Dialogue: 0,{a},{b},Shape,,0,0,0,,{{\\an5\\pos({cx},{cy})\\bord0\\shad0\\1c{}\\1a&H{box_alpha:02X}&{fade}\\p1}}{}{{\\p0}}",
            ass_color(style.key_box_color),
            rounded_rect(box_w, box_h, font_size * 2 / 5),
        );
        let _ = writeln!(s, "Dialogue: 1,{a},{b},Key,,0,0,0,,{{\\an5\\pos({cx},{cy}){fade}}}{}", line.text);
    }

    // Clicurile: stratul 2, deasupra etichetelor.
    let mut clicks: Vec<(u64, i64, i64, u8)> = events
        .iter()
        .filter_map(|e| match e.kind {
            InputKind::Click { x, y, button } => Some((e.t_ms, i64::from(x) - i64::from(origin_x), i64::from(y) - i64::from(origin_y), button)),
            _ => None,
        })
        .filter(|&(_, x, y, _)| x >= 0 && y >= 0 && x < i64::from(video_w) && y < i64::from(video_h))
        .collect();
    clicks.sort_by_key(|c| c.0);
    let shape = click_shape(style.click_radius, style.click_filled);
    let dur = style.click_ms.max(100);
    for (t, x, y, button) in clicks {
        let _ = writeln!(
            s,
            "Dialogue: 2,{},{},Shape,,0,0,0,,{{\\an5\\pos({x},{y})\\bord0\\shad0\\1c{}\\1a&H00&\\fscx{CLICK_SCALE_START}\\fscy{CLICK_SCALE_START}\\t(\\fscx{CLICK_SCALE_END}\\fscy{CLICK_SCALE_END})\\fad(0,{})\\p1}}{shape}{{\\p0}}",
            ass_time(t),
            ass_time(t + dur),
            ass_color(style.button_color(button)),
            dur / 2,
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialogues(s: &str) -> Vec<&str> {
        s.lines().filter(|l| l.starts_with("Dialogue:")).collect()
    }

    #[test]
    fn formatul_timpului() {
        assert_eq!(ass_time(0), "0:00:00.00");
        assert_eq!(ass_time(9), "0:00:00.00");
        assert_eq!(ass_time(1000), "0:00:01.00");
        assert_eq!(ass_time(1500), "0:00:01.50");
        assert_eq!(ass_time(61_230), "0:01:01.23");
        assert_eq!(ass_time(3_600_000 + 59 * 60_000 + 59_990), "1:59:59.99");
        assert_eq!(ass_time(36_000_000), "10:00:00.00");
    }

    #[test]
    fn culoarea_este_bgr() {
        assert_eq!(ass_color([255, 214, 10]), "&H0AD6FF&");
        assert_eq!(ass_color([0, 0, 255]), "&HFF0000&");
    }

    #[test]
    fn textul_nu_poate_injecta_comenzi() {
        let e = escape_ass_text("{\\p1}m 0 0 l 9999 0{\\p0}\\N\r\nx\ty");
        assert!(!e.contains('{') && !e.contains('}') && !e.contains('\\'));
        assert!(!e.chars().any(|c| c.is_control()));
        assert_eq!(escape_ass_text("a{b}c\\d"), "a｛b｝c＼d");
        assert_eq!(escape_ass_text("a\nb\rc\u{2028}d"), "a b c d");
        assert_eq!(escape_ass_text("Ctrl+Ș"), "Ctrl+Ș");
        assert_eq!(escape_ass_text(&"x".repeat(100)).chars().count(), MAX_LABEL_CHARS);
    }

    #[test]
    fn scriptul_intreg_nu_contine_injectii() {
        let ev = vec![InputEvent::key(1000, "{\\fs200}BUM\nDialogue: 0,0:00:00.00,9:00:00.00,Key,,0,0,0,,HA"), InputEvent::key(5000, "} {\\pos(0,0)}")];
        let st = OverlayStyle { key_font: "Evil,99,{\\x}\nStyle: Z".into(), ..Default::default() };
        let s = ass_overlay(&ev, 640, 360, 0, 0, &st);
        let d = dialogues(&s);
        // exact două linii pe eveniment (fundal + text); nicio linie strecurată prin „\n”
        assert_eq!(d.len(), 4);
        assert_eq!(s.lines().filter(|l| l.starts_with("Style:")).count(), 2);
        for l in d.iter().filter(|l| l.contains(",Key,,")) {
            // singurul bloc de comenzi este al nostru, la început; textul de după el nu are acolade sau bare inverse
            let text = l.splitn(10, ',').nth(9).unwrap();
            assert!(text.starts_with("{\\an5\\pos(320,"), "{text}");
            let after = &text[text.find('}').unwrap() + 1..];
            assert!(!after.contains('{') && !after.contains('}') && !after.contains('\\'), "{after}");
        }
        assert!(!s.contains("fs200") || !s.contains("{\\fs200}"));
        let style_line = s.lines().find(|l| l.starts_with("Style: Key,")).unwrap();
        assert_eq!(style_line.split(',').count(), 23, "{style_line}");
    }

    #[test]
    fn clicul_este_asezat_si_colorat() {
        let st = OverlayStyle::default();
        let ev = vec![InputEvent::click(1000, 300, 250, 1), InputEvent::click(2000, 110, 120, 3)];
        let s = ass_overlay(&ev, 640, 360, 100, 50, &st);
        let d = dialogues(&s);
        assert_eq!(d.len(), 2);
        assert!(d[0].starts_with("Dialogue: 2,0:00:01.00,0:00:01.50,Shape,"), "{}", d[0]);
        assert!(d[0].contains("\\pos(200,200)") && d[0].contains("\\1c&H0AD6FF&") && d[0].contains("\\p1}m "));
        assert!(d[0].contains("\\fscx60\\fscy60\\t(\\fscx130\\fscy130)\\fad(0,250)"));
        assert!(d[1].contains("\\pos(10,70)") && d[1].contains(&ass_color(st.color_right)));
        assert!(s.contains("PlayResX: 640\nPlayResY: 360\n"));
    }

    #[test]
    fn clicurile_din_afara_imaginii_dispar() {
        let st = OverlayStyle::default();
        let ev = vec![
            InputEvent::click(0, 99, 60, 1),   // stânga regiunii
            InputEvent::click(0, 150, 49, 1),  // deasupra
            InputEvent::click(0, 740, 60, 1),  // x == lățime: în afară
            InputEvent::click(0, 150, 410, 1), // y == înălțime: în afară
            InputEvent::click(0, i32::MIN, i32::MAX, 1),
            InputEvent::click(0, 100, 50, 2),  // colțul stânga-sus: înăuntru
            InputEvent::click(0, 739, 409, 9), // colțul dreapta-jos: înăuntru
        ];
        let s = ass_overlay(&ev, 640, 360, 100, 50, &st);
        let d = dialogues(&s);
        assert_eq!(d.len(), 2);
        assert!(d[0].contains("\\pos(0,0)") && d[0].contains(&ass_color(st.color_middle)));
        assert!(d[1].contains("\\pos(639,359)") && d[1].contains(&ass_color(st.color_other)));
    }

    #[test]
    fn formele_sunt_inchise_si_pozitive() {
        for shape in [click_shape(24, false), click_shape(24, true), rounded_rect(200, 34, 8)] {
            let nums: Vec<i64> = shape.split(' ').filter_map(|t| t.parse().ok()).collect();
            assert!(nums.iter().all(|&n| n >= 0), "{shape}");
            assert!(shape.starts_with("m "));
            assert!(!shape.contains(['{', '}', '\\']));
        }
        assert_eq!(click_shape(24, false).matches("m ").count(), 2);
        assert_eq!(click_shape(24, true).matches("m ").count(), 1);
        assert_eq!(click_shape(24, true).split(' ').filter_map(|t| t.parse::<i64>().ok()).max(), Some(48));
        assert!(rounded_rect(200, 34, 8).starts_with("m 8 0 l 192 0 b "));
    }

    #[test]
    fn tastele_rapide_se_unesc() {
        let st = OverlayStyle::default();
        let ev = vec![InputEvent::key(1300, "Ctrl+V"), InputEvent::click(1100, 1, 1, 1), InputEvent::key(1000, "Ctrl+C"), InputEvent::key(4000, "Enter")];
        let l = merge_keys(&ev, &st);
        assert_eq!(
            l,
            vec![
                KeyLine { start_ms: 1000, end_ms: 1300, text: "Ctrl+C".into(), last: false },
                KeyLine { start_ms: 1300, end_ms: 2500, text: "Ctrl+C  Ctrl+V".into(), last: true },
                KeyLine { start_ms: 4000, end_ms: 5200, text: "Enter".into(), last: true },
            ]
        );
    }

    #[test]
    fn grupurile_nu_se_suprapun() {
        let st = OverlayStyle::default();
        // 800 ms între taste: peste pragul de unire (500), dar sub durata de afișare (1200)
        let ev = vec![InputEvent::key(1000, "F5"), InputEvent::key(1800, "Esc")];
        let l = merge_keys(&ev, &st);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].start_ms, l[0].end_ms, l[0].text.as_str()), (1000, 1800, "F5"));
        assert_eq!((l[1].start_ms, l[1].end_ms, l[1].text.as_str()), (1800, 3000, "Esc"));
    }

    #[test]
    fn grupul_are_o_limita_si_ignora_etichetele_goale() {
        let st = OverlayStyle { key_max_merged: 3, ..Default::default() };
        let ev: Vec<InputEvent> = (0..5).map(|i| InputEvent::key(1000 + i * 100, format!("F{}", i + 1))).chain([InputEvent::key(1050, " \n ")]).collect();
        let l = merge_keys(&ev, &st);
        let texts: Vec<&str> = l.iter().map(|k| k.text.as_str()).collect();
        assert_eq!(texts, ["F1", "F1  F2", "F1  F2  F3", "F4", "F4  F5"]);
        assert_eq!(l[2].end_ms, 1300); // tăiat de grupul următor
                                       // două taste în aceeași sutime de secundă: starea intermediară de durată zero nu se scrie
        let l = merge_keys(&[InputEvent::key(1000, "A"), InputEvent::key(1003, "B")], &st);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].text, "A  B");
    }

    #[test]
    fn eticheta_sta_jos_pe_centru() {
        let s = ass_overlay(&[InputEvent::key(1500, "Ctrl+S")], 640, 360, 0, 0, &OverlayStyle::default());
        let d = dialogues(&s);
        assert_eq!(d.len(), 2);
        // font 20, cutie 34, margine 25 → centrul la y = 360 − 25 − 17 = 318
        assert!(d[0].starts_with("Dialogue: 0,0:00:01.50,0:00:02.70,Shape,") && d[0].contains("\\pos(320,318)") && d[0].contains("\\p1}m "), "{}", d[0]);
        assert!(d[1].starts_with("Dialogue: 1,0:00:01.50,0:00:02.70,Key,") && d[1].ends_with("}Ctrl+S"), "{}", d[1]);
        assert!(s.contains("Style: Key,DejaVu Sans,20,&H00FFFFFF,"));
    }

    #[test]
    fn fara_evenimente_scriptul_este_valid() {
        let s = ass_overlay(&[], 1280, 720, 0, 0, &OverlayStyle::default());
        assert!(s.starts_with("[Script Info]\n") && s.contains("[V4+ Styles]") && s.trim_end().ends_with("Effect, Text"));
        assert!(dialogues(&s).is_empty());
    }
}
