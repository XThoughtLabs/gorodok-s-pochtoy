//! Мини-аркады в домиках. Правила лежат в крейте `arcades`; здесь запуск, тишина перед
//! подсказкой, похвала в конце и таблица «событие → звук». Что при этом говорит хозяин,
//! решает [`crate::game`].

use crate::circles::GAMES;
use crate::content::Resident;
use crate::lines;
use arcades::karusel::ZavediKarusel;
use arcades::mini::{nabor, Igra, Mini};
use arcades::orehopad::Orehopad;
use arcades::pirozhki::Pirozhki;
use arcades::podushki::PoPodushkam;
use arcades::sad::PoleySad;
use arcades::shar::PoletNaShare;
use contract::rng::Xorshift32;
use contract::{Action, Event, Game, Status, Target, TargetId};
use contract::{Shape, Trigger, CANVAS_H, CANVAS_W, STEPS_PER_SECOND};
use std::collections::{BTreeMap, HashMap};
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

/// Когда новую игру уже несколько раз бросали или в ней ошиблись, рука не ждёт долго.
const QUIET_FOR_HAND: u32 = STEPS_PER_SECOND;
/// Палец, который сдвинулся не дальше, просто лежит: так и держат планшет.
const RESTS: i32 = 40;

/// Файл первой аркады жителя из `assets/arcades`.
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

/// Одна мини-игра: чья она и которая по порядку, с единицы.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Play {
    pub who: Resident,
    pub number: u8,
}

impl Play {
    pub const fn new(who: Resident, number: u8) -> Play {
        Play { who, number }
    }

    /// Прежняя аркада жителя: с неё у него всё начинается.
    pub const fn first(who: Resident) -> Play {
        Play::new(who, 1)
    }

    /// Все игры всех жителей.
    pub fn all() -> impl Iterator<Item = Play> {
        let games = |r| (1..=GAMES).map(move |n| Play::new(r, n));
        Resident::ALL.into_iter().flat_map(games)
    }

    /// Новая мини-игра; `None` у первой.
    pub fn mini(self) -> Option<&'static Igra> {
        nabor::nayti(self.who.code(), self.number)
    }

    /// Папка в `assets/arcades`; так же названа её музыка.
    pub fn folder(self) -> &'static str {
        if let Some(m) = self.mini() {
            return m.kod;
        }
        match self.who {
            Resident::Enot => "sad",
            Resident::Belka => "orehopad",
            Resident::Yozh => "karusel",
            Resident::Kot => "pirozhki",
            Resident::Drakonchik => "shar",
            Resident::Lenivets => "podushki",
        }
    }

    /// Начало кодов её реплик: `belka-oreh`, `belka-busy`.
    pub fn lines(self) -> String {
        match (self.mini(), self.who) {
            (Some(m), _) => m.kod.to_string(),
            (None, Resident::Belka) => "belka-oreh".to_string(),
            (None, r) => format!("{}-{}", r.code(), self.folder()),
        }
    }

    /// Чем хозяин зовёт в неё.
    pub fn invites(self) -> String {
        match self.mini() {
            Some(m) => format!("{}-poigraem", m.kod),
            None => format!("{}-poigraem", self.who.code()),
        }
    }

    /// Слова подсказки. В простых играх это то же, что в начале.
    pub fn hint_words(self) -> String {
        let own = format!("{}-podskazka", self.lines());
        if lines::variants(&own).is_empty() {
            format!("{}-start", self.lines())
        } else {
            own
        }
    }

    fn sounds(self) -> &'static str {
        self.mini()
            .map_or(file!(self.who, "zvuki.json"), |m| m.zvuki)
    }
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
    Mini(Mini),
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
            Rules::Mini($g) => $what,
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
    /// Рука показывает каждый шаг, не дожидаясь тишины.
    pub hand: bool,
    /// Где сейчас палец на экране.
    finger: Option<(i32, i32)>,
    /// Где палец был, когда заметно сдвинулся в последний раз.
    finger_led: Option<(i32, i32)>,
    /// Шаги с тех пор, как аркада пройдена.
    ended: Option<u32>,
}

