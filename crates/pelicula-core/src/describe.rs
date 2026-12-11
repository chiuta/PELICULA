// SPDX-License-Identifier: Apache-2.0
//! Descriere pentru persoane care nu văd ecranul: din indexul OCR (`pelicula index`) și din jurnalul de clicuri/taste se
//! scrie o pistă WebVTT cu ce se schimbă pe ecran („text nou: …”, „clic la …% din lățime…”, „se apasă …”).
//!
//! Limite, spuse deschis: nu există model de vedere; descrierea se bazează doar pe textul citit de OCR și pe poziții,
//! deci ignoră imaginile, culorile și grafica, iar OCR-ul poate greși. Textul sensibil (e-mail, carduri, chei) a fost
//! deja scos din index. Descrierea e un ajutor, nu un înlocuitor al unei descrieri scrise de om.

use crate::search::Frame;
use crate::tr;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub t: f64,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Clic: poziția în procente din lățimea și înălțimea clipului.
    Click {
        x_pct: u32,
        y_pct: u32,
        right: bool,
    },
    Keys(String),
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(crate::search::fold).filter(|w| w.chars().count() >= 3).collect()
}

/// Descrierile schimbărilor de text dintre cadre consecutive.
pub fn screen_changes(frames: &[Frame]) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    let mut prev: HashSet<String> = HashSet::new();
    for (i, f) in frames.iter().enumerate() {
        let cur_words = words(&f.text);
        let cur: HashSet<String> = cur_words.iter().cloned().collect();
        if cur.is_empty() {
            prev = cur;
            continue;
        }
        let new: Vec<&str> = f.text.split_whitespace().filter(|w| cur.contains(&crate::search::fold(w)) && !prev.contains(&crate::search::fold(w))).collect();
        let inter = cur.intersection(&prev).count();
        let union = cur.union(&prev).count().max(1);
        let similarity = inter as f64 / union as f64;
        let snippet: String = new.iter().take(10).copied().collect::<Vec<_>>().join(" ");
        if i == 0 || prev.is_empty() {
            out.push((f.t, tr!("Pe ecran: {}", snippet)));
        } else if similarity < 0.3 && new.len() >= 3 {
            out.push((f.t, tr!("Ecranul se schimbă complet: {}", snippet)));
        } else if new.len() >= 3 {
            out.push((f.t, tr!("Text nou: {}", snippet)));
        }
        prev = cur;
    }
    out
}

pub fn event_text(e: &Event) -> String {
    match &e.what {
        What::Click { x_pct, y_pct, right: false } => tr!("Clic la {}% din lățime, {}% din înălțime", x_pct, y_pct),
        What::Click { x_pct, y_pct, right: true } => tr!("Clic dreapta la {}% din lățime, {}% din înălțime", x_pct, y_pct),
        What::Keys(k) => tr!("Se apasă {}", k),
    }
}

/// Toate replicile în ordine cronologică; o schimbare de ecran și o acțiune în aceeași secundă se păstrează ambele.
pub fn cues(frames: &[Frame], events: &[Event]) -> Vec<(f64, String)> {
    let mut v = screen_changes(frames);
    v.extend(events.iter().filter(|e| e.t.is_finite()).map(|e| (e.t, event_text(e))));
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

fn ts(t: f64) -> String {
    let ms = (t.max(0.0) * 1000.0).round() as u64;
    format!("{:02}:{:02}:{:02}.{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

/// WebVTT; fiecare replică ține până la următoarea (cel mult 6 s), ca un cititor de ecran să nu se încurce.
pub fn webvtt(cues: &[(f64, String)], duration: f64) -> String {
    let mut s = String::from("WEBVTT\n\n");
    for (i, (t, text)) in cues.iter().enumerate() {
        let end = cues.get(i + 1).map(|c| c.0).unwrap_or(duration).min(t + 6.0).max(t + 0.5);
        let clean = text.replace("-->", "->").replace(['<', '>', '&'], "");
        s.push_str(&format!("{}\n{} --> {}\n{}\n\n", i + 1, ts(*t), ts(end), clean));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(t: f64, s: &str) -> Frame {
        Frame { t, text: s.into() }
    }

    #[test]
    fn detects_new_text_and_full_changes_and_ignores_small_noise() {
        let frames = vec![
            f(0.0, "Fisier Editare Vizualizare Ajutor"),
            f(2.0, "Fisier Editare Vizualizare Ajutor"),
            f(4.0, "Fisier Editare Vizualizare Ajutor Salvare reusita document nou"),
            f(6.0, "Setari Retea Securitate Conturi Utilizatori Parola"),
            f(8.0, "Setari Retea Securitate Conturi Utilizatori Parola ab"),
        ];
        let c = screen_changes(&frames);
        assert_eq!(c.len(), 3, "{c:?}");
        assert!(c[0].1.contains("Fisier"));
        assert!(c[1].0 == 4.0 && c[1].1.contains("Salvare"));
        assert!(c[2].0 == 6.0 && c[2].1.contains("Setari"));
    }

    #[test]
    fn webvtt_is_valid_and_escapes_markup() {
        let v = webvtt(&[(1.0, "a --> <b>".into()), (3.0, "doi".into())], 10.0);
        assert!(v.starts_with("WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.000\n"));
        assert!(!v.contains("<b>") && v.matches("-->").count() == 2);
        assert!(v.contains("00:00:03.000 --> 00:00:09.000"));
    }

    #[test]
    fn click_and_key_events_are_merged_in_time_order() {
        let ev = vec![Event { t: 5.0, what: What::Keys("Ctrl+S".into()) }, Event { t: 1.0, what: What::Click { x_pct: 10, y_pct: 20, right: false } }];
        let c = cues(&[f(3.0, "Fisier Editare Vizualizare")], &ev);
        assert_eq!(c.iter().map(|x| x.0).collect::<Vec<_>>(), vec![1.0, 3.0, 5.0]);
    }
}
