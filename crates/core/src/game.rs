//! Состояние игры: какая сцена открыта, где тележка, что сохранить.
//!
//! Правила обмена с оболочкой (раздел 6 архитектуры):
//! - движение, открытие сцены и запись снимка это операции с номером и поколением
//!   сцены; ядро ждёт ровно один итог, чужой и повторный итог отбрасывает;
//! - на паузе идущее движение считается законченным: тележка стоит у цели;
//! - пока сцена открывается, целей нет и действия не принимаются;
//! - говорит кто-то один: очередь речи своя у каждой сцены и начинается, когда сцену
//!   уже видно ([`Input::Shown`]).
//!
//! Что происходит на площади, написано в `square`, задания в домиках ведёт `house`,
//! аркады ведёт `arcade`.

mod album;
mod arcade;
mod evening;
mod house;
mod parent;
mod prank;
mod square;

pub use parent::Parent;
pub use prank::CornerButton;
#[cfg(test)]
mod tests;

use crate::arcade::{Arcade, Play};
use crate::circles::{Slot, GAMES};
use crate::content::{self, Resident};
use crate::day::{Life, Phase, Reward, Settings};
use crate::lines::{self, Line, Speaker};
use crate::prank::Prank;
use crate::save::Snapshot;
use crate::speech::{Cue, Speech, Talk};
use crate::tasks::Task;
use crate::town::{self, Point};
use contract::{Action, Event, Target, TargetId, STEPS_PER_SECOND};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Title,
    Square,
    House(Resident),
    /// Мини-игра.
    Arcade(Play),
    /// Площадь вечером, когда гаснут окошки, и ночью.
    Evening,
    /// Альбом марок.
    Album,
}

impl Scene {
    /// Тихий фон этой сцены. На заставке `evening` значит, что городок уже спит.
    pub fn air(self, evening: bool) -> Option<&'static str> {
        match self {
            Scene::Title => evening.then_some(content::AIR_EVENING),
            Scene::Square if !evening => Some(content::AIR_SQUARE),
            Scene::House(Resident::Lenivets) | Scene::Square | Scene::Evening => {
                Some(content::AIR_EVENING)
            }
            Scene::House(Resident::Enot) => Some(content::AIR_GARDEN),
            Scene::House(Resident::Belka) => Some(content::AIR_PANTRY),
            Scene::House(Resident::Yozh) => Some(content::AIR_WORKSHOP),
            Scene::House(Resident::Kot) => Some(content::AIR_BAKERY),
            Scene::Arcade(p) => match p.who {
                Resident::Enot => Some(content::AIR_GARDEN),
                Resident::Kot => Some(content::AIR_BAKERY),
                Resident::Drakonchik => Some(content::AIR_FLIGHT),
                _ => None,
            },
            Scene::House(Resident::Drakonchik) | Scene::Album => None,
        }
    }

    fn music(self) -> Command {
        match self {
            Scene::Title => Command::Music(Some(content::MUSIC_TITLE)),
            Scene::Square => Command::Music(Some(content::MUSIC_SQUARE)),
            Scene::House(r) => Command::Music(Some(r.music())),
            Scene::Arcade(p) => Command::ArcadeMusic(p),
            Scene::Evening => Command::Music(Some(content::MUSIC_LULLABY)),
            Scene::Album => Command::Music(Some(content::MUSIC_ALBUM)),
        }
    }
}

/// Номер операции и поколение сцены, в которой она начата.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Op {
    pub number: u32,
    pub generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpResult {
    Done,
    /// Реплика без записи голоса: время прошло, слов не было.
    Silent,
    Cancelled,
    Failed,
}

/// Событие от оболочки.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// Выбрана цель.
    Action(Action),
    /// Нажато свободное место площади.
    GoTo(Point),
    /// Где сейчас палец, который ведут по экрану мини-игры; `None`, если его нет.
    /// Оболочка шлёт это перед каждым шагом.
    Finger(Option<(i32, i32)>),
    /// Где сейчас едущая тележка. Оболочка шлёт это перед каждым действием.
    CartAt(Point),
    Finished(Op, OpResult),
    /// Новую сцену уже видно: занавес открыт, на заставке выросла кнопка.
    Shown,
    /// Шаг активного времени, 1/60 секунды.
    Step,
    /// Номер сегодняшнего дня по местному времени. Оболочка шлёт его при запуске, перед
    /// возвратом из паузы и когда дата сменилась.
    Today(i32),
    Pause,
    Resume,
    /// Взрослый изменил настройку. Число писем и громкость приходят и на паузе, остальное
    /// после возврата из неё.
    Parent(Parent),
}

