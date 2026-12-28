//! «Пирог для гостей»: каждому гостю по кусочку.

use super::{
    missed, place, place_index, shuffle, target, Rounds, Turn, EMPTY_HAND, NEXT_ROUND, TAKEN,
};
use crate::content::Resident;
use contract::{codes, Action, Event, Game, Rng, Status, Target, TargetId};

/// Пирог: одна цель, кусочек берут с него.
pub const PIE: TargetId = TargetId(100);
/// Где стоит пирог: середина цели и размер.
pub const PIE_AT: (i32, i32) = (1535, 700);
const PIE_W: i32 = 230;
const PIE_H: i32 = 180;
const GUEST_W: i32 = 170;
const GUEST_H: i32 = 250;
const GUESTS_Y: i32 = 455;

fn column(i: usize, count: usize) -> i32 {
    const MIDDLE: i32 = 785;
    const APART: i32 = 212;
    MIDDLE + APART * (2 * i as i32 + 1 - count as i32) / 2
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guest {
    pub who: Resident,
    /// Середина гостя над столом.
    pub at: (i32, i32),
    pub served: bool,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub guests: Vec<Guest>,
    /// Кусочек уже взят.
    pub held: bool,
}

#[derive(Clone, Debug)]
pub struct Pie {
    pub(super) rounds: Rounds,
    guests: usize,
    view: View,
}

impl Pie {
    pub fn new(round: u8) -> Pie {
        Pie {
            rounds: Rounds::new(round),
            guests: 2,
            view: View::default(),
        }
    }

    fn deal(&mut self) {
        let count = self.guests;
        self.view = self.rounds.deal(|rng, _| {
            let mut who: Vec<Resident> = Resident::ALL
                .into_iter()
                .filter(|r| *r != Resident::Kot)
                .collect();
            shuffle(&mut who, rng);
            View {
                guests: who
                    .into_iter()
                    .take(count)
                    .enumerate()
                    .map(|(i, who)| Guest {
                        who,
                        at: (column(i, count), GUESTS_Y),
                        served: false,
                    })
                    .collect(),
                held: false,
            }
        });
    }

    fn take(&mut self) -> Vec<Event> {
        self.view.held = true;
        vec![Event::new(TAKEN)]
    }

    fn give(&mut self, i: usize) -> Vec<Event> {
        if !self.view.held {
            return vec![Event::with(EMPTY_HAND, i as i32)];
        }
        if self.view.guests[i].served {
            // Кусочек остаётся в руке: ждёт того, кому ещё не досталось.
            return vec![missed(self.rounds.miss(), i as i32)];
        }
        self.view.held = false;
        self.view.guests[i].served = true;
        self.rounds.hit();
        let count = self.view.guests.iter().filter(|g| g.served).count();
        let mut out = vec![Event::with(codes::CORRECT, count as i32)];
        if count == self.view.guests.len() {
            out.push(self.rounds.done());
        }
        out
    }
}

impl Game for Pie {
    type View = View;

    fn start(&mut self, difficulty: u8, _tuning: &str, rng: &mut dyn Rng) -> Vec<Event> {
        self.rounds.seed = rng.next_u32();
        self.guests = 2 + difficulty.min(3) as usize;
        self.deal();
        Vec::new()
    }

    fn act(&mut self, action: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        if !self.rounds.live() {
            return Vec::new();
        }
        let guests = self.view.guests.len();
        match action {
            Action::Target(PIE) => self.take(),
            Action::Target(id) => match place_index(id, guests) {
                Some(i) => self.give(i),
                None => Vec::new(),
            },
            Action::Transfer { from: PIE, to } => match place_index(to, guests) {
                Some(i) => {
                    let mut out = self.take();
                    out.extend(self.give(i));
                    out
                }
                None => Vec::new(),
            },
            Action::Transfer { .. } => Vec::new(),
        }
    }

    fn step(&mut self, _rng: &mut dyn Rng) -> Vec<Event> {
        match self.rounds.step() {
            Some(Turn::Next) => {
                self.deal();
                vec![Event::new(NEXT_ROUND)]
            }
            Some(Turn::Finished) => vec![Event::new(codes::FINISHED)],
            None => Vec::new(),
        }
    }

    fn targets(&self) -> Vec<Target> {
        if !self.rounds.live() {
            return Vec::new();
        }
        let guests = self.view.guests.iter().enumerate();
        std::iter::once(target(PIE, PIE_AT, PIE_W, PIE_H))
            .chain(guests.map(|(i, g)| target(place(i), g.at, GUEST_W, GUEST_H)))
            .collect()
    }

    fn hint(&self) -> Option<TargetId> {
        if !self.rounds.live() {
            return None;
        }
        if self.view.held {
            self.view.guests.iter().position(|g| !g.served).map(place)
        } else {
            Some(PIE)
        }
    }

    fn view(&self) -> &View {
        &self.view
    }

    fn status(&self) -> Status {
        self.rounds.status()
    }
}

#[cfg(test)]
mod tests {
    use super::super::item;
    use super::*;
    use contract::rng::Xorshift32;

    #[test]
    fn guests_are_different_heroes_and_the_host_is_not_among_them() {
        assert_eq!(PIE, item(0));
        for difficulty in 0..4 {
            for seed in 1..40 {
                let mut g = Pie::new(0);
                g.start(difficulty, "", &mut Xorshift32::new(seed));
                let mut who: Vec<_> = g.view().guests.iter().map(|g| g.who.index()).collect();
                assert_eq!(who.len(), 2 + difficulty as usize);
                who.sort_unstable();
                who.dedup();
                assert_eq!(who.len(), 2 + difficulty as usize);
                assert!(!who.contains(&Resident::Kot.index()));
            }
        }
    }

    #[test]
    fn second_piece_for_the_same_guest_is_a_soft_miss_and_the_piece_waits() {
        let rng = &mut Xorshift32::new(3);
        let mut g = Pie::new(0);
        g.start(1, "", rng);
        assert_eq!(g.act(Action::Target(place(0)), rng)[0].code, EMPTY_HAND);
        g.act(Action::Target(PIE), rng);
        assert_eq!(
            g.act(Action::Target(place(0)), rng),
            [Event::with(codes::CORRECT, 1)]
        );
        g.act(Action::Target(PIE), rng);
        assert_eq!(
            g.act(Action::Target(place(0)), rng)[0].code,
            codes::SOFT_MISS
        );
        assert!(g.view().held);
        assert_eq!(
            g.act(Action::Target(place(1)), rng),
            [Event::with(codes::CORRECT, 2)]
        );
    }
}
