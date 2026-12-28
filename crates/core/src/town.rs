//! Площадь и комната: где что стоит, на что можно нажать, как едет тележка.
//!
//! Все числа в точках холста 1920×1080. Точка тележки это середина низа колёс.

use crate::circles::GAMES;
use crate::content::Resident;
use crate::day::Phase;
use contract::{Shape, Target, TargetId, Trigger, CANVAS_H, CANVAS_W};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    pub fn distance(self, other: Point) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

pub const PLAY: TargetId = TargetId(1);
pub const DOOR: TargetId = TargetId(2);
pub const HOST: TargetId = TargetId(3);
/// Картинка аркады в комнате.
pub const TICKET: TargetId = TargetId(4);
/// Маленькие картинки на полке: за этим номером идут игры с первой по шестую.
pub const SHELF: u32 = 300;
/// Альбом марок на площади, кнопка «назад» и подарки внутри него.
pub const ALBUM: TargetId = TargetId(6);
pub const ALBUM_BACK: TargetId = TargetId(7);
pub const ALBUM_GIFTS: TargetId = TargetId(8);
const ALBUM_STAMPS: u32 = 50;
/// Весь экран: ночью на нажатие мимо кнопки отвечает сверчок.
pub const NIGHT: TargetId = TargetId(5);
pub const POST: TargetId = TargetId(10);
pub const FOUNTAIN: TargetId = TargetId(11);
pub const TREE: TargetId = TargetId(12);
pub const BELL: TargetId = TargetId(13);
/// Кнопка «Иди в угут».
pub const CORNER: TargetId = TargetId(14);
/// Свободное место площади. Стоит последним: любая другая цель важнее.
pub const GROUND: TargetId = TargetId(99);
const FIRST_HOUSE: u32 = 20;
const FIRST_LETTER: u32 = 30;

pub fn house_target(r: Resident) -> TargetId {
    TargetId(FIRST_HOUSE + r.index() as u32)
}

pub fn house_of(id: TargetId) -> Option<Resident> {
    let i = id.0.checked_sub(FIRST_HOUSE)? as usize;
    Resident::ALL.get(i).copied()
}

/// Конверт с письмом этому жителю.
pub fn letter_target(r: Resident) -> TargetId {
    TargetId(FIRST_LETTER + r.index() as u32)
}

pub fn letter_of(id: TargetId) -> Option<Resident> {
    let i = id.0.checked_sub(FIRST_LETTER)? as usize;
    Resident::ALL.get(i).copied()
}

const fn rect(id: TargetId, x: i32, y: i32, w: i32, h: i32) -> Target {
    Target {
        id,
        shape: Shape::Rect { x, y, w, h },
        trigger: Trigger::OnRelease,
    }
}

/// Кнопка «играть» на заставке.
pub const PLAY_BUTTON: (i32, i32, i32) = (960, 972, 98);

pub fn title_targets() -> Vec<Target> {
    let (cx, cy, r) = PLAY_BUTTON;
    vec![Target {
        id: PLAY,
        shape: Shape::Circle { cx, cy, r },
        trigger: Trigger::OnRelease,
    }]
}

/// Размер конверта-цели и промежуток между конвертами.
const ENVELOPE_W: i32 = 180;
const ENVELOPE_H: i32 = 165;
const ENVELOPES_Y: i32 = 365;

