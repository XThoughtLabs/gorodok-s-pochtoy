//! Проказа на площади: житель шалит, рядом лежит то, что он натворил, слева кнопка «Иди в
//! угут», у стены почты угол.

use super::*;
use gorodok_core::game::CornerButton;
use gorodok_core::prank::{Prank, State};
use gorodok_core::town::Point;

/// Сколько места от жителя до того, что он натворил.
const ASIDE: f32 = 78.0;
/// Высота сидящего жителя вместе с табуреткой.
const SITTING: f32 = 140.0;

/// Шалун рисуется крупнее соседей, чтобы его сразу заметили. Дома он прежнего роста.
const TALL: f32 = 146.0;

const RIM: Color = Color::new(0.36, 0.2, 0.09, 1.0);
const ORANGE: Color = Color::new(0.95, 0.55, 0.16, 1.0);
const CREAM: Color = Color::new(1.0, 0.94, 0.8, 1.0);
const DIM: Color = Color::new(0.86, 0.82, 0.74, 1.0);

/// Когда рисовать жителя: уголок рисуется целиком, и житель в нём стоит впереди стен.
pub fn depth(at: Point) -> f32 {
    let inside = (at.x - CORNER.x).abs() < CORNER.w * 0.5 && at.y > 560.0;
    if inside {
        at.y.max(CORNER.base + 0.5)
    } else {
        at.y
    }
}

