//! Движение тележки по пути и ответы предметов на нажатие: только расчёт.

use gorodok_core::game::{facing, Actor, Cart, Op};
use gorodok_core::town::Point;
use std::collections::HashMap;

/// Скорость тележки, точек холста за шаг в 1/60 секунды.
const SPEED: f32 = 7.0;

/// Тележка в пути.
pub struct Ride {
    pub op: Op,
    path: Vec<Point>,
    next: usize,
    before: Point,
    now: Point,
    left: bool,
}

impl Ride {
    pub fn new(op: Op, from: Cart, path: Vec<Point>) -> Ride {
        Ride {
            op,
            path,
            next: 0,
            before: from.at,
            now: from.at,
            left: from.left,
        }
    }

    pub fn at(&self) -> Point {
        self.now
    }

    /// Один шаг. Возвращает `true`, когда тележка доехала.
    pub fn step(&mut self) -> bool {
        self.before = self.now;
        let mut rest = SPEED;
        while let Some(&goal) = self.path.get(self.next) {
            self.left = facing(self.now, goal, self.left);
            let far = self.now.distance(goal);
            if far > rest {
                let part = rest / far;
                self.now.x += (goal.x - self.now.x) * part;
                self.now.y += (goal.y - self.now.y) * part;
                return false;
            }
            rest -= far;
            self.now = goal;
            self.next += 1;
        }
        true
    }

    /// Где рисовать тележку между двумя шагами.
    pub fn shown(&self, alpha: f32) -> Cart {
        let mix = |a: f32, b: f32| a + (b - a) * alpha.clamp(0.0, 1.0);
        Cart {
            at: Point::new(
                mix(self.before.x, self.now.x),
                mix(self.before.y, self.now.y),
            ),
            left: self.left,
        }
    }
}

/// Сколько секунд длится ответ.
pub fn reaction_seconds(who: Actor) -> f32 {
    match who {
        Actor::Fountain => 2.0,
        Actor::Bird => 1.2,
        Actor::Bell => 2.6,
        Actor::Pigeon | Actor::Resident(_) => 1.5,
    }
}

/// Кто сейчас отвечает на нажатие.
#[derive(Default)]
pub struct Reactions {
    started: HashMap<Actor, f32>,
}

impl Reactions {
    pub fn start(&mut self, who: Actor, now: f32) {
        self.started.insert(who, now);
    }

    /// Сколько секунд назад начался ответ; `None`, если его нет или он кончился.
    pub fn age(&self, who: Actor, now: f32) -> Option<f32> {
        let age = now - self.started.get(&who)?;
        (0.0..reaction_seconds(who)).contains(&age).then_some(age)
    }
}

/// Угол качания колокола в градусах: размах 11 и плавное затухание.
pub fn bell_angle(age: f32) -> f32 {
    let left = (1.0 - age / reaction_seconds(Actor::Bell)).max(0.0);
    11.0 * left * (age * std::f32::consts::TAU * 1.3).sin()
}

/// Высота прыжка птички в долях наибольшей: три прыжка подряд.
pub fn hop(age: f32) -> f32 {
    let part = age / reaction_seconds(Actor::Bird);
    if (0.0..1.0).contains(&part) {
        (part * 3.0 * std::f32::consts::PI).sin().abs() * (1.0 - part * 0.5)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gorodok_core::content::Resident;
    use gorodok_core::town::{house_stop, route, START};

    fn ride(to: Point) -> Ride {
        let from = Cart {
            at: START,
            left: false,
        };
        let op = Op {
            number: 1,
            generation: 1,
        };
        Ride::new(op, from, route(START, to))
    }

    #[test]
    fn cart_reaches_every_house_in_a_few_seconds_without_jumps() {
        for r in Resident::ALL {
            let mut c = ride(house_stop(r));
            let mut steps = 0;
            let mut last = c.at();
            while !c.step() {
                assert!(last.distance(c.at()) <= SPEED + 0.01);
                last = c.at();
                steps += 1;
                assert!(steps < 60 * 5, "{r:?}: слишком долго");
            }
            assert_eq!(c.at(), house_stop(r));
        }
    }

    #[test]
    fn cart_looks_where_it_goes() {
        let mut c = ride(house_stop(Resident::Enot));
        while !c.step() {}
        assert!(c.shown(1.0).left);
        let mut c = ride(house_stop(Resident::Belka));
        while !c.step() {}
        assert!(!c.shown(1.0).left);
    }

    #[test]
    fn reaction_ends_by_itself_and_restarts() {
        let mut r = Reactions::default();
        assert_eq!(r.age(Actor::Bell, 5.0), None);
        r.start(Actor::Bell, 5.0);
        assert_eq!(r.age(Actor::Bell, 6.0), Some(1.0));
        assert_eq!(r.age(Actor::Bell, 8.0), None);
        r.start(Actor::Bell, 8.0);
        assert_eq!(r.age(Actor::Bell, 8.0), Some(0.0));
    }

    #[test]
    fn bell_swings_within_its_limit_and_stops() {
        for i in 0..300 {
            assert!(bell_angle(i as f32 / 100.0).abs() <= 11.0);
        }
        assert_eq!(bell_angle(2.6), 0.0);
        assert_eq!(hop(1.2), 0.0);
        assert!((0..120).all(|i| (0.0..=1.0).contains(&hop(i as f32 / 100.0))));
    }
}
