//! Комната жителя: дверь, хозяин, голубь на двери и задание.

use super::*;
use crate::motion::{ease, pop, Rest};
use crate::stage::{Look, Place};
use contract::Game as _;
use gorodok_core::arcade::Play;
use gorodok_core::circles::{Mark, Slot, GAMES};
use gorodok_core::game::Game;
use gorodok_core::tasks::{gears, hide, item, nuts, pie, Task};

/// Дверь и голубь около неё: голубь сидит сверху. В пекарне дверь ниже стола, а голубь
/// стоит рядом, иначе они закрыли бы гостей.
fn door_spot(r: Resident) -> (Spot, (f32, f32)) {
    match r {
        Resident::Kot => (spot(390.0, 1056.0, 172.0), (556.0, 1050.0)),
        _ => (spot(390.0, 990.0, 226.0), (390.0, 636.0)),
    }
}

/// Хозяин стоит справа, середина комнаты для задания.
const HOST: (f32, f32, f32) = (1550.0, 1020.0, 450.0);
/// Кот стоит за столом.
const KOT: (f32, f32, f32) = (1550.0, 740.0, 450.0);
/// Дальний край стола в пекарне: всё, что ниже, закрывает того, кто за столом.
const TABLE_TOP: f32 = 666.0;
/// Где на столе стоят тарелки: середина.
const PLATES_Y: f32 = 716.0;
const PLATE_W: f32 = 150.0;
/// Кусочек, который ребёнок взял: ключ для [`crate::motion::Slides`] и место над пирогом.
const HELD_PIECE: TargetId = pie::PIE;
const PIECE_AT: (f32, f32) = (1535.0, 585.0);
/// Полка, на которой стоит то, что чинит Ёж: середина низа и высота вещи.
const BROKEN: (f32, f32, f32) = (466.0, 309.0, 212.0);

/// Доска под полкой с играми: левый верхний угол и размер.
const SHELF_BOARD: (f32, f32, f32, f32) = (520.0, 30.0, 890.0, 926.0);

/// Дверца котла Дракончика: середина и радиус отверстия.
const FIREBOX: (f32, f32, f32) = (955.0, 506.0, 63.0);

/// Места предметов задания. Кусочек гостя лежит у пирога, пока гостю его не дали.
pub fn rests(task: &Task) -> Vec<(TargetId, Rest)> {
    let at = |p: (i32, i32), size: f32| Rest {
        x: p.0 as f32,
        y: p.1 as f32,
        size,
    };
    let lifted = |r: Rest, held: bool| {
        if held {
            Rest {
                y: r.y - 26.0,
                size: r.size * 1.15,
                ..r
            }
        } else {
            r
        }
    };
    match task {
        Task::Hide(_) => Vec::new(),
        Task::Nuts(t) => {
            let v = t.view();
            let mut inside = vec![0; v.baskets.len()];
            let place = |(i, n): (usize, &nuts::Nut)| {
                let rest = match n.basket {
                    Some(b) => {
                        inside[b] += 1;
                        let (x, y) = v.basket_at(b);
                        // Орехи лежат в корзинке рядком.
                        let shift = [0.0, -44.0, 44.0, 0.0][(inside[b] - 1) % 4];
                        Rest {
                            x: x as f32 + shift,
                            y: y as f32 - 34.0,
                            size: 0.55,
                        }
                    }
                    None => lifted(at(n.at, 1.0), v.held == Some(i)),
                };
                (item(i), rest)
            };
            v.nuts.iter().enumerate().map(place).collect()
        }
        Task::Gears(t) => {
            let v = t.view();
            let place = |(i, g): (usize, &gears::Gear)| {
                let rest = match g.socket {
                    Some(s) => at(v.socket_at(s), 1.0),
                    None => lifted(at(g.at, 1.0), v.held == Some(i)),
                };
                (item(i), rest)
            };
            v.gears.iter().enumerate().map(place).collect()
        }
        Task::Pie(t) => {
            let v = t.view();
            let hand = |size| Rest {
                x: PIECE_AT.0,
                y: PIECE_AT.1,
                size,
            };
            let mut all = vec![(HELD_PIECE, hand(if v.held { 1.0 } else { 0.0 }))];
            all.extend(v.guests.iter().enumerate().map(|(i, g)| {
                let rest = if g.served {
                    Rest {
                        x: g.at.0 as f32,
                        y: PLATES_Y - 8.0,
                        size: 1.0,
                    }
                } else {
                    hand(0.0)
                };
                (gorodok_core::tasks::place(i), rest)
            }));
            all
        }
    }
}

