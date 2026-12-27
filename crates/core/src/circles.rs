//! Круги мини-игр: у каждого жителя их шесть, и открываются они кругами.
//!
//! Круг это по одной новой игре у каждого из шести жителей. Пока хоть у одного она не
//! пройдена, следующие закрыты у всех. Новая игра у одного жителя бывает раз в игровой
//! день. Пройденные можно повторять сколько угодно, круг от этого не двигается.
//!
//! Который идёт круг, отдельно не хранится: он виден по тому, кто сколько прошёл.

use crate::content::Resident;
use serde::{Deserialize, Serialize};

/// Мини-игр у каждого жителя.
pub const GAMES: u8 = 6;
/// Столько раз бросили новую игру, и рука показывает в ней каждый шаг.
const DROPS_UNTIL_HAND: u8 = 3;

/// Место на полке жителя.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Пройдена: можно играть ещё.
    Passed,
    /// Новая, её можно пройти сегодня.
    New,
    Locked,
}

/// Что горит над домом жителя на площади.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Здесь ждёт новая игра.
    Lantern,
    /// Новая игра откроется завтра: сегодня одна уже пройдена. Фонарик не горит.
    Tomorrow,
    /// В этом круге здесь уже сыграли.
    Star,
}

/// Кто что прошёл. Списки идут по порядку жителей [`Resident::ALL`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Circles {
    /// Сколько игр пройдено у жителя: они идут по порядку.
    passed: [u8; 6],
    /// Сколько раз пройдена каждая игра: от этого зависит её трудность.
    times: [[u8; GAMES as usize]; 6],
    /// Сколько раз подряд бросили новую игру жителя.
    drops: [u8; 6],
    /// У кого сегодня уже прошли новую игру.
    today: [bool; 6],
    /// Круг пройден, а праздника на площади ещё не было.
    party: bool,
    /// Взрослый открыл все игры сразу.
    pub open_all: bool,
}

impl Circles {
    /// Сколько кругов пройдено целиком.
    pub fn complete(&self) -> u8 {
        self.passed.into_iter().min().unwrap_or(0)
    }

    /// Сколько игр пройдено у этого жителя.
    pub fn passed(&self, r: Resident) -> u8 {
        self.passed[r.index()]
    }

    /// Все игры у всех пройдены.
    pub fn over(&self) -> bool {
        self.complete() >= GAMES
    }

    /// Кто ещё нужен кругу: у них новая игра в этом круге не пройдена.
    pub fn waiting(&self) -> Vec<Resident> {
        let mut all = Resident::ALL.to_vec();
        all.retain(|r| !self.over() && self.passed(*r) == self.complete());
        all
    }

    /// Кругу остался один этот житель.
    pub fn last_one(&self) -> Option<Resident> {
        match self.waiting()[..] {
            [r] => Some(r),
            _ => None,
        }
    }

    /// Новая игра жителя, которую можно пройти сегодня: её номер с единицы.
    pub fn new_game(&self, r: Resident) -> Option<u8> {
        let open = self.waiting().contains(&r) && !self.today[r.index()];
        open.then(|| self.passed(r) + 1)
    }

    /// Пора ли вечеру прийти раньше трёх заданий: круг ждёт одного Ленивца, а он днём спит.
    pub fn evening_for_lenivets(&self) -> bool {
        self.last_one() == Some(Resident::Lenivets) && self.new_game(Resident::Lenivets).is_some()
    }

    pub fn mark(&self, r: Resident) -> Mark {
        if self.new_game(r).is_some() {
            Mark::Lantern
        } else if self.waiting().contains(&r) {
            Mark::Tomorrow
        } else {
            Mark::Star
        }
    }

    /// Место игры `number` на полке.
    pub fn slot(&self, r: Resident, number: u8) -> Slot {
        if number <= self.passed(r) {
            Slot::Passed
        } else if self.new_game(r) == Some(number) {
            Slot::New
        } else {
            Slot::Locked
        }
    }

