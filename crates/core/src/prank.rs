//! Проказа и «Иди в угут» (раздел 12 архитектуры): кто что делает и сколько это длится.
//!
//! Здесь только ход времени и дорога жителя по площади. Кто проказничает, решает
//! [`crate::day`], слова, звуки и запись снимка ведёт [`crate::game`].

use crate::content::{self, Resident};
use crate::town::{self, Point};
use contract::STEPS_PER_SECOND;

/// Чем занят житель.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Идёт из дома туда, где будет шалить.
    Comes,
    /// Шалит.
    Plays,
    /// Кнопка ждёт первого нажатия.
    Waits,
    /// «Иди в угут!» и «А мне же не хочется!».
    FirstPair,
    /// Возразил и стоит: кнопка ждёт второго нажатия.
    Objected,
    /// Второе «Иди в угут!», строже.
    SecondPair,
    /// Снова говорит, что не хочется, но уже идёт.
    ToCorner,
    InCorner,
    /// «Я больше не буду».
    Promises,
    /// Кнопку не нажали целую минуту: «Ой!».
    Oops,
    /// Идёт из угла туда, где нашалил.
    Returns,
    /// Исправляет проказу.
    Fixes,
    GoesHome,
}

/// Сколько кнопка ждёт нажатия.
pub const PATIENCE: u32 = 60 * STEPS_PER_SECOND;
/// Сколько житель сидит в углу.
pub const CORNER_TIME: u32 = 10 * STEPS_PER_SECOND;
const PLAY_TIME: u32 = 7 * STEPS_PER_SECOND / 2;
const FIX_TIME: u32 = 3 * STEPS_PER_SECOND / 2;
/// Точек холста за шаг: обычная походка и понурая.
const WALK: f32 = 4.6;
const TRUDGE: f32 = 3.2;
/// Место, которое житель занимает на экране.
const WIDTH: f32 = 90.0;
const HEIGHT: f32 = 170.0;

/// Где житель стоит, когда шалит: рядом с тележкой, лучше ближе к середине площади, но не
/// за почтой и не под кнопкой «Иди в угут».
fn beside(cart: Point) -> Point {
    let side = if cart.x < 960.0 { 1.0 } else { -1.0 };
    let level = cart.y.clamp(380.0, 750.0) + 6.0;
    let places = [level, 750.0, 386.0].map(|y| [side, -side].map(|s| (cart.x + s * 165.0, y)));
    let places = places.as_flattened().iter().map(|&(x, y)| Point::new(x, y));
    let free = |p: &Point| {
        let inside = (330.0..=1590.0).contains(&p.x) && town::standable(*p) == *p;
        inside && !under_the_button(*p)
    };
    let first = Point::new(cart.x + side * 165.0, level);
    let mut places = places.filter(free);
    places.next().unwrap_or_else(|| town::standable(first))
}

/// Закроет ли кнопка того, кто стоит в этой точке.
fn under_the_button(p: Point) -> bool {
    let (x, y, w, h) = town::corner_target().shape.bounds();
    let [x, y, w, h] = [x, y, w, h].map(|v| v as f32);
    (x - WIDTH / 2.0..x + w + WIDTH / 2.0).contains(&p.x) && (y..y + h + HEIGHT).contains(&p.y)
}

#[derive(Clone, Debug)]
pub struct Prank {
    who: Resident,
    state: State,
    /// Шаги с начала этого состояния. Пока ребёнок занят другим, время стоит.
    age: u32,
    spot: Point,
    /// Тележка слева от него.
    faces_left: bool,
    /// Дорога, если житель идёт: точки вместе с первой.
    path: Vec<Point>,
    /// Ребёнок выбрал письмо, ушёл с площади или игра стояла на паузе.
    away: bool,
}

impl Prank {
    pub fn new(who: Resident, cart: Point) -> Prank {
        let mut p = Prank {
            who,
            state: State::Comes,
            age: 0,
            spot: beside(cart),
            faces_left: beside(cart).x > cart.x,
            path: Vec::new(),
            away: false,
        };
        p.go(State::Comes);
        p
    }

