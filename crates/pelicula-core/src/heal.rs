// SPDX-License-Identifier: Apache-2.0
//! `guide-heal`: repară un ghid care s-a învechit fără să-l refaci întreg. Se reînregistrează doar porțiunea stricată;
//! `merge` păstrează pașii vechi dinainte, pune în loc pașii noi și păstrează pașii vechi de după, de la primul care
//! se potrivește cu ultimul pas nou.

use crate::guide::{same_step, Step};
use crate::tr;
use anyhow::{bail, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Old(usize),
    New(usize),
}

pub struct Healed {
    pub picks: Vec<Pick>,
    /// Pașii vechi înlocuiți, `de..=pana` (0-based).
    pub replaced: (usize, usize),
}

/// `from` = primul pas vechi stricat (0-based). `to` = ultimul pas vechi de înlocuit; lipsa lui înseamnă „până la
/// primul pas vechi care se potrivește cu ultimul pas nou”, iar dacă nu există, până la sfârșit.
pub fn merge(old: &[(Step, Option<String>)], new: &[(Step, Option<String>)], from: usize, to: Option<usize>) -> Result<Healed> {
    if new.is_empty() {
        bail!("{}", tr!("înregistrarea nouă nu are pași"));
    }
    if from >= old.len() {
        bail!("{}", tr!("pasul {} nu există în ghidul vechi ({} pași)", from + 1, old.len()));
    }
    let last = new.last().expect("nevidă");
    let to = match to {
        Some(t) if t < from || t >= old.len() => bail!("{}", tr!("interval de pași nevalid: {}–{}", from + 1, t + 1)),
        Some(t) => t,
        None => (from..old.len()).find(|&k| same_step(&old[k], last)).unwrap_or(old.len() - 1),
    };
    let mut picks: Vec<Pick> = (0..from).map(Pick::Old).collect();
    picks.extend((0..new.len()).map(Pick::New));
    picks.extend((to + 1..old.len()).map(Pick::Old));
    Ok(Healed { picks, replaced: (from, to) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::Kind;

    fn s(label: &str) -> (Step, Option<String>) {
        (Step { kind: Kind::Click, frame_t: 0.0, at: Some((1.0, 1.0)), keys: String::new() }, Some(label.into()))
    }

    fn v(l: &[&str]) -> Vec<(Step, Option<String>)> {
        l.iter().map(|x| s(x)).collect()
    }

    #[test]
    fn broken_middle_is_replaced_and_the_tail_is_kept() {
        let old = v(&["Deschide", "Fișier", "Salvare", "Închide"]);
        let new = v(&["Meniu", "Exportă", "Salvare"]);
        let h = merge(&old, &new, 1, None).unwrap();
        assert_eq!(h.replaced, (1, 2));
        assert_eq!(h.picks, vec![Pick::Old(0), Pick::New(0), Pick::New(1), Pick::New(2), Pick::Old(3)]);
    }

    #[test]
    fn without_a_matching_tail_everything_after_is_replaced() {
        let old = v(&["A", "B", "C"]);
        let h = merge(&old, &v(&["X"]), 1, None).unwrap();
        assert_eq!(h.picks, vec![Pick::Old(0), Pick::New(0)]);
    }

    #[test]
    fn explicit_range_wins() {
        let old = v(&["A", "B", "C", "D"]);
        let h = merge(&old, &v(&["X", "Y"]), 1, Some(1)).unwrap();
        assert_eq!(h.picks, vec![Pick::Old(0), Pick::New(0), Pick::New(1), Pick::Old(2), Pick::Old(3)]);
    }

    #[test]
    fn bad_input_is_refused() {
        let old = v(&["A", "B"]);
        assert!(merge(&old, &[], 0, None).is_err());
        assert!(merge(&old, &v(&["X"]), 5, None).is_err());
        assert!(merge(&old, &v(&["X"]), 1, Some(0)).is_err());
        assert!(merge(&old, &v(&["X"]), 0, Some(9)).is_err());
    }
}