    /// Можно ли сейчас открыть эту игру.
    pub fn can_play(&self, r: Resident, number: u8) -> bool {
        let known = (1..=GAMES).contains(&number);
        known && (self.open_all || self.slot(r, number) != Slot::Locked)
    }

    /// Ступень трудности с нуля: растёт с каждым прохождением этой же игры. Слушаются её
    /// только первые игры: в новых трудность растёт от кона к кону и от круга к кругу.
    pub fn step(&self, r: Resident, number: u8) -> u8 {
        let i = usize::from(number.clamp(1, GAMES) - 1);
        self.times[r.index()][i].min(2)
    }

    /// Показывать ли рукой каждый шаг: новую игру уже несколько раз бросали.
    pub fn needs_hand(&self, r: Resident, number: u8) -> bool {
        number == self.passed(r) + 1 && self.drops[r.index()] >= DROPS_UNTIL_HAND
    }

    /// Игра пройдена. `true`, если она была новой и круг сдвинулся.
    pub fn pass(&mut self, r: Resident, number: u8) -> bool {
        let i = r.index();
        if !(1..=GAMES).contains(&number) {
            return false;
        }
        let times = &mut self.times[i][usize::from(number - 1)];
        *times = times.saturating_add(1);
        if self.new_game(r) != Some(number) {
            return false;
        }
        let before = self.complete();
        self.passed[i] = number;
        self.drops[i] = 0;
        self.today[i] = true;
        self.party |= self.complete() > before;
        true
    }

    /// Игру бросили на середине.
    pub fn drop(&mut self, r: Resident, number: u8) {
        if self.new_game(r) == Some(number) {
            let n = &mut self.drops[r.index()];
            *n = n.saturating_add(1);
        }
    }

    /// Настало утро: у каждого снова можно пройти новую игру.
    pub fn morning(&mut self) {
        self.today = [false; 6];
    }

    /// Круг пройден, и пора праздновать на площади.
    pub fn party_due(&self) -> bool {
        self.party
    }

    pub fn party_shown(&mut self) {
        self.party = false;
    }

    /// Взрослый открывает следующий круг: непройденные игры этого круга засчитаны, и новые
    /// можно проходить уже сегодня.
    pub fn open_next(&mut self) {
        for r in self.waiting() {
            self.passed[r.index()] += 1;
        }
        self.drops = [0; 6];
        self.today = [false; 6];
        self.party = false;
    }

    /// Какой круг откроет [`Circles::open_next`]; `None`, если открыты уже все.
    pub fn next_to_open(&self) -> Option<u8> {
        Some(self.complete() + 2).filter(|n| *n <= GAMES)
    }