impl Pen<'_> {
    /// Сидит ли кто-нибудь в углу: табуретка тогда нарисована вместе с ним.
    pub(super) fn seated(&self) -> bool {
        let state = self.m.game.prank().map(Prank::state);
        self.m.prank.is_some() && matches!(state, Some(State::InCorner | State::Promises))
    }

    pub(super) fn prankster(&mut self) {
        let Some(p) = self.m.game.prank() else { return };
        let who = p.who();
        let (Point { x, y }, left) = p.at();
        let time = p.seconds();
        let special = self.m.prank.filter(|a| a.who == who);
        if let (true, Some(a)) = (self.seated(), special) {
            // Дышит: чуть выше и чуть ниже.
            let tall = SITTING * (1.0 + 0.012 * (self.m.now * 2.4).sin());
            let w = tall * a.sitting.width() / a.sitting.height();
            let base = STOOL.base + 6.0;
            self.shadow(x, base - 4.0, 36.0);
            self.painter
                .image(&a.sitting, x - w / 2.0, base - tall, w, tall, WHITE);
            return;
        }
        let far = p.at().0.distance(town::porch(who));
        let tall = RESIDENT_HEIGHT + (TALL - RESIDENT_HEIGHT) * (far / 200.0).min(1.0);
        self.shadow(x, y - 3.0, 46.0);
        let talking = self.m.talking(Speaker::Resident(who));
        let busy = matches!(p.state(), State::Plays | State::Waits);
        if let (true, Some(pose)) = (busy, special.and_then(|a| a.pose.as_ref())) {
            let anim = match (who, p.state()) {
                (Resident::Enot, State::Plays) => "polivaet",
                (Resident::Enot, _) => "stoit-s-leykoy",
                (_, State::Plays) => "krutit-klyuch",
                _ => "derzhit-klyuch",
            };
            self.puppet(pose, anim, time, x, y, tall, left, false);
            if anim == "polivaet" {
                self.drops(x + if left { -70.0 } else { 70.0 }, y - 38.0, time);
            }
            return;
        }
        let refuses = matches!(
            p.state(),
            State::FirstPair | State::Objected | State::SecondPair
        );
        let (anim, time) = match (p.state(), talking) {
            (State::ToCorner, _) => (anim::TRUDGE, time),
            (State::Comes | State::Returns | State::GoesHome, _) => (anim::WALK, time * 1.3),
            (State::Plays, _) if who == Resident::Drakonchik => (anim::PUFF, time),
            (_, Some(t)) => (anim::TALK, t),
            (State::Plays | State::Fixes, None) => (anim::HAPPY, time),
            (State::Waits, None) if who == Resident::Lenivets => (anim::DOZE, self.m.now),
            _ => (anim::IDLE, self.m.now),
        };
        let art = self.art;
        let sprite = &art.residents[who.index()];
        self.puppet(sprite, anim, time, x, y, tall, left, refuses);
        self.in_hands(p, x, y, left);
    }

    /// То, что житель держит: марку, кусочек пирога, огонёк.
    fn in_hands(&self, p: &Prank, x: f32, y: f32, left: bool) {
        let side = if left { -1.0 } else { 1.0 };
        let time = p.seconds();
        match (p.who(), p.state()) {
            (Resident::Belka, State::Plays | State::Waits) => {
                let up = (self.m.now * 4.0).sin().abs() * 5.0;
                self.stolen_stamp(x + side * 46.0, y - 76.0 - up);
            }
            (Resident::Kot, State::Plays) => {
                // Кусочек поднимается ко рту и с каждым укусом меньше.
                let bites = ((time - 0.8) / 0.7).max(0.0).floor().min(4.0);
                let w = 62.0 * (1.0 - bites * 0.25);
                let rise = ease(time / 0.8);
                let t = &self.art.props.piece;
                let (px, py) = (x + side * 26.0, y - 36.0 - 46.0 * rise);
                let h = height(t, w);
                self.painter
                    .image(t, px - w / 2.0, py - h / 2.0, w, h, WHITE);
            }
            (Resident::Drakonchik, State::Plays) => {
                let Some(fire) = self.thing(1).filter(|_| (0.9..2.2).contains(&time)) else {
                    return;
                };
                let grow = pop((time - 0.9) / 0.3) * (1.0 - ease((time - 1.8) / 0.4));
                let (w, h) = (46.0 * grow, height(fire, 46.0) * grow);
                let (px, py) = (x + side * 60.0, y - 84.0);
                self.painter.image_rotated(
                    fire,
                    px - w / 2.0,
                    py - h / 2.0,
                    w,
                    h,
                    90.0 * side,
                    (px, py),
                    WHITE,
                );
            }
            _ => {}
        }
    }

    /// Чужая марка: на ней портрет Кота. Середина картинки.
    fn stolen_stamp(&self, x: f32, y: f32) {
        let t = &self.art.props.stamp;
        let (w, h) = (54.0, height(t, 54.0));
        self.painter.image(t, x - w / 2.0, y - h / 2.0, w, h, WHITE);
        self.portrait(Resident::Kot, x, y, h * 0.62, 0.0);
    }

    fn thing(&self, i: usize) -> Option<&Texture2D> {
        self.m.prank.and_then(|a| a.things.get(i))
    }

    /// Капли из лейки.
    fn drops(&self, x: f32, y: f32, time: f32) {
        for i in 0..9 {
            let t = (time * 1.7 + i as f32 / 9.0).fract();
            let side = ((i * 7) % 5) as f32 * 4.0 - 8.0;
            let color = Color::new(0.35, 0.68, 0.95, 0.95 * (1.0 - t * t));
            self.painter
                .spot(x + side * (0.5 + t), y + 34.0 * t, 4.5, 7.0, color);
        }
    }

    /// Что натворили: лежит рядом, пока житель не вернётся и не исправит.
    pub(super) fn mess(&self) {
        let Some(p) = self.m.game.prank() else { return };
        let (fixing, time) = (p.state() == State::Fixes, p.seconds());
        if !(p.mess() || fixing) {
            return;
        }
        let grow = match p.state() {
            State::Plays => pop((time - 1.2) / 0.4),
            State::Fixes => 1.0 - ease((time - 0.8) / 0.5),
            _ => 1.0,
        };
        let props = &self.art.props;
        let Point { x, y } = p.spot();
        // Сторона, где тележка, и сторона, где пусто.
        let near = if p.faces_left() { -1.0 } else { 1.0 };
        let free = x - near * ASIDE;
        let put = |t: &Texture2D, x: f32, base: f32, w: f32| {
            self.painter.spot(x, base - 2.0, w * 0.5, w * 0.12, SHADOW);
            self.put(t, &spot(x, base, w), grow.max(0.0));
        };
        match p.who() {
            Resident::Enot => {
                // Лужа у тележки.
                let blue = Color::new(0.45, 0.72, 0.95, 0.75);
                let w = 58.0 * grow.max(0.0);
                self.painter
                    .spot(x + near * 74.0, y + 4.0, w, w * 0.3, blue);
            }
            Resident::Belka => {
                let in_hands = matches!(p.state(), State::Plays | State::Waits);
                if !in_hands {
                    self.painter.spot(free, y, 26.0, 7.0, SHADOW);
                    self.stolen_stamp(free, y - 34.0);
                }
            }
            Resident::Yozh => {
                if let Some(t) = self.thing(0) {
                    put(t, free, y, 54.0);
                }
            }
            Resident::Kot => {
                put(&props.plate, free, y + 2.0, 76.0);
                if fixing {
                    let w = 58.0 * pop(time / 0.4);
                    self.put(&props.piece, &spot(free, y - 6.0, w), grow);
                }
            }
            Resident::Drakonchik => {
                let sooty = self.thing(0).filter(|_| !fixing);
                put(sooty.unwrap_or(&props.envelope), free, y, 74.0);
            }
            Resident::Lenivets => {
                if let Some(t) = self.thing(0) {
                    for (dx, dy, w) in [(0.0, 0.0, 62.0), (-34.0, 14.0, 54.0), (30.0, 18.0, 56.0)] {
                        put(t, free + dx, y + dy, w);
                    }
                }
            }
        }
        if fixing {
            self.stars(free, y - 30.0, time / 1.5, 9);
        }
    }

    /// Кнопка с нарисованным уголком и табуреткой: читать ребёнок не умеет.
    pub(super) fn corner_button(&self) {
        let Some(look) = self.m.game.corner_button() else {
            return;
        };
        let calls = look == CornerButton::Calls;
        let (x, y, w, h) = town::corner_target().shape.bounds();
        let (x, y) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
        let mut size = pressed_scale(self.m, town::CORNER);
        let mut shake = self
            .m
            .reactions
            .age(Actor::CornerButton, self.m.now)
            .map_or(0.0, |a| (a * 30.0).sin() * 9.0 * (1.0 - a / 0.6));
        if calls {
            // Зовёт: пульсирует реже раза в секунду и качается из стороны в сторону.
            let wave = self.m.now * 5.0;
            size *= 1.06 + 0.06 * wave.sin();
            shake += 7.0 * (wave * 0.5).sin();
        }
        let x = x + shake;
        let r = w as f32 / 2.0 * size;
        self.painter.spot(x, y + r * 0.94, r * 0.9, r * 0.2, SHADOW);
        self.painter.disc(x, y, r, RIM);
        self.painter
            .disc(x, y, r * 0.95, if calls { ORANGE } else { DIM });
        let face = if look == CornerButton::Busy {
            DIM
        } else {
            CREAM
        };
        self.painter.disc(x, y, r * 0.82, face);
        self.put(&self.art.corner, &spot(x, y + r * 0.6, 136.0), size);
        self.put(&self.art.stool, &spot(x - 4.0, y + r * 0.3, 50.0), size);
    }
}
