//! «Орехи по корзинкам»: взять орех и положить в корзинку с такой же картинкой.

use super::{
    item, item_index, missed, place, place_index, shuffle, target, Rounds, Turn, EMPTY_HAND,
    NEXT_ROUND, TAKEN,
};
use contract::{codes, Action, Event, Game, Rng, Status, Target, TargetId};

/// Видов орехов всего: грецкий, лесной, шишка, жёлудь.
pub const KINDS: u8 = 4;
/// Ступень: сколько корзинок и сколько орехов.
const STEPS: [(usize, usize); 3] = [(2, 3), (3, 4), (4, 4)];
const SIZE: i32 = 160;
const NUTS_Y: i32 = 440;
const BASKETS_Y: i32 = 800;
const BASKET_H: i32 = 210;

/// Середина места номер `i` из `count` в ряду.
fn column(i: usize, count: usize) -> i32 {
    const MIDDLE: i32 = 970;
    const APART: i32 = 220;
    MIDDLE + APART * (2 * i as i32 + 1 - count as i32) / 2
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nut {
    pub kind: u8,
    /// Где лежит, пока не убран: середина.
    pub at: (i32, i32),
    /// В какой корзинке.
    pub basket: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub nuts: Vec<Nut>,
    /// Вид орехов каждой корзинки.
    pub baskets: Vec<u8>,
    /// Какой орех взят.
    pub held: Option<usize>,
}

impl View {
    pub fn basket_at(&self, i: usize) -> (i32, i32) {
        (column(i, self.baskets.len()), BASKETS_Y)
    }
}

#[derive(Clone, Debug)]
pub struct Nuts {
    pub(super) rounds: Rounds,
    step: usize,
    view: View,
}

impl Nuts {
    pub fn new(round: u8) -> Nuts {
        Nuts {
            rounds: Rounds::new(round),
            step: 0,
            view: View::default(),
        }
    }

    fn deal(&mut self) {
        let (baskets, nuts) = STEPS[self.step];
        self.view = self.rounds.deal(|rng, _| {
            let mut kinds: Vec<u8> = (0..KINDS).collect();
            shuffle(&mut kinds, rng);
            kinds.truncate(baskets);
            // Пустых корзинок не остаётся: сначала по одному ореху в каждую.
            let mut dealt = kinds.clone();
            while dealt.len() < nuts {
                dealt.push(kinds[rng.below(baskets as u32) as usize]);
            }
            shuffle(&mut dealt, rng);
            View {
                nuts: dealt
                    .iter()
                    .enumerate()
                    .map(|(i, &kind)| Nut {
                        kind,
                        at: (column(i, nuts), NUTS_Y),
                        basket: None,
                    })
                    .collect(),
                baskets: kinds,
                held: None,
            }
        });
    }

    fn take(&mut self, i: usize) -> Vec<Event> {
        self.view.held = Some(i);
        vec![Event::with(TAKEN, self.view.nuts[i].kind as i32)]
    }

    fn put(&mut self, b: usize) -> Vec<Event> {
        let Some(i) = self.view.held else {
            return vec![Event::new(EMPTY_HAND)];
        };
        if self.view.nuts[i].kind != self.view.baskets[b] {
            let hint = self.rounds.miss();
            // С подсказкой орех остаётся в руке: светится корзинка, куда его положить.
            if !hint {
                self.view.held = None;
            }
            return vec![missed(hint, b as i32)];
        }
        self.view.held = None;
        self.view.nuts[i].basket = Some(b);
        self.rounds.hit();
        let mut out = vec![Event::with(codes::CORRECT, i as i32)];
        if self.view.nuts.iter().all(|n| n.basket.is_some()) {
            out.push(self.rounds.done());
        }
        out
    }

    fn free_nut(&self, id: TargetId) -> Option<usize> {
        item_index(id, self.view.nuts.len()).filter(|&i| self.view.nuts[i].basket.is_none())
    }
}

impl Game for Nuts {
    type View = View;

    fn start(&mut self, difficulty: u8, _tuning: &str, rng: &mut dyn Rng) -> Vec<Event> {
        self.rounds.seed = rng.next_u32();
        self.step = (difficulty as usize).min(STEPS.len() - 1);
        self.deal();
        Vec::new()
    }

    fn act(&mut self, action: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        if !self.rounds.live() {
            return Vec::new();
        }
        let baskets = self.view.baskets.len();
        match action {
            Action::Target(id) => {
                if let Some(i) = self.free_nut(id) {
                    self.take(i)
                } else if let Some(b) = place_index(id, baskets) {
                    self.put(b)
                } else {
                    Vec::new()
                }
            }
            Action::Transfer { from, to } => {
                let (Some(i), Some(b)) = (self.free_nut(from), place_index(to, baskets)) else {
                    return Vec::new();
                };
                let mut out = self.take(i);
                out.extend(self.put(b));
                out
            }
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
        let v = &self.view;
        let nuts = v
            .nuts
            .iter()
            .enumerate()
            .filter(|(_, n)| n.basket.is_none());
        nuts.map(|(i, n)| target(item(i), n.at, SIZE, SIZE))
            .chain((0..v.baskets.len()).map(|b| target(place(b), v.basket_at(b), SIZE, BASKET_H)))
            .collect()
    }

    fn hint(&self) -> Option<TargetId> {
        if !self.rounds.live() {
            return None;
        }
        let v = &self.view;
        match v.held {
            Some(i) => v
                .baskets
                .iter()
                .position(|&k| k == v.nuts[i].kind)
                .map(place),
            None => v.nuts.iter().position(|n| n.basket.is_none()).map(item),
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
    use super::*;
    use contract::rng::Xorshift32;

    #[test]
    fn every_basket_gets_a_nut_and_every_nut_has_its_basket() {
        for (difficulty, (baskets, nuts)) in STEPS.into_iter().enumerate() {
            for seed in 1..50 {
                let mut g = Nuts::new(0);
                g.start(difficulty as u8, "", &mut Xorshift32::new(seed));
                let v = g.view();
                assert_eq!((v.baskets.len(), v.nuts.len()), (baskets, nuts));
                let mut kinds = v.baskets.clone();
                kinds.sort_unstable();
                kinds.dedup();
                assert_eq!(kinds.len(), baskets, "корзинки разные");
                assert!(v
                    .baskets
                    .iter()
                    .all(|b| v.nuts.iter().any(|n| n.kind == *b)));
                assert!(v.nuts.iter().all(|n| v.baskets.contains(&n.kind)));
            }
        }
    }

    #[test]
    fn wrong_basket_returns_the_nut_and_the_second_miss_keeps_it_in_hand() {
        let mut g = Nuts::new(0);
        let rng = &mut Xorshift32::new(5);
        g.start(0, "", rng);
        let wrong = |g: &Nuts| {
            let kind = g.view().nuts[0].kind;
            place(g.view().baskets.iter().position(|&b| b != kind).unwrap())
        };
        assert_eq!(
            g.act(Action::Target(wrong(&g)), rng)[0].code,
            EMPTY_HAND,
            "класть ещё нечего"
        );
        g.act(Action::Target(item(0)), rng);
        assert_eq!(
            g.act(Action::Target(wrong(&g)), rng)[0].code,
            codes::SOFT_MISS
        );
        assert_eq!(g.view().held, None);
        g.act(Action::Target(item(0)), rng);
        assert_eq!(
            g.act(Action::Target(wrong(&g)), rng)[0].code,
            super::super::HINT
        );
        assert_eq!(g.view().held, Some(0));
    }
}
