//! Состояние игры: какая сцена открыта, где тележка, что сохранить.
//!
//! Правила обмена с оболочкой (раздел 6 архитектуры):
//! - движение, открытие сцены и запись снимка это операции с номером и поколением
//!   сцены; ядро ждёт ровно один итог, чужой и повторный итог отбрасывает;
//! - на паузе идущее движение считается законченным: тележка стоит у цели;
//! - пока сцена открывается, целей нет и действия не принимаются;
//! - говорит кто-то один: очередь речи своя у каждой сцены и начинается, когда сцену
//!   уже видно ([`Input::Shown`]).

use crate::content::{self, Resident};
use crate::lines::{self, Line, Speaker};
use crate::save::Snapshot;
use crate::speech::{Speech, Talk};
use crate::town::{self, Point};
use contract::{Action, Target, STEPS_PER_SECOND};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Title,
    Square,
    House(Resident),
}

impl Scene {
    fn music(self) -> &'static str {
        match self {
            Scene::Title => content::MUSIC_TITLE,
            Scene::Square => content::MUSIC_SQUARE,
            Scene::House(r) => r.music(),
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
    /// Где сейчас едущая тележка. Оболочка шлёт это перед каждым действием.
    CartAt(Point),
    Finished(Op, OpResult),
    /// Новую сцену уже видно: занавес открыт, на заставке выросла кнопка.
    Shown,
    /// Шаг активного времени, 1/60 секунды.
    Step,
    Pause,
    Resume,
}

/// Кто или что отвечает движением на нажатие.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Actor {
    Fountain,
    Bird,
    Bell,
    Pigeon,
    Resident(Resident),
}

