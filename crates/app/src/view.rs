//! Рисование сцен по состоянию ядра. Ничего в игре не меняет.

mod album;
mod circles;
mod evening;
mod parent;
mod prank;
mod room;

pub use album::album;
pub use evening::{sky, NIGHT};
pub use parent::{gear, parent, News};
pub use room::{rests, room};

use crate::art::{anim, PrankArt, Town};
use crate::motion::{bell_angle, ease, hop, pop, stamp_flight, Reactions, Slides, LETTER_FLIGHT};
use crate::stage::Stage;
use contract::{TargetId, CANVAS_H, CANVAS_W};
use evening::Dusk;
use gorodok_core::content::Resident;
use gorodok_core::day::Phase;
use gorodok_core::game::{Actor, Cart, Game};
use gorodok_core::lines::{Line, Speaker};
use gorodok_core::town;
use kit::gfx::{colors, Painter, PuppetSprite};
use kit::puppet::Placement;
use macroquad::color::Color;
use macroquad::texture::Texture2D;

const WHITE: Color = colors::WHITE;
const SHADOW: Color = Color::new(0.12, 0.16, 0.05, 0.42);

/// Что нужно знать для рисования кадра.
pub struct Moment<'a> {
    pub game: &'a Game,
    /// Картинки аркады этого дома.
    pub stage: &'a Stage,
    /// Картинки сегодняшней проказы.
    pub prank: Option<&'a PrankArt>,
    /// Где сейчас предметы задания.
    pub slides: &'a Slides,
    pub reactions: &'a Reactions,
    /// Секунды активного времени.
    pub now: f32,
    pub cart: Cart,
    pub riding: bool,
    /// Цель, на которой сейчас лежит палец.
    pub pressed: Option<TargetId>,
    /// Какая реплика звучит и сколько уже секунд.
    pub speaking: Option<(&'static Line, f32)>,
}

impl Moment<'_> {
    /// Сколько секунд говорит этот герой; `None`, если он молчит.
    fn talking(&self, who: Speaker) -> Option<f32> {
        self.speaking.filter(|(l, _)| l.who == who).map(|(_, t)| t)
    }

    /// Говорит ли он сейчас с надутым лицом.
    fn cross(&self, who: Speaker) -> bool {
        self.speaking
            .is_some_and(|(l, _)| l.who == who && l.cross())
    }
}

/// Картинка на площади: середина низа и ширина в точках холста.
struct Spot {
    x: f32,
    base: f32,
    w: f32,
}

const fn spot(x: f32, base: f32, w: f32) -> Spot {
    Spot { x, base, w }
}

fn house_spot(r: Resident) -> Spot {
    match r {
        Resident::Enot => spot(440.0, 330.0, 320.0),
        Resident::Belka => spot(960.0, 325.0, 330.0),
        Resident::Yozh => spot(1480.0, 330.0, 320.0),
        Resident::Kot => spot(440.0, 1056.0, 305.0),
        Resident::Drakonchik => spot(960.0, 1056.0, 330.0),
        Resident::Lenivets => spot(1480.0, 1056.0, 290.0),
    }
}

/// Середина верёвки с флажками и её ширина, в долях картинки дома.
fn garland_place(r: Resident) -> (f32, f32, f32) {
    match r {
        Resident::Enot => (0.35, 0.44, 0.56),
        Resident::Belka => (0.66, 0.47, 0.50),
        Resident::Yozh => (0.60, 0.47, 0.60),
        Resident::Kot => (0.74, 0.40, 0.46),
        Resident::Drakonchik => (0.68, 0.45, 0.56),
        Resident::Lenivets => (0.40, 0.30, 0.40),
    }
}

/// Клумба стоит с другой стороны крыльца, чем житель: середина низа.
fn flower_bed_place(r: Resident) -> (f32, f32) {
    match r {
        Resident::Enot => (588.0, 344.0),
        Resident::Belka => (832.0, 342.0),
        Resident::Yozh => (1330.0, 346.0),
        Resident::Kot => (590.0, 1066.0),
        Resident::Drakonchik => (800.0, 1066.0),
        Resident::Lenivets => (1350.0, 1066.0),
    }
}

