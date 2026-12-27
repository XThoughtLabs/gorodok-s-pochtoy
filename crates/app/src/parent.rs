//! Взрослый замок и настройки: когда что открывается. Рисует их `view::parent`.
//!
//! Значок шестерёнки держат три секунды, потом решают пример. Неверный ответ или
//! пятнадцать секунд без ответа закрывают замок без звука и без слов. Сброс защищён ещё
//! раз: кнопку держат пять секунд и решают второй пример.

use contract::rng::Xorshift32;
use contract::Rng;
use gorodok_core::day::{Channel, Settings, LOUDEST};
use gorodok_core::game::Parent as Act;
use kit::gesture::PointerId;

/// Сколько секунд держат шестерёнку и кнопку сброса.
const GEAR_HOLD: f32 = 3.0;
const RESET_HOLD: f32 = 5.0;
/// Сколько секунд пример ждёт ответа, а настройки нового нажатия.
const ANSWER_TIME: f32 = 15.0;
const IDLE_TIME: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Gear,
    Answer(u8),
    Letters(u8),
    Less(Channel),
    More(Channel),
    Wake,
    Quit,
    ResetDay,
    ResetGame,
    /// Засчитать круг мини-игр и открыть следующий.
    NextCircle,
    /// Открыть все мини-игры сразу.
    AllGames,
    /// Проверять ли обновления самой.
    Auto,
    /// Проверить или поставить новую версию.
    Renew,
    Close,
}

/// Что должна сделать оболочка.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Замок открылся: игра встаёт на паузу.
    Pause,
    /// Настройка меняется, экран остаётся.
    Set(Act),
    /// Переключить проверку обновлений.
    Auto,
    /// Проверить или поставить новую версию.
    Renew,
    /// Игра идёт дальше; если что-то выбрано, то с этого.
    Resume(Option<Act>),
    Quit,
}

/// Зачем решают пример.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goal {
    Settings,
    Reset(Act),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub a: u8,
    pub b: u8,
    pub answers: [u8; 3],
}