/// Комната целиком.
pub fn room(painter: &mut Painter, art: &Town, back: &Texture2D, r: Resident, m: &Moment) {
    painter.image(back, 0.0, 0.0, CANVAS_W as f32, CANVAS_H as f32, WHITE);
    let mut pen = Pen {
        painter,
        art,
        m,
        dusk: None,
    };
    if r == Resident::Drakonchik && m.game.done().is_some() {
        pen.fire();
    }
    if r == Resident::Kot {
        pen.behind_the_table(back);
    } else {
        pen.host(r, HOST);
    }
    let shelf = m.game.shelf();
    if !shelf {
        pen.in_front(r);
    }
    match m.game.task() {
        Some(Task::Hide(t)) => pen.bushes(t.view()),
        Some(Task::Nuts(t)) => pen.nuts(t.view()),
        Some(Task::Gears(t)) => pen.gears(t.view(), back),
        Some(Task::Pie(t)) => pen.pie(t.view()),
        None => {}
    }
    if let Some(age) = m.reactions.age(Actor::Round, m.now) {
        pen.stars(970.0, 470.0, age / 2.0, 12);
    }
    let (_, pigeon) = door_spot(r);
    if let Some((x, y, w, who)) = pen.stamp(pigeon.0, pigeon.1 - 90.0) {
        pen.stamp_picture(x, y, w, who);
    }
    if shelf {
        pen.shelf(r);
    } else {
        pen.ticket(r);
    }
    pen.hand();
}