/// Кто или что отвечает движением на нажатие.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Actor {
    Fountain,
    Bird,
    Bell,
    Pigeon,
    Resident(Resident),
    /// Выбранный конверт прыгает в тележку.
    Letter(Resident),
    /// Конверты появились на площади.
    Envelopes,
    /// Марка летит в альбом.
    Stamp(Resident),
    /// На площади появился подарок этого жителя.
    Gift(Resident),
    /// Предмет или место в задании: его взяли, положили или задели.
    Thing(TargetId),
    /// Раунд собран: механизм крутится, гости рады.
    Round,
    /// В комнате появилась картинка аркады.
    Ticket,
    /// Кнопку «Иди в угут» нажали, пока голубь и житель говорят.
    CornerButton,
    /// Солнце садится.
    Sunset,
    /// В этом доме погасло окошко.
    Window(Resident),
    /// Всходит луна.
    Moon,
    /// Круг мини-игр пройден: праздник на всей площади.
    Party,
}

/// Команда оболочке.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Sound(&'static str),
    /// Сменить музыку; `None` значит плавно убрать, в том числе музыку аркады.
    Music(Option<&'static str>),
    /// Музыка аркады: вступление, за ним мелодия из трёх слоёв.
    ArcadeMusic(Play),
    /// Какие слои мелодии слышны: 0 один, 1 два, 2 все три.
    Layers(i32),
    /// Аркада пройдена: слои смолкают, звучит конец мелодии.
    Finale,
    React(Actor),
    /// Провезти тележку по точкам.
    Move {
        op: Op,
        path: Vec<Point>,
    },
    /// Сказать реплики подряд; итог один на все. `instead` это короткий звук, если записи
    /// голоса нет.
    Say {
        op: Op,
        lines: Vec<&'static Line>,
        instead: Option<&'static str>,
    },
    /// Прервать движение или речь. Тележка уже там, где говорит [`Game::cart`].
    Cancel(Op),
    OpenScene {
        op: Op,
        scene: Scene,
    },
    /// Записать снимок. Номер записи ставит тот, кто пишет файлы.
    Save {
        op: Op,
        snapshot: Snapshot,
        /// Переписать оба файла: был сброс.
        both: bool,
    },
}

/// Тележка: где стоит и куда смотрит.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cart {
    pub at: Point,
    pub left: bool,
}

/// Куда смотрит тележка после отрезка пути: по отвесному пути не разворачивается.
pub fn facing(from: Point, to: Point, before: bool) -> bool {
    if (to.x - from.x).abs() < 1.0 {
        before
    } else {
        to.x < from.x
    }
}

#[derive(Clone, Debug)]
struct Moving {
    op: Op,
    goal: Cart,
    /// Дом, который откроется по приезде.
    house: Option<Resident>,
}