    pub fn who(&self) -> Resident {
        self.who
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Секунды с начала состояния.
    pub fn seconds(&self) -> f32 {
        self.age as f32 / STEPS_PER_SECOND as f32
    }

    /// Где шалили: там лежит то, что натворили.
    pub fn spot(&self) -> Point {
        self.spot
    }

    /// С какой стороны от него тележка: слева ли.
    pub fn faces_left(&self) -> bool {
        self.faces_left
    }

    /// Житель стоит и ждёт, что ему скажут: кнопка зовёт.
    pub fn calls(&self) -> bool {
        matches!(self.state, State::Waits | State::Objected)
    }

    /// Ещё только идёт шалить или уже идёт домой: ругать его не за что.
    pub fn innocent(&self) -> bool {
        matches!(self.state, State::Comes | State::GoesHome)
    }

    /// Что будет, если нажать кнопку сейчас. Застать его можно и посреди шалости.
    pub fn scolded(&self) -> Option<State> {
        match self.state {
            State::Plays | State::Waits => Some(State::FirstPair),
            State::Objected => Some(State::SecondPair),
            _ => None,
        }
    }

    /// Проказа ещё не исправлена.
    pub fn mess(&self) -> bool {
        !matches!(self.state, State::Comes | State::Fixes | State::GoesHome)
    }

    /// Звук самой проказы, если на этом шаге он начинается.
    pub fn deed(&self) -> Option<content::Turn> {
        // Секунды с начала проказы те же, что и в рисунке.
        let (sounds, at): (content::Turn, &[f32]) = match self.who {
            Resident::Enot => (content::WATERING, &[0.2]),
            Resident::Belka => (content::SCURRY, &[0.1]),
            Resident::Yozh => (content::KEY, &[0.2, 1.4]),
            Resident::Kot => (content::YUM, &[0.8, 1.5, 2.2, 2.9]),
            Resident::Drakonchik => (content::PUFF, &[0.9]),
            Resident::Lenivets => (content::PILLOW, &[1.2, 1.6]),
        };
        let step = |s: &f32| (s * STEPS_PER_SECOND as f32) as u32;
        (self.state == State::Plays && at.iter().any(|s| step(s) == self.age)).then_some(sounds)
    }

    /// Шаги, пока житель идёт.
    pub fn footsteps(&self) -> Option<&'static str> {
        let code = match self.state {
            State::Comes | State::Returns | State::GoesHome => content::STEPS,
            State::ToCorner => content::TRUDGE,
            _ => return None,
        };
        let walking = !self.away && self.lasts().is_some_and(|n| self.age < n);
        walking.then_some(code)
    }

    pub fn go(&mut self, state: State) {
        let from = self.at().0;
        self.state = state;
        self.age = 0;
        self.path = match state {
            State::Comes => walk(town::porch(self.who), self.spot),
            State::ToCorner => {
                let mut path = walk(from, town::CORNER_ENTRY);
                path.push(town::STOOL);
                path
            }
            State::Returns => {
                let mut path = walk(town::CORNER_ENTRY, self.spot);
                path.insert(0, town::STOOL);
                path
            }
            State::GoesHome => walk(self.spot, town::porch(self.who)),
            _ => Vec::new(),
        };
    }

    fn speed(&self) -> f32 {
        match self.state {
            State::ToCorner => TRUDGE,
            _ => WALK,
        }
    }

    /// Сколько шагов длится движение; `None`, если состояние кончается не само.
    fn lasts(&self) -> Option<u32> {
        match self.state {
            State::Comes | State::ToCorner | State::Returns | State::GoesHome => {
                let far: f32 = self.path.windows(2).map(|w| w[0].distance(w[1])).sum();
                Some((far / self.speed()).ceil() as u32)
            }
            State::Plays => Some(PLAY_TIME),
            State::InCorner => Some(CORNER_TIME),
            State::Fixes => Some(FIX_TIME),
            State::Waits | State::Objected => Some(PATIENCE),
            State::FirstPair | State::SecondPair | State::Promises | State::Oops => None,
        }
    }

