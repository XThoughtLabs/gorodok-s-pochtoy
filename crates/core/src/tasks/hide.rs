//! «Где кузнечик?»: один из кустов дрожит и стрекочет, его надо найти.

use super::{item, item_index, missed, target, Rounds, Turn, NEXT_ROUND, RUSTLE};
use contract::{codes, Action, Event, Game, Rng, Status, Target, TargetId, STEPS_PER_SECOND};

/// Первый раз куст дрожит почти сразу, потом через каждые столько шагов.
const FIRST_RUSTLE: u32 = STEPS_PER_SECOND;
const RUSTLE_EVERY: u32 = 5 * STEPS_PER_SECOND / 2;
/// Размер куста-цели.
pub const BUSH: i32 = 210;

/// Середины кустов: сначала дальний ряд, потом ближний.
fn spots(count: usize) -> &'static [(i32, i32)] {
    match count {
        3 => &[(910, 590), (680, 860), (1140, 860)],
        4 => &[(785, 590), (1035, 590), (660, 860), (1160, 860)],
        _ => &[(785, 590), (1035, 590), (660, 860), (910, 860), (1160, 860)],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bush {
    /// Середина куста.
    pub at: (i32, i32),
    /// Сюда уже нажимали, тут только листик.
    pub checked: bool,
}

#[derive(Clone, Debug)]
pub struct View {
    pub bushes: Vec<Bush>,
    /// В каком кусте кузнечик.
    pub secret: usize,
    pub found: bool,
    /// Сколько шагов назад куст с кузнечиком дрогнул.
    pub rustle: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct Hide {
    pub(super) rounds: Rounds,
    bushes: usize,
    /// Шагов до следующего шороха.
    wait: u32,
    view: View,
}

impl Hide {
    pub fn new(round: u8) -> Hide {
        Hide {
            rounds: Rounds::new(round),
            bushes: 3,
            wait: FIRST_RUSTLE,
            view: View {
                bushes: Vec::new(),
                secret: 0,
                found: false,
                rustle: None,
            },
        }
    }

    fn deal(&mut self) {
        let count = self.bushes;
        // Два раза подряд в одном кусте кузнечик не сидит.
        let secret = self.rounds.deal(|rng, before: Option<usize>| match before {
            None => rng.below(count as u32) as usize,
            Some(b) => (b + 1 + rng.below(count as u32 - 1) as usize) % count,
        });
        self.wait = FIRST_RUSTLE;
        self.view = View {
            bushes: spots(count)
                .iter()
                .map(|&at| Bush { at, checked: false })
                .collect(),
            secret,
            found: false,
            rustle: None,
        };
    }
}

impl Game for Hide {
    type View = View;

    fn start(&mut self, difficulty: u8, _tuning: &str, rng: &mut dyn Rng) -> Vec<Event> {
        self.rounds.seed = rng.next_u32();
        self.bushes = 3 + difficulty.min(2) as usize;
        self.deal();
        Vec::new()
    }

    fn act(&mut self, action: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        let Action::Target(id) = action else {
            return Vec::new();
        };
        let Some(i) = item_index(id, self.bushes).filter(|_| self.rounds.live()) else {
            return Vec::new();
        };
        if i != self.view.secret {
            self.view.bushes[i].checked = true;
            let hint = self.rounds.miss();
            return vec![missed(hint, i as i32)];
        }
        self.view.found = true;
        self.view.rustle = None;
        self.rounds.hit();
        vec![Event::with(codes::CORRECT, i as i32), self.rounds.done()]
    }

    fn step(&mut self, _rng: &mut dyn Rng) -> Vec<Event> {
        match self.rounds.step() {
            Some(Turn::Next) => {
                self.deal();
                return vec![Event::new(NEXT_ROUND)];
            }
            Some(Turn::Finished) => return vec![Event::new(codes::FINISHED)],
            None => {}
        }
        if !self.rounds.live() {
            return Vec::new();
        }
        if let Some(age) = &mut self.view.rustle {
            *age += 1;
        }
        self.wait -= 1;
        if self.wait > 0 {
            return Vec::new();
        }
        self.wait = RUSTLE_EVERY;
        self.view.rustle = Some(0);
        vec![Event::with(RUSTLE, self.view.secret as i32)]
    }

    fn targets(&self) -> Vec<Target> {
        if !self.rounds.live() {
            return Vec::new();
        }
        self.view
            .bushes
            .iter()
            .enumerate()
            .map(|(i, b)| target(item(i), b.at, BUSH, BUSH))
            .collect()
    }

    fn hint(&self) -> Option<TargetId> {
        self.rounds.live().then(|| item(self.view.secret))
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
    use super::*;
    use contract::rng::Xorshift32;

    fn started(difficulty: u8, seed: u32) -> Hide {
        let mut g = Hide::new(0);
        g.start(difficulty, "", &mut Xorshift32::new(seed));
        g
    }

    #[test]
    fn bushes_grow_from_three_to_five() {
        for (difficulty, count) in [(0, 3), (1, 4), (2, 5), (9, 5)] {
            assert_eq!(started(difficulty, 1).targets().len(), count);
        }
    }

    #[test]
    fn only_the_right_bush_rustles_and_it_does_so_soon_and_again() {
        let mut g = started(2, 77);
        let mut at = Vec::new();
        for step in 1..=FIRST_RUSTLE + 2 * RUSTLE_EVERY {
            for e in g.step(&mut Xorshift32::new(1)) {
                assert_eq!(e, Event::with(RUSTLE, g.view().secret as i32));
                at.push(step);
            }
        }
        assert_eq!(
            at,
            [
                FIRST_RUSTLE,
                FIRST_RUSTLE + RUSTLE_EVERY,
                FIRST_RUSTLE + 2 * RUSTLE_EVERY
            ]
        );
    }

    #[test]
    fn grasshopper_changes_the_bush_every_round() {
        for seed in 1..60 {
            let mut g = started(0, seed);
            let mut before = None;
            for _ in 0..3 {
                assert_ne!(Some(g.view().secret), before);
                before = Some(g.view().secret);
                g.act(
                    Action::Target(item(g.view().secret)),
                    &mut Xorshift32::new(1),
                );
                for _ in 0..200 {
                    g.step(&mut Xorshift32::new(1));
                }
            }
        }
    }
}