/// Через сколько секунд подарок раскрывается.
const GIFT_OPENS: f32 = 1.5;

const RESIDENT_HEIGHT: f32 = 118.0;
const POST: Spot = spot(880.0, 690.0, 350.0);
const FOUNTAIN: Spot = spot(700.0, 270.0, 192.0);
const TREE: Spot = spot(1220.0, 270.0, 205.0);
const BELL: Spot = spot(700.0, 990.0, 178.0);
const CORNER: Spot = spot(1165.0, 682.0, 215.0);
const STOOL: Spot = spot(1158.0, 632.0, 52.0);
const SIGN: Spot = spot(1275.0, 690.0, 74.0);
const FLOWERS: Spot = spot(1220.0, 985.0, 150.0);
const BENCH: Spot = spot(1735.0, 640.0, 130.0);
/// Правый фонарь за скамейкой: перед ней лежит альбом.
const LAMPS: [Spot; 2] = [spot(185.0, 640.0, 58.0), spot(1850.0, 640.0, 58.0)];
const CART_W: f32 = 212.0;
const PIGEON_HEIGHT: f32 = 150.0;
/// Крупный конверт во время дороги: середина и ширина.
const BIG_ENVELOPE: (f32, f32, f32) = (345.0, 545.0, 224.0);
/// Место альбома, середина: сюда улетает марка.
const ALBUM: (f32, f32) = (1600.0, 545.0);

struct Pen<'a> {
    painter: &'a mut Painter,
    art: &'a Town,
    m: &'a Moment<'a>,
    /// Вечер: чем окрашена площадь и где горит свет.
    dusk: Option<Dusk>,
}

fn height(t: &Texture2D, w: f32) -> f32 {
    w * t.height() / t.width()
}

/// Насколько крупнее рисуется то, на чём лежит палец.
fn pressed_scale(m: &Moment, id: TargetId) -> f32 {
    if m.pressed == Some(id) {
        1.05
    } else {
        1.0
    }
}