    /// Где житель сейчас и смотрит ли он влево: шалит он лицом к тележке.
    pub fn at(&self) -> (Point, bool) {
        if self.path.is_empty() {
            return match self.state {
                State::InCorner | State::Promises => (town::STOOL, false),
                _ => (self.spot, self.faces_left),
            };
        }
        let mut left = self.age as f32 * self.speed();
        for w in self.path.windows(2) {
            let far = w[0].distance(w[1]);
            if left < far {
                let part = left / far;
                let x = w[0].x + (w[1].x - w[0].x) * part;
                let y = w[0].y + (w[1].y - w[0].y) * part;
                return (Point::new(x, y), w[1].x < w[0].x);
            }
            left -= far;
        }
        (self.path[self.path.len() - 1], false)
    }

    /// Шаг времени на площади. `true`, если время этого состояния вышло.
    pub fn step(&mut self) -> bool {
        self.age += 1;
        self.lasts().is_some_and(|n| self.age >= n)
    }

    /// Ребёнок занялся другим: время проказы стоит, пока он не вернётся.
    pub fn leave(&mut self) {
        self.away = true;
    }

    /// Ребёнок снова на площади. `true`, если он уходил. Прерванное движение считается
    /// законченным.
    pub fn come_back(&mut self) -> bool {
        let was = std::mem::replace(&mut self.away, false);
        let moving = !matches!(self.state, State::Waits | State::Objected | State::InCorner);
        if let (true, true, Some(n)) = (was, moving, self.lasts()) {
            self.age = n;
        }
        was
    }
}

/// Дорога жителя вокруг почты вместе с первой точкой.
fn walk(from: Point, to: Point) -> Vec<Point> {
    let mut path = vec![from];
    path.extend(town::route(from, to));
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: f32 = 40.0;

    #[test]
    fn everyone_reaches_the_cart_the_corner_and_home() {
        for who in Resident::ALL {
            for host in Resident::ALL.into_iter().filter(|r| r.at_home_by_day()) {
                let mut p = Prank::new(who, town::house_stop(host));
                assert_eq!(p.at().0, town::porch(who));
                for (state, goal) in [
                    (State::Comes, p.spot()),
                    (State::ToCorner, town::STOOL),
                    (State::Returns, p.spot()),
                    (State::GoesHome, town::porch(who)),
                ] {
                    p.go(state);
                    let mut before = p.at().0;
                    let mut steps = 0;
                    while !p.step() {
                        let now = p.at().0;
                        assert!(now.distance(before) < 6.0, "{who:?} {state:?}: прыжок");
                        before = now;
                        steps += 1;
                    }
                    assert!(before.distance(goal) < 6.0, "{who:?} {state:?}");
                    let seconds = steps as f32 / STEPS_PER_SECOND as f32;
                    assert!(seconds < 9.0, "{who:?} {state:?}: {seconds} с");
                }
            }
        }
    }

    #[test]
    fn every_prank_is_heard_and_so_are_the_steps() {
        for who in Resident::ALL {
            let mut p = Prank::new(who, town::START);
            for (state, steps) in [
                (State::Comes, content::STEPS),
                (State::ToCorner, content::TRUDGE),
            ] {
                p.go(state);
                assert_eq!(p.footsteps(), Some(steps));
                while !p.step() {}
                assert_eq!(p.footsteps(), None, "{who:?} {state:?}: уже пришёл");
            }
            p.go(State::Plays);
            let mut deeds = 0;
            while !p.step() {
                deeds += p.deed().is_some() as u32;
                assert_eq!(p.footsteps(), None);
            }
            assert!(deeds > 0, "{who:?} шалит молча");
            p.go(State::GoesHome);
            p.leave();
            assert_eq!(p.footsteps(), None, "ребёнок ушёл с площади");
        }
    }

    #[test]
    fn prankster_stands_on_the_screen_and_not_on_the_cart() {
        let stops = Resident::ALL.map(town::house_stop);
        let anywhere = (320..=1600).step_by(40).flat_map(|x| {
            let at = move |y| town::standable(Point::new(x as f32, y as f32));
            (366..=750).step_by(32).map(at)
        });
        for cart in stops.into_iter().chain(anywhere) {
            let spot = beside(cart);
            assert_eq!(town::standable(spot), spot, "{cart:?}");
            assert!((240.0 + HALF..1680.0 - HALF).contains(&spot.x), "{cart:?}");
            assert!((spot.x - cart.x).abs() > 106.0 + 30.0, "{cart:?}: {spot:?}");
            assert!(!under_the_button(spot), "{cart:?}: {spot:?}");
        }
    }
}