/// Цели площади: дома, почта, игрушки и сама земля. Пока письмо не выбрано, перед почтой
/// висят конверты; пока оно в тележке, почта молчит.
pub fn square_targets(phase: Phase, letters: &[Resident]) -> Vec<Target> {
    let mut all = Vec::new();
    match phase {
        Phase::Choosing => {
            const MIDDLE: i32 = 970;
            const APART: i32 = ENVELOPE_W + 40;
            let count = letters.len() as i32;
            all.extend(letters.iter().enumerate().map(|(i, &r)| {
                let cx = MIDDLE + APART * (2 * i as i32 + 1 - count) / 2;
                let x = cx - ENVELOPE_W / 2;
                rect(letter_target(r), x, ENVELOPES_Y, ENVELOPE_W, ENVELOPE_H)
            }));
        }
        Phase::Road(_) => {}
        _ => all.push(rect(POST, 700, 370, 360, 320)),
    }
    all.extend([
        rect(house_target(Resident::Enot), 300, 40, 280, 285),
        rect(house_target(Resident::Belka), 820, 40, 280, 285),
        rect(house_target(Resident::Yozh), 1340, 40, 280, 285),
        rect(house_target(Resident::Kot), 300, 770, 280, 290),
        rect(house_target(Resident::Drakonchik), 820, 770, 280, 290),
        rect(house_target(Resident::Lenivets), 1340, 770, 280, 290),
        rect(FOUNTAIN, 620, 90, 160, 180),
        rect(TREE, 1140, 80, 160, 190),
        rect(BELL, 620, 810, 160, 180),
        rect(ALBUM, 1520, 465, 160, 160),
        // Земля на весь холст, а не до безопасной области: дорога видна и по краям, и
        // нажатие на неё не должно оставаться без ответа.
        rect(GROUND, 0, 0, CANVAS_W, CANVAS_H),
    ]);
    all
}

/// Места альбома: слева и справа по три.
const PAGE_CELL: (i32, i32) = (690, 250);

/// Место жителя в альбоме. Ленивцу писем не носят, на его месте подарки городку.
pub fn album_place(r: Resident) -> Target {
    let i = r.index() as i32;
    let (w, h) = PAGE_CELL;
    let id = match r {
        Resident::Lenivets => ALBUM_GIFTS,
        _ => TargetId(ALBUM_STAMPS + r.index() as u32),
    };
    rect(id, 240 + (i / 3) * (w + 60), 200 + (i % 3) * (h + 40), w, h)
}

/// Чьё место в альбоме нажали.
pub fn stamp_of(id: TargetId) -> Option<Resident> {
    let i = id.0.checked_sub(ALBUM_STAMPS)?;
    let r = Resident::ALL.get(i as usize).copied()?;
    (r != Resident::Lenivets).then_some(r)
}

/// Кнопка «назад» на том же месте, что и в аркадах.
pub fn album_targets() -> Vec<Target> {
    let (cx, cy, r) = crate::arcade::BACK_AT;
    let mut all = vec![Target {
        id: ALBUM_BACK,
        shape: Shape::Circle { cx, cy, r },
        trigger: Trigger::OnRelease,
    }];
    all.extend(Resident::ALL.map(album_place));
    all
}

pub fn night_targets() -> Vec<Target> {
    vec![rect(NIGHT, 0, 0, CANVAS_W, CANVAS_H)]
}

/// Ночная заставка: кнопка «играть» начинает новый день, всё остальное спит.
pub fn night_title_targets() -> Vec<Target> {
    let mut all = title_targets();
    all.extend(night_targets());
    all
}

/// Кнопка «Иди в угут»: на том же месте, где во время дороги висит крупный конверт.
pub fn corner_target() -> Target {
    rect(CORNER, 250, 450, 190, 190)
}

/// Где житель стоит у своего дома: середина ступней.
pub fn porch(r: Resident) -> Point {
    match r {
        Resident::Enot => Point::new(326.0, 340.0),
        Resident::Belka => Point::new(1072.0, 334.0),
        Resident::Yozh => Point::new(1592.0, 342.0),
        Resident::Kot => Point::new(335.0, 1064.0),
        Resident::Drakonchik => Point::new(1078.0, 1064.0),
        Resident::Lenivets => Point::new(1590.0, 1062.0),
    }
}

/// Табуретка в уголке и место перед ним, откуда к ней подходят.
pub const STOOL: Point = Point::new(1158.0, 632.0);
pub const CORNER_ENTRY: Point = Point::new(1190.0, 738.0);

/// Цели комнаты: дверь обратно на площадь и хозяин. Хозяин стоит справа, середина
/// комнаты свободна для задания; Кот стоит за столом, и видно его только по пояс, а
/// дверь у него ниже стола, чтобы не закрывать гостей.
pub fn room_targets(r: Resident) -> Vec<Target> {
    match r {
        Resident::Kot => vec![
            rect(DOOR, 270, 768, 240, 292),
            rect(HOST, 1420, 280, 260, 280),
        ],
        _ => vec![
            rect(DOOR, 270, 620, 240, 380),
            rect(HOST, 1420, 560, 260, 460),
        ],
    }
}