#[derive(Clone, Debug)]
pub struct Game {
    scene: Scene,
    generation: u32,
    last_op: u32,
    opening: Option<(Op, Scene)>,
    moving: Option<Moving>,
    /// Дом, у которого тележка уже стоит: откроется, когда голубь договорит.
    entering: Option<Resident>,
    /// Нажата дверь: комната закроется, когда хозяин попрощается.
    leaving: bool,
    cart: Cart,
    /// День, накопленное и настройки.
    life: Life,
    /// Сегодняшняя дата; `None`, пока оболочка её не сказала.
    today: Option<i32>,
    /// Откуда пришли в эту сцену.
    came_from: Scene,
    /// Задание в открытом доме.
    task: Option<Task>,
    /// Задание, пройденное в этом доме, и его награда.
    done: Option<Reward>,
    /// Хозяин зовёт играть: в комнате картинка аркады или полка со всеми играми.
    ticket: bool,
    /// Игру бросили на середине: в комнате сразу полка, здороваться и благодарить незачем.
    back_to_shelf: bool,
    /// Сколько раз о ней уже напоминали.
    ticket_reminders: u32,
    /// Открытая аркада и события её начала, пока сцену не видно.
    arcade: Option<Arcade>,
    first_events: Vec<Event>,
    /// Когда Ёж в последний раз хвалил скорость карусели.
    faster_at: Option<u64>,
    /// Енот уже сказал, что кустик загрустил.
    sad_told: bool,
    /// Марку за последнюю доставку уже показали.
    stamp_told: bool,
    /// Проказа на площади. В снимок не пишется: после запуска житель уже дома.
    prank: Option<Prank>,
    /// Вечером: в чьих домах ещё горит свет.
    lit: Vec<Resident>,
    /// Подарок уже начислен, но на площади его ещё не показали.
    wrapped: Option<Resident>,
    /// После сброса оба файла сохранения надо переписать, чтобы старое не вернулось.
    wipe: bool,
    /// Рука показывает, куда нажать.
    pointing: bool,
    paused: bool,
    /// Идёт запись; снимок, который пишется.
    saving: Option<(Op, Snapshot, bool)>,
    /// Последний записанный снимок. `None`: что лежит на диске, неизвестно.
    saved: Option<Snapshot>,
    /// В игру ещё не играли: голубь на заставке знакомится.
    first_run: bool,
    /// Игра продолжается: в неё уже играли до этого запуска.
    continued: bool,
    /// Взрослый прибавил писем: если на сегодня они кончились, почта предложит ещё.
    more_letters: bool,
    /// Сцена, которую не удалось открыть: для строки в журнале и сообщения родителю.
    failed_scene: Option<Scene>,
    /// Сколько раз звучал каждый набор звуков: они идут по очереди.
    turns: HashMap<&'static str, usize>,
    speech: Speech,
    /// Сцену уже видно, можно говорить.
    shown: bool,
    /// Голубь уже поздоровался на площади после запуска.
    greeted: bool,
    /// Сколько раз звучала каждая фраза: варианты идут по очереди.
    said: HashMap<String, usize>,
    /// Шаги активного времени от начала сцены.
    clock: u64,
    /// Шаги тишины без единого нажатия и шаг, на котором прозвучит подсказка.
    idle: u32,
    next_hint: u32,
    /// Подряд идущие нажатия на одного героя: кто, сколько, когда было последнее.
    pokes: Option<(Speaker, u32, u64)>,
    /// Когда в последний раз звучало «Поехали!».
    set_off: Option<u64>,
}

/// После стольких нажатий подряд герой ворчит.
const POKES: u32 = 3;
/// Нажатия с большим перерывом уже не подряд.
const POKES_APART: u64 = 5 * STEPS_PER_SECOND as u64;
/// Через сколько тишины голубь на заставке зовёт ещё раз. Каждый раз вдвое реже.
const TITLE_HINT: u32 = 12 * STEPS_PER_SECOND;
/// «Поехали!» не чаще, чем раз в столько шагов.
const SET_OFF_APART: u64 = 10 * STEPS_PER_SECOND as u64;

/// Через сколько тишины подсказка звучит на площади и в задании, потом тоже вдвое реже.
const HINT: u32 = 8 * STEPS_PER_SECOND;

impl Game {
    /// Новая игра или продолжение по снимку. Начинается всегда с заставки. `seed` это
    /// случайное число от оболочки, оно нужно только самому первому запуску.
    pub fn new(snapshot: Option<Snapshot>, seed: u32) -> Game {
        let cart = snapshot.as_ref().map_or(
            Cart {
                at: town::START,
                left: false,
            },
            |s| Cart {
                at: town::standable(Point::new(s.cart_x, s.cart_y)),
                left: s.cart_left,
            },
        );
        let life = snapshot
            .as_ref()
            .map_or_else(Life::default, |s| s.life.clone());
        let untouched = life.untouched();
        Game {
            scene: Scene::Title,
            generation: 0,
            last_op: 0,
            opening: None,
            moving: None,
            entering: None,
            leaving: false,
            cart,
            life: life.tidy(seed),
            today: None,
            came_from: Scene::Title,
            task: None,
            done: None,
            ticket: false,
            back_to_shelf: false,
            ticket_reminders: 0,
            arcade: None,
            first_events: Vec::new(),
            faster_at: None,
            sad_told: false,
            stamp_told: false,
            prank: None,
            lit: Vec::new(),
            wrapped: None,
            wipe: false,
            pointing: false,
            paused: false,
            saving: None,
            first_run: untouched,
            continued: !untouched,
            more_letters: false,
            saved: snapshot,
            failed_scene: None,
            turns: HashMap::new(),
            speech: Speech::default(),
            shown: false,
            greeted: false,
            said: HashMap::new(),
            clock: 0,
            idle: 0,
            next_hint: TITLE_HINT,
            pokes: None,
            set_off: None,
        }
    }

    /// Первые команды: открыть заставку.
    pub fn begin(&mut self) -> Vec<Command> {
        let mut out = Vec::new();
        self.open(Scene::Title, &mut out);
        out
    }

    pub fn scene(&self) -> Scene {
        self.scene
    }