impl Pen<'_> {
    /// Рисует картинку с серединой низа в точке. Возвращает её левый верхний угол и
    /// размер.
    fn put(&self, t: &Texture2D, s: &Spot, scale: f32) -> (f32, f32, f32, f32) {
        let w = s.w * scale;
        let h = height(t, w);
        let (x, y) = (s.x - w / 2.0, s.base - h);
        self.painter.image(t, x, y, w, h, WHITE);
        (x, y, w, h)
    }

    fn shadow(&self, x: f32, base: f32, half: f32) {
        self.painter.spot(x, base, half, half * 0.24, SHADOW);
    }

    #[allow(clippy::too_many_arguments)]
    fn puppet(
        &mut self,
        sprite: &PuppetSprite,
        anim: &str,
        time: f32,
        x: f32,
        y: f32,
        tall: f32,
        flip: bool,
        cross: bool,
    ) {
        let place = Placement {
            x,
            y,
            scale: tall / sprite.puppet.data().bounds[3],
            flip,
        };
        let puppet = &sprite.puppet;
        let Some(mut pose) = puppet.pose(anim, time * puppet.data().fps) else {
            return;
        };
        if cross && pose.face == anim::CALM_FACE {
            pose.face = anim::CROSS_FACE;
        }
        self.painter
            .posed(sprite, &pose, &puppet.placing(&place), WHITE);
    }

    /// Движение жителя и время от его начала.
    fn resident_anim(&self, r: Resident, by_day: bool) -> (&'static str, f32) {
        // Разный сдвиг, чтобы жители не дышали в один такт.
        let own = self.m.now + 0.37 * r.index() as f32;
        if let Some(time) = self.m.talking(Speaker::Resident(r)) {
            return (anim::TALK, time);
        }
        let cheers = self.m.reactions.age(Actor::Party, self.m.now);
        let glad = self.m.reactions.age(Actor::Resident(r), self.m.now);
        match (r, glad.or(cheers)) {
            (Resident::Lenivets, Some(age)) if by_day => (anim::TALK, age),
            (_, Some(age)) => (anim::HAPPY, age),
            (Resident::Lenivets, None) if by_day => (anim::DOZE, own),
            (_, None) => (anim::IDLE, own),
        }
    }

    fn pigeon_anim(&self) -> (&'static str, f32) {
        let happy = self.m.reactions.age(Actor::Pigeon, self.m.now);
        match (self.m.talking(Speaker::Pigeon), happy) {
            (Some(time), _) => (anim::TALK, time),
            (None, Some(age)) => (anim::HAPPY, age),
            (None, None) => (anim::IDLE, self.m.now),
        }
    }

    fn phase(&self) -> Phase {
        self.m.game.life().day.phase
    }

    /// Конверт с головой адресата: середина и ширина.
    fn envelope(&self, who: Resident, x: f32, y: f32, w: f32, angle: f32) {
        let t = &self.art.props.envelope;
        let h = height(t, w);
        self.painter
            .image_rotated(t, x - w / 2.0, y - h / 2.0, w, h, angle, (x, y), WHITE);
        self.portrait(who, x, y - h * 0.02, h * 0.92, angle);
    }

    /// Голова жителя: середина и высота.
    fn portrait(&self, who: Resident, x: f32, y: f32, tall: f32, angle: f32) {
        self.tinted_portrait(who, x, y, tall, angle, WHITE);
    }

    fn tinted_portrait(&self, who: Resident, x: f32, y: f32, tall: f32, angle: f32, tint: Color) {
        let sprite = &self.art.residents[who.index()];
        if let Some(t) = sprite.face(anim::CALM_FACE) {
            let w = tall * t.width() / t.height();
            let (left, top) = (x - w / 2.0, y - tall / 2.0);
            self.painter
                .image_rotated(t, left, top, w, tall, angle, (x, y), tint);
        }
    }

    /// Конверты перед почтой, конверт в полёте и крупный конверт во время дороги.
    fn letters(&self) {
        let day = &self.m.game.life().day;
        let shown = town::square_targets(Phase::Choosing, &day.letters);
        let place = |r: Resident| {
            let t = shown.iter().find(|t| t.id == town::letter_target(r))?;
            let (x, y, w, h) = t.shape.bounds();
            Some((x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0))
        };
        match day.phase {
            Phase::Choosing => {
                let age = self.m.reactions.age(Actor::Envelopes, self.m.now);
                for (i, &r) in day.letters.iter().enumerate() {
                    let Some((x, y)) = place(r) else { continue };
                    // Вылетают из почты по одному и покачиваются.
                    let out = age.map_or(1.0, |a| pop(a / 0.45 - 0.25 * i as f32));
                    let sway = self.m.now * 2.0 + i as f32 * 1.3;
                    let w = 186.0 * out * pressed_scale(self.m, town::letter_target(r));
                    let y = y + 60.0 * (1.0 - out) + sway.sin() * 5.0;
                    self.painter.spot(x, y + 82.0, 70.0 * out, 14.0, SHADOW);
                    self.envelope(r, x, y, w, (sway * 0.8).sin() * 2.5);
                }
            }
            Phase::Road(r) => {
                let (bx, by, bw) = BIG_ENVELOPE;
                let part = self
                    .m
                    .reactions
                    .age(Actor::Letter(r), self.m.now)
                    .map_or(1.0, |a| ease(a / LETTER_FLIGHT));
                let from = place(r).unwrap_or((bx, by));
                let x = from.0 + (bx - from.0) * part;
                let y = from.1 + (by - from.1) * part - 120.0 * part * (1.0 - part);
                let w = 186.0 + (bw - 186.0) * part;
                self.painter.spot(x, y + w * 0.4, w * 0.45, 16.0, SHADOW);
                let sway = (self.m.now * 1.7).sin() * 2.0;
                self.envelope(r, x, y, w, sway);
            }
            _ => {}
        }
    }

    /// Где сейчас марка, если её показывают: середина, ширина и угол. Сначала она крупно
    /// посередине, потом улетает в точку (`to_x`, `to_y`).
    fn stamp(&self, to_x: f32, to_y: f32) -> Option<(f32, f32, f32, Resident)> {
        let (r, age) = Resident::ALL.into_iter().find_map(|r| {
            let age = self.m.reactions.age(Actor::Stamp(r), self.m.now)?;
            Some((r, age))
        })?;
        let part = stamp_flight(age);
        let (x, y) = (960.0, 430.0);
        Some((
            x + (to_x - x) * part,
            y + (to_y - y) * part - 160.0 * part * (1.0 - part),
            300.0 * pop(age / 0.45) * (1.0 - 0.82 * part),
            r,
        ))
    }

    fn stamp_picture(&self, x: f32, y: f32, w: f32, r: Resident) {
        let angle = (self.m.now * 3.0).sin() * 4.0;
        let t = &self.art.props.stamp;
        let h = height(t, w);
        if w > 200.0 {
            self.stars(x, y, (self.m.now * 0.6).fract(), 9);
        }
        self.painter
            .image_rotated(t, x - w / 2.0, y - h / 2.0, w, h, angle, (x, y), WHITE);
        self.portrait(r, x, y, h * 0.62, angle);
    }

    /// Подарок городку появляется у дома того, кто его подарил.
    fn new_gift(&self) {
        for r in Resident::ALL {
            let Some(age) = self.m.reactions.age(Actor::Gift(r), self.m.now) else {
                continue;
            };
            let s = house_spot(r);
            // Коробка раскрывается, и на её месте остаётся украшение.
            let w = 120.0 * pop(age / 0.5) * (1.0 - ease((age - GIFT_OPENS) / 0.35));
            let y = s.base + 20.0 - hop(age / 2.0) * 30.0;
            self.shadow(s.x, s.base + 16.0, 62.0);
            self.stars(s.x, y - 60.0, age / 2.2, 8);
            self.put(&self.art.props.gift, &spot(s.x, y, w), 1.0);
        }
    }

    /// Насколько уже видно украшение номер `n` у этого дома: каждый подарок это одно.
    fn decoration(&self, r: Resident, n: u8) -> f32 {
        let got = self.m.game.life().keep.gifts[r.index()];
        if got != n {
            return if got > n { 1.0 } else { 0.0 };
        }
        match self.m.reactions.age(Actor::Gift(r), self.m.now) {
            Some(age) => pop((age - GIFT_OPENS) / 0.4),
            None if self.m.game.wrapped() == Some(r) => 0.0,
            None => 1.0,
        }
    }

    /// Первый подарок: флажки на доме.
    fn garland(&self, r: Resident, (x, y, w, h): (f32, f32, f32, f32)) {
        let size = self.decoration(r, 1);
        if size <= 0.0 {
            return;
        }
        let (cx, cy, wide) = garland_place(r);
        let t = &self.art.garland;
        let gw = wide * w * size;
        let sway = (self.m.now * 1.4 + r.index() as f32).sin() * 1.3;
        let (gx, gy) = (x + cx * w, y + cy * h);
        self.painter.image_rotated(
            t,
            gx - gw / 2.0,
            gy,
            gw,
            height(t, gw),
            sway,
            (gx, gy),
            WHITE,
        );
    }

    /// Второй подарок: маленькая клумба у крыльца.
    fn flower_bed(&self, r: Resident) {
        let size = self.decoration(r, 2);
        if size > 0.0 {
            let (x, base) = flower_bed_place(r);
            self.shadow(x, base - 6.0, 44.0 * size);
            self.put(&self.art.flowers, &spot(x, base, 84.0), size);
        }
    }

    fn album(&self) {
        let (x, y) = ALBUM;
        let w = 150.0 * pressed_scale(self.m, town::ALBUM);
        let t = &self.art.album;
        let h = height(t, w);
        self.shadow(x, y + h * 0.42, w * 0.5);
        self.painter.image(t, x - w / 2.0, y - h / 2.0, w, h, WHITE);
    }

    /// Рука показывает, куда нажать.
    fn hand(&self) {
        let Some(id) = self.m.game.hint() else { return };
        let targets = self.m.game.targets();
        let Some(t) = targets.iter().find(|t| t.id == id) else {
            return;
        };
        let (x, y, w, h) = t.shape.bounds();
        let (x, y) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
        // Кончик пальца на картинке справа внизу. На верхней половине экрана рука
        // показывает снизу вверх: так она не закрывает того, на кого показывает.
        const TIP: (f32, f32) = (0.6, 0.97);
        let hand = &self.art.props.hand;
        let hw = 132.0;
        let hh = height(hand, hw);
        let back = 12.0 + (self.m.now * 5.0).sin() * 12.0;
        let from_below = y < 620.0;
        let (turn, tip) = if from_below {
            (180.0, y + h as f32 * 0.24 + back)
        } else {
            (0.0, y - h as f32 * 0.1 - back)
        };
        let (left, top) = (x - hw * TIP.0, tip - hh * TIP.1);
        self.painter
            .image_rotated(hand, left, top, hw, hh, turn, (x, tip), WHITE);
    }

    fn house(&mut self, r: Resident) {
        let s = house_spot(r);
        let t = &self.art.houses[r.index()];
        // Дом, где ждут письмо, покачивается.
        let calls = if self.phase() == Phase::Road(r) {
            1.0 + 0.022 * (self.m.now * 4.5).sin()
        } else {
            1.0
        };
        let scale = calls * pressed_scale(self.m, town::house_target(r));
        self.shadow(s.x, s.base - 12.0, s.w * 0.56);
        if let Some(from) = self.art.smoke[r.index()] {
            let (w, h) = (s.w * scale, height(t, s.w * scale));
            let (x, y) = (s.x - w / 2.0 + from[0] * w, s.base - h + from[1] * h);
            self.smoke(x, y + 6.0, r.index() as f32);
        }
        let place = self.put(t, &s, scale);
        self.windows(r, place);
        self.garland(r, place);
    }

    /// Дым из трубы: клубы поднимаются, растут и тают. Рисуется под домом.
    fn smoke(&self, x: f32, y: f32, seed: f32) {
        const PUFFS: usize = 6;
        const LIFE: f32 = 3.6;
        for i in 0..PUFFS {
            let t = ((self.m.now + seed) / LIFE + i as f32 / PUFFS as f32).fract();
            let r = 13.0 + 26.0 * t;
            let drift = (t * 5.0 + i as f32 * 1.7).sin() * 7.0 * t + 16.0 * t;
            let alpha = 0.95 * (1.0 - t) * (t * 8.0).min(1.0);
            self.painter.spot(
                x + drift,
                y - 92.0 * t,
                r,
                r,
                Color::new(0.96, 0.95, 0.93, alpha),
            );
        }
    }

    fn resident(&mut self, r: Resident) {
        if self.m.game.prank().is_some_and(|p| p.who() == r) {
            return;
        }
        if r != Resident::Lenivets && self.dusk.is_some_and(|d| d.bedtime) {
            return;
        }
        let town::Point { x, y } = town::porch(r);
        let (anim, time) = self.resident_anim(r, self.dusk.is_none());
        self.shadow(x, y - 3.0, 40.0);
        let art = self.art;
        self.puppet(
            &art.residents[r.index()],
            anim,
            time,
            x,
            y,
            RESIDENT_HEIGHT,
            false,
            self.m.cross(Speaker::Resident(r)),
        );
    }

    fn fountain(&mut self) {
        let age = self.m.reactions.age(Actor::Fountain, self.m.now);
        let speed = if age.is_some() { 16.0 } else { 7.0 };
        let i = (self.m.now * speed) as usize % self.art.fountain.len();
        let scale = pressed_scale(self.m, town::FOUNTAIN);
        self.shadow(FOUNTAIN.x, FOUNTAIN.base - 14.0, FOUNTAIN.w * 0.54);
        let (x, y, w, h) = self.put(&self.art.fountain[i], &FOUNTAIN, scale);
        let Some(age) = age else { return };
        // Брызги: капли летят вверх и в стороны по дуге.
        let (cx, cy) = (x + w / 2.0, y + h * 0.08);
        for i in 0..14 {
            let t = age * 1.4 - (i % 7) as f32 * 0.16;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let side = (i as f32 * 2.399).sin() * 88.0;
            let up = 120.0 + (i as f32 * 1.7).cos() * 26.0;
            let r = 9.0 * (1.0 - 0.5 * t);
            self.painter.spot(
                cx + side * t,
                cy - up * t * (1.0 - t) * 4.0 * 0.6 + 40.0 * t * t,
                r,
                r,
                Color::new(0.62, 0.88, 1.0, 1.0 - t * 0.6),
            );
        }
    }

    fn tree(&mut self) {
        let age = self.m.reactions.age(Actor::Bird, self.m.now);
        let scale = pressed_scale(self.m, town::TREE);
        self.shadow(TREE.x, TREE.base - 6.0, TREE.w * 0.4);
        let (x, y, w, h) = self.put(&self.art.tree, &TREE, scale);
        let bird = &self.art.bird;
        // Птичка на картинке того же масштаба, что дерево.
        let bw = w * bird.width() / self.art.tree.width();
        let bh = height(bird, bw);
        let perch = self.art.perch;
        let up = age.map_or(0.0, |a| hop(a) * 34.0);
        let sway = (self.m.now * 1.3).sin() * 1.2;
        self.painter.image(
            bird,
            x + perch[0] * w - bw / 2.0,
            y + perch[1] * h - bh - up + sway * 0.5,
            bw,
            bh,
            WHITE,
        );
    }

    fn bell(&mut self) {
        let scale = pressed_scale(self.m, town::BELL);
        self.shadow(BELL.x, BELL.base - 12.0, BELL.w * 0.52);
        let b = &self.art.bell;
        let (x, y, w, h) = self.put(&b.frame, &BELL, scale);
        let angle = self
            .m
            .reactions
            .age(Actor::Bell, self.m.now)
            .map_or(0.0, bell_angle);
        let pivot = (x + b.axis[0] * w, y + b.axis[1] * h);
        self.painter
            .image_rotated(&b.bell, x, y, w, h, angle, pivot, WHITE);
        self.painter.image(&b.rope, x, y, w, h, WHITE);
    }

    fn post(&mut self) {
        self.shadow(POST.x, POST.base - 14.0, POST.w * 0.54);
        self.put(&self.art.post, &POST, pressed_scale(self.m, town::POST));
    }

    fn corner(&mut self) {
        self.shadow(CORNER.x, CORNER.base - 40.0, CORNER.w * 0.55);
        self.put(&self.art.corner, &CORNER, 1.0);
        if !self.seated() {
            self.put(&self.art.stool, &STOOL, 1.0);
        }
        self.put(&self.art.sign, &SIGN, 1.0);
    }

    /// Тележка с голубем: целая тележка, голубь, передняя стенка поверх него.
    fn cart(&mut self) {
        let Cart { at, left } = self.m.cart;
        let h = height(&self.art.cart, CART_W);
        // На ходу тележка подпрыгивает, голубь чуть отстаёт от неё.
        let bounce = |phase: f32| {
            if self.m.riding {
                (self.m.now * 17.0 + phase).sin().abs() * 5.0
            } else {
                0.0
            }
        };
        let (y, dip) = (at.y - h - bounce(0.0), bounce(0.8));
        self.shadow(at.x, at.y - 6.0, CART_W * 0.48);
        if self.m.riding {
            self.dust(at.x + if left { 60.0 } else { -60.0 }, at.y, left);
        }
        let x = at.x - CART_W / 2.0;
        self.painter
            .image_flipped(&self.art.cart, x, y, CART_W, h, left, WHITE);
        // Середина кузова левее середины картинки: справа ручка.
        let seat = if left { 0.59 } else { 0.41 };
        let (anim, time) = self.pigeon_anim();
        let art = self.art;
        self.puppet(
            &art.pigeon,
            anim,
            time,
            x + CART_W * seat,
            at.y - h * 0.44 - dip,
            PIGEON_HEIGHT,
            left,
            self.m.cross(Speaker::Pigeon),
        );
        if let Phase::Road(r) = self.phase() {
            // Письмо едет в кузове рядом с голубем.
            let side = if left { -1.0 } else { 1.0 };
            let (ex, ey) = (x + CART_W * seat + side * 46.0, at.y - h * 0.84 - dip);
            self.envelope(r, ex, ey, 78.0, side * 8.0);
        }
        self.painter
            .image_flipped(&self.art.cart_front, x, y, CART_W, h, left, WHITE);
    }

    fn dust(&self, x: f32, y: f32, left: bool) {
        for i in 0..4 {
            let t = (self.m.now * 1.8 + i as f32 * 0.25).fract();
            let back = if left { 1.0 } else { -1.0 } * 46.0 * t;
            let r = 7.0 + 13.0 * t;
            self.painter.spot(
                x + back,
                y - 5.0 - 12.0 * t,
                r,
                r * 0.8,
                Color::new(0.93, 0.85, 0.66, 0.55 * (1.0 - t)),
            );
        }
    }
}

