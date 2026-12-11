// SPDX-License-Identifier: Apache-2.0
//! `coach`: ghid în direct pe ecranul real. Citește ecranul la câteva secunde (OCR) și arată în terminal pasul la care
//! se află utilizatorul, după eticheta care trebuie să fie vizibilă. Nu mișcă mouse-ul și nu apasă nimic; doar
//! recunoaște ce se vede. Pașii fără etichetă (taste, clicuri fără text) se sar, deoarece ecranul nu-i poate confirma.

use crate::redact::Word;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Eticheta pasului curent s-a văzut: arată textul pasului (indice, text).
    Show(usize, String),
    /// Pasul `from` nu mai e pe ecran și următorul e: treci mai departe.
    Advance(usize, usize),
    /// Ultimul pas s-a văzut și a dispărut.
    Done,
}

pub struct Coach {
    labels: Vec<String>,
    texts: Vec<String>,
    cur: usize,
    shown: bool,
    done: bool,
}

fn visible(label: &str, words: &[Word]) -> bool {
    let have: std::collections::HashSet<String> = words.iter().map(|w| crate::search::fold(&w.text)).collect();
    let need: Vec<String> = label.split_whitespace().map(crate::search::fold).filter(|t| !t.is_empty()).collect();
    !need.is_empty() && need.iter().all(|t| have.contains(t))
}

impl Coach {
    /// `steps` = (etichetă, text) pentru pașii care au etichetă.
    pub fn new(steps: Vec<(String, String)>) -> Self {
        let (labels, texts) = steps.into_iter().unzip();
        Coach { labels, texts, cur: 0, shown: false, done: false }
    }

    pub fn current(&self) -> usize {
        self.cur
    }

    pub fn finished(&self) -> bool {
        self.done || self.labels.is_empty()
    }

    pub fn update(&mut self, words: &[Word]) -> Vec<Event> {
        let mut ev = Vec::new();
        if self.finished() {
            return ev;
        }
        let here = visible(&self.labels[self.cur], words);
        if here && !self.shown {
            self.shown = true;
            ev.push(Event::Show(self.cur, self.texts[self.cur].clone()));
            return ev;
        }
        if here {
            return ev;
        }
        // pasul curent nu se vede: a fost făcut (sau sărit) dacă se vede următorul
        if self.cur + 1 >= self.labels.len() {
            if self.shown {
                self.done = true;
                ev.push(Event::Done);
            }
            return ev;
        }
        if visible(&self.labels[self.cur + 1], words) {
            let from = self.cur;
            self.cur += 1;
            self.shown = true;
            ev.push(Event::Advance(from, self.cur));
            ev.push(Event::Show(self.cur, self.texts[self.cur].clone()));
        }
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(t: &str) -> Word {
        Word { text: t.into(), x: 0, y: 0, w: 10, h: 10, line: (0, 0, 0, 0) }
    }

    fn coach() -> Coach {
        Coach::new(vec![("Meniu".into(), "Clic pe Meniu".into()), ("Salvare".into(), "Clic pe Salvare".into()), ("Gata".into(), "Clic pe Gata".into())])
    }

    #[test]
    fn follows_the_steps_in_order_and_finishes() {
        let mut c = coach();
        assert!(c.update(&[w("altceva")]).is_empty());
        assert_eq!(c.update(&[w("MENIU"), w("x")]), vec![Event::Show(0, "Clic pe Meniu".into())]);
        assert!(c.update(&[w("Meniu")]).is_empty());
        assert_eq!(c.update(&[w("Salvare")]), vec![Event::Advance(0, 1), Event::Show(1, "Clic pe Salvare".into())]);
        assert_eq!(c.update(&[w("Gata")]), vec![Event::Advance(1, 2), Event::Show(2, "Clic pe Gata".into())]);
        assert!(c.update(&[w("Gata")]).is_empty());
        assert_eq!(c.update(&[w("nimic")]), vec![Event::Done]);
        assert!(c.finished() && c.update(&[w("Meniu")]).is_empty());
    }

    #[test]
    fn a_skipped_step_is_passed_over_only_one_at_a_time() {
        let mut c = coach();
        // se vede direct al doilea pas fără să fi fost văzut primul
        let e = c.update(&[w("Salvare")]);
        assert_eq!(e, vec![Event::Advance(0, 1), Event::Show(1, "Clic pe Salvare".into())]);
    }

    #[test]
    fn multi_word_labels_need_every_word_and_ignore_accents() {
        let mut c = Coach::new(vec![("Salvează fișier".into(), "t".into())]);
        assert!(c.update(&[w("Salveaza")]).is_empty());
        assert_eq!(c.update(&[w("Salveaza"), w("fisier")]).len(), 1);
    }

    #[test]
    fn no_labelled_steps_means_finished_from_the_start() {
        assert!(Coach::new(vec![]).finished());
    }
}