    /// Где тележка стоит, а если она едет, то откуда выехала.
    pub fn cart(&self) -> Cart {
        self.cart
    }

    pub fn failed_scene(&self) -> Option<Scene> {
        self.failed_scene
    }

    /// Попала ли точка площади в тележку с голубем.
    pub fn on_pigeon(&self, p: Point) -> bool {
        self.scene == Scene::Square && town::on_pigeon(self.cart.at, p)
    }

    /// На что сейчас можно нажать. Считается из состояния, другого списка нет.
    pub fn targets(&self) -> Vec<Target> {
        if self.paused || self.opening.is_some() {
            return Vec::new();
        }
        match self.scene {
            Scene::Title if self.asleep() => town::night_title_targets(),
            Scene::Title => town::title_targets(),
            Scene::Square => {
                let mut all = Vec::new();
                all.extend(self.corner_button().map(|_| town::corner_target()));
                let day = &self.life.day;
                all.extend(town::square_targets(day.phase, &day.letters));
                all
            }
            Scene::House(r) => {
                let mut all = town::room_targets(r);
                all.extend(self.task.iter().flat_map(Task::targets));
                if self.shelf() {
                    // Полка закрывает середину комнаты.
                    all.retain(|t| [town::DOOR, town::HOST].contains(&t.id));
                    all.extend(town::shelf_targets());
                } else if self.ticket {
                    all.push(town::ticket_target(r));
                }
                all
            }
            Scene::Arcade(_) => self.arcade.iter().flat_map(Arcade::targets).collect(),
            Scene::Evening => self.evening_targets(),
            Scene::Album => town::album_targets(),
        }
    }

    /// Чей подарок уже начислен, но ещё не показан на площади.
    pub fn wrapped(&self) -> Option<Resident> {
        self.wrapped
    }

    pub fn life(&self) -> &Life {
        &self.life
    }

    /// Задание открытого дома.
    pub fn task(&self) -> Option<&Task> {
        self.task.as_ref()
    }

    /// Награда за задание, которое только что пройдено в этом доме.
    pub fn done(&self) -> Option<Reward> {
        self.done
    }

    /// Висит ли в комнате картинка аркады.
    pub fn ticket(&self) -> bool {
        self.ticket
    }

    /// Стоит ли в комнате полка с шестью играми. До полёта с письмом у Дракончика висит
    /// одна картинка: этот полёт и есть задание.
    pub fn shelf(&self) -> bool {
        self.ticket && self.life.day.task.is_none()
    }

    /// Какая игра сейчас большая на полке: новая, а если её сегодня нет, то следующая
    /// закрытая. У кого пройдены все, там последняя.
    pub fn shelf_big(&self, r: Resident) -> (Play, Slot) {
        let circles = &self.life.keep.circles;
        let number = (circles.passed(r) + 1).min(GAMES);
        (Play::new(r, number), circles.slot(r, number))
    }

    pub fn arcade(&self) -> Option<&Arcade> {
        self.arcade.as_ref()
    }

    /// Куда показывает рука.
    pub fn hint(&self) -> Option<TargetId> {
        if self.paused || self.opening.is_some() || self.moving.is_some() {
            return None;
        }
        match self.scene {
            Scene::Title => None,
            Scene::Square => self.square_hint(),
            Scene::House(_) => self.house_hint(),
            Scene::Arcade(_) => self.arcade.as_ref().and_then(Arcade::hint),
            Scene::Evening => self.evening_hint(),
            Scene::Album => self.pointing.then_some(town::ALBUM_BACK),
        }
    }

