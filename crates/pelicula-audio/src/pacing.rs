// SPDX-License-Identifier: Apache-2.0
//! Aritmetica ritmului: câte cadre trebuie trimise ca fluxul să țină pasul cu ceasul.

use std::time::Duration;

/// Câte cadre trebuie să fi fost trimise în total după `elapsed` de la conectare.
pub fn frames_due(elapsed: Duration, sample_rate: u32) -> u64 {
    let total = elapsed.as_nanos() * u128::from(sample_rate) / 1_000_000_000;
    u64::try_from(total).unwrap_or(u64::MAX)
}

/// Durata a `frames` cadre.
pub fn frames_to_duration(frames: u64, sample_rate: u32) -> Duration {
    if sample_rate == 0 {
        return Duration::ZERO;
    }
    let nanos = u128::from(frames) * 1_000_000_000 / u128::from(sample_rate);
    Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
}

/// Ce se trimite la un pas: întâi liniștea, apoi cadrele din tampon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickPlan {
    /// Cadre de liniște, trimise înaintea celor din tampon.
    pub silence: u64,
    /// Cadre luate din tampon.
    pub from_ring: u64,
}

/// Planul unui pas.
///
/// * `due` — cadre datorate până acum ([`frames_due`]); `sent` — cadre deja trimise;
/// * `available` — cadre aflate în tampon;
/// * `slack` — cât poate rămâne fluxul în urmă înainte de a insera liniște (acoperă
///   livrarea în pachete a producătorului).
///
/// Nu se trimite niciodată peste `due`. Dacă tamponul nu acoperă golul și lipsa
/// depășește `slack`, toată lipsa se umple cu liniște, pusă *înaintea* datelor:
/// cadrele din tampon sunt cele mai recente și trebuie să se termine „acum”.
pub fn plan_tick(due: u64, sent: u64, available: u64, slack: u64) -> TickPlan {
    let deficit = due.saturating_sub(sent);
    let from_ring = available.min(deficit);
    let missing = deficit - from_ring;
    let silence = if missing > slack { missing } else { 0 };
    TickPlan { silence, from_ring }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cadre_datorate() {
        assert_eq!(frames_due(Duration::ZERO, 48_000), 0);
        assert_eq!(frames_due(Duration::from_secs(1), 48_000), 48_000);
        assert_eq!(frames_due(Duration::from_millis(10), 44_100), 441);
        assert_eq!(frames_due(Duration::from_nanos(20_832), 48_000), 0); // sub un cadru
        assert_eq!(frames_due(Duration::from_secs(36_000), 192_000), 6_912_000_000);
    }

    #[test]
    fn durata_cadrelor() {
        assert_eq!(frames_to_duration(48_000, 48_000), Duration::from_secs(1));
        assert_eq!(frames_to_duration(441, 44_100), Duration::from_millis(10));
        assert_eq!(frames_to_duration(1, 0), Duration::ZERO);
    }

    #[test]
    fn producator_in_timp_real() {
        // Tamponul acoperă tot golul: fără liniște.
        assert_eq!(plan_tick(1_000, 520, 480, 4_800), TickPlan { silence: 0, from_ring: 480 });
        // Tamponul are mai mult decât golul: nu se trimite în avans.
        assert_eq!(plan_tick(1_000, 520, 2_000, 4_800), TickPlan { silence: 0, from_ring: 480 });
    }

    #[test]
    fn intarziere_mica_se_tolereaza() {
        assert_eq!(plan_tick(10_000, 9_000, 0, 4_800), TickPlan { silence: 0, from_ring: 0 });
        assert_eq!(plan_tick(10_000, 5_200, 0, 4_800), TickPlan { silence: 0, from_ring: 0 });
        assert_eq!(plan_tick(10_000, 5_000, 300, 4_800), TickPlan { silence: 0, from_ring: 300 });
    }

    #[test]
    fn liniste_cand_producatorul_tace() {
        // Lipsa depășește toleranța: se umple în întregime.
        assert_eq!(plan_tick(10_000, 5_199, 0, 4_800), TickPlan { silence: 4_801, from_ring: 0 });
        // Cu date puține în tampon: liniștea acoperă restul.
        assert_eq!(plan_tick(20_000, 5_000, 1_000, 4_800), TickPlan { silence: 14_000, from_ring: 1_000 });
    }

    #[test]
    fn golire_finala_fara_toleranta() {
        assert_eq!(plan_tick(1_000, 900, 30, 0), TickPlan { silence: 70, from_ring: 30 });
        assert_eq!(plan_tick(1_000, 1_000, 30, 0), TickPlan { silence: 0, from_ring: 0 });
    }

    #[test]
    fn nimic_daca_s_a_trimis_deja_destul() {
        assert_eq!(plan_tick(1_000, 1_200, 500, 0), TickPlan { silence: 0, from_ring: 0 });
    }

    #[test]
    fn totalul_urmareste_ceasul() {
        // Simulare: producător care tace între 1 s și 2 s; pași de 10 ms.
        let (rate, slack) = (48_000u64, 4_800u64);
        let (mut sent, mut ring, mut silence) = (0u64, 0u64, 0u64);
        for step in 1..=300u64 {
            if !(100..200).contains(&step) {
                ring += 480;
            }
            let p = plan_tick(step * rate / 100, sent, ring, slack);
            ring -= p.from_ring;
            sent += p.silence + p.from_ring;
            silence += p.silence;
        }
        let p = plan_tick(3 * rate, sent, ring, 0);
        sent += p.silence + p.from_ring;
        silence += p.silence;
        assert_eq!(sent, 3 * rate);
        assert_eq!(silence, rate); // exact secunda de tăcere
    }
}
