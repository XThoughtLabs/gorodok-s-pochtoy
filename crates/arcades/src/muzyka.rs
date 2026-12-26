//! Музыка по ходу аркады: какой слой мелодии должен звучать.
//!
//! Правила сообщают только уровень, событием `muzyka`. Громкость слоёв
//! меняет тот, кто играет звук.
//!
//! - 0: звучит одна основа;
//! - 1: «получается», два успеха подряд без помощи; пропадает после промаха;
//! - 2: «почти готово», остался один предмет; держится до конца.

use crate::dogovor::Event;

pub const EV_MUZYKA: &str = "muzyka";

pub const OSNOVA: u32 = 0;
pub const POLUCHAETSYA: u32 = 1;
pub const POCHTI: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Muzyka {
    pub uroven: u32,
    /// Успехов подряд без помощи и без промахов.
    pub uspehov_podryad: u32,
}

impl Muzyka {
    /// До начала игры.
    pub const fn tishina() -> Self {
        Muzyka {
            uroven: OSNOVA,
            uspehov_podryad: 0,
        }
    }

    /// Начало игры. `tsel`: сколько предметов надо собрать.
    pub fn nachat(tsel: u32) -> (Self, Event) {
        let uroven = if tsel <= 1 { POCHTI } else { OSNOVA };
        let m = Muzyka {
            uroven,
            uspehov_podryad: 0,
        };
        (m, Event::new(EV_MUZYKA, uroven))
    }

    /// Предмет собран. `s_pomoshchyu`: это был облегчённый предмет.
    /// `ostalos`: сколько ещё собрать. Событие только при смене уровня.
    pub fn uspeh(&mut self, s_pomoshchyu: bool, ostalos: u32) -> Option<Event> {
        self.uspehov_podryad = if s_pomoshchyu { 0 } else { self.uspehov_podryad + 1 };
        let novyy = if ostalos == 0 {
            // Игра кончилась: дальше звучит финал, уровень не меняем.
            self.uroven
        } else if ostalos == 1 {
            POCHTI
        } else if self.uspehov_podryad >= 2 {
            POLUCHAETSYA
        } else {
            self.uroven
        };
        self.smenit(novyy)
    }

    /// Предмет упущен.
    pub fn promah(&mut self) -> Option<Event> {
        self.uspehov_podryad = 0;
        let novyy = if self.uroven == POLUCHAETSYA {
            OSNOVA
        } else {
            self.uroven
        };
        self.smenit(novyy)
    }

    fn smenit(&mut self, novyy: u32) -> Option<Event> {
        if novyy == self.uroven {
            return None;
        }
        self.uroven = novyy;
        Some(Event::new(EV_MUZYKA, novyy))
    }
}