    /// Тихий фон места. Пока сцена меняется, его нет.
    pub fn air(&self) -> Option<&'static str> {
        let evening = match self.scene {
            Scene::Title => self.asleep(),
            _ => self.life.day.phase == Phase::Evening,
        };
        let here = self.opening.is_none().then_some(self.scene)?;
        here.air(evening)
    }

    /// Звуки, которые идут по кругу, пока кто-то движется: колёса и шаги.
    pub fn loops(&self) -> Vec<&'static str> {
        let on_square = !self.paused && self.opening.is_none() && self.scene == Scene::Square;
        let walks = on_square && !matches!(self.life.day.phase, Phase::Road(_));
        let wheels = self.moving.is_some().then_some(content::WHEELS);
        let steps = self.prank.as_ref().filter(|_| walks);
        let steps = steps.and_then(Prank::footsteps);
        wheels.into_iter().chain(steps).collect()
    }

    /// Снимок состояния. Движение не хранится: тележка уже стоит у цели.
    pub fn snapshot(&self) -> Snapshot {
        let cart = self.moving.as_ref().map_or(self.cart, |m| m.goal);
        Snapshot {
            cart_x: cart.at.x,
            cart_y: cart.at.y,
            cart_left: cart.left,
            life: self.life.clone(),
        }
    }

    pub fn handle(&mut self, input: Input) -> Vec<Command> {
        let mut out = Vec::new();
        match input {
            Input::Action(Action::Target(id)) => self.act(id, &mut out),
            Input::Action(Action::Transfer { from, to }) => {
                if self.accepts(from) && self.accepts(to) {
                    self.awake();
                    self.play(Action::Transfer { from, to }, &mut out);
                }
            }
            Input::GoTo(p) => {
                // Под тем же номером в мини-играх стоит вся поляна.
                if self.scene == Scene::Square && self.accepts(town::GROUND) {
                    self.awake();
                    if self.on_pigeon(p) {
                        let coo = self.next_sound(content::PIGEON);
                        self.poke(Speaker::Pigeon, coo, None, &mut out);
                    } else if !self.day_is_over(&mut out) {
                        self.pokes = None;
                        self.drive(town::standable(p), None, &mut out);
                    }
                }
            }
            Input::CartAt(p) => {
                if self.moving.is_some() && p.x.is_finite() && p.y.is_finite() {
                    self.cart.at = p;
                }
            }
            Input::Finger(at) => {
                if let (Some(a), false) = (&mut self.arcade, self.paused) {
                    a.finger(at.filter(|_| self.shown));
                }
            }
            Input::Finished(op, result) => self.finished(op, result, &mut out),
            Input::Shown => {
                if self.opening.is_none() && !self.shown {
                    self.shown = true;
                    self.greet(&mut out);
                }
            }
            Input::Step => self.step(&mut out),
            Input::Today(date) => {
                let slept = self.today.is_some() && self.asleep();
                self.today = Some(date);
                if slept && !self.asleep() && self.scene == Scene::Title {
                    // На ночной заставке рассвело: кнопка снова зовёт.
                    self.awake();
                    out.push(self.music());
                }
            }
            Input::Pause => {
                if !self.paused {
                    self.paused = true;
                    if let Some(m) = self.moving.take() {
                        self.cart = m.goal;
                        self.entering = m.house;
                        out.push(Command::Cancel(m.op));
                    }
                    self.prank_waits(&mut out);
                    out.extend(self.speech.pause().map(Command::Cancel));
                }
                // И при повторе: так закрытие свёрнутой игры повторяет сорвавшуюся запись.
                self.save(&mut out);
            }
            Input::Parent(act) => self.parent(act, &mut out),
            Input::Resume => {
                let was = std::mem::take(&mut self.paused);
                if was && self.scene == Scene::Square && self.shown {
                    self.offer_more_letters(&mut out);
                }
                if was && self.life.is_new_date(self.today) {
                    // Вернулись уже на другой день: прежний закрыт, начатое в нём отменено.
                    if self.scene != Scene::Title {
                        self.life.morning(self.today);
                        self.open(Scene::Square, &mut out);
                    }
                }
            }
        }
        self.prank_cancelled(&mut out);
        self.settle(&mut out);
        out
    }

    /// Что ждало конца речи, то и происходит; потом говорит следующий.
    fn settle(&mut self, out: &mut Vec<Command>) {
        if self.paused || self.opening.is_some() {
            return;
        }
        if self.speech.quiet() {
            if let Some(r) = self.entering.take() {
                self.enter_house(r, out);
            } else if self.leaving {
                self.leave_house(out);
            } else if self.evening_is_over() {
                self.open(Scene::Title, out);
            }
        }
        if !self.shown {
            return;
        }
        if let Some(talk) = self.speech.take_next() {
            let op = self.op();
            out.push(Command::Say {
                op,
                lines: talk.lines.clone(),
                instead: talk.instead,
            });
            match talk.cue {
                Some(Cue::Ticket) => self.show_ticket(out),
                Some(Cue::Stamp(r)) => {
                    self.stamp_told = true;
                    out.push(Command::React(Actor::Stamp(r)));
                    self.sound(content::STAMP, out);
                }
                Some(Cue::Gift(r)) => {
                    self.wrapped = None;
                    out.push(Command::React(Actor::Gift(r)));
                    self.sound(content::GIFT, out);
                }
                Some(Cue::Party) => {
                    self.life.keep.circles.party_shown();
                    out.push(Command::React(Actor::Party));
                    self.sound(content::PARTY, out);
                    self.save(out);
                }
                None => {}
            }
            self.speech.started(op, talk);
        }
    }

    /// Ребёнок что-то нажал: тишина считается заново, рука убирается.
    fn awake(&mut self) {
        self.idle = 0;
        self.next_hint = first_hint(self.scene);
        self.pointing = false;
    }

    /// Шаг времени: подсказка после долгой тишины.
    fn step(&mut self, out: &mut Vec<Command>) {
        if self.paused || !self.shown || self.opening.is_some() {
            return;
        }
        self.clock += 1;
        if let Scene::Arcade(p) = self.scene {
            self.arcade_step(p, out);
            return;
        }
        self.task_step(out);
        self.prank_step(out);
        if !self.speech.quiet() || self.moving.is_some() || self.prank_plays() {
            return;
        }
        self.idle += 1;
        if self.idle < self.next_hint {
            return;
        }
        self.idle = 0;
        self.next_hint *= 2;
        match self.scene {
            Scene::Title if self.asleep() => {}
            Scene::Title => self.say("golub-zastavka", None, out),
            Scene::Square => self.square_reminder(out),
            Scene::House(r) => self.house_reminder(r, out),
            Scene::Evening => self.evening_reminder(out),
            Scene::Album => self.pointing = true,
            // У аркады свой счёт тишины.
            Scene::Arcade(_) => {}
        }
    }

    /// Первые слова сцены.
    fn greet(&mut self, out: &mut Vec<Command>) {
        match self.scene {
            Scene::Title if self.asleep() => {}
            Scene::Title if self.first_run => {
                self.say("golub-znakomstvo", None, out);
                // «Привет!» голубь уже сказал, поэтому дальше сразу второй вариант.
                self.said.insert("golub-zastavka".to_string(), 1);
                self.then("golub-zastavka");
            }
            Scene::Title => self.say("golub-zastavka", None, out),
            Scene::Square => self.square_opened(out),
            Scene::House(r) => self.host_greets(r, out),
            Scene::Arcade(p) => self.arcade_opened(p, out),
            Scene::Evening => self.say("lenivets-okoshki", None, out),
            Scene::Album => self.say("golub-albom", None, out),
        }
    }

    /// Следующий вариант фразы.
    fn talk(&mut self, code: &str, instead: Option<&'static str>) -> Talk {
        let variants = lines::variants(code);
        let first = self.life.keep.days as usize;
        let turn = self.said.entry(code.to_string()).or_insert(first);
        let line = variants.get(*turn % variants.len().max(1)).copied();
        *turn += 1;
        Talk {
            lines: line.into_iter().collect(),
            instead,
            cue: None,
        }
    }

    /// Следующий звук из набора.
    fn sound(&mut self, list: content::Turn, out: &mut Vec<Command>) {
        let code = self.next_sound(list);
        out.push(Command::Sound(code));
    }

    fn next_sound(&mut self, list: content::Turn) -> &'static str {
        let turn = self.turns.entry(list[0]).or_default();
        let code = list[*turn % list.len()];
        *turn += 1;
        code
    }

    /// Фраза в ответ на событие.
    fn say(&mut self, code: &str, instead: Option<&'static str>, out: &mut Vec<Command>) {
        let talk = self.talk(code, instead);
        out.extend(self.speech.say(talk).map(Command::Cancel));
    }

    /// Фраза в ответ на частое нажатие: пока она звучит, заново не начинается.
    fn say_once(&mut self, code: &str, out: &mut Vec<Command>) {
        if !self.speech.saying(code) {
            self.say(code, None, out);
        }
    }

    /// Фраза вслед за уже сказанной.
    fn then(&mut self, code: &str) {
        let talk = self.talk(code, None);
        self.speech.then(talk);
    }

    /// То же, и в миг начала слов что-то показывается.
    fn then_show(&mut self, code: &str, cue: Cue) {
        let talk = Talk {
            cue: Some(cue),
            ..self.talk(code, None)
        };
        self.speech.then(talk);
    }

    /// Нажатие на героя: он радуется, а после трёх подряд ворчит. `words` он говорит
    /// вместо своей нотки, пока не заворчал.
    fn poke(
        &mut self,
        who: Speaker,
        sound: &'static str,
        words: Option<&str>,
        out: &mut Vec<Command>,
    ) {
        out.push(Command::React(match who {
            Speaker::Pigeon => Actor::Pigeon,
            Speaker::Resident(r) => Actor::Resident(r),
        }));
        let grumble = format!("{}-vorchit", who.code());
        // Пока герой ворчит, новые нажатия не считаются: он договорит.
        if self.speech.saying(&grumble) {
            return;
        }
        let count = match self.pokes {
            Some((w, n, at)) if w == who && self.clock - at <= POKES_APART => n + 1,
            _ => 1,
        };
        if count < POKES {
            self.pokes = Some((who, count, self.clock));
            match words {
                Some(w) => self.say(w, Some(sound), out),
                None => out.push(Command::Sound(sound)),
            }
        } else {
            self.pokes = None;
            self.say(&grumble, Some(sound), out);
        }
    }

    fn accepts(&self, id: TargetId) -> bool {
        self.targets().iter().any(|t| t.id == id)
    }

    fn act(&mut self, id: TargetId, out: &mut Vec<Command>) {
        if !self.accepts(id) {
            return;
        }
        self.awake();
        let before = self.pokes.take();
        match self.scene {
            Scene::Title if id == town::NIGHT => self.sound(content::CRICKET, out),
            Scene::Title => {
                out.push(Command::Sound(content::PLAY));
                let scene = self.start_scene();
                self.open(scene, out);
            }
            Scene::Square => self.act_on_square(id, before, out),
            Scene::House(r) => self.act_in_house(r, id, before, out),
            Scene::Arcade(p) => self.act_in_arcade(p, id, out),
            Scene::Evening => self.act_in_the_evening(id, out),
            Scene::Album => self.act_in_album(id, out),
        }
    }

    /// Куда ведёт кнопка «играть»: в прерванное задание, а если его нет или пришёл новый
    /// день, то на площадь.
    fn start_scene(&mut self) -> Scene {
        // Ночью кнопка будит городок, не дожидаясь завтрашней даты.
        if self.asleep() || self.life.is_new_date(self.today) {
            self.life.morning(self.today);
        }
        match self.life.day.task {
            Some(t) => Scene::House(t.who),
            None => Scene::Square,
        }
    }

    fn op(&mut self) -> Op {
        self.last_op += 1;
        Op {
            number: self.last_op,
            generation: self.generation,
        }
    }

    fn drive(&mut self, goal: Point, house: Option<Resident>, out: &mut Vec<Command>) {
        if let Some(m) = self.moving.take() {
            out.push(Command::Cancel(m.op));
        }
        self.entering = None;
        if self.cart.at.distance(goal) < 1.0 {
            self.cart.at = goal;
            self.arrived(house, out);
            return;
        }
        let path = town::route(self.cart.at, goal);
        let mut at = self.cart.at;
        let mut left = self.cart.left;
        for &p in &path {
            left = facing(at, p, left);
            at = p;
        }
        let op = self.op();
        self.moving = Some(Moving {
            op,
            goal: Cart { at: goal, left },
            house,
        });
        // У дома уже прозвучала нотка жителя, второй звук был бы лишним.
        if house.is_none() {
            self.sound(content::CART, out);
        }
        out.push(Command::Move { op, path });
        let long_ago = self
            .set_off
            .is_none_or(|at| self.clock - at >= SET_OFF_APART);
        if long_ago && self.speech.quiet() {
            self.set_off = Some(self.clock);
            self.say("golub-poehali", None, out);
        }
    }

    /// Начинает переход. Операции прежней сцены с этого мига не в счёт.
    fn open(&mut self, scene: Scene, out: &mut Vec<Command>) {
        if let Some(m) = self.moving.take() {
            self.cart = m.goal;
            out.push(Command::Cancel(m.op));
        }
        // Новый день начинается до загрузки площади: тогда готовы и картинки того, кто с утра
        // шалит. Неоткрытую награду площадь сначала покажет сама.
        let rewarded = self.life.day.reward.is_some();
        if scene == Scene::Square && !rewarded && self.life.is_new_date(self.today) {
            self.life.morning(self.today);
        }
        if scene == Scene::Square {
            self.life.evening_comes_early();
        }
        self.prank_waits(out);
        out.extend(self.speech.clear().map(Command::Cancel));
        match (self.scene, scene) {
            (Scene::House(_), Scene::Arcade(_)) | (Scene::Arcade(_), _) => {
                self.sound(content::PASSAGE, out)
            }
            (Scene::House(_), _) => self.sound(content::DOOR_CLOSED, out),
            (Scene::Square, Scene::House(_)) => self.sound(content::DOOR_OPENED, out),
            _ => {}
        }
        self.entering = None;
        self.leaving = false;
        self.wrapped = None;
        self.shown = false;
        self.pokes = None;
        self.set_off = None;
        self.clock = 0;
        self.idle = 0;
        self.next_hint = first_hint(scene);
        self.pointing = false;
        self.generation += 1;
        let op = self.op();
        self.opening = Some((op, scene));
        if !self.asleep() {
            out.push(Command::Music(None));
        }
        out.push(Command::OpenScene { op, scene });
    }

    fn finished(&mut self, op: Op, result: OpResult, out: &mut Vec<Command>) {
        // Запись снимка к поколению сцены не привязана.
        if let Some((_, snapshot, both)) = self.saving.take_if(|(o, ..)| *o == op) {
            if result == OpResult::Done {
                self.wipe &= !both;
                self.saved = Some(snapshot);
                // За время записи состояние могло измениться.
                self.save(out);
            } else {
                // Файл мог и замениться до ошибки: следующее событие запишет заново.
                self.saved = None;
            }
            return;
        }
        if op.generation != self.generation || self.speech.finished(op) {
            return;
        }
        if let Some((_, scene)) = self.opening.filter(|(o, _)| *o == op) {
            self.opening = None;
            if result == OpResult::Done {
                let from = std::mem::replace(&mut self.scene, scene);
                self.failed_scene.take_if(|s| *s == scene);
                self.entered(from);
                out.push(self.music());
                // Площадь пишется, когда её видно: в той же записи утро и показанная награда.
                if let Scene::House(_) = scene {
                    self.save(out);
                }
                return;
            }
            self.failed_scene = Some(scene);
            match scene {
                // Ленивец не открыл: окошки всё равно можно погасить.
                Scene::House(r) | Scene::Arcade(Play { who: r, .. })
                    if self.way_out(r) == Scene::Evening =>
                {
                    self.open(Scene::Evening, out)
                }
                Scene::House(_) | Scene::Arcade(_) => {
                    // Дом прерванного задания не открылся: день остаётся как до задания.
                    self.life.leave();
                    self.open(Scene::Square, out);
                }
                // Альбом не открылся: площадь осталась как была.
                Scene::Album => self.open(Scene::Square, out),
                Scene::Square | Scene::Evening => self.open(Scene::Title, out),
                // Заставка не открылась: дальше идти некуда, причину покажет оболочка.
                Scene::Title => {}
            }
            return;
        }
        if self.moving.as_ref().is_some_and(|m| m.op == op) {
            if let Some(m) = self.moving.take() {
                self.cart = m.goal;
                self.sound(content::CART_STOPPED, out);
                self.arrived(m.house, out);
            }
        }
    }

    /// Просит записать снимок, если он отличается от записанного. Пока идёт одна
    /// запись, вторая не начинается.
    fn save(&mut self, out: &mut Vec<Command>) {
        let snapshot = self.snapshot();
        let known = !self.wipe && self.saved.as_ref() == Some(&snapshot);
        if self.saving.is_some() || known {
            return;
        }
        // Первый снимок пишется после заставки, если взрослый ничего на ней не настроил.
        let title = self.scene == Scene::Title;
        let nothing_yet = self.saved.is_none() && self.life.settings == Settings::default();
        if title && self.first_run && !self.wipe && nothing_yet {
            return;
        }
        self.first_run &= self.wipe || title;
        let op = self.op();
        let both = self.wipe;
        self.saving = Some((op, snapshot.clone(), both));
        out.push(Command::Save { op, snapshot, both });
    }

    /// Сцена открыта: состояние дня меняется только теперь, после удачного перехода.
    fn entered(&mut self, from: Scene) {
        self.task = None;
        self.arcade = None;
        self.ticket = false;
        self.ticket_reminders = 0;
        // К полке возвращаются только прямо из игры: дом мог не открыться, а день смениться.
        self.back_to_shelf &= matches!(self.scene, Scene::House(_));
        match self.scene {
            Scene::Title => {}
            Scene::Square => {
                self.done = None;
                self.life.leave();
            }
            Scene::House(_) if self.back_to_shelf => self.ticket = true,
            // После полёта за искорками задание уже пройдено, второе не начинается.
            Scene::House(r) if from == Scene::Arcade(Play::first(r)) && self.done.is_some() => {}
            Scene::House(r) => {
                self.done = None;
                self.task = self.start_task(r);
            }
            Scene::Arcade(p) => self.set_arcade(p),
            Scene::Evening => self.lit = Resident::ALL.to_vec(),
            Scene::Album => {}
        }
        self.came_from = from;
    }
}

/// Сколько тишины до первой подсказки в этой сцене.
fn first_hint(scene: Scene) -> u32 {
    match scene {
        Scene::Title => TITLE_HINT,
        _ => HINT,
    }
}