impl Pen<'_> {
    fn host(&mut self, r: Resident, (x, y, tall): (f32, f32, f32)) {
        let (anim, time) = self.resident_anim(r, false);
        if r != Resident::Kot {
            self.shadow(x, y - 4.0, 150.0);
        }
        let art = self.art;
        let tall = tall * pressed_scale(self.m, town::HOST);
        let cross = self.m.cross(Speaker::Resident(r));
        self.puppet(
            &art.residents[r.index()],
            anim,
            time,
            x,
            y,
            tall,
            false,
            cross,
        );
    }

    /// Дверь на площадь. На ней сидит голубь: отсюда он подсказывает.
    /// Что стоит перед доской с играми: дверь, голубь и вещь, которую чинит Ёж.
    fn in_front(&mut self, r: Resident) {
        if r == Resident::Yozh {
            self.broken_thing(self.m.game);
        }
        self.door(r);
    }

    fn door(&mut self, r: Resident) {
        let (door, (x, y)) = door_spot(r);
        self.shadow(door.x, door.base - 4.0, door.w * 0.62);
        self.put(&self.art.door, &door, pressed_scale(self.m, town::DOOR));
        let (anim, time) = self.pigeon_anim();
        let art = self.art;
        let cross = self.m.cross(Speaker::Pigeon);
        self.puppet(&art.pigeon, anim, time, x, y, PIGEON_HEIGHT, false, cross);
    }

    /// Одна картинка: полёт Дракончика, без которого письмо не доставить. Она выскакивает
    /// и чуть покачивается.
    fn ticket(&mut self, r: Resident) {
        if !self.m.game.ticket() {
            return;
        }
        let (x, y, w, h) = town::ticket_target(r).shape.bounds();
        let (x, y) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
        let age = self.m.reactions.age(Actor::Ticket, self.m.now);
        let calls = 1.0 + 0.015 * (self.m.now * 3.0).sin();
        let size = age.map_or(calls, |a| pop(a / 0.5)) * pressed_scale(self.m, town::TICKET);
        self.shadow(x, y + h as f32 * 0.54, w as f32 * 0.42 * size);
        let at = Place { x, y, size };
        self.tile(Play::first(r), Look::Bright, at);
    }

    fn tile(&mut self, p: Play, look: Look, at: Place) {
        let (art, stage, now) = (self.art, self.m.stage, self.m.now);
        stage.draw_tile(self.painter, art, p, look, at, now);
    }

    /// Полка с шестью играми: сверху большая новая или та, что откроется следующей, под ней
    /// все шесть по порядку. Пройденные со звездой, будущие под замком.
    fn shelf(&mut self, r: Resident) {
        let circles = &self.m.game.life().keep.circles;
        let age = self.m.reactions.age(Actor::Ticket, self.m.now);
        let (big, slot) = self.m.game.shelf_big(r);
        self.shelf_board(age.map_or(1.0, |a| (a / 0.25).min(1.0)));
        self.in_front(r);
        for number in 1..=GAMES {
            let (x, y, w, h) = town::shelf_slot(number);
            let id = TargetId(town::SHELF + u32::from(number));
            let slot = circles.slot(r, number);
            // Маленькие вылетают вслед за большой, одна за другой.
            let out = age.map_or(1.0, |a| pop(a / 0.4 - 0.4 - 0.18 * f32::from(number)));
            let at = self.shelf_place(id, (x, y, w, h), out);
            let look = Look::of(slot, circles.open_all);
            if number == big.number && look == Look::Bright && slot != Slot::Passed {
                self.new_game_glow(at, 0.8);
            }
            self.tile(Play::new(r, number), look, at);
            if slot == Slot::Passed {
                self.passed_star(at, 62.0);
            }
        }
        let look = Look::of(slot, circles.open_all);
        let calls = match look {
            Look::Bright => 1.0 + 0.015 * (self.m.now * 3.0).sin(),
            Look::Locked => 1.0,
        };
        let out = age.map_or(calls, |a| pop(a / 0.5));
        let at = self.shelf_place(town::TICKET, town::SHELF_BIG, out);
        if slot == Slot::New {
            self.new_game_glow(at, 1.0);
        }
        self.tile(big, look, at);
        match slot {
            Slot::Passed => self.passed_star(at, 96.0),
            Slot::Locked if look == Look::Locked => self.who_has_played(r, at),
            _ => {}
        }
    }

    /// Доска под картинками: закрывает остатки задания, и видно только игры.
    fn shelf_board(&mut self, seen: f32) {
        let (x, y, w, h) = SHELF_BOARD;
        let shade = Color::new(0.24, 0.13, 0.05, 0.34 * seen);
        self.painter
            .round_rect(x + 6.0, y + 14.0, w, h, 40.0, shade);
        let (art, stage) = (self.art, self.m.stage);
        stage.draw_board(self.painter, art, SHELF_BOARD, seen);
    }

    /// Середина и размер картинки на полке. Закрытая от нажатия качается.
    fn shelf_place(&self, id: TargetId, slot: (i32, i32, i32, i32), out: f32) -> Place {
        let (x, y, w, h) = slot;
        Place {
            x: x as f32 + w as f32 / 2.0 + self.wobble(id),
            y: y as f32 + h as f32 / 2.0,
            size: w as f32 / town::TICKET_SIZE.0 as f32 * out * pressed_scale(self.m, id),
        }
    }

    /// Свет за новой игрой: она зовёт.
    fn new_game_glow(&self, at: Place, bright: f32) {
        let breath = 1.0 + 0.05 * (self.m.now * 2.2).sin();
        let (w, h) = (town::TICKET_SIZE.0 as f32, town::TICKET_SIZE.1 as f32);
        let k = at.size * breath * 0.86;
        let glow = Color::new(1.0, 0.90, 0.50, bright);
        self.painter.spot(at.x, at.y, w * k, h * k, glow);
        self.painter
            .spot(at.x, at.y, w * k * 0.86, h * k * 0.92, glow);
    }

    /// Звезда на углу пройденной игры.
    fn passed_star(&self, at: Place, w: f32) {
        let (tw, th) = (town::TICKET_SIZE.0 as f32, town::TICKET_SIZE.1 as f32);
        let (x, y) = (
            at.x + tw * at.size * 0.5 - w * 0.34,
            at.y - th * at.size * 0.5 + w * 0.34,
        );
        self.centred(&self.art.props.star, x, y, w, 8.0, WHITE);
    }

    /// Под закрытой игрой видно, чего она ждёт: портреты жителей, у кого в этом круге уже
    /// сыграно, яркие, остальные серые. Если ждёт только завтрашнего дня, там погасший
    /// фонарик, такой же, как над домом на площади.
    fn who_has_played(&self, r: Resident, at: Place) {
        let circles = &self.m.game.life().keep.circles;
        let h = town::TICKET_SIZE.1 as f32 * at.size;
        let y = at.y + h * 0.5 - 58.0 * at.size;
        if circles.mark(r) == Mark::Tomorrow {
            let x = at.x - town::TICKET_SIZE.0 as f32 * at.size * 0.32;
            let y = at.y - h * 0.16;
            let w = 84.0 * at.size;
            self.centred(&self.art.props.dark_lantern, x, y, w, 0.0, WHITE);
            return;
        }
        let waiting = circles.waiting();
        for (i, who) in Resident::ALL.into_iter().enumerate() {
            let x = at.x + 65.0 * at.size * (i as f32 - 2.5);
            let r = 29.0 * at.size;
            let (plate, tint) = if waiting.contains(&who) {
                (
                    Color::new(0.62, 0.58, 0.52, 1.0),
                    Color::new(0.42, 0.40, 0.40, 0.75),
                )
            } else {
                (Color::new(1.0, 0.93, 0.66, 1.0), WHITE)
            };
            self.painter
                .disc(x, y, r + 3.0, Color::new(0.45, 0.28, 0.13, 1.0));
            self.painter.disc(x, y, r, plate);
            self.tinted_portrait(who, x, y, 2.0 * r * 0.86, 0.0, tint);
        }
    }

    /// Насколько предмет качнулся после нажатия, в градусах.
    fn wobble(&self, id: TargetId) -> f32 {
        self.m
            .reactions
            .age(Actor::Thing(id), self.m.now)
            .map_or(0.0, |a| (a * 26.0).sin() * 9.0 * (1.0 - a / 0.8))
    }

    /// Картинка серединой в точке, с поворотом.
    fn centred(&self, t: &Texture2D, x: f32, y: f32, w: f32, angle: f32, tint: Color) {
        let h = height(t, w);
        self.painter
            .image_rotated(t, x - w / 2.0, y - h / 2.0, w, h, angle, (x, y), tint);
    }

    // «Где кузнечик?»

    fn bushes(&mut self, v: &hide::View) {
        let mut order: Vec<usize> = (0..v.bushes.len()).collect();
        order.sort_by_key(|&i| v.bushes[i].at.1);
        for i in order {
            let b = v.bushes[i];
            let (x, y) = (b.at.0 as f32, b.at.1 as f32);
            let w = 224.0 * pressed_scale(self.m, item(i));
            let h = height(&self.art.props.bush, w);
            let here = i == v.secret;
            let age = v.rustle.filter(|_| here && !v.found);
            let shake = age.map_or(0.0, |steps| {
                let t = steps as f32 / contract::STEPS_PER_SECOND as f32;
                (1.0 - t / 0.9).max(0.0)
            });
            self.shadow(x, y + h * 0.44, w * 0.5);
            if shake > 0.0 {
                // Из куста на миг выглядывают усики.
                let up = 34.0 * (shake * std::f32::consts::PI).sin();
                self.grasshopper(x + 14.0, y - h * 0.5 + 118.0 - up, 104.0);
            }
            let angle = self.wobble(item(i)) + (self.m.now * 34.0).sin() * 5.0 * shake;
            let tint = if b.checked {
                Color::new(0.82, 0.86, 0.80, 1.0)
            } else {
                WHITE
            };
            let base = (x, y + h * 0.45);
            self.painter.image_rotated(
                &self.art.props.bush,
                x - w / 2.0,
                y - h / 2.0,
                w,
                h,
                angle,
                base,
                tint,
            );
            if here && v.found {
                let age = self
                    .m
                    .reactions
                    .age(Actor::Thing(item(i)), self.m.now)
                    .map_or(1.0, |a| a / 0.8);
                // Выпрыгнул из куста, сел перед ним и радостно подскакивает.
                let arc = 4.0 * age * (1.0 - age) * 190.0;
                let bounce = if age < 1.0 {
                    arc
                } else {
                    (self.m.now * 7.0).sin().abs() * 16.0
                };
                let from = y;
                let to = y + h * 0.5;
                self.painter.spot(
                    x,
                    y + h * 0.1,
                    130.0,
                    110.0,
                    Color::new(1.0, 0.98, 0.7, 0.75 * age),
                );
                self.grasshopper(x, from + (to - from) * ease(age) - bounce, 186.0);
            }
        }
    }

    /// Кузнечик: середина низа и ширина.
    fn grasshopper(&self, x: f32, base: f32, w: f32) {
        self.put(&self.art.props.grasshopper, &spot(x, base, w), 1.0);
    }

    // «Орехи по корзинкам»

    fn nuts(&mut self, v: &nuts::View) {
        let props = &self.art.props;
        for (i, &kind) in v.baskets.iter().enumerate() {
            let (x, y) = v.basket_at(i);
            let (x, y) = (x as f32, y as f32);
            let id = gorodok_core::tasks::place(i);
            let w = 200.0 * pressed_scale(self.m, id);
            let h = height(&props.basket, w);
            self.shadow(x, y + 100.0, w * 0.56);
            self.painter
                .image(&props.basket, x - w / 2.0, y + 106.0 - h, w, h, WHITE);
            // Ярлычок: какие орехи сюда.
            self.painter
                .disc(x, y + 50.0, 48.0, Color::new(0.42, 0.26, 0.12, 1.0));
            self.painter
                .disc(x, y + 50.0, 43.0, Color::new(1.0, 0.97, 0.88, 1.0));
            self.nut(kind, x, y + 50.0, 0.5, 0.0);
        }
        let mut order: Vec<usize> = (0..v.nuts.len()).collect();
        // Взятый орех поверх всех.
        order.sort_by_key(|&i| v.held == Some(i));
        for i in order {
            let Some(at) = self.m.slides.at(item(i)) else {
                continue;
            };
            if v.nuts[i].basket.is_none() {
                self.shadow(at.x, v.nuts[i].at.1 as f32 + 68.0, 58.0 * at.size);
            }
            let scale = at.size * pressed_scale(self.m, item(i));
            self.nut(v.nuts[i].kind, at.x, at.y, scale, self.wobble(item(i)));
        }
    }

    /// Орех серединой в точке. Все виды одной высоты.
    fn nut(&self, kind: u8, x: f32, y: f32, scale: f32, angle: f32) {
        let nuts = &self.art.props.nuts;
        let t = &nuts[kind as usize % nuts.len()];
        let w = 142.0 * scale * (t.width() / t.height()).min(1.12);
        self.centred(t, x, y, w, angle, WHITE);
    }

    // «Почини механизм»

    /// Доска с осями: собрана из досок верстака, чтобы не спорила с комнатой.
    fn board(&mut self, back: &Texture2D, from: f32, to: f32) {
        const TOP: f32 = 122.0;
        const PLANK: f32 = 62.0;
        const PLANKS: usize = 4;
        let dark = Color::new(0.30, 0.17, 0.07, 1.0);
        let h = PLANK * PLANKS as f32;
        self.painter
            .rect(from - 9.0, TOP - 9.0, to - from + 18.0, h + 18.0, dark);
        for i in 0..PLANKS {
            let y = TOP + PLANK * i as f32;
            let corners = [
                [from, y],
                [to, y],
                [to, y + PLANK - 3.0],
                [from, y + PLANK - 3.0],
            ];
            // Доски берут разные куски, чтобы сучки не повторялись.
            let shift = 34.0 * i as f32;
            let part = [
                (640.0 + shift) / 1920.0,
                424.0 / 1080.0,
                (1130.0 + shift) / 1920.0,
                452.0 / 1080.0,
            ];
            self.painter.quad(Some(back), corners, part, [WHITE; 4]);
        }
    }

    fn gears(&mut self, v: &gears::View, back: &Texture2D) {
        let ends = (v.socket_at(0).0, v.socket_at(v.sockets.len() - 1).0);
        self.board(back, ends.0 as f32 - 140.0, ends.1 as f32 + 140.0);
        for (i, &size) in v.sockets.iter().enumerate() {
            let (x, y) = v.socket_at(i);
            let id = gorodok_core::tasks::place(i);
            let w = gears::diameter(size) as f32 * 1.22 * pressed_scale(self.m, id);
            let (x, y) = (x as f32, y as f32);
            self.centred(&self.art.props.socket, x, y, w, 0.0, WHITE);
            self.painter
                .disc(x, y, 11.0, Color::new(0.25, 0.16, 0.10, 1.0));
            self.painter
                .disc(x - 2.0, y - 2.0, 7.0, Color::new(0.75, 0.70, 0.62, 1.0));
        }
        // Собранный механизм делает пол-оборота, соседние шестерёнки в разные стороны.
        let turn = self
            .m
            .reactions
            .age(Actor::Round, self.m.now)
            .map_or(0.0, |a| 180.0 * ease(a / 1.8));
        let mut order: Vec<usize> = (0..v.gears.len()).collect();
        order.sort_by_key(|&i| v.held == Some(i));
        for i in order {
            let Some(at) = self.m.slides.at(item(i)) else {
                continue;
            };
            let g = v.gears[i];
            let d = gears::diameter(g.size) as f32;
            if g.socket.is_none() {
                self.shadow(at.x, g.at.1 as f32 + d * 0.5, d * 0.48 * at.size);
            }
            let side = g
                .socket
                .map_or(0.0, |s| if s % 2 == 0 { 1.0 } else { -1.0 });
            let w = d * at.size * pressed_scale(self.m, item(i));
            let angle = side * turn + self.wobble(item(i));
            self.centred(&self.art.props.gear, at.x, at.y, w, angle, WHITE);
        }
    }

    /// То, что Ёж чинит: стоит на полке серым, а починенное оживает.
    fn broken_thing(&mut self, game: &Game) {
        let fixed = game.done().is_some();
        let tint = if fixed {
            WHITE
        } else {
            Color::new(0.62, 0.62, 0.68, 1.0)
        };
        let (x, base, h) = BROKEN;
        let props = &self.art.props;
        let now = self.m.now;
        let hop = if fixed {
            (now * 5.0).sin().abs() * 6.0
        } else {
            0.0
        };
        let put = |t: &Texture2D| {
            let w = h * t.width() / t.height();
            let (left, top) = (x - w / 2.0, base - h - hop);
            self.painter.image(t, left, top, w, h, tint);
            (left, top, w)
        };
        match game.repair() {
            0 => {
                let i = if fixed { (now * 14.0) as usize } else { 0 };
                put(&self.art.fountain[i % self.art.fountain.len()]);
            }
            1 => {
                put(&props.carousel);
            }
            _ => {
                let (left, top, w) = put(&props.clock);
                // Середина циферблата и ось каждой стрелки долями картинок.
                let (cx, cy) = (left + w * 0.4945, top + h * 0.353);
                let time = if fixed { now } else { 0.0 };
                for (hand, axis, angle) in [
                    (&props.hour_hand, 0.80, -58.0 + time * 20.0),
                    (&props.minute_hand, 0.85, 70.0 + time * 240.0),
                ] {
                    let k = w / props.clock.width();
                    let (hw, hh) = (hand.width() * k, hand.height() * k);
                    let (hx, hy) = (cx - hw / 2.0, cy - hh * axis);
                    self.painter
                        .image_rotated(hand, hx, hy, hw, hh, angle, (cx, cy), tint);
                }
            }
        }
        if fixed {
            self.stars(x, base - h * 0.6, (now * 0.5).fract(), 5);
        }
    }

    /// Искорки собраны: в котле Дракончика снова горит огонь.
    fn fire(&mut self) {
        let (x, y, r) = FIREBOX;
        let now = self.m.now;
        let warm = 0.85 + 0.08 * (now * 7.0).sin() + 0.05 * (now * 11.3).sin();
        self.painter.spot(
            x,
            y,
            r * 3.2,
            r * 3.0,
            Color::new(1.0, 0.62, 0.2, 0.42 * warm),
        );
        self.painter
            .disc(x, y, r, Color::new(0.86, 0.27, 0.05, 1.0));
        // Язычки пламени: каждый колышется по-своему и не вылезает за дверцу.
        for (i, dx) in [-0.46f32, 0.42, 0.0, -0.2, 0.22].into_iter().enumerate() {
            let own = now * (5.0 + i as f32) + i as f32 * 1.7;
            let tall = r * (0.66 + 0.12 * own.sin());
            let (fx, fy) = (
                x + r * dx + 3.0 * (own * 0.7).sin(),
                y + r * 0.72 - tall * 0.72,
            );
            let glow = Color::new(1.0, 0.66 + 0.06 * i as f32, 0.16 + 0.08 * i as f32, 0.95);
            self.painter.spot(fx, fy, r * 0.42, tall, glow);
        }
    }

    // «Пирог для гостей»

    /// Кот и гости стоят за столом: стол рисуется поверх них ещё раз.
    fn behind_the_table(&mut self, back: &Texture2D) {
        self.host(Resident::Kot, KOT);
        if let Some(Task::Pie(t)) = self.m.game.task() {
            let art = self.art;
            for (i, g) in t.view().guests.iter().enumerate() {
                let id = gorodok_core::tasks::place(i);
                let own = self.m.now + 0.41 * i as f32;
                let anim = if g.served { anim::HAPPY } else { anim::IDLE };
                self.puppet(
                    &art.residents[g.who.index()],
                    anim,
                    own,
                    g.at.0 as f32,
                    KOT.1,
                    410.0 * pressed_scale(self.m, id),
                    false,
                    false,
                );
            }
        }
        let (w, h) = (CANVAS_W as f32, CANVAS_H as f32);
        let part = [0.0, TABLE_TOP / h, 1.0, 1.0];
        let corners = [[0.0, TABLE_TOP], [w, TABLE_TOP], [w, h], [0.0, h]];
        self.painter.quad(Some(back), corners, part, [WHITE; 4]);
    }

    fn pie(&mut self, v: &pie::View) {
        let props = &self.art.props;
        for g in &v.guests {
            self.centred(&props.plate, g.at.0 as f32, PLATES_Y, PLATE_W, 0.0, WHITE);
        }
        let whole = !v.held && v.guests.iter().all(|g| !g.served);
        let t = if whole { &props.pie } else { &props.cut_pie };
        let (x, y) = (pie::PIE_AT.0 as f32, pie::PIE_AT.1 as f32);
        let w = 236.0 * pressed_scale(self.m, pie::PIE);
        self.centred(t, x, y + 6.0, w, self.wobble(pie::PIE), WHITE);
        let pieces = (0..v.guests.len()).map(gorodok_core::tasks::place);
        for id in pieces.chain([HELD_PIECE]) {
            if let Some(at) = self.m.slides.at(id).filter(|at| at.size > 0.05) {
                let w = PLATE_W * at.size;
                self.centred(&props.piece, at.x, at.y, w, self.wobble(id), WHITE);
            }
        }
    }

    /// Звёздочки разлетаются из точки. `part` это пройденная доля их пути.
    pub(super) fn stars(&self, x: f32, y: f32, part: f32, count: usize) {
        for i in 0..count {
            let angle = i as f32 / count as f32 * std::f32::consts::TAU + 0.4;
            let far = (190.0 + 70.0 * (i % 3) as f32) * ease(part) * count as f32 / 12.0;
            let size = (34.0 + 12.0 * (i % 3) as f32) * pop(part * 4.0);
            let tint = Color::new(1.0, 1.0, 1.0, ((1.0 - part) * 2.0).clamp(0.0, 1.0));
            self.centred(
                &self.art.props.star,
                x + far * angle.cos(),
                y + far * angle.sin() * 0.7 - 60.0 * part * (1.0 - part),
                size,
                part * 200.0 + 40.0 * i as f32,
                tint,
            );
        }
    }
}