    /// Приводит прочитанное к виду, который могла записать сама игра.
    pub fn tidy(&mut self) {
        let most = (self.complete() + 1).min(GAMES);
        for n in &mut self.passed {
            *n = (*n).min(most);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Resident::*;

    #[test]
    fn second_games_wait_until_every_first_one_is_passed() {
        let mut c = Circles::default();
        for (i, r) in Resident::ALL.into_iter().enumerate() {
            assert_eq!(c.new_game(r), Some(1));
            assert_eq!(c.mark(r), Mark::Lantern);
            assert_eq!(c.waiting().len(), 6 - i);
            assert!(!c.party_due());
            assert!(c.pass(r, 1));
            c.morning();
            if i < 5 {
                assert_eq!(c.new_game(r), None, "{r:?} ждёт остальных");
                assert_eq!(c.mark(r), Mark::Star);
                assert_eq!(c.slot(r, 1), Slot::Passed);
                assert_eq!(c.slot(r, 2), Slot::Locked);
                assert!(!c.can_play(r, 2));
            }
        }
        assert!(c.party_due());
        c.party_shown();
        assert!(!c.party_due());
        assert_eq!(c.complete(), 1);
        for r in Resident::ALL {
            assert_eq!(c.new_game(r), Some(2));
            assert_eq!(c.slot(r, 2), Slot::New);
            assert_eq!(c.slot(r, 3), Slot::Locked);
        }
    }

    #[test]
    fn one_new_game_a_day_at_each_house() {
        let mut c = Circles::default();
        for r in Resident::ALL {
            c.pass(r, 1);
        }
        // Круг закрылся сегодня же: у тех, кто сегодня играл, новая будет завтра.
        for r in Resident::ALL {
            assert_eq!(c.new_game(r), None);
            assert_eq!(c.mark(r), Mark::Tomorrow);
            assert!(!c.can_play(r, 2));
            assert!(c.can_play(r, 1), "повторять можно");
        }
        c.morning();
        assert_eq!(c.new_game(Kot), Some(2));
        assert!(c.pass(Kot, 2));
        assert_eq!(c.passed(Kot), 2);
    }

    #[test]
    fn playing_again_moves_nothing_but_the_difficulty() {
        let mut c = Circles::default();
        assert_eq!(c.step(Enot, 1), 0);
        assert!(c.pass(Enot, 1));
        for step in [1, 2, 2] {
            assert_eq!(c.step(Enot, 1), step);
            assert!(!c.pass(Enot, 1));
        }
        assert_eq!(c.passed(Enot), 1);
        assert!(!c.pass(Enot, 2), "вторая ещё закрыта");
        assert!(!c.pass(Enot, 0));
        assert!(!c.pass(Enot, 7));
        assert_eq!(c.passed(Enot), 1);
    }

    #[test]
    fn hand_helps_after_three_drops_and_only_in_the_new_game() {
        let mut c = Circles::default();
        for _ in 0..2 {
            c.drop(Belka, 1);
        }
        assert!(!c.needs_hand(Belka, 1));
        c.drop(Belka, 1);
        assert!(c.needs_hand(Belka, 1));
        assert!(!c.needs_hand(Kot, 1));
        c.pass(Belka, 1);
        assert!(!c.needs_hand(Belka, 1));
        c.drop(Belka, 1);
        c.drop(Belka, 2);
        assert!(!c.needs_hand(Belka, 2), "закрытую бросить нельзя");
    }

    #[test]
    fn evening_comes_early_only_for_lenivets_alone() {
        let mut c = Circles::default();
        for r in [Enot, Belka, Yozh, Kot] {
            assert!(!c.evening_for_lenivets());
            c.pass(r, 1);
        }
        assert_eq!(c.last_one(), None);
        c.pass(Drakonchik, 1);
        assert_eq!(c.last_one(), Some(Lenivets));
        assert!(c.evening_for_lenivets());
        c.pass(Lenivets, 1);
        assert!(!c.evening_for_lenivets());
        assert!(c.party_due());
    }

    #[test]
    fn adult_opens_the_next_circle_or_everything() {
        let mut c = Circles::default();
        c.pass(Enot, 1);
        c.open_next();
        assert_eq!(c.complete(), 1);
        assert!(Resident::ALL.iter().all(|r| c.new_game(*r) == Some(2)));
        assert!(!c.can_play(Kot, 6));
        c.open_all = true;
        assert!(c.can_play(Kot, 6));
        assert!(!c.can_play(Kot, 7));
        assert!(!c.pass(Kot, 6), "шестая не засчитана вместо второй");
        assert_eq!(c.passed(Kot), 1);
        for _ in 0..9 {
            c.open_next();
        }
        assert!(c.over());
        assert_eq!(c.waiting(), []);
        assert_eq!(c.last_one(), None);
        for r in Resident::ALL {
            assert_eq!(c.mark(r), Mark::Star);
            assert_eq!(c.new_game(r), None);
            assert_eq!(c.slot(r, 6), Slot::Passed);
        }
    }

    #[test]
    fn strange_save_is_put_in_order() {
        let mut c = Circles {
            passed: [9, 1, 0, 3, 1, 0],
            ..Circles::default()
        };
        c.tidy();
        assert_eq!(c.passed, [1, 1, 0, 1, 1, 0]);
        let mut c = Circles {
            passed: [200; 6],
            ..Circles::default()
        };
        c.tidy();
        assert!(c.over());
        assert_eq!(c.passed, [6; 6]);
    }
}