/// Размер картинки аркады.
pub const TICKET_SIZE: (i32, i32) = (440, 340);

/// Картинка аркады висит там, где не закрывает сделанное: гостей с пирогом, собранный
/// механизм, кузнечика, холодную печку.
pub fn ticket_target(r: Resident) -> Target {
    let (x, y) = match r {
        Resident::Enot => (740, 50),
        Resident::Belka | Resident::Lenivets => (740, 260),
        Resident::Yozh => (740, 630),
        Resident::Kot => (780, 730),
        Resident::Drakonchik => (740, 690),
    };
    rect(TICKET, x, y, TICKET_SIZE.0, TICKET_SIZE.1)
}

/// Полка с шестью играми: сверху большая картинка, под ней все шесть в два ряда. Дверь
/// и хозяин остаются по краям.
pub const SHELF_BIG: (i32, i32, i32, i32) = (723, 84, 484, 374);
const SHELF_SMALL: (i32, i32) = (250, 193);

/// Место игры `number` на полке: левый верхний угол и размер.
pub fn shelf_slot(number: u8) -> (i32, i32, i32, i32) {
    let i = i32::from(number.clamp(1, GAMES) - 1);
    let (w, h) = SHELF_SMALL;
    (550 + 290 * (i % 3), 500 + 233 * (i / 3), w, h)
}

pub fn shelf_targets() -> Vec<Target> {
    let (x, y, w, h) = SHELF_BIG;
    let mut all = vec![rect(TICKET, x, y, w, h)];
    all.extend((1..=GAMES).map(|n| {
        let (x, y, w, h) = shelf_slot(n);
        rect(TargetId(SHELF + u32::from(n)), x, y, w, h)
    }));
    all
}

/// Где тележка стоит в начале игры.
pub const START: Point = Point::new(580.0, 600.0);

/// Попала ли точка в тележку с голубем: `cart` это середина низа колёс.
pub fn on_pigeon(cart: Point, p: Point) -> bool {
    (p.x - cart.x).abs() <= 106.0 && (-206.0..=0.0).contains(&(p.y - cart.y))
}

/// Где тележка останавливается у дома.
pub fn house_stop(r: Resident) -> Point {
    match r {
        Resident::Enot => Point::new(505.0, 395.0),
        Resident::Belka => Point::new(960.0, 372.0),
        Resident::Yozh => Point::new(1430.0, 395.0),
        Resident::Kot => Point::new(505.0, 745.0),
        Resident::Drakonchik => Point::new(960.0, 752.0),
        Resident::Lenivets => Point::new(1430.0, 745.0),
    }
}

/// Чей дом ближе всего к этому месту. Дом того, кто сейчас гуляет (`away`), не в счёт.
pub fn nearest_house(p: Point, away: Option<Resident>) -> Resident {
    let far = |r: &Resident| house_stop(*r).distance(p);
    let near = Resident::ALL
        .into_iter()
        .filter(|r| away != Some(*r))
        .min_by(|a, b| far(a).total_cmp(&far(b)));
    near.unwrap_or(Resident::Enot)
}

/// Кольцо дороги вокруг почты.
const RING: [Point; 18] = [
    Point::new(580.0, 600.0),
    Point::new(585.0, 500.0),
    Point::new(640.0, 415.0),
    Point::new(740.0, 378.0),
    Point::new(850.0, 368.0),
    Point::new(960.0, 366.0),
    Point::new(1090.0, 368.0),
    Point::new(1220.0, 378.0),
    Point::new(1320.0, 420.0),
    Point::new(1385.0, 500.0),
    Point::new(1390.0, 600.0),
    Point::new(1340.0, 690.0),
    Point::new(1220.0, 735.0),
    Point::new(1090.0, 748.0),
    Point::new(960.0, 752.0),
    Point::new(830.0, 748.0),
    Point::new(710.0, 735.0),
    Point::new(630.0, 690.0),
];

