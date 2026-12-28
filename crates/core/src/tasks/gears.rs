//! «Почини механизм»: поставить шестерёнки на оси подходящего размера.

use super::{
    item, item_index, missed, place, place_index, shuffle, target, Rounds, Turn, EMPTY_HAND,
    NEXT_ROUND, TAKEN,
};
use contract::{codes, Action, Event, Game, Rng, Status, Target, TargetId};

/// Размеров три: маленькая, средняя, большая.
pub const SIZES: u8 = 3;
const CELL: i32 = 190;
const SOCKETS_Y: i32 = 245;
const GEARS_Y: i32 = 720;

fn column(i: usize, count: usize) -> i32 {
    const MIDDLE: i32 = 970;
    const APART: i32 = 240;
    MIDDLE + APART * (2 * i as i32 + 1 - count as i32) / 2
}

/// Поперечник шестерёнки на экране.
pub fn diameter(size: u8) -> i32 {
    [110, 146, 188][size.min(SIZES - 1) as usize]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gear {
    pub size: u8,
    pub at: (i32, i32),
    /// На какой оси стоит.
    pub socket: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub gears: Vec<Gear>,
    /// Размер каждой оси.
    pub sockets: Vec<u8>,
    pub held: Option<usize>,
}

impl View {
    pub fn socket_at(&self, i: usize) -> (i32, i32) {
        (column(i, self.sockets.len()), SOCKETS_Y)
    }

    fn filled(&self, socket: usize) -> bool {
        self.gears.iter().any(|g| g.socket == Some(socket))
    }
}

#[derive(Clone, Debug)]
pub struct Gears {
    pub(super) rounds: Rounds,
    sockets: usize,
    view: View,
}

impl Gears {
    pub fn new(round: u8) -> Gears {
        Gears {
            rounds: Rounds::new(round),
            sockets: 1,
            view: View::default(),
        }
    }

    fn deal(&mut self) {
        let count = self.sockets;
        self.view = self.rounds.deal(|rng, before: Option<View>| {
            let mut sockets: Vec<u8> = (0..SIZES).collect();
            shuffle(&mut sockets, rng);
            sockets.truncate(count);
            // Одна и та же единственная ось два раза подряд скучна.
            if before.is_some_and(|b| b.sockets == sockets) {
                sockets.iter_mut().for_each(|s| *s = (*s + 1) % SIZES);
            }
            let mut gears: Vec<u8> = (0..SIZES).collect();
            shuffle(&mut gears, rng);
            View {
                gears: gears
                    .iter()
                    .enumerate()
                    .map(|(i, &size)| Gear {
                        size,
                        at: (column(i, SIZES as usize), GEARS_Y),
                        socket: None,
                    })
                    .collect(),
                sockets,
                held: None,
            }
        });
    }

    fn take(&mut self, i: usize) -> Vec<Event> {
        self.view.held = Some(i);
        vec![Event::with(TAKEN, self.view.gears[i].size as i32)]
    }

    fn put(&mut self, s: usize) -> Vec<Event> {
        let Some(i) = self.view.held else {
            return vec![Event::new(EMPTY_HAND)];
        };
        let (gear, socket) = (self.view.gears[i].size, self.view.sockets[s]);
        if gear != socket {
            let hint = self.rounds.miss();
            // Число больше нуля: шестерёнка велика, меньше нуля: мала.
            let value = gear as i32 - socket as i32;
            // С подсказкой в руке остаётся шестерёнка, для которой есть ось.
            if !hint || !self.fits_somewhere(gear) {
                self.view.held = None;
            }
            return vec![missed(hint, value)];
        }
        self.view.held = None;
        self.view.gears[i].socket = Some(s);
        self.rounds.hit();
        let mut out = vec![Event::with(codes::CORRECT, i as i32)];
        if (0..self.view.sockets.len()).all(|s| self.view.filled(s)) {
            out.push(self.rounds.done());
        }
        out
    }

    fn fits_somewhere(&self, size: u8) -> bool {
        self.free_socket_of(size).is_some()
    }

    fn free_socket_of(&self, size: u8) -> Option<usize> {
        let v = &self.view;
        (0..v.sockets.len()).find(|&s| v.sockets[s] == size && !v.filled(s))
    }

    fn free_gear(&self, id: TargetId) -> Option<usize> {
        item_index(id, self.view.gears.len()).filter(|&i| self.view.gears[i].socket.is_none())
    }

    fn free_socket(&self, id: TargetId) -> Option<usize> {
        place_index(id, self.view.sockets.len()).filter(|&s| !self.view.filled(s))
    }
}

impl Game for Gears {
    type View = View;

    fn start(&mut self, difficulty: u8, _tuning: &str, rng: &mut dyn Rng) -> Vec<Event> {
        self.rounds.seed = rng.next_u32();
        self.sockets = 1 + difficulty.min(SIZES - 1) as usize;
        self.deal();
        Vec::new()
    }

    fn act(&mut self, action: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        if !self.rounds.live() {
            return Vec::new();
        }
        match action {
            Action::Target(id) => {
                if let Some(i) = self.free_gear(id) {
                    self.take(i)
                } else if let Some(s) = self.free_socket(id) {
                    self.put(s)
                } else {
                    Vec::new()
                }
            }
            Action::Transfer { from, to } => {
                let (Some(i), Some(s)) = (self.free_gear(from), self.free_socket(to)) else {
                    return Vec::new();
                };
                let mut out = self.take(i);
                out.extend(self.put(s));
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
        let gears = v
            .gears
            .iter()
            .enumerate()
            .filter(|(_, g)| g.socket.is_none());
        let sockets = (0..v.sockets.len()).filter(|&s| !v.filled(s));
        gears
            .map(|(i, g)| target(item(i), g.at, CELL, CELL))
            .chain(sockets.map(|s| target(place(s), v.socket_at(s), CELL, CELL)))
            .collect()
    }

    fn hint(&self) -> Option<TargetId> {
        if !self.rounds.live() {
            return None;
        }
        let v = &self.view;
        // Взята лишняя шестерёнка: подсказка показывает ту, которая подойдёт.
        if let Some(s) = v.held.and_then(|i| self.free_socket_of(v.gears[i].size)) {
            return Some(place(s));
        }
        v.gears
            .iter()
            .position(|g| g.socket.is_none() && self.fits_somewhere(g.size))
            .map(item)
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

    fn started(difficulty: u8, seed: u32) -> Gears {
        let mut g = Gears::new(0);
        g.start(difficulty, "", &mut Xorshift32::new(seed));
        g
    }

    #[test]
    fn sockets_grow_from_one_to_three_and_always_differ() {
        for seed in 1..50 {
            for (difficulty, count) in [(0, 1), (1, 2), (2, 3)] {
                let g = started(difficulty, seed);
                let mut sizes = g.view().sockets.clone();
                assert_eq!(sizes.len(), count);
                sizes.sort_unstable();
                sizes.dedup();
                assert_eq!(sizes.len(), count);
                assert_eq!(g.view().gears.len(), 3);
            }
        }
    }

    #[test]
    fn miss_tells_whether_the_gear_is_too_big_or_too_small() {
        let rng = &mut Xorshift32::new(1);
        let mut big = 0;
        let mut small = 0;
        for seed in 1..40 {
            let mut g = started(0, seed);
            let socket = g.view().sockets[0];
            for i in 0..3 {
                let size = g.view().gears[i].size;
                if size == socket {
                    continue;
                }
                g.act(Action::Target(item(i)), rng);
                let e = g.act(Action::Target(place(0)), rng)[0];
                assert_eq!(e.value > 0, size > socket);
                if e.value > 0 {
                    big += 1;
                } else {
                    small += 1;
                }
            }
        }
        assert!(big > 5 && small > 5);
    }

    #[test]
    fn useless_gear_in_hand_does_not_hide_the_hint() {
        for seed in 1..40 {
            let mut g = started(0, seed);
            let socket = g.view().sockets[0];
            let wrong = g
                .view()
                .gears
                .iter()
                .position(|x| x.size != socket)
                .unwrap();
            g.act(Action::Target(item(wrong)), &mut Xorshift32::new(1));
            let hint = g.hint().unwrap();
            let right = g.view().gears.iter().position(|x| x.size == socket);
            assert_eq!(Some(hint), right.map(item));
        }
    }
}
