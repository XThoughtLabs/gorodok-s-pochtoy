//! Мини-аркады в домиках. Правила лежат в крейте `arcades`; здесь запуск, тишина перед
//! подсказкой, похвала в конце и таблица «событие → звук». Что при этом говорит хозяин,
//! решает [`crate::game`].

use crate::content::Resident;
use arcades::karusel::ZavediKarusel;
use arcades::orehopad::Orehopad;
use arcades::pirozhki::Pirozhki;
use arcades::podushki::PoPodushkam;
use arcades::sad::PoleySad;
use arcades::shar::PoletNaShare;
use contract::rng::Xorshift32;
use contract::{Action, Event, Game, Status, Target, TargetId};
use contract::{Shape, Trigger, CANVAS_H, CANVAS_W, STEPS_PER_SECOND};
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Кнопка «назад» в углу.
pub const BACK: TargetId = TargetId(1000);
/// Середина и радиус кнопки «назад»: на это место рассчитаны цели всех аркад.
pub const BACK_AT: (i32, i32, i32) = (340, 80, 80);
/// Весь экран, когда аркада пройдена: любое касание ведёт обратно.
pub const LEAVE: TargetId = TargetId(1001);
/// Столько тишины до подсказки.
pub const QUIET: u32 = 8 * STEPS_PER_SECOND;
/// Похвалу нельзя пролистнуть сразу: руки ещё нажимают по привычке.
pub const PRAISE_AT_LEAST: u32 = 5 * STEPS_PER_SECOND / 2;
/// Через столько похвала кончается сама.
pub const PRAISE_AT_MOST: u32 = 8 * STEPS_PER_SECOND;

/// Папка аркады в `assets/arcades`; так же названа её музыка.
pub fn folder(r: Resident) -> &'static str {
    match r {
        Resident::Enot => "sad",
        Resident::Belka => "orehopad",
        Resident::Yozh => "karusel",
        Resident::Kot => "pirozhki",
        Resident::Drakonchik => "shar",
        Resident::Lenivets => "podushki",
    }
}

/// Начало кодов реплик аркады: `belka-oreh`.
pub fn lines_of(r: Resident) -> String {
    let game = match r {
        Resident::Belka => "oreh",
        _ => folder(r),
    };
    format!("{}-{game}", r.code())
}

/// Файл аркады из `assets/arcades`.
macro_rules! file {
    ($r:expr, $name:literal) => {
        match $r {
            Resident::Enot => include_str!(concat!("../../../assets/arcades/sad/", $name)),
            Resident::Belka => include_str!(concat!("../../../assets/arcades/orehopad/", $name)),
            Resident::Yozh => include_str!(concat!("../../../assets/arcades/karusel/", $name)),
            Resident::Kot => include_str!(concat!("../../../assets/arcades/pirozhki/", $name)),
            Resident::Drakonchik => include_str!(concat!("../../../assets/arcades/shar/", $name)),
            Resident::Lenivets => include_str!(concat!("../../../assets/arcades/podushki/", $name)),
        }
    };
}

/// Правила аркады каждого жителя.
#[derive(Clone, Debug)]
pub enum Rules {
    Garden(PoleySad),
    Nuts(Orehopad),
    Carousel(ZavediKarusel),
    Pies(Pirozhki),
    Balloon(PoletNaShare),
    Pillows(PoPodushkam),
}

/// Одно и то же действие с любыми правилами.
macro_rules! each {
    ($rules:expr, $g:ident => $what:expr) => {
        match $rules {
            Rules::Garden($g) => $what,
            Rules::Nuts($g) => $what,
            Rules::Carousel($g) => $what,
            Rules::Pies($g) => $what,
            Rules::Balloon($g) => $what,
            Rules::Pillows($g) => $what,
        }
    };
}

/// Открытая аркада.
#[derive(Clone, Debug)]
pub struct Arcade {
    rules: Rules,
    rng: Xorshift32,
    /// Задание хозяина, а не игра по желанию.
    pub task: bool,
    /// Шаги от начала.
    age: u32,
    /// Шаги без нажатий и была ли уже подсказка.
    quiet: u32,
    hinted: bool,
    /// Шаги с тех пор, как аркада пройдена.
    ended: Option<u32>,
}