/// Прямоугольник на земле: левый, верхний, правый, нижний край.
#[derive(Clone, Copy, Debug)]
struct Area {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

/// Где тележка вообще может стоять: между рядами домов.
const DRIVABLE: Area = Area {
    left: 320.0,
    top: 366.0,
    right: 1600.0,
    bottom: 760.0,
};

/// Что тележка объезжает: почта, уголок «Угут» и место, где висит кнопка «Иди в угут» или
/// крупный конверт: под ними не было бы видно голубя.
const OBSTACLES: [Area; 3] = [
    Area {
        left: 688.0,
        top: 402.0,
        right: 1072.0,
        bottom: 702.0,
    },
    Area {
        left: 1040.0,
        top: 465.0,
        right: 1300.0,
        bottom: 694.0,
    },
    Area {
        left: 200.0,
        top: 460.0,
        right: 500.0,
        bottom: 800.0,
    },
];

impl Area {
    fn holds(&self, p: Point) -> bool {
        p.x > self.left && p.x < self.right && p.y > self.top && p.y < self.bottom
    }

    /// То же вместе с краями.
    fn reaches(&self, p: Point) -> bool {
        (self.left..=self.right).contains(&p.x) && (self.top..=self.bottom).contains(&p.y)
    }

    /// Проходит ли отрезок через внутренность прямоугольника.
    fn crossed_by(&self, a: Point, b: Point) -> bool {
        let (mut from, mut to) = (0.0f32, 1.0f32);
        for (start, delta, low, high) in [
            (a.x, b.x - a.x, self.left, self.right),
            (a.y, b.y - a.y, self.top, self.bottom),
        ] {
            if delta == 0.0 {
                if start <= low || start >= high {
                    return false;
                }
                continue;
            }
            let (t1, t2) = ((low - start) / delta, (high - start) / delta);
            from = from.max(t1.min(t2));
            to = to.min(t1.max(t2));
        }
        from < to
    }
}

fn blocked(a: Point, b: Point) -> bool {
    OBSTACLES.iter().any(|o| o.crossed_by(a, b))
}

/// Ближайшее место, где тележка может стоять. Нечисло превращается в место старта.
pub fn standable(p: Point) -> Point {
    if !(p.x.is_finite() && p.y.is_finite()) {
        return START;
    }
    let inside = Point::new(
        p.x.clamp(DRIVABLE.left, DRIVABLE.right),
        p.y.clamp(DRIVABLE.top, DRIVABLE.bottom),
    );
    let free = |q: Point| DRIVABLE.reaches(q) && !OBSTACLES.iter().any(|o| o.holds(q));
    if free(inside) {
        return inside;
    }
    OBSTACLES
        .iter()
        .flat_map(|o| {
            [
                Point::new(o.left, inside.y),
                Point::new(o.right, inside.y),
                Point::new(inside.x, o.top),
                Point::new(inside.x, o.bottom),
            ]
        })
        .filter(|&q| free(q))
        .min_by(|a, b| inside.distance(*a).total_cmp(&inside.distance(*b)))
        .unwrap_or(START)
}

/// Путь тележки по точкам, без начальной. Дорога предпочтительнее травы.
pub fn route(from: Point, to: Point) -> Vec<Point> {
    /// Во сколько раз трава «длиннее» дороги.
    const GRASS: f32 = 1.35;
    if from.distance(to) < 1.0 {
        return vec![to];
    }
    // Вершины: кольцо, затем начало и конец. Кратчайший путь по Дейкстре.
    let nodes: Vec<Point> = RING.iter().copied().chain([from, to]).collect();
    let (start, goal) = (RING.len(), RING.len() + 1);
    let cost = |a: usize, b: usize| -> Option<f32> {
        let length = nodes[a].distance(nodes[b]);
        if a < RING.len() && b < RING.len() {
            let apart = a.abs_diff(b);
            return (apart == 1 || apart == RING.len() - 1).then_some(length);
        }
        (!blocked(nodes[a], nodes[b])).then_some(length * GRASS)
    };
    let mut best = vec![f32::INFINITY; nodes.len()];
    let mut before = vec![start; nodes.len()];
    let mut done = vec![false; nodes.len()];
    best[start] = 0.0;
    while let Some(here) = (0..nodes.len())
        .filter(|&i| !done[i] && best[i].is_finite())
        .min_by(|&a, &b| best[a].total_cmp(&best[b]))
    {
        done[here] = true;
        for next in 0..nodes.len() {
            if let (false, Some(c)) = (done[next], cost(here, next)) {
                if best[here] + c < best[next] {
                    best[next] = best[here] + c;
                    before[next] = here;
                }
            }
        }
    }
    let mut path = vec![to];
    // Из свободного места всегда видна хотя бы одна точка кольца (это проверяет тест),
    // поэтому путь находится всегда; на всякий случай остаётся прямая.
    if best[goal].is_finite() {
        let mut at = before[goal];
        while at != start {
            path.push(nodes[at]);
            at = before[at];
        }
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::check_targets;

    fn without_ground(mut t: Vec<Target>) -> Vec<Target> {
        t.retain(|t| t.id != GROUND);
        t
    }

    #[test]
    fn targets_of_every_scene_follow_the_size_rule() {
        assert_eq!(check_targets(&title_targets()), Ok(()));
        for r in Resident::ALL {
            let mut room = room_targets(r);
            room.push(ticket_target(r));
            assert_eq!(check_targets(&room), Ok(()), "{r:?}");
        }
        for n in 0..=3 {
            let road = Phase::Road(Resident::Kot);
            for phase in [Phase::Choosing, Phase::Free, Phase::Evening, road] {
                let mut t = square_targets(phase, &Resident::ALL[..n]);
                t.push(corner_target());
                assert_eq!(check_targets(&without_ground(t)), Ok(()));
            }
        }
    }

    #[test]
    fn ground_covers_the_canvas_and_stands_last() {
        let t = square_targets(Phase::Free, &[]);
        assert_eq!(t.last().map(|t| t.id), Some(GROUND));
        assert_eq!(
            t.last().map(|t| t.shape.bounds()),
            Some((0, 0, CANVAS_W, CANVAS_H))
        );
    }

    #[test]
    fn house_ids_turn_back_into_residents() {
        for r in Resident::ALL {
            assert_eq!(house_of(house_target(r)), Some(r));
            assert_eq!(letter_of(letter_target(r)), Some(r));
            assert_eq!(house_of(letter_target(r)), None);
        }
        assert_eq!(house_of(POST), None);
        assert_eq!(house_of(GROUND), None);
    }

    #[test]
    fn road_start_and_stops_are_standable_and_free() {
        for p in RING
            .into_iter()
            .chain([START])
            .chain(Resident::ALL.map(house_stop))
        {
            assert_eq!(standable(p), p);
        }
        for i in 0..RING.len() {
            assert!(!blocked(RING[i], RING[(i + 1) % RING.len()]), "отрезок {i}");
        }
    }

    #[test]
    fn any_point_gets_a_free_place_and_a_clear_route() {
        let starts = [START, house_stop(Resident::Yozh), Point::new(960.0, 760.0)];
        for x in (0..=1920).step_by(60) {
            for y in (0..=1080).step_by(45) {
                let goal = standable(Point::new(x as f32, y as f32));
                assert!(!OBSTACLES.iter().any(|o| o.holds(goal)), "{x},{y}");
                assert_eq!(standable(goal), goal, "{x},{y}");
                for from in starts {
                    let path = route(from, goal);
                    assert_eq!(path.last(), Some(&goal));
                    let mut at = from;
                    for p in path {
                        assert!(!blocked(at, p), "{x},{y}: {at:?} -> {p:?}");
                        at = p;
                    }
                }
            }
        }
    }

    #[test]
    fn broken_numbers_give_the_start_place() {
        assert_eq!(standable(Point::new(f32::NAN, 5.0)), START);
        assert_eq!(standable(Point::new(5.0, f32::INFINITY)), START);
    }

    #[test]
    fn route_to_the_far_side_goes_around_the_post() {
        let path = route(
            house_stop(Resident::Belka),
            house_stop(Resident::Drakonchik),
        );
        assert!(path.len() > 3);
    }

    #[test]
    fn cart_never_hides_under_the_corner_button() {
        for y in (300..=1000).step_by(20) {
            let at = standable(Point::new(340.0, y as f32));
            assert!(at.x >= 500.0 || at.y <= 460.0, "{at:?}");
        }
    }

    #[test]
    fn nearest_house_is_the_one_the_cart_stands_at() {
        for r in Resident::ALL {
            assert_eq!(nearest_house(house_stop(r), None), r);
        }
        assert_eq!(nearest_house(START, None), Resident::Kot);
        assert_eq!(nearest_house(START, Some(Resident::Kot)), Resident::Enot);
    }
}