/// Команда оболочке.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Sound(&'static str),
    /// Сменить музыку; `None` значит плавно убрать.
    Music(Option<&'static str>),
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
    /// Куда ведёт кнопка «играть».
    start_scene: Scene,
    paused: bool,
    /// Идёт запись; снимок, который пишется.
    saving: Option<(Op, Snapshot)>,
    /// Последний записанный снимок. `None`: что лежит на диске, неизвестно.
    saved: Option<Snapshot>,
    /// Самый первый запуск: снимка ещё не было, на заставке писать нечего.
    first_run: bool,
    /// Игра продолжается: при запуске снимок был.
    continued: bool,
    /// Сцена, которую не удалось открыть: для строки в журнале и сообщения родителю.
    failed_scene: Option<Scene>,
    /// Счётчики нажатий: звуки идут по очереди.
    turns: Turns,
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

#[derive(Clone, Copy, Debug, Default)]
struct Turns {
    cart: usize,
    bird: usize,
    bell: usize,
    fountain: usize,
}

fn next(list: &[&'static str], turn: &mut usize) -> &'static str {
    let code = list[*turn % list.len()];
    *turn += 1;
    code
}

impl Game {
    /// Новая игра или продолжение по снимку. Начинается всегда с заставки.
    pub fn new(snapshot: Option<Snapshot>) -> Game {
        let cart = snapshot.map_or(
            Cart {
                at: town::START,
                left: false,
            },
            |s| Cart {
                at: town::standable(Point::new(s.cart_x, s.cart_y)),
                left: s.cart_left,
            },
        );
        let house = snapshot
            .and_then(|s| s.house)
            .filter(|r| r.at_home_by_day());
        Game {
            scene: Scene::Title,
            generation: 0,
            last_op: 0,
            opening: None,
            moving: None,
            entering: None,
            leaving: false,
            cart,
            start_scene: house.map_or(Scene::Square, Scene::House),
            paused: false,
            saving: None,
            saved: snapshot,
            first_run: snapshot.is_none(),
            continued: snapshot.is_some(),
            failed_scene: None,
            turns: Turns::default(),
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
            Scene::Title => town::title_targets(),
            Scene::Square => town::square_targets(),
            Scene::House(_) => town::room_targets(),
        }
    }

    /// Снимок состояния. Движение не хранится: тележка уже стоит у цели.
    pub fn snapshot(&self) -> Snapshot {
        let cart = self.moving.as_ref().map_or(self.cart, |m| m.goal);
        let scene = match self.scene {
            Scene::Title => self.start_scene,
            other => other,
        };
        Snapshot {
            house: match scene {
                Scene::House(r) => Some(r),
                _ => None,
            },
            cart_x: cart.at.x,
            cart_y: cart.at.y,
            cart_left: cart.left,
        }
    }

    pub fn handle(&mut self, input: Input) -> Vec<Command> {
        let mut out = Vec::new();
        match input {
            Input::Action(Action::Target(id)) => self.act(id, &mut out),
            // Переносить в городке пока нечего.
            Input::Action(Action::Transfer { .. }) => {}
            Input::GoTo(p) => {
                if self.accepts(town::GROUND) {
                    self.idle = 0;
                    if self.on_pigeon(p) {
                        self.poke(Speaker::Pigeon, content::PIGEON_NOTE, &mut out);
                    } else {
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
            Input::Finished(op, result) => self.finished(op, result, &mut out),
            Input::Shown => {
                if self.opening.is_none() && !self.shown {
                    self.shown = true;
                    self.greet(&mut out);
                }
            }
            Input::Step => self.step(&mut out),
            Input::Pause => {
                if !self.paused {
                    self.paused = true;
                    if let Some(m) = self.moving.take() {
                        self.cart = m.goal;
                        self.entering = m.house;
                        out.push(Command::Cancel(m.op));
                    }
                    out.extend(self.speech.pause().map(Command::Cancel));
                }
                // И при повторе: так закрытие свёрнутой игры повторяет сорвавшуюся запись.
                self.save(&mut out);
            }
            Input::Resume => self.paused = false,
        }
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
                self.open(Scene::House(r), out);
            } else if self.leaving {
                self.open(Scene::Square, out);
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
            self.speech.started(op, talk);
        }
    }

    /// Шаг времени: подсказка после долгой тишины.
    fn step(&mut self, out: &mut Vec<Command>) {
        if self.paused || !self.shown || self.opening.is_some() {
            return;
        }
        self.clock += 1;
        if !self.speech.quiet() || self.moving.is_some() {
            return;
        }
        self.idle += 1;
        if self.idle < self.next_hint {
            return;
        }
        self.idle = 0;
        self.next_hint *= 2;
        if self.scene == Scene::Title {
            self.say("golub-zastavka", None, out);
        }
    }

    /// Первые слова сцены.
    fn greet(&mut self, out: &mut Vec<Command>) {
        match self.scene {
            Scene::Title if self.first_run => {
                self.say("golub-znakomstvo", None, out);
                // «Привет!» голубь уже сказал, поэтому дальше сразу второй вариант.
                self.said.insert("golub-zastavka".to_string(), 1);
                self.then("golub-zastavka");
            }
            Scene::Title => self.say("golub-zastavka", None, out),
            Scene::Square => {
                if !self.greeted && self.continued {
                    self.say("golub-snova", None, out);
                }
                self.greeted = true;
            }
            Scene::House(r) => self.say(&format!("{}-gosti", r.code()), None, out),
        }
    }

    /// Следующий вариант фразы.
    fn talk(&mut self, code: &str, instead: Option<&'static str>) -> Talk {
        let variants = lines::variants(code);
        let turn = self.said.entry(code.to_string()).or_default();
        let line = variants.get(*turn % variants.len().max(1)).copied();
        *turn += 1;
        Talk {
            lines: line.into_iter().collect(),
            instead,
        }
    }

    /// Фраза в ответ на событие.
    fn say(&mut self, code: &str, instead: Option<&'static str>, out: &mut Vec<Command>) {
        let talk = self.talk(code, instead);
        out.extend(self.speech.say(talk).map(Command::Cancel));
    }

    /// Фраза вслед за уже сказанной.
    fn then(&mut self, code: &str) {
        let talk = self.talk(code, None);
        self.speech.then(talk);
    }

    /// Нажатие на героя: он радуется, а после трёх подряд ворчит.
    fn poke(&mut self, who: Speaker, sound: &'static str, out: &mut Vec<Command>) {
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
            if who == Speaker::Resident(Resident::Lenivets) && self.scene == Scene::Square {
                self.say("lenivets-dnyom", Some(sound), out);
            } else {
                out.push(Command::Sound(sound));
            }
        } else {
            self.pokes = None;
            self.say(&grumble, Some(sound), out);
        }
    }

    fn accepts(&self, id: contract::TargetId) -> bool {
        self.targets().iter().any(|t| t.id == id)
    }

    fn act(&mut self, id: contract::TargetId, out: &mut Vec<Command>) {
        if !self.accepts(id) {
            return;
        }
        self.idle = 0;
        let before = self.pokes.take();
        let mut answer = |actor, sound| {
            out.push(Command::React(actor));
            out.push(Command::Sound(sound));
        };
        match self.scene {
            Scene::Title => {
                out.push(Command::Sound(content::PLAY));
                self.open(self.start_scene, out);
            }
            Scene::Square => match id {
                town::POST => {
                    self.pokes = before;
                    self.poke(Speaker::Pigeon, content::PIGEON_NOTE, out);
                }
                town::FOUNTAIN => answer(
                    Actor::Fountain,
                    next(&content::FOUNTAIN, &mut self.turns.fountain),
                ),
                town::TREE => answer(Actor::Bird, next(&content::BIRD, &mut self.turns.bird)),
                town::BELL => answer(Actor::Bell, next(&content::BELL, &mut self.turns.bell)),
                _ => {
                    let Some(r) = town::house_of(id) else { return };
                    if !r.at_home_by_day() {
                        // Днём ленивец дремлет, тележка к нему не едет.
                        self.pokes = before;
                        self.poke(Speaker::Resident(r), content::YAWN, out);
                    } else if self.entering == Some(r) {
                        // Второе нажатие: ждать, пока голубь договорит, не нужно.
                        self.open(Scene::House(r), out);
                    } else {
                        answer(Actor::Resident(r), r.note());
                        self.drive(town::house_stop(r), Some(r), out);
                    }
                }
            },
            Scene::House(r) => match id {
                town::DOOR if self.leaving => self.open(Scene::Square, out),
                town::DOOR => {
                    answer(Actor::Resident(r), content::DOOR);
                    self.leaving = true;
                    self.say(&format!("{}-poka", r.code()), None, out);
                }
                _ => {
                    self.pokes = before;
                    self.poke(Speaker::Resident(r), r.note(), out);
                }
            },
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
            out.push(Command::Sound(next(&content::CART, &mut self.turns.cart)));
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

    fn arrived(&mut self, house: Option<Resident>, out: &mut Vec<Command>) {
        match house {
            Some(r) => {
                self.entering = Some(r);
                self.say("golub-priehali", None, out);
            }
            None => self.save(out),
        }
    }

    /// Начинает переход. Операции прежней сцены с этого мига не в счёт.
    fn open(&mut self, scene: Scene, out: &mut Vec<Command>) {
        if let Some(m) = self.moving.take() {
            self.cart = m.goal;
            out.push(Command::Cancel(m.op));
        }
        out.extend(self.speech.clear().map(Command::Cancel));
        self.entering = None;
        self.leaving = false;
        self.shown = false;
        self.pokes = None;
        self.set_off = None;
        self.clock = 0;
        self.idle = 0;
        self.next_hint = TITLE_HINT;
        self.generation += 1;
        let op = self.op();
        self.opening = Some((op, scene));
        out.push(Command::Music(None));
        out.push(Command::OpenScene { op, scene });
    }

    fn finished(&mut self, op: Op, result: OpResult, out: &mut Vec<Command>) {
        // Запись снимка к поколению сцены не привязана.
        if let Some((_, snapshot)) = self.saving.filter(|(o, _)| *o == op) {
            self.saving = None;
            if result == OpResult::Done {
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
                self.scene = scene;
                self.failed_scene.take_if(|s| *s == scene);
                out.push(Command::Music(Some(scene.music())));
                if scene != Scene::Title {
                    self.save(out);
                }
                return;
            }
            self.failed_scene = Some(scene);
            match scene {
                Scene::House(_) => self.open(Scene::Square, out),
                Scene::Square => self.open(Scene::Title, out),
                // Заставка не открылась: дальше идти некуда, причину покажет оболочка.
                Scene::Title => {}
            }
            return;
        }
        if self.moving.as_ref().is_some_and(|m| m.op == op) {
            if let Some(m) = self.moving.take() {
                self.cart = m.goal;
                self.arrived(m.house, out);
            }
        }
    }

    /// Просит записать снимок, если он отличается от записанного. Пока идёт одна
    /// запись, вторая не начинается.
    fn save(&mut self, out: &mut Vec<Command>) {
        let snapshot = self.snapshot();
        if self.saving.is_some() || self.saved == Some(snapshot) {
            return;
        }
        // Первый снимок пишется после заставки.
        if self.scene == Scene::Title && self.first_run {
            return;
        }
        self.first_run = false;
        let op = self.op();
        self.saving = Some((op, snapshot));
        out.push(Command::Save { op, snapshot });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::TargetId;

    /// Оболочка для проверок: выполняет команды сразу и помнит, что просили.
    struct Shell {
        game: Game,
        log: Vec<Command>,
        moving: Option<Op>,
        saved: Vec<Snapshot>,
        fail_scene: Option<Scene>,
        fail_save: bool,
        /// Не отвечать на команды: итог пошлёт сама проверка.
        manual: bool,
        /// Реплики длятся, пока проверка не скажет [`Shell::hush`]. Иначе записей нет.
        talking: bool,
        speaking: Option<Op>,
    }

    impl Shell {
        fn new(snapshot: Option<Snapshot>) -> Shell {
            let mut s = Shell {
                game: Game::new(snapshot),
                log: Vec::new(),
                moving: None,
                saved: Vec::new(),
                fail_scene: None,
                fail_save: false,
                manual: false,
                talking: false,
                speaking: None,
            };
            let first = s.game.begin();
            s.run(first);
            s
        }

        fn on_square() -> Shell {
            let mut s = Shell::new(None);
            s.tap(town::PLAY);
            assert_eq!(s.game.scene(), Scene::Square);
            s.log.clear();
            s
        }

        fn run(&mut self, commands: Vec<Command>) {
            for c in commands {
                self.log.push(c.clone());
                if self.manual && !matches!(c, Command::Say { .. }) {
                    continue;
                }
                match c {
                    Command::Move { op, .. } => self.moving = Some(op),
                    Command::Cancel(op) => {
                        self.moving.take_if(|o| *o == op);
                        self.speaking.take_if(|o| *o == op);
                    }
                    Command::OpenScene { op, scene } => {
                        let r = if self.fail_scene == Some(scene) {
                            OpResult::Failed
                        } else {
                            OpResult::Done
                        };
                        self.send(Input::Finished(op, r));
                        if r == OpResult::Done {
                            self.send(Input::Shown);
                        }
                    }
                    Command::Say { op, .. } => {
                        if self.talking {
                            self.speaking = Some(op);
                        } else {
                            self.send(Input::Finished(op, OpResult::Silent));
                        }
                    }
                    Command::Save { op, snapshot } => {
                        let r = if self.fail_save {
                            OpResult::Failed
                        } else {
                            self.saved.push(snapshot);
                            OpResult::Done
                        };
                        self.send(Input::Finished(op, r));
                    }
                    _ => {}
                }
            }
        }

        fn send(&mut self, i: Input) {
            let c = self.game.handle(i);
            self.run(c);
        }

        fn tap(&mut self, id: TargetId) {
            self.send(Input::Action(Action::Target(id)));
        }

        fn house(&mut self, r: Resident) {
            self.tap(town::house_target(r));
        }

        fn last_move(&self) -> Op {
            let moves = self.log.iter().rev().find_map(|c| match c {
                Command::Move { op, .. } => Some(*op),
                _ => None,
            });
            moves.expect("нет движения")
        }

        fn arrive(&mut self) {
            let op = self.moving.take().expect("тележка не едет");
            self.send(Input::Finished(op, OpResult::Done));
        }

        /// Игра с голосом с самой заставки.
        fn with_voice(snapshot: Option<Snapshot>) -> Shell {
            let mut s = Shell::new(snapshot);
            s.talking = true;
            s.game = Game::new(snapshot);
            s.log.clear();
            let first = s.game.begin();
            s.run(first);
            s
        }

        /// Площадь с голосом, где всё уже сказано.
        fn talking_square() -> Shell {
            let mut s = Shell::on_square();
            s.talking = true;
            s
        }

        /// Герой договорил.
        fn hush(&mut self) {
            let op = self.speaking.take().expect("никто не говорит");
            self.send(Input::Finished(op, OpResult::Done));
        }

        /// Коды всех прозвучавших реплик по порядку.
        fn lines(&self) -> Vec<&'static str> {
            self.log
                .iter()
                .filter_map(|c| match c {
                    Command::Say { lines, .. } => Some(lines.iter().map(|l| l.code.as_str())),
                    _ => None,
                })
                .flatten()
                .collect()
        }

        fn steps(&mut self, n: u32) {
            for _ in 0..n {
                self.send(Input::Step);
            }
        }

        fn sounds(&self) -> Vec<&'static str> {
            self.log
                .iter()
                .filter_map(|c| match c {
                    Command::Sound(s) => Some(*s),
                    _ => None,
                })
                .collect()
        }
    }

    #[test]
    fn title_leads_to_the_square_and_the_first_snapshot_is_written_there() {
        let mut s = Shell::new(None);
        assert_eq!(s.game.scene(), Scene::Title);
        assert!(s.saved.is_empty());
        s.tap(town::PLAY);
        assert_eq!(s.game.scene(), Scene::Square);
        assert_eq!(s.saved.len(), 1);
        assert_eq!(s.saved[0].house, None);
    }

    #[test]
    fn tap_on_the_ground_moves_the_cart_there() {
        let mut s = Shell::on_square();
        s.send(Input::GoTo(Point::new(1385.0, 500.0)));
        s.arrive();
        let cart = s.game.cart();
        assert_eq!((cart.at, cart.left), (Point::new(1385.0, 500.0), false));
        assert_eq!(s.saved.last().map(|s| s.cart_x), Some(1385.0));
    }

    #[test]
    fn each_day_house_opens_after_the_cart_arrives_and_the_door_leads_back() {
        for r in Resident::ALL.into_iter().filter(|r| r.at_home_by_day()) {
            let mut s = Shell::on_square();
            s.house(r);
            assert_eq!(s.game.scene(), Scene::Square, "{r:?}: ещё едем");
            s.arrive();
            assert_eq!(s.game.scene(), Scene::House(r));
            assert_eq!(s.saved.last().and_then(|s| s.house), Some(r));
            assert_eq!(s.sounds(), [r.note()]);
            s.tap(town::HOST);
            assert!(s.log.contains(&Command::React(Actor::Resident(r))));
            s.tap(town::DOOR);
            assert_eq!(s.game.scene(), Scene::Square);
            assert_eq!(s.game.cart().at, town::house_stop(r));
            assert_eq!(s.saved.last().and_then(|s| s.house), None);
        }
    }

    #[test]
    fn house_opens_at_once_when_the_cart_already_stands_there() {
        let mut s = Shell::on_square();
        s.house(Resident::Belka);
        s.arrive();
        s.tap(town::DOOR);
        s.house(Resident::Belka);
        assert_eq!(s.game.scene(), Scene::House(Resident::Belka));
    }

    #[test]
    fn sloth_only_mumbles_by_day() {
        let mut s = Shell::on_square();
        for _ in 0..3 {
            s.house(Resident::Lenivets);
        }
        assert_eq!(
            s.lines(),
            ["lenivets-dnyom-1", "lenivets-dnyom-2", "lenivets-vorchit-1"]
        );
        // Без записи голоса вместо слов зевок.
        for c in &s.log {
            if let Command::Say { instead, .. } = c {
                assert_eq!(*instead, Some(content::YAWN));
            }
        }
        assert!(s.moving.is_none());
    }

    #[test]
    fn first_launch_introduces_the_pigeon_and_the_next_ones_only_call_to_play() {
        let mut s = Shell::with_voice(None);
        assert_eq!(s.lines(), ["golub-znakomstvo"]);
        s.hush();
        assert_eq!(s.lines()[1..], ["golub-zastavka-2"]);
        s.hush();
        s.tap(town::PLAY);
        assert_eq!(s.lines().len(), 2, "в первый раз «ещё раз» не говорят");

        let kept = *s.saved.last().expect("есть снимок");
        let mut again = Shell::with_voice(Some(kept));
        assert_eq!(again.lines(), ["golub-zastavka-1"]);
        again.tap(town::PLAY);
        assert_eq!(again.lines()[1..], ["golub-snova"]);
        again.hush();
        again.house(Resident::Enot);
        again.hush();
        again.arrive();
        again.hush();
        again.tap(town::DOOR);
        again.tap(town::DOOR);
        assert_eq!(again.game.scene(), Scene::Square);
        let snova = again
            .lines()
            .iter()
            .filter(|l| **l == "golub-snova")
            .count();
        assert_eq!(snova, 1, "здоровается один раз");
    }

    #[test]
    fn title_calls_again_in_silence_and_more_and_more_rarely() {
        let mut s = Shell::new(Some(Snapshot {
            house: None,
            cart_x: 580.0,
            cart_y: 600.0,
            cart_left: false,
        }));
        assert_eq!(s.lines(), ["golub-zastavka-1"]);
        s.steps(TITLE_HINT - 1);
        assert_eq!(s.lines().len(), 1);
        s.steps(1);
        assert_eq!(s.lines()[1..], ["golub-zastavka-2"]);
        s.steps(2 * TITLE_HINT - 1);
        assert_eq!(s.lines().len(), 2);
        s.steps(1);
        assert_eq!(s.lines().len(), 3);
        s.send(Input::Pause);
        s.steps(100 * TITLE_HINT);
        assert_eq!(s.lines().len(), 3, "на паузе время стоит");
    }

    #[test]
    fn trip_to_a_house_is_told_from_the_start_to_the_goodbye() {
        for r in Resident::ALL.into_iter().filter(|r| r.at_home_by_day()) {
            let mut s = Shell::talking_square();
            s.house(r);
            assert_eq!(s.lines(), ["golub-poehali-1"]);
            s.arrive();
            assert_eq!(s.lines()[1..], ["golub-priehali-1"]);
            assert_eq!(s.game.scene(), Scene::Square, "голубь договорит");
            s.hush();
            assert_eq!(s.game.scene(), Scene::House(r));
            assert_eq!(s.lines()[2..], [format!("{}-gosti", r.code())]);
            s.tap(town::DOOR);
            assert_eq!(s.lines()[3..], [format!("{}-poka", r.code())]);
            assert_eq!(s.game.scene(), Scene::House(r), "хозяин договорит");
            s.hush();
            assert_eq!(s.game.scene(), Scene::Square);
        }
    }

    #[test]
    fn second_tap_does_not_wait_for_the_end_of_the_phrase() {
        let mut s = Shell::talking_square();
        s.house(Resident::Kot);
        s.arrive();
        s.house(Resident::Kot);
        assert_eq!(s.game.scene(), Scene::House(Resident::Kot));
        s.tap(town::DOOR);
        s.tap(town::DOOR);
        assert_eq!(s.game.scene(), Scene::Square);
        assert!(s.game.speech.quiet(), "в новой сцене прежних слов нет");
    }

    #[test]
    fn new_goal_while_the_pigeon_speaks_at_the_door_drives_on() {
        let mut s = Shell::talking_square();
        s.house(Resident::Kot);
        s.arrive();
        s.send(Input::GoTo(Point::new(1385.0, 500.0)));
        s.hush();
        assert_eq!(s.game.scene(), Scene::Square);
        s.arrive();
        assert_eq!(s.game.scene(), Scene::Square);
        assert_eq!(s.game.cart().at, Point::new(1385.0, 500.0));
    }

    #[test]
    fn pause_at_the_door_opens_the_house_at_the_return() {
        for enter in [true, false] {
            let mut s = Shell::talking_square();
            s.house(Resident::Kot);
            s.arrive();
            if !enter {
                s.hush();
                s.tap(town::DOOR);
            }
            let before = s.game.scene();
            s.send(Input::Pause);
            assert!(s.speaking.is_none(), "на паузе тихо");
            assert_eq!(s.game.scene(), before);
            s.send(Input::Resume);
            let after = match enter {
                true => Scene::House(Resident::Kot),
                false => Scene::Square,
            };
            assert_eq!(s.game.scene(), after);
        }
    }

    #[test]
    fn set_off_phrase_is_not_repeated_at_every_tap() {
        let mut s = Shell::on_square();
        let there = Point::new(1385.0, 500.0);
        let back = Point::new(740.0, 378.0);
        for goal in [there, back, there, back] {
            s.send(Input::GoTo(goal));
            s.arrive();
        }
        assert_eq!(s.lines(), ["golub-poehali-1"]);
        s.steps(SET_OFF_APART as u32);
        s.send(Input::GoTo(there));
        assert_eq!(s.lines(), ["golub-poehali-1", "golub-poehali-2"]);
    }

    /// Нажимает на героя и возвращает, что он за это сказал.
    fn poked(s: &mut Shell, who: Speaker) -> Vec<&'static str> {
        let before = s.lines().len();
        match who {
            Speaker::Pigeon => s.tap(town::POST),
            Speaker::Resident(Resident::Lenivets) => s.house(Resident::Lenivets),
            Speaker::Resident(_) => s.tap(town::HOST),
        }
        s.lines().split_off(before)
    }

    #[test]
    fn every_hero_grumbles_after_three_taps_in_turn() {
        let heroes = Resident::ALL.map(Speaker::Resident);
        for who in heroes.into_iter().chain([Speaker::Pigeon]) {
            let mut s = Shell::on_square();
            if let Speaker::Resident(r) = who {
                if r.at_home_by_day() {
                    s.house(r);
                    s.arrive();
                }
            }
            for turn in [1, 2, 3, 1] {
                for tap in 1..POKES {
                    let said = poked(&mut s, who);
                    let quiet = said.iter().all(|l| l.contains("-dnyom-"));
                    assert!(quiet, "{who:?}, нажатие {tap}: {said:?}");
                }
                let grumble = format!("{}-vorchit-{turn}", who.code());
                assert_eq!(poked(&mut s, who), [grumble]);
            }
        }
    }

    /// Фразы, которым место в игре ещё не найдено. В полной версии список пуст.
    const NO_PLACE_YET: &[&str] = &[
        "golub-utro",
        "golub-pisma",
        "golub-eshchyo",
        "golub-zhdyom-pismo",
        "golub-komu-enot",
        "golub-komu-belka",
        "golub-komu-yozh",
        "golub-komu-kot",
        "golub-komu-drakonchik",
        "golub-zhdyom-doroga",
        "golub-marka",
        "golub-podarok",
        "golub-albom",
        "golub-gulyaem",
        "golub-pochta",
        "golub-zhdyom-gulyaem",
        "golub-knopka",
        "golub-idi-v-ugut",
        "golub-zanyat-on",
        "golub-zanyat-ona",
        "golub-kuznechik",
        "golub-orehi",
        "golub-shesterenka",
        "golub-pirog",
        "golub-okoshko",
        "golub-vecher",
        "golub-poka",
        "enot-pismo",
        "enot-ne-mne",
        "enot-prosba",
        "enot-raund",
        "enot-mimo",
        "enot-uspeh",
        "enot-spasibo",
        "enot-poigraem",
        "enot-sad-start",
        "enot-sad-tsvetyot",
        "enot-sad-vesyolyy",
        "enot-sad-podskazka",
        "enot-sad-pomoshch",
        "enot-sad-konets",
        "enot-shalost",
        "enot-ne-hochetsya",
        "enot-ne-budu",
        "enot-oy",
        "belka-pismo",
        "belka-ne-mne",
        "belka-prosba",
        "belka-raund",
        "belka-mimo",
        "belka-uspeh",
        "belka-spasibo",
        "belka-poigraem",
        "belka-oreh-start",
        "belka-schet",
        "belka-oreh-podskazka",
        "belka-oreh-pomoshch",
        "belka-oreh-konets",
        "belka-shalost",
        "belka-ne-hochetsya",
        "belka-ne-budu",
        "belka-oy",
        "yozh-pismo",
        "yozh-ne-mne",
        "yozh-prosba-fontan",
        "yozh-prosba-karusel",
        "yozh-prosba-chasy",
        "yozh-raund",
        "yozh-mimo-bolshaya",
        "yozh-mimo-malenkaya",
        "yozh-uspeh",
        "yozh-gotovo-fontan",
        "yozh-gotovo-karusel",
        "yozh-gotovo-chasy",
        "yozh-spasibo",
        "yozh-poigraem",
        "yozh-karusel-start",
        "yozh-karusel-bystree",
        "yozh-karusel-pomoshch",
        "yozh-karusel-konets",
        "yozh-shalost",
        "yozh-ne-hochetsya",
        "yozh-ne-budu",
        "yozh-oy",
        "kot-pismo",
        "kot-ne-mne",
        "kot-prosba",
        "kot-raund",
        "kot-mimo",
        "kot-uspeh",
        "kot-spasibo",
        "kot-poigraem",
        "kot-pirozhki-start",
        "kot-schet",
        "kot-pirozhki-rano",
        "kot-pirozhki-podskazka",
        "kot-pirozhki-pomoshch",
        "kot-pirozhki-konets",
        "kot-shalost",
        "kot-ne-hochetsya",
        "kot-ne-budu",
        "kot-oy",
        "drakonchik-pismo",
        "drakonchik-ne-mne",
        "drakonchik-prosba",
        "drakonchik-spasibo",
        "drakonchik-poigraem",
        "drakonchik-shar-start",
        "drakonchik-schet",
        "drakonchik-shar-podskazka",
        "drakonchik-shar-pomoshch",
        "drakonchik-shar-konets",
        "drakonchik-shalost",
        "drakonchik-ne-hochetsya",
        "drakonchik-ne-budu",
        "drakonchik-oy",
        "lenivets-vstrecha",
        "lenivets-okoshki",
        "lenivets-pogaslo",
        "lenivets-konets",
        "lenivets-poigraem",
        "lenivets-podushki-start",
        "lenivets-schet",
        "lenivets-podushki-podskazka",
        "lenivets-podushki-pomoshch",
        "lenivets-podushki-konets",
        "lenivets-shalost",
        "lenivets-ne-hochetsya",
        "lenivets-ne-budu",
        "lenivets-oy",
    ];

    /// Все реплики, которые прозвучали в пробежке по всем местам игры.
    fn everything_said() -> std::collections::BTreeSet<&'static str> {
        let mut said = std::collections::BTreeSet::new();
        let mut first = Shell::new(None);
        first.steps(4 * TITLE_HINT);
        first.tap(town::PLAY);
        said.extend(first.lines());
        let mut s = Shell::new(first.saved.last().copied());
        s.steps(4 * TITLE_HINT);
        s.tap(town::PLAY);
        for round in 0..3 {
            for r in Resident::ALL.into_iter().filter(|r| r.at_home_by_day()) {
                s.steps(SET_OFF_APART as u32);
                s.house(r);
                s.arrive();
                for _ in 0..3 * (round + 1) {
                    s.tap(town::HOST);
                }
                s.tap(town::DOOR);
            }
            for _ in 0..POKES {
                s.house(Resident::Lenivets);
            }
            for _ in 0..POKES {
                s.tap(town::POST);
            }
        }
        said.extend(s.lines());
        said
    }

    #[test]
    fn every_line_has_its_place_in_the_game() {
        let said = everything_said();
        let waits = |code: &str| {
            let phrase = code.trim_end_matches(|c: char| c.is_ascii_digit());
            NO_PLACE_YET.contains(&phrase.trim_end_matches('-'))
        };
        for l in lines::all() {
            let sounds = said.contains(l.code.as_str());
            assert!(sounds || waits(&l.code), "реплике {} нет места", l.code);
            assert!(!(sounds && waits(&l.code)), "{} уже звучит", l.code);
        }
    }

    #[test]
    fn grumble_is_not_cut_by_more_taps_and_needs_taps_in_a_row() {
        let mut s = Shell::talking_square();
        for _ in 0..10 {
            s.tap(town::POST);
        }
        assert_eq!(s.lines(), ["golub-vorchit-1"], "договаривает");
        s.hush();
        // Между нажатиями на голубя нажат колокол: уже не подряд.
        for id in [town::POST, town::POST, town::BELL, town::POST] {
            s.tap(id);
        }
        assert_eq!(s.lines().len(), 1);
        // Долгий перерыв тоже не подряд.
        s.tap(town::POST);
        s.steps(POKES_APART as u32 + 1);
        s.tap(town::POST);
        assert_eq!(s.lines().len(), 1);
    }

    #[test]
    fn tap_on_the_cart_is_a_tap_on_the_pigeon() {
        let mut s = Shell::on_square();
        let at = s.game.cart().at;
        for _ in 0..3 {
            s.send(Input::GoTo(Point::new(at.x + 20.0, at.y - 120.0)));
        }
        assert!(s.moving.is_none(), "тележка стоит");
        assert_eq!(s.lines(), ["golub-vorchit-1"]);
        assert_eq!(s.sounds(), [content::PIGEON_NOTE; 2]);
    }

    #[test]
    fn speech_starts_only_when_the_scene_is_seen() {
        let mut game = Game::new(None);
        let Some(Command::OpenScene { op, .. }) = game.begin().last().cloned() else {
            panic!("нет перехода")
        };
        let says = |c: &[Command]| c.iter().any(|c| matches!(c, Command::Say { .. }));
        assert!(!says(&game.handle(Input::Finished(op, OpResult::Done))));
        assert!(!says(&game.handle(Input::Step)));
        assert!(says(&game.handle(Input::Shown)));
        assert!(!says(&game.handle(Input::Shown)), "повтор ничего не меняет");
    }

    #[test]
    fn toys_answer_in_turn_and_do_not_stop_the_cart() {
        let mut s = Shell::on_square();
        s.send(Input::GoTo(Point::new(1385.0, 500.0)));
        for _ in 0..9 {
            s.tap(town::BELL);
        }
        let bells: Vec<_> = s.sounds().split_off(1);
        assert_eq!(bells[..8], content::BELL);
        assert_eq!(bells[8], content::BELL[0]);
        s.tap(town::FOUNTAIN);
        s.tap(town::TREE);
        s.tap(town::POST);
        for a in [Actor::Bell, Actor::Fountain, Actor::Bird, Actor::Pigeon] {
            assert!(s.log.contains(&Command::React(a)), "{a:?}");
        }
        s.arrive();
        assert_eq!(s.game.cart().at, Point::new(1385.0, 500.0));
    }

    #[test]
    fn new_goal_on_the_way_starts_from_where_the_cart_is() {
        let mut s = Shell::on_square();
        s.house(Resident::Yozh);
        let old = s.moving.expect("едет");
        s.send(Input::CartAt(Point::new(740.0, 378.0)));
        s.house(Resident::Enot);
        let Some(Command::Move { path, op }) = s.log.last().cloned() else {
            panic!("нет движения")
        };
        assert_ne!(op, old);
        assert!(s.log.contains(&Command::Cancel(old)));
        assert!(
            path.iter().all(|p| p.x < 760.0),
            "едет назад, а не вокруг: {path:?}"
        );
        // Поздний итог прежнего движения ничего не открывает.
        s.send(Input::Finished(old, OpResult::Done));
        assert_eq!(s.game.scene(), Scene::Square);
        s.arrive();
        assert_eq!(s.game.scene(), Scene::House(Resident::Enot));
    }

    #[test]
    fn pause_puts_the_cart_at_its_goal_and_return_opens_the_house() {
        let mut s = Shell::on_square();
        s.house(Resident::Kot);
        s.send(Input::Pause);
        assert!(s.game.targets().is_empty());
        assert_eq!(s.game.cart().at, town::house_stop(Resident::Kot));
        assert_eq!(
            s.saved.last().map(|s| s.cart_x),
            Some(town::house_stop(Resident::Kot).x)
        );
        // Повтор паузы и лишний возврат безвредны.
        s.send(Input::Pause);
        s.send(Input::Resume);
        assert_eq!(s.game.scene(), Scene::House(Resident::Kot));
        s.send(Input::Resume);
        assert_eq!(s.game.scene(), Scene::House(Resident::Kot));
    }

    #[test]
    fn nothing_is_accepted_while_a_scene_opens_and_while_paused() {
        let mut s = Shell::on_square();
        s.manual = true;
        s.house(Resident::Enot);
        let op = s.last_move();
        s.send(Input::Finished(op, OpResult::Done));
        let Some(Command::OpenScene { op, .. }) = s.log.last().cloned() else {
            panic!("нет перехода")
        };
        s.log.clear();
        assert!(s.game.targets().is_empty());
        s.tap(town::BELL);
        s.send(Input::GoTo(Point::new(500.0, 500.0)));
        assert!(s.log.is_empty());
        // Пауза во время перехода его не ломает.
        s.send(Input::Pause);
        s.send(Input::Finished(op, OpResult::Done));
        assert_eq!(s.game.scene(), Scene::House(Resident::Enot));
        assert!(s.game.targets().is_empty());
        s.send(Input::Resume);
        assert_eq!(s.game.targets().len(), 2);
        // Повторный итог отбрасывается.
        s.log.clear();
        s.send(Input::Finished(op, OpResult::Failed));
        assert!(s.log.is_empty());
        assert_eq!(s.game.scene(), Scene::House(Resident::Enot));
    }

    #[test]
    fn house_that_did_not_open_returns_to_the_square_and_can_be_tried_again() {
        let mut s = Shell::on_square();
        s.fail_scene = Some(Scene::House(Resident::Yozh));
        s.house(Resident::Yozh);
        s.arrive();
        assert_eq!(s.game.scene(), Scene::Square);
        assert_eq!(s.game.failed_scene(), Some(Scene::House(Resident::Yozh)));
        assert!(!s.game.targets().is_empty());
        s.fail_scene = None;
        s.house(Resident::Yozh);
        assert_eq!(s.game.scene(), Scene::House(Resident::Yozh));
        assert_eq!(s.game.failed_scene(), None);
    }

    #[test]
    fn square_that_did_not_open_returns_to_the_title() {
        let mut s = Shell::new(None);
        s.fail_scene = Some(Scene::Square);
        s.tap(town::PLAY);
        assert_eq!(s.game.scene(), Scene::Title);
        s.fail_scene = None;
        s.tap(town::PLAY);
        assert_eq!(s.game.scene(), Scene::Square);
    }

    #[test]
    fn title_that_did_not_open_does_not_loop() {
        let mut s = Shell::new(None);
        s.fail_scene = Some(Scene::Title);
        s.log.clear();
        let c = s.game.begin();
        s.run(c);
        let opened = |c: &&Command| matches!(c, Command::OpenScene { .. });
        assert_eq!(s.log.iter().filter(opened).count(), 1);
        assert_eq!(s.game.failed_scene(), Some(Scene::Title));
    }

    #[test]
    fn failed_save_is_repeated_at_the_next_event_and_never_stops_the_game() {
        let mut s = Shell::on_square();
        s.saved.clear();
        s.fail_save = true;
        s.house(Resident::Enot);
        s.arrive();
        assert_eq!(s.game.scene(), Scene::House(Resident::Enot));
        assert!(s.saved.is_empty());
        s.fail_save = false;
        s.send(Input::Pause);
        assert_eq!(s.saved.last().and_then(|s| s.house), Some(Resident::Enot));
    }

    #[test]
    fn save_that_failed_on_pause_is_repeated_when_the_paused_game_closes() {
        let mut s = Shell::on_square();
        s.house(Resident::Enot);
        s.arrive();
        s.saved.clear();
        s.tap(town::DOOR);
        s.saved.clear();
        s.send(Input::GoTo(Point::new(500.0, 500.0)));
        s.fail_save = true;
        s.send(Input::Pause);
        assert!(s.saved.is_empty());
        s.fail_save = false;
        s.send(Input::Pause);
        assert_eq!(s.saved.len(), 1);
        s.send(Input::Pause);
        assert_eq!(s.saved.len(), 1, "то же самое второй раз не пишется");
    }

    /// Запись сообщила о неудаче, но файл уже заменён: в нём «в доме». Возврат на
    /// площадь обязан записаться, хотя площадь и была последней удачной записью.
    #[test]
    fn return_to_the_square_is_written_after_a_doubtful_save() {
        let mut s = Shell::on_square();
        s.house(Resident::Enot);
        s.arrive();
        s.tap(town::DOOR);
        let square = *s.saved.last().unwrap();
        s.saved.clear();
        s.fail_save = true;
        s.house(Resident::Enot);
        assert_eq!(s.game.scene(), Scene::House(Resident::Enot));
        s.fail_save = false;
        s.tap(town::DOOR);
        assert_eq!(s.saved, [square]);
    }

    #[test]
    fn one_save_at_a_time_and_the_last_state_is_written() {
        let mut s = Shell::on_square();
        s.manual = true;
        let save_op = |log: &[Command]| {
            log.iter().rev().find_map(|c| match c {
                Command::Save { op, .. } => Some(*op),
                _ => None,
            })
        };
        s.send(Input::GoTo(Point::new(740.0, 378.0)));
        s.send(Input::Finished(s.last_move(), OpResult::Done));
        let first = save_op(&s.log).unwrap();
        s.send(Input::GoTo(Point::new(1385.0, 500.0)));
        s.send(Input::Finished(s.last_move(), OpResult::Done));
        assert_eq!(save_op(&s.log), Some(first), "вторая запись ждёт первую");
        s.send(Input::Finished(first, OpResult::Done));
        let Some(Command::Save { snapshot, .. }) = s.log.last() else {
            panic!("нет второй записи")
        };
        assert_eq!(snapshot.cart_x, 1385.0);
    }

    #[test]
    fn restart_continues_in_the_same_place() {
        let mut s = Shell::on_square();
        s.house(Resident::Drakonchik);
        s.arrive();
        let kept = *s.saved.last().expect("есть снимок");
        let mut again = Shell::new(Some(kept));
        assert_eq!(again.game.scene(), Scene::Title);
        again.tap(town::PLAY);
        assert_eq!(again.game.scene(), Scene::House(Resident::Drakonchik));
        assert!(again.saved.is_empty(), "то же состояние не пишется заново");
        again.tap(town::DOOR);
        assert_eq!(again.game.cart().at, town::house_stop(Resident::Drakonchik));
    }

    #[test]
    fn strange_snapshot_is_brought_to_a_legal_state() {
        let s = Snapshot {
            house: Some(Resident::Lenivets),
            cart_x: f32::MAX,
            cart_y: -5.0,
            cart_left: true,
        };
        let mut s = Shell::new(Some(s));
        s.tap(town::PLAY);
        assert_eq!(s.game.scene(), Scene::Square);
        let at = s.game.cart().at;
        assert_eq!(town::standable(at), at);
    }

    #[test]
    fn cart_keeps_its_direction_on_a_vertical_road() {
        let a = Point::new(500.0, 400.0);
        assert!(facing(a, Point::new(500.4, 700.0), true));
        assert!(!facing(a, Point::new(500.4, 700.0), false));
        assert!(facing(a, Point::new(300.0, 400.0), false));
    }

    #[test]
    fn long_random_play_keeps_the_state_legal() {
        use contract::{rng::Xorshift32, Rng};
        let mut rng = Xorshift32::new(20261226);
        let mut s = Shell::on_square();
        for i in 0..20_000 {
            match rng.below(12) {
                0 => s.send(Input::Pause),
                1..=3 => s.send(Input::Resume),
                4 | 5 => {
                    if s.moving.is_some() {
                        s.arrive();
                    }
                }
                6 | 7 => s.send(Input::GoTo(Point::new(
                    rng.below(1920) as f32,
                    rng.below(1080) as f32,
                ))),
                8 => s.send(Input::CartAt(town::standable(Point::new(
                    rng.below(1920) as f32,
                    rng.below(1080) as f32,
                )))),
                _ => {
                    let t = s.game.targets();
                    if !t.is_empty() {
                        s.tap(t[rng.below(t.len() as u32) as usize].id);
                    }
                }
            }
            s.log.clear();
            let at = s.game.cart().at;
            assert_eq!(town::standable(at), at, "шаг {i}");
            // Снимок всегда читается обратно в то же состояние.
            let kept = s.game.snapshot();
            assert_eq!(Game::new(Some(kept)).snapshot(), kept, "шаг {i}");
        }
    }
}