impl Arcade {
    /// Начинает аркаду жителя; `step` это ступень сложности с нуля. Вторым идут события
    /// начала.
    pub fn new(r: Resident, step: u8, seed: u32, task: bool) -> (Arcade, Vec<Event>) {
        let mut rules = match r {
            Resident::Enot => Rules::Garden(PoleySad::new()),
            Resident::Belka => Rules::Nuts(Orehopad::new()),
            Resident::Yozh => Rules::Carousel(ZavediKarusel::new()),
            Resident::Kot => Rules::Pies(Pirozhki::new()),
            Resident::Drakonchik => Rules::Balloon(PoletNaShare::new()),
            Resident::Lenivets => Rules::Pillows(PoPodushkam::new()),
        };
        let mut rng = Xorshift32::new(seed);
        let tuning = file!(r, "chisla.txt");
        let difficulty = (step + 1).min(3);
        let events = each!(&mut rules, g => g.start(difficulty, tuning, &mut rng));
        let arcade = Arcade {
            rules,
            rng,
            task,
            age: 0,
            quiet: 0,
            hinted: false,
            ended: None,
        };
        (arcade, events)
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// Секунды от начала.
    pub fn seconds(&self) -> f32 {
        self.age as f32 / STEPS_PER_SECOND as f32
    }

    /// Сколько секунд длится похвала; `None`, пока игра идёт.
    pub fn praise(&self) -> Option<f32> {
        self.ended.map(|n| n as f32 / STEPS_PER_SECOND as f32)
    }

    /// Похвала показана, пора возвращаться.
    pub fn over(&self) -> bool {
        self.ended.is_some_and(|n| n >= PRAISE_AT_MOST)
    }

    pub fn act(&mut self, id: TargetId) -> Vec<Event> {
        self.quiet = 0;
        self.hinted = false;
        each!(&mut self.rules, g => g.act(Action::Target(id), &mut self.rng))
    }

    pub fn step(&mut self) -> Vec<Event> {
        self.age += 1;
        if let Some(n) = &mut self.ended {
            *n += 1;
            return Vec::new();
        }
        self.quiet += 1;
        let events = each!(&mut self.rules, g => g.step(&mut self.rng));
        if self.status() != Status::Running {
            self.ended = Some(0);
        }
        events
    }

    pub fn status(&self) -> Status {
        each!(&self.rules, g => g.status())
    }

    /// На что можно нажать: кнопка «назад» и цели самой аркады.
    pub fn targets(&self) -> Vec<Target> {
        let (cx, cy, r) = BACK_AT;
        let mut all = vec![Target {
            id: BACK,
            shape: Shape::Circle { cx, cy, r },
            trigger: Trigger::OnRelease,
        }];
        match self.ended {
            None => all.extend(each!(&self.rules, g => g.targets())),
            Some(n) if n >= PRAISE_AT_LEAST => all.push(Target {
                id: LEAVE,
                shape: Shape::Rect {
                    x: 0,
                    y: 0,
                    w: CANVAS_W,
                    h: CANVAS_H,
                },
                trigger: Trigger::OnRelease,
            }),
            Some(_) => {}
        }
        all
    }

    /// Что сейчас надо нажать, если игра чего-то ждёт.
    pub fn wanted(&self) -> Option<TargetId> {
        each!(&self.rules, g => g.hint()).filter(|_| self.ended.is_none())
    }

    /// Куда показывает рука после долгой тишины.
    pub fn hint(&self) -> Option<TargetId> {
        self.wanted().filter(|_| self.quiet >= QUIET)
    }

    /// Пора ли сказать подсказку: один раз до следующего нажатия.
    pub fn hint_begins(&mut self) -> bool {
        let now = !self.hinted && self.hint().is_some();
        self.hinted |= now;
        now
    }
}

/// Звуки одного события по порядку. По числу события, если в таблице стоит `{n}`, иначе
/// по очереди.
#[derive(Debug, PartialEq)]
struct Sounds {
    by_number: bool,
    codes: Vec<String>,
}

type Table = BTreeMap<String, Sounds>;

/// Больше предметов за одну игру не собирают: на столько есть звуков счёта.
const MOST: u32 = arcades::NAIBOLSHIY_SCHYOT as u32;

/// Разбирает `{"schet": "lesenka-{n}", "oreh-tyuk": "oreh-v-korzinku-{1-3}"}`.
fn table(text: &str) -> Table {
    let rows: BTreeMap<String, String> = serde_json::from_str(text).unwrap_or_default();
    let sounds = |code: String| {
        let range = code.split_once('{').and_then(|(start, rest)| {
            let (inside, end) = rest.split_once('}')?;
            if inside == "n" {
                return Some((start, 1, MOST, end));
            }
            let (from, to) = inside.split_once('-')?;
            Some((start, from.parse().ok()?, to.parse().ok()?, end))
        });
        Sounds {
            by_number: code.contains("{n}"),
            codes: match range {
                Some((start, from, to, end)) => {
                    (from..=to).map(|n| format!("{start}{n}{end}")).collect()
                }
                None => vec![code],
            },
        }
    };
    rows.into_iter()
        .map(|(e, code)| (e, sounds(code)))
        .collect()
}

static TABLES: LazyLock<[Table; 6]> =
    LazyLock::new(|| Resident::ALL.map(|r| table(file!(r, "zvuki.json"))));

/// Звук события; `None`, если оно беззвучное. `turn` это сколько раз оно уже звучало.
pub fn sound(r: Resident, e: &Event, turn: usize) -> Option<&'static str> {
    let s = TABLES[r.index()].get(e.code)?;
    let i = if s.by_number {
        usize::try_from(e.value - 1).ok()?
    } else {
        turn % s.codes.len()
    };
    s.codes.get(i).map(String::as_str)
}