impl Puzzle {
    /// Сложение с переходом через десяток: ребёнок четырёх лет его не решит.
    fn new(rng: &mut Xorshift32) -> Puzzle {
        let a = 5 + rng.below(5) as u8;
        let b = 11 - a + rng.below(a as u32 - 1) as u8;
        let right = a + b;
        let other = 1 + rng.below(2) as u8;
        let mut answers = [right, right - other, right + 3 - other];
        answers.rotate_right(rng.below(3) as usize);
        Puzzle { a, b, answers }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Layer {
    Closed,
    Puzzle {
        puzzle: Puzzle,
        left: f32,
        goal: Goal,
    },
    Settings {
        left: f32,
    },
}

pub struct Parent {
    layer: Layer,
    /// Какой палец на какой кнопке и сколько секунд.
    held: Option<(PointerId, Button, f32)>,
    rng: Xorshift32,
    /// Городок спит, его можно разбудить.
    pub asleep: bool,
    /// Игра умеет обновляться: в настройках есть строка об этом.
    pub updates: bool,
    /// Какой круг мини-игр откроет кнопка; `None`, если открыты все.
    pub next_circle: Option<u8>,
    /// Открыты ли все мини-игры сразу.
    pub all_games: bool,
}

type Area = (f32, f32, f32, f32);

/// Середина значка шестерёнки: правый верхний угол видимой части холста.
pub fn gear_at(visible: Area) -> (f32, f32) {
    (visible.0 + visible.2 - 62.0, visible.1 + 62.0)
}

/// Высоты строк в настройках. Со строкой обновлений строки стоят теснее.
pub struct Rows {
    pub title: f32,
    pub letters: f32,
    pub voice: f32,
    /// От строки до строки и высота кнопки.
    pub pitch: f32,
    pub height: f32,
    pub wake: f32,
    pub games: f32,
    pub reset: f32,
    pub hint: f32,
    pub status: f32,
    pub renew: f32,
}

const ROOMY: Rows = Rows {
    title: 116.0,
    letters: 156.0,
    voice: 252.0,
    pitch: 96.0,
    height: 82.0,
    wake: 540.0,
    games: 636.0,
    reset: 732.0,
    hint: 862.0,
    status: 0.0,
    renew: 0.0,
};

const TIGHT: Rows = Rows {
    title: 104.0,
    letters: 130.0,
    voice: 215.0,
    pitch: 85.0,
    height: 74.0,
    wake: 470.0,
    games: 555.0,
    reset: 640.0,
    hint: 747.0,
    status: 794.0,
    renew: 812.0,
};

impl Rows {
    /// Верх строки с громкостью.
    pub fn channel(&self, c: Channel) -> f32 {
        let n = match c {
            Channel::Voice => 0.0,
            Channel::Music => 1.0,
            Channel::Effects => 2.0,
        };
        self.voice + self.pitch * n
    }
}

pub const CHANNELS: [Channel; 3] = [Channel::Voice, Channel::Music, Channel::Effects];

fn inside((x, y, w, h): Area, p: (f32, f32)) -> bool {
    (x..x + w).contains(&p.0) && (y..y + h).contains(&p.1)
}

impl Parent {
    pub fn new(seed: u32) -> Parent {
        Parent {
            layer: Layer::Closed,
            held: None,
            rng: Xorshift32::new(seed),
            asleep: false,
            updates: false,
            next_circle: None,
            all_games: false,
        }
    }

    pub fn rows(&self) -> &'static Rows {
        if self.updates {
            &TIGHT
        } else {
            &ROOMY
        }
    }

    /// Кнопки примера и настроек: место на холсте.
    pub fn area(&self, b: Button) -> Area {
        const LEFT: f32 = 400.0;
        const RIGHT: f32 = 990.0;
        const WIDE: f32 = 530.0;
        let r = self.rows();
        let h = r.height;
        match b {
            Button::Gear => (0.0, 0.0, 0.0, 0.0),
            Button::Answer(i) => (600.0 + 260.0 * i as f32, 560.0, 200.0, 170.0),
            Button::Letters(n) => (960.0 + 200.0 * (n as f32 - 1.0), r.letters, 150.0, h),
            Button::Less(c) => (870.0, r.channel(c), 110.0, h),
            Button::More(c) => (1400.0, r.channel(c), 110.0, h),
            Button::Wake => (LEFT, r.wake, WIDE, h),
            Button::Quit => (RIGHT, r.wake, WIDE, h),
            Button::NextCircle => (LEFT, r.games, WIDE, h),
            Button::AllGames => (RIGHT, r.games, WIDE, h),
            Button::ResetDay => (LEFT, r.reset, WIDE, h),
            Button::ResetGame => (RIGHT, r.reset, WIDE, h),
            Button::Auto => (LEFT, r.renew, WIDE, h),
            Button::Renew => (RIGHT, r.renew, WIDE, h),
            Button::Close => (670.0, 902.0, 580.0, 84.0),
        }
    }

    pub fn is_open(&self) -> bool {
        self.layer != Layer::Closed
    }

    pub fn puzzle(&self) -> Option<Puzzle> {
        match self.layer {
            Layer::Puzzle { puzzle, .. } => Some(puzzle),
            _ => None,
        }
    }

    /// Какую кнопку держат и какая доля нужного времени прошла.
    pub fn held(&self) -> Option<(Button, f32)> {
        let (_, b, seconds) = self.held?;
        Some((b, hold(b).map_or(0.0, |all| (seconds / all).min(1.0))))
    }

    pub fn buttons(&self) -> Vec<Button> {
        match self.layer {
            Layer::Closed => Vec::new(),
            Layer::Puzzle { .. } => (0..3).map(Button::Answer).collect(),
            Layer::Settings { .. } => {
                let mut all: Vec<_> = (1..=3).map(Button::Letters).collect();
                all.extend(CHANNELS.map(Button::Less));
                all.extend(CHANNELS.map(Button::More));
                all.extend([
                    Button::Wake,
                    Button::Quit,
                    Button::NextCircle,
                    Button::AllGames,
                    Button::ResetDay,
                    Button::ResetGame,
                    Button::Close,
                ]);
                if self.updates {
                    all.extend([Button::Auto, Button::Renew]);
                }
                all
            }
        }
    }

    fn at(&self, p: (f32, f32), visible: Area) -> Option<Button> {
        if self.is_open() {
            return self
                .buttons()
                .into_iter()
                .find(|b| inside(self.area(*b), p));
        }
        let (x, y) = gear_at(visible);
        ((p.0 - x).hypot(p.1 - y) <= 52.0).then_some(Button::Gear)
    }

    /// Палец лёг на экран. `true`: игра этого касания не видит.
    pub fn down(&mut self, pointer: PointerId, p: (f32, f32), visible: Area) -> bool {
        let button = self.at(p, visible);
        if let Layer::Settings { left } = &mut self.layer {
            *left = IDLE_TIME;
        }
        if self.held.is_none() {
            self.held = button.map(|b| (pointer, b, 0.0));
        }
        self.is_open() || button.is_some()
    }

    /// Палец поднят: действует кнопка, на которую он лёг и с которой не ушёл. Второе
    /// значение: игра этого касания не видит.
    pub fn up(
        &mut self,
        pointer: PointerId,
        p: (f32, f32),
        visible: Area,
        now: &Settings,
    ) -> (Option<Decision>, bool) {
        let Some((_, b, _)) = self.held.take_if(|(o, ..)| *o == pointer) else {
            return (None, self.is_open());
        };
        let same = self.at(p, visible) == Some(b);
        (same.then(|| self.press(b, now)).flatten(), true)
    }

    pub fn cancel(&mut self, pointer: PointerId) -> bool {
        self.held.take_if(|(o, ..)| *o == pointer).is_some() || self.is_open()
    }

    fn press(&mut self, b: Button, now: &Settings) -> Option<Decision> {
        match b {
            Button::Answer(i) => {
                let Layer::Puzzle { puzzle, goal, .. } = self.layer else {
                    return None;
                };
                if puzzle.answers[i as usize] != puzzle.a + puzzle.b {
                    return Some(self.close(None));
                }
                match goal {
                    Goal::Settings => {
                        self.layer = Layer::Settings { left: IDLE_TIME };
                        None
                    }
                    Goal::Reset(act) => Some(self.close(Some(act))),
                }
            }
            Button::Letters(n) => Some(Decision::Set(Act::Letters(n))),
            Button::Less(c) => {
                let n = now.volume(c).checked_sub(1)?;
                Some(Decision::Set(Act::Volume(c, n)))
            }
            Button::More(c) => {
                let n = now.volume(c) + 1;
                (n <= LOUDEST).then_some(Decision::Set(Act::Volume(c, n)))
            }
            Button::Wake => self.asleep.then(|| self.close(Some(Act::Wake))),
            Button::Close => Some(self.close(None)),
            Button::Quit => Some(Decision::Quit),
            Button::AllGames => Some(Decision::Set(Act::AllGames(!self.all_games))),
            Button::Auto => Some(Decision::Auto),
            Button::Renew => Some(Decision::Renew),
            // Эти только удерживают.
            Button::Gear | Button::NextCircle | Button::ResetDay | Button::ResetGame => None,
        }
    }

    fn close(&mut self, act: Option<Act>) -> Decision {
        self.layer = Layer::Closed;
        self.held = None;
        Decision::Resume(act)
    }

    /// Игру свернули: замок закрывается сам, чтобы не достаться ребёнку открытым.
    pub fn dismiss(&mut self) -> Option<Decision> {
        self.held = None;
        self.is_open().then(|| self.close(None))
    }

    /// Кнопку больше не держат: палец мог уйти, пока игра стояла на паузе.
    pub fn release(&mut self) {
        self.held = None;
    }

    fn ask(&mut self, goal: Goal) {
        self.held = None;
        self.layer = Layer::Puzzle {
            puzzle: Puzzle::new(&mut self.rng),
            left: ANSWER_TIME,
            goal,
        };
    }

    /// Прошло `seconds` настоящих секунд. `calm`: сцену видно, её можно остановить.
    pub fn tick(&mut self, seconds: f32, calm: bool) -> Option<Decision> {
        if let Some((_, b, held)) = &mut self.held {
            let b = *b;
            *held = if calm { *held + seconds } else { 0.0 };
            if hold(b).is_some_and(|all| *held >= all) {
                match b {
                    Button::NextCircle if self.next_circle.is_none() => self.held = None,
                    Button::NextCircle => self.ask(Goal::Reset(Act::NextCircle)),
                    Button::ResetDay => self.ask(Goal::Reset(Act::ResetDay)),
                    Button::ResetGame => self.ask(Goal::Reset(Act::ResetGame)),
                    _ => {
                        self.ask(Goal::Settings);
                        return Some(Decision::Pause);
                    }
                }
                return None;
            }
        }
        match &mut self.layer {
            Layer::Puzzle { left, .. } | Layer::Settings { left } => {
                *left -= seconds;
                (*left <= 0.0).then(|| self.close(None))
            }
            Layer::Closed => None,
        }
    }
}

/// Сколько секунд держат эту кнопку; `None`, если её просто нажимают.
fn hold(b: Button) -> Option<f32> {
    match b {
        Button::Gear => Some(GEAR_HOLD),
        Button::NextCircle | Button::ResetDay | Button::ResetGame => Some(RESET_HOLD),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = (0.0, 0.0, 1920.0, 1080.0);

    fn middle(p: &Parent, b: Button) -> (f32, f32) {
        if b == Button::Gear {
            return gear_at(SCREEN);
        }
        let (x, y, w, h) = p.area(b);
        (x + w / 2.0, y + h / 2.0)
    }

    fn press(p: &mut Parent, b: Button, seconds: f32) -> Vec<Decision> {
        let mut all = Vec::new();
        let at = middle(p, b);
        p.down(1, at, SCREEN);
        for _ in 0..(seconds * 60.0) as u32 {
            all.extend(p.tick(1.0 / 60.0, true));
        }
        all.extend(p.up(1, at, SCREEN, &Settings::default()).0);
        all
    }

    fn answer(p: &Parent, right: bool) -> Button {
        let q = p.puzzle().expect("пример на экране");
        let is = |i: &u8| (q.answers[*i as usize] == q.a + q.b) == right;
        Button::Answer((0..3).find(is).unwrap())
    }

    fn opened() -> Parent {
        let mut p = Parent::new(7);
        assert_eq!(press(&mut p, Button::Gear, 3.1), [Decision::Pause]);
        let right = answer(&p, true);
        assert_eq!(press(&mut p, right, 0.1), []);
        assert!(p.is_open() && p.puzzle().is_none());
        p
    }

    #[test]
    fn puzzles_are_hard_enough_and_have_one_right_answer() {
        let mut rng = Xorshift32::new(1);
        let mut places = [0; 3];
        for _ in 0..3000 {
            let q = Puzzle::new(&mut rng);
            assert!((2..=9).contains(&q.a) && (2..=9).contains(&q.b), "{q:?}");
            assert!(q.a + q.b > 10, "{q:?}");
            let right: Vec<_> = (0..3).filter(|i| q.answers[*i] == q.a + q.b).collect();
            assert_eq!(right.len(), 1, "{q:?}");
            assert_ne!(q.answers[(right[0] + 1) % 3], q.answers[(right[0] + 2) % 3]);
            places[right[0]] += 1;
        }
        assert!(places.iter().all(|n| *n > 800), "{places:?}");
    }

    #[test]
    fn short_press_does_not_open_the_lock() {
        let mut p = Parent::new(7);
        assert_eq!(press(&mut p, Button::Gear, 2.8), []);
        assert!(!p.is_open());
        // Пока занавес закрыт, время не идёт.
        p.down(1, gear_at(SCREEN), SCREEN);
        for _ in 0..600 {
            assert_eq!(p.tick(1.0 / 60.0, false), None);
        }
        assert!(!p.is_open());
    }

    #[test]
    fn wrong_answer_and_silence_close_the_lock() {
        let mut p = Parent::new(7);
        press(&mut p, Button::Gear, 3.1);
        let wrong = answer(&p, false);
        assert_eq!(press(&mut p, wrong, 0.1), [Decision::Resume(None)]);
        press(&mut p, Button::Gear, 3.1);
        let all: Vec<_> = (0..16).filter_map(|_| p.tick(1.0, true)).collect();
        assert_eq!(all, [Decision::Resume(None)]);
        assert!(!p.is_open());
    }

    #[test]
    fn settings_change_by_one_step_and_stop_at_the_ends() {
        let mut p = opened();
        let c = Channel::Music;
        let less = Decision::Set(Act::Volume(c, LOUDEST - 1));
        assert_eq!(press(&mut p, Button::Less(c), 0.1), [less]);
        assert_eq!(press(&mut p, Button::More(c), 0.1), []);
        let two = Decision::Set(Act::Letters(2));
        assert_eq!(press(&mut p, Button::Letters(2), 0.1), [two]);
        assert!(p.is_open());
        let end = Decision::Resume(None);
        assert_eq!(press(&mut p, Button::Close, 0.1), [end]);
    }

    #[test]
    fn only_a_sleeping_town_can_be_woken() {
        let mut p = opened();
        assert_eq!(press(&mut p, Button::Wake, 0.1), []);
        assert!(p.is_open());
        p.asleep = true;
        let woken = Decision::Resume(Some(Act::Wake));
        assert_eq!(press(&mut p, Button::Wake, 0.1), [woken]);
    }

    #[test]
    fn reset_needs_a_long_hold_and_one_more_puzzle() {
        for (b, act) in [
            (Button::ResetDay, Act::ResetDay),
            (Button::ResetGame, Act::ResetGame),
            (Button::NextCircle, Act::NextCircle),
        ] {
            let mut p = opened();
            p.next_circle = Some(2);
            assert_eq!(press(&mut p, b, 4.8), []);
            assert!(p.puzzle().is_none());
            assert_eq!(press(&mut p, b, 5.1), []);
            let right = answer(&p, true);
            let done = Decision::Resume(Some(act));
            assert_eq!(press(&mut p, right, 0.1), [done]);
        }
    }

    #[test]
    fn thousands_of_random_touches_never_reset_anything() {
        let mut rng = Xorshift32::new(5);
        let mut p = Parent::new(9);
        for i in 0..50_000 {
            if i % 50 == 0 && !p.is_open() {
                p = opened();
            }
            let at = (rng.below(1920) as f32, rng.below(1080) as f32);
            let id = 1 + rng.below(2) as PointerId;
            p.down(id, at, SCREEN);
            // Малыш держит палец до четырёх секунд.
            let held = rng.below(40) as f32 / 10.0;
            let mut all = vec![p.tick(held, true)];
            all.push(p.up(id, at, SCREEN, &Settings::default()).0);
            for d in all.into_iter().flatten() {
                let reset = matches!(
                    d,
                    Decision::Resume(Some(Act::ResetDay | Act::ResetGame | Act::NextCircle))
                );
                assert!(!reset, "сброс от случайных касаний");
            }
        }
    }

    #[test]
    fn games_are_opened_all_at_once_and_back_and_circles_have_an_end() {
        let mut p = opened();
        let all = |open| Decision::Set(Act::AllGames(open));
        assert_eq!(press(&mut p, Button::AllGames, 0.1), [all(true)]);
        p.all_games = true;
        assert_eq!(press(&mut p, Button::AllGames, 0.1), [all(false)]);
        // Открывать больше нечего.
        assert_eq!(p.next_circle, None);
        assert_eq!(press(&mut p, Button::NextCircle, 5.1), []);
        assert!(p.is_open() && p.puzzle().is_none());
    }

    #[test]
    fn game_does_not_see_touches_under_the_lock() {
        let mut p = opened();
        assert!(p.down(1, (5.0, 5.0), SCREEN));
        assert!(p.up(1, (5.0, 5.0), SCREEN, &Settings::default()).1);
        assert_eq!(p.dismiss(), Some(Decision::Resume(None)));
        assert!(!p.down(1, (500.0, 500.0), SCREEN));
        assert!(!p.up(1, (500.0, 500.0), SCREEN, &Settings::default()).1);
    }

    #[test]
    fn buttons_do_not_overlap_and_stay_on_the_narrowest_screen() {
        let mut asked = Parent::new(3);
        press(&mut asked, Button::Gear, 3.1);
        let mut tablet = opened();
        tablet.updates = true;
        for p in [opened(), asked, tablet] {
            let all: Vec<_> = p.buttons().into_iter().map(|b| p.area(b)).collect();
            for (i, a) in all.iter().enumerate() {
                assert!(a.0 >= 240.0 && a.0 + a.2 <= 1680.0 && a.1 + a.3 <= 1080.0);
                for b in &all[i + 1..] {
                    let apart =
                        a.0 + a.2 < b.0 || b.0 + b.2 < a.0 || a.1 + a.3 < b.1 || b.1 + b.3 < a.1;
                    assert!(apart, "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn update_buttons_are_only_where_the_game_updates_itself() {
        let mut p = opened();
        assert!(!p.buttons().contains(&Button::Renew));
        p.updates = true;
        assert_eq!(press(&mut p, Button::Auto, 0.1), [Decision::Auto]);
        assert_eq!(press(&mut p, Button::Renew, 0.1), [Decision::Renew]);
        assert!(p.is_open(), "настройки остаются на экране");
    }
}
