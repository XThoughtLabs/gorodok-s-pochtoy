//! Движение тележки по пути и ответы предметов на нажатие: только расчёт.

use contract::TargetId;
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
        Actor::Letter(_) => LETTER_FLIGHT,
        Actor::Envelopes => 0.7,
        Actor::Stamp(_) => STAMP_SHOWN + STAMP_FLIGHT,
        Actor::Gift(_) => 2.2,
        Actor::Party => PARTY,
        Actor::Thing(_) => 0.8,
        Actor::Round => 2.0,
        Actor::Ticket => 1.4,
        Actor::CornerButton => 0.6,
        Actor::Sunset | Actor::Moon => 3.0,
        Actor::Window(_) => 0.8,
    }
}

/// Сколько длится праздник на площади.
pub const PARTY: f32 = 6.0;
/// Сколько конверт летит в тележку.
pub const LETTER_FLIGHT: f32 = 0.8;
/// Сколько марку видно крупно и сколько она потом летит.
const STAMP_SHOWN: f32 = 1.7;
const STAMP_FLIGHT: f32 = 0.9;

/// Плавный ход от нуля до единицы: разгон и торможение.
pub fn ease(part: f32) -> f32 {
    let t = part.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Появление: предмет вырастает чуть больше своего размера и садится на место.
pub fn pop(part: f32) -> f32 {
    let t = part.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}

/// Какая часть полёта марки пройдена: ноль, пока её показывают крупно.
pub fn stamp_flight(age: f32) -> f32 {
    ease((age - STAMP_SHOWN) / STAMP_FLIGHT)
}

/// Место предмета задания: середина и размер в долях обычного.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// Предметы задания едут на свои места, а не прыгают туда. Взятый едет за пальцем.
#[derive(Default)]
pub struct Slides {
    deal: u32,
    at: HashMap<u32, Rest>,
}

/// Какую долю оставшегося пути предмет проходит за шаг.
const SLIDE: f32 = 0.16;

impl Slides {
    /// Шаг. `rests` говорит, где предметам место, `deal` меняется с каждой раздачей:
    /// тогда прежние предметы забыты, а новые вырастают на своих местах.
    pub fn step(
        &mut self,
        deal: u32,
        rests: &[(TargetId, Rest)],
        drag: Option<(TargetId, (f32, f32))>,
    ) {
        if self.deal != deal {
            self.deal = deal;
            self.at.clear();
        }
        for &(id, goal) in rests {
            let now = self.at.entry(id.0).or_insert(Rest { size: 0.0, ..goal });
            let toward = |a: f32, b: f32| a + (b - a) * SLIDE;
            *now = match drag.filter(|d| d.0 == id) {
                Some((_, (x, y))) => Rest { x, y, size: 1.1 },
                None => Rest {
                    x: toward(now.x, goal.x),
                    y: toward(now.y, goal.y),
                    size: toward(now.size, goal.size),
                },
            };
        }
    }

    pub fn at(&self, id: TargetId) -> Option<Rest> {
        self.at.get(&id.0).copied()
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
    fn thing_slides_to_its_place_and_follows_the_finger() {
        let id = TargetId(100);
        let rest = |x| Rest {
            x,
            y: 5.0,
            size: 1.0,
        };
        let mut s = Slides::default();
        for _ in 0..90 {
            s.step(1, &[(id, rest(10.0))], None);
        }
        s.step(1, &[(id, rest(500.0))], None);
        let on_way = s.at(id).unwrap().x;
        assert!(on_way > 10.0 && on_way < 200.0, "не прыгает: {on_way}");
        s.step(1, &[(id, rest(500.0))], Some((id, (300.0, 40.0))));
        assert_eq!(s.at(id).map(|r| (r.x, r.y)), Some((300.0, 40.0)));
        for _ in 0..90 {
            s.step(1, &[(id, rest(500.0))], None);
        }
        let end = s.at(id).unwrap();
        assert!((end.x - 500.0).abs() < 0.5 && (end.size - 1.0).abs() < 0.01);
        // Новая раздача: предмет вырастает сразу на своём месте.
        s.step(2, &[(id, rest(800.0))], None);
        let new = s.at(id).unwrap();
        assert!(new.x == 800.0 && new.size < 0.5);
    }

    #[test]
    fn stamp_is_shown_and_then_flies_away() {
        assert_eq!(stamp_flight(0.5), 0.0);
        assert_eq!(stamp_flight(3.0), 1.0);
        assert!((pop(1.0) - 1.0).abs() < 1e-6 && pop(0.0).abs() < 1e-5);
        assert!(pop(0.7) > 1.0);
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