/// Все звуки, которые могут назвать аркады, без повторов.
pub fn effects() -> Vec<&'static str> {
    let all = TABLES.iter().flat_map(Table::values);
    let mut codes: Vec<&str> = all.flat_map(|s| &s.codes).map(String::as_str).collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::check_targets;

    fn every() -> impl Iterator<Item = (Resident, u8)> {
        Resident::ALL
            .into_iter()
            .flat_map(|r| (0..4).map(move |step| (r, step)))
    }

    #[test]
    fn numbers_and_sound_table_of_every_arcade_are_read() {
        for (r, step) in every() {
            let (_, events) = Arcade::new(r, step, 7, false);
            assert!(events.iter().all(|e| e.code != "chisla-oshibka"), "{r:?}");
            assert!(TABLES[r.index()].len() > 3, "{r:?}");
        }
        let count = |n| sound(Resident::Belka, &Event::with("schet", n), 9);
        assert_eq!(count(1), Some("lesenka-1"));
        assert_eq!(count(5), Some("lesenka-5"));
        assert_eq!(count(0), None);
        assert_eq!(count(6), None);
        let caught = |turn| sound(Resident::Belka, &Event::new("oreh-tyuk"), turn);
        assert_eq!(caught(0), Some("oreh-v-korzinku-1"));
        assert_eq!(caught(2), Some("oreh-v-korzinku-3"));
        assert_eq!(caught(3), Some("oreh-v-korzinku-1"));
        assert_eq!(sound(Resident::Belka, &Event::new("net"), 0), None);
    }

    /// Ребёнок нажимает, что просят, или не делает ничего: аркада всё равно кончается, а
    /// цели и кнопка «назад» в любой миг не меньше положенного.
    #[test]
    fn every_arcade_ends_with_help_and_without_it() {
        for (r, step) in every() {
            for plays in [true, false] {
                let (mut a, _) = Arcade::new(r, step, 41, false);
                let mut steps = 0;
                while a.status() == Status::Running {
                    if steps % 20 == 0 {
                        assert_eq!(check_targets(&a.targets()), Ok(()), "{r:?} {step}");
                        if let Some(id) = a.wanted().filter(|_| plays) {
                            assert!(a.targets().iter().any(|t| t.id == id));
                            a.act(id);
                        }
                    }
                    a.step();
                    steps += 1;
                    assert!(steps < 60 * 60 * 10, "{r:?} {step} не кончается");
                }
                assert_eq!(a.praise(), Some(0.0));
                assert_eq!(a.targets().len(), 1, "похвалу сразу не пролистнуть");
                for _ in 0..PRAISE_AT_LEAST {
                    assert!(a.step().is_empty());
                }
                assert_eq!(a.targets()[1].id, LEAVE);
                assert!(!a.over());
                for _ in PRAISE_AT_LEAST..PRAISE_AT_MOST {
                    a.step();
                }
                assert!(a.over());
            }
        }
    }

    #[test]
    fn hint_comes_once_after_quiet_and_goes_away_with_a_tap() {
        let (mut a, _) = Arcade::new(Resident::Enot, 0, 3, false);
        let mut begins = 0;
        for i in 0..60 * 30 {
            a.step();
            if a.hint_begins() {
                assert!(i + 1 >= QUIET);
                begins += 1;
            }
            assert!(a.hint().is_none() || i + 1 >= QUIET);
        }
        assert_eq!(begins, 1, "без нажатий подсказка говорится один раз");
        while a.hint().is_none() {
            a.step();
        }
        let id = a.hint().unwrap();
        a.act(id);
        assert_eq!(a.hint(), None);
    }
}