impl Arcade {
    /// Начинает игру; `step` это ступень сложности с нуля. Вторым идут события
    /// начала.
    pub fn new(play: Play, step: u8, seed: u32, task: bool) -> (Arcade, Vec<Event>) {
        let mut rules = match (play.mini(), play.who) {
            (Some(m), _) => Rules::Mini(Mini::new(m)),
            (None, Resident::Enot) => Rules::Garden(PoleySad::new()),
            (None, Resident::Belka) => Rules::Nuts(Orehopad::new()),
            (None, Resident::Yozh) => Rules::Carousel(ZavediKarusel::new()),
            (None, Resident::Kot) => Rules::Pies(Pirozhki::new()),
            (None, Resident::Drakonchik) => Rules::Balloon(PoletNaShare::new()),
            (None, Resident::Lenivets) => Rules::Pillows(PoPodushkam::new()),
        };
        let mut rng = Xorshift32::new(seed);
        let tuning = file!(play.who, "chisla.txt");
        let difficulty = (step + 1).min(3);
        let events = each!(&mut rules, g => g.start(difficulty, tuning, &mut rng));
        let arcade = Arcade {
            rules,
            rng,
            task,
            age: 0,
            quiet: 0,
            hinted: false,
            hand: false,
            finger: None,
            finger_led: None,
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

    /// Где сейчас палец, который ведут по экрану. За ним идут игры «протри» и «веди».
    pub fn finger(&mut self, at: Option<(i32, i32)>) {
        self.finger = at;
    }

    pub fn step(&mut self) -> Vec<Event> {
        self.age += 1;
        if let Some(n) = &mut self.ended {
            *n += 1;
            return Vec::new();
        }
        self.quiet += 1;
        let mut events = Vec::new();
        if let Rules::Mini(m) = &mut self.rules {
            events = m.palets(self.finger, &mut self.rng);
            let leads = match (self.finger, self.finger_led) {
                (Some((x, y)), Some((x0, y0))) => (x - x0).abs().max((y - y0).abs()) > RESTS,
                (finger, _) => finger.is_some(),
            };
            if leads || self.finger.is_none() {
                self.finger_led = self.finger;
            }
            if leads || !m.zhdyot() {
                // Палец ведёт, или показывает сама игра: тишиной это не считается.
                self.quiet = 0;
                self.hinted &= !leads;
            }
        }
        events.extend(each!(&mut self.rules, g => g.step(&mut self.rng)));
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
        let helps = matches!(&self.rules, Rules::Mini(m) if m.hod.pomoshch());
        let wait = if self.hand || helps {
            QUIET_FOR_HAND
        } else {
            QUIET
        };
        self.wanted().filter(|_| self.quiet >= wait)
    }

    /// Дорога руки: где палец начинает и куда ведёт. Одна точка, если надо просто нажать.
    pub fn hand_path(&self) -> Vec<(i32, i32)> {
        match &self.rules {
            Rules::Mini(m) if self.hint().is_some() => m.ruka(),
            _ => Vec::new(),
        }
    }

    /// Пора ли сказать подсказку: один раз до следующего нажатия. Рука, которая не ждёт
    /// тишины, показывает молча.
    pub fn hint_begins(&mut self) -> bool {
        let now = !self.hinted && self.quiet >= QUIET && self.hint().is_some();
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

/// Разбирает `{"schet": "lesenka-{n}", "oreh-tyuk": "oreh-v-korzinku-{1-3}"}`. Запись
/// `{n3}` это по числу события, но не больше трёх.
fn table(text: &str) -> Table {
    let rows: BTreeMap<String, String> = serde_json::from_str(text).unwrap_or_default();
    let sounds = |code: String| {
        let range = code.split_once('{').and_then(|(start, rest)| {
            let (inside, end) = rest.split_once('}')?;
            if let Some(most) = inside.strip_prefix('n') {
                return Some((start, 1, most.parse().unwrap_or(MOST), end));
            }
            let (from, to) = inside.split_once('-')?;
            Some((start, from.parse().ok()?, to.parse().ok()?, end))
        });
        Sounds {
            by_number: code.contains("{n"),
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

static TABLES: LazyLock<HashMap<Play, Table>> =
    LazyLock::new(|| Play::all().map(|p| (p, table(p.sounds()))).collect());

/// Звук события; `None`, если оно беззвучное. `turn` это сколько раз оно уже звучало.
pub fn sound(p: Play, e: &Event, turn: usize) -> Option<&'static str> {
    let s = TABLES.get(&p)?.get(e.code)?;
    let i = if s.by_number {
        usize::try_from(e.value - 1).ok()?
    } else {
        turn % s.codes.len()
    };
    s.codes.get(i).map(String::as_str)
}

/// Все звуки, которые могут назвать аркады, без повторов.
pub fn effects() -> Vec<&'static str> {
    let all = TABLES.values().flat_map(Table::values);
    let mut codes: Vec<&str> = all.flat_map(|s| &s.codes).map(String::as_str).collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::check_targets;

    /// Прежние аркады и новые игры на всех ступенях.
    fn every() -> impl Iterator<Item = (Play, u8)> {
        Play::all().flat_map(|p| (0..4).map(move |step| (p, step)))
    }

    #[test]
    fn numbers_and_sound_table_of_every_arcade_are_read() {
        for (r, step) in every() {
            let (_, events) = Arcade::new(r, step, 7, false);
            assert!(events.iter().all(|e| e.code != "chisla-oshibka"), "{r:?}");
            assert!(TABLES[&r].len() > 2, "{r:?}");
        }
        let count = |n| sound(Play::first(Resident::Belka), &Event::with("schet", n), 9);
        assert_eq!(count(1), Some("lesenka-1"));
        assert_eq!(count(5), Some("lesenka-5"));
        assert_eq!(count(0), None);
        assert_eq!(count(6), None);
        let caught = |turn| sound(Play::first(Resident::Belka), &Event::new("oreh-tyuk"), turn);
        assert_eq!(caught(0), Some("oreh-v-korzinku-1"));
        assert_eq!(caught(2), Some("oreh-v-korzinku-3"));
        assert_eq!(caught(3), Some("oreh-v-korzinku-1"));
        assert_eq!(
            sound(Play::first(Resident::Belka), &Event::new("net"), 0),
            None
        );
    }

    /// Ребёнок нажимает, что просят, или не делает ничего: аркада всё равно кончается, а
    /// цели и кнопка «назад» в любой миг не меньше положенного.
    #[test]
    fn every_arcade_ends_with_help_and_without_it() {
        for (r, step) in every() {
            // Новые игры без ребёнка не кончаются: они ждут его.
            let ways = if r.mini().is_some() {
                &[true][..]
            } else {
                &[true, false]
            };
            for &plays in ways {
                let (mut a, _) = Arcade::new(r, step, 41, false);
                let mut steps = 0;
                while a.status() == Status::Running {
                    if steps % 20 == 0 {
                        assert_eq!(check_targets(&a.targets()), Ok(()), "{r:?} {step}");
                        if let Some(id) = a.wanted().filter(|_| plays) {
                            assert!(a.targets().iter().any(|t| t.id == id));
                            a.act(id);
                            follow(&mut a);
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

    /// Палец проходит по дороге руки: так ведут и трут.
    fn follow(a: &mut Arcade) {
        let Rules::Mini(m) = a.rules() else { return };
        let path = m.ruka();
        for ends in path.windows(2) {
            let ((x0, y0), (x1, y1)) = (ends[0], ends[1]);
            for i in 0..=30 {
                a.finger(Some((x0 + (x1 - x0) * i / 30, y0 + (y1 - y0) * i / 30)));
                a.step();
            }
        }
        a.finger(None);
    }

    #[test]
    fn every_game_has_its_words_sounds_and_folder() {
        let mut folders: Vec<_> = Play::all().map(Play::folder).collect();
        folders.sort_unstable();
        folders.dedup();
        assert_eq!(folders.len(), 36);
        for p in Play::all() {
            let said = |code: String| assert!(!lines::variants(&code).is_empty(), "{code}");
            said(p.invites());
            said(p.hint_words());
            said(format!("{}-start", p.lines()));
            said(format!("{}-konets", p.lines()));
        }
        let note = |n| {
            let e = Event::with("mini-nota", n);
            sound(Play::new(Resident::Belka, 6), &e, 0)
        };
        assert_eq!(note(3), Some("mini-dyatel-3"));
        assert_eq!(note(4), None);
    }

    #[test]
    fn hand_that_does_not_wait_shows_the_way_without_words() {
        let mut a = Arcade::new(Play::new(Resident::Lenivets, 6), 0, 3, false).0;
        a.hand = true;
        for _ in 0..2 * QUIET_FOR_HAND {
            a.step();
            assert!(!a.hint_begins());
        }
        assert!(a.hint().is_some());
        assert!(a.hand_path().len() > 2);
        // Пока палец ведёт, рука не мешает.
        a.finger(Some((960, 540)));
        a.step();
        assert_eq!(a.hint(), None);
        assert!(a.hand_path().is_empty());
        a.finger(None);
        for _ in 0..QUIET {
            a.step();
        }
        assert!(a.hint_begins(), "долгая тишина: подсказка со словами");
    }

    /// В «поймай» сначала нечего ловить, а планшет держат, и палец лежит на экране.
    #[test]
    fn help_comes_in_time_even_when_a_finger_rests_on_the_screen() {
        for p in Play::all().filter(|p| p.mini().is_some()) {
            for finger in [None, Some((960, 900))] {
                let mut a = Arcade::new(p, 0, 3, false).0;
                let mut steps = 0;
                while !a.hint_begins() {
                    a.finger(finger);
                    a.step();
                    steps += 1;
                    assert!(steps < 14 * STEPS_PER_SECOND, "{p:?} {finger:?} молчит");
                }
                assert!(steps >= QUIET);
            }
        }
    }

    #[test]
    fn hint_comes_once_after_quiet_and_goes_away_with_a_tap() {
        let (mut a, _) = Arcade::new(Play::first(Resident::Enot), 0, 3, false);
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
