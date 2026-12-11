// SPDX-License-Identifier: Apache-2.0
//! `audiodescriere`: o voce suplimentară care spune, la fiecare pas, ce se face și în ce parte a ecranului, pentru
//! persoane care nu văd imaginea. Textul vine din eticheta OCR de sub clic și din poziția clicului; elementele doar
//! grafice, fără text, nu pot fi descrise (spus și în rezultat).

use crate::guide::{step_text, Step};
use crate::narrate::Cue;
use crate::tr;

fn third(v: f64, size: f64) -> usize {
    if size.is_nan() || size <= 0.0 || !v.is_finite() {
        return 1;
    }
    ((v / size * 3.0).floor() as isize).clamp(0, 2) as usize
}

/// Zona ecranului ca două cuvinte: rândul (sus/mijloc/jos) și coloana (stânga/centru/dreapta).
pub fn place(at: (f64, f64), screen: (f64, f64)) -> (String, String) {
    let rows = [tr!("sus"), tr!("la mijloc"), tr!("jos")];
    let cols = [tr!("în stânga"), tr!("în centru"), tr!("în dreapta")];
    (rows[third(at.1, screen.1)].clone(), cols[third(at.0, screen.0)].clone())
}

/// O replică pe pas, la momentul cadrului pasului. Pașii cu clic primesc și zona; cei cu taste doar textul.
pub fn cues(steps: &[(Step, Option<String>)], screen: (f64, f64)) -> Vec<Cue> {
    let n = steps.len();
    steps
        .iter()
        .enumerate()
        .map(|(i, (s, label))| {
            let mut t = tr!("Pasul {} din {}.", i + 1, n);
            t.push(' ');
            t.push_str(&step_text(s, label.as_deref()));
            if !t.ends_with(['.', '!', '?']) {
                t.push('.');
            }
            if let Some(at) = s.at {
                let (r, c) = place(at, screen);
                t.push(' ');
                t.push_str(&tr!("Zona clicului: {}, {}.", r, c));
            }
            Cue { t: s.frame_t, text: t }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::Kind;

    fn click(x: f64, y: f64) -> (Step, Option<String>) {
        (Step { kind: Kind::Click, frame_t: 1.0, at: Some((x, y)), keys: String::new() }, Some("Salvare".into()))
    }

    #[test]
    fn corners_and_edges_map_to_the_nine_zones() {
        let s = (900.0, 600.0);
        assert_eq!(place((0.0, 0.0), s), (tr!("sus"), tr!("în stânga")));
        assert_eq!(place((450.0, 300.0), s), (tr!("la mijloc"), tr!("în centru")));
        assert_eq!(place((899.0, 599.0), s), (tr!("jos"), tr!("în dreapta")));
        assert_eq!(place((5000.0, -4.0), s), (tr!("sus"), tr!("în dreapta")));
        assert_eq!(place((1.0, 1.0), (0.0, 0.0)), (tr!("la mijloc"), tr!("în centru")));
    }

    #[test]
    fn click_steps_get_a_zone_and_key_steps_do_not() {
        let key = (Step { kind: Kind::Keys, frame_t: 2.0, at: None, keys: "Ctrl+S".into() }, None);
        let c = cues(&[click(10.0, 10.0), key], (300.0, 300.0));
        assert_eq!(c.len(), 2);
        assert!(c[0].text.contains(&tr!("Zona clicului: {}, {}.", tr!("sus"), tr!("în stânga"))));
        assert!(!c[1].text.contains(&tr!("Zona clicului: {}, {}.", tr!("sus"), tr!("în stânga"))));
        assert!(c[1].text.contains("Ctrl+S"));
    }
}