/// Площадь. Предметы рисуются по порядку: что ниже на экране, то ближе.
pub fn square(painter: &mut Painter, art: &Town, m: &Moment) {
    #[derive(Clone, Copy)]
    enum Thing {
        House(Resident),
        Resident(Resident),
        Fountain,
        Tree,
        Bell,
        Post,
        Corner,
        Flowers,
        Bench,
        Lamp(usize),
        Cart,
        Album,
        FlowerBed(Resident),
        Mess,
        Prankster,
    }
    let dusk = Dusk::of(m);
    painter.set_shade(dusk.map_or(WHITE, |d| d.shade));
    let (w, h) = (CANVAS_W as f32, CANVAS_H as f32);
    painter.image(&art.ground, 0.0, 0.0, w, h, WHITE);
    let mut things = vec![
        (FOUNTAIN.base, Thing::Fountain),
        (TREE.base, Thing::Tree),
        (BELL.base, Thing::Bell),
        (POST.base, Thing::Post),
        (CORNER.base, Thing::Corner),
        (FLOWERS.base, Thing::Flowers),
        (BENCH.base, Thing::Bench),
        (LAMPS[0].base, Thing::Lamp(0)),
        (LAMPS[1].base, Thing::Lamp(1)),
        (m.cart.at.y, Thing::Cart),
        (ALBUM.1 + 50.0, Thing::Album),
    ];
    for r in Resident::ALL {
        things.push((house_spot(r).base, Thing::House(r)));
        things.push((town::porch(r).y, Thing::Resident(r)));
        things.push((flower_bed_place(r).1, Thing::FlowerBed(r)));
    }
    if let Some(p) = m.game.prank() {
        things.push((p.spot().y - 1.0, Thing::Mess));
        things.push((prank::depth(p.at().0), Thing::Prankster));
    }
    things.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut pen = Pen {
        painter,
        art,
        m,
        dusk,
    };
    for (_, thing) in things {
        match thing {
            Thing::House(r) => pen.house(r),
            Thing::Resident(r) => pen.resident(r),
            Thing::Fountain => pen.fountain(),
            Thing::Tree => pen.tree(),
            Thing::Bell => pen.bell(),
            Thing::Post => pen.post(),
            Thing::Corner => pen.corner(),
            Thing::Flowers => {
                pen.shadow(FLOWERS.x, FLOWERS.base - 10.0, FLOWERS.w * 0.52);
                pen.put(&art.flowers, &FLOWERS, 1.0);
            }
            Thing::Bench => {
                pen.put(&art.bench, &BENCH, 1.0);
            }
            Thing::Lamp(i) => {
                let place = pen.put(&art.lamp, &LAMPS[i], 1.0);
                pen.lamp_light(place);
            }
            Thing::Cart => pen.cart(),
            Thing::Album => pen.album(),
            Thing::FlowerBed(r) => pen.flower_bed(r),
            Thing::Mess => pen.mess(),
            Thing::Prankster => pen.prankster(),
        }
    }
    pen.painter.set_shade(WHITE);
    pen.night_sky();
    pen.marks();
    pen.letters();
    pen.corner_button();
    pen.new_gift();
    pen.party();
    if let Some((x, y, w, r)) = pen.stamp(ALBUM.0, ALBUM.1) {
        pen.stamp_picture(x, y, w, r);
    }
    pen.hand();
}
