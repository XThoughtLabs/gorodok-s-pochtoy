//! Состояние игры: какая сцена открыта, где тележка, что сохранить.
//!
//! Правила обмена с оболочкой (раздел 6 архитектуры):
//! - движение, открытие сцены и запись снимка это операции с номером и поколением
//!   сцены; ядро ждёт ровно один итог, чужой и повторный итог отбрасывает;
//! - на паузе идущее движение считается законченным: тележка стоит у цели;
//! - пока сцена открывается, целей нет и действия не принимаются.

use crate::content::{self, Resident};
use crate::save::Snapshot;
use crate::town::{self, Point};
use contract::{Action, Target};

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
    /// Остановить движение: тележка уже там, где говорит [`Game::cart`].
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
    /// Дом, у которого тележка встала из-за паузы: откроется при возврате.
    waiting_house: Option<Resident>,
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
    /// Сцена, которую не удалось открыть: для строки в журнале и сообщения родителю.
    failed_scene: Option<Scene>,
    /// Счётчики нажатий: звуки идут по очереди.
    turns: Turns,
}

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
            waiting_house: None,
            cart,
            start_scene: house.map_or(Scene::Square, Scene::House),
            paused: false,
            saving: None,
            saved: snapshot,
            first_run: snapshot.is_none(),
            failed_scene: None,
            turns: Turns::default(),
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
                    self.drive(town::standable(p), None, &mut out);
                }
            }
            Input::CartAt(p) => {
                if self.moving.is_some() && p.x.is_finite() && p.y.is_finite() {
                    self.cart.at = p;
                }
            }
            Input::Finished(op, result) => self.finished(op, result, &mut out),
            Input::Pause => {
                if !self.paused {
                    self.paused = true;
                    if let Some(m) = self.moving.take() {
                        self.cart = m.goal;
                        self.waiting_house = m.house;
                        out.push(Command::Cancel(m.op));
                    }
                }
                // И при повторе: так закрытие свёрнутой игры повторяет сорвавшуюся запись.
                self.save(&mut out);
            }
            Input::Resume => {
                if self.paused {
                    self.paused = false;
                    if let Some(r) = self.waiting_house.take() {
                        self.open(Scene::House(r), &mut out);
                    }
                }
            }
        }
        out
    }

    fn accepts(&self, id: contract::TargetId) -> bool {
        self.targets().iter().any(|t| t.id == id)
    }

    fn act(&mut self, id: contract::TargetId, out: &mut Vec<Command>) {
        if !self.accepts(id) {
            return;
        }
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
                town::POST => answer(Actor::Pigeon, content::PIGEON_NOTE),
                town::FOUNTAIN => answer(
                    Actor::Fountain,
                    next(&content::FOUNTAIN, &mut self.turns.fountain),
                ),
                town::TREE => answer(Actor::Bird, next(&content::BIRD, &mut self.turns.bird)),
                town::BELL => answer(Actor::Bell, next(&content::BELL, &mut self.turns.bell)),
                _ => {
                    let Some(r) = town::house_of(id) else { return };
                    if r.at_home_by_day() {
                        answer(Actor::Resident(r), r.note());
                        self.drive(town::house_stop(r), Some(r), out);
                    } else {
                        // Днём ленивец только зевает, тележка к нему не едет.
                        answer(Actor::Resident(r), content::YAWN);
                    }
                }
            },
            Scene::House(r) => match id {
                town::DOOR => {
                    out.push(Command::Sound(content::DOOR));
                    self.open(Scene::Square, out);
                }
                _ => answer(Actor::Resident(r), r.note()),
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
    }

    fn arrived(&mut self, house: Option<Resident>, out: &mut Vec<Command>) {
        match house {
            Some(r) => self.open(Scene::House(r), out),
            None => self.save(out),
        }
    }

    /// Начинает переход. Операции прежней сцены с этого мига не в счёт.
    fn open(&mut self, scene: Scene, out: &mut Vec<Command>) {
        if let Some(m) = self.moving.take() {
            self.cart = m.goal;
            out.push(Command::Cancel(m.op));
        }
        self.waiting_house = None;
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
        if op.generation != self.generation {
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
                if self.manual {
                    continue;
                }
                match c {
                    Command::Move { op, .. } => self.moving = Some(op),
                    Command::Cancel(_) => self.moving = None,
                    Command::OpenScene { op, scene } => {
                        let r = if self.fail_scene == Some(scene) {
                            OpResult::Failed
                        } else {
                            OpResult::Done
                        };
                        self.send(Input::Finished(op, r));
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

        fn arrive(&mut self) {
            let op = self.moving.take().expect("тележка не едет");
            self.send(Input::Finished(op, OpResult::Done));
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
        assert!(matches!(s.log.last(), Some(Command::Move { .. })));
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
    fn sloth_only_yawns_by_day() {
        let mut s = Shell::on_square();
        s.house(Resident::Lenivets);
        assert_eq!(s.sounds(), [content::YAWN]);
        assert!(s.moving.is_none());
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
        let Some(Command::Move { op, .. }) = s.log.last().cloned() else {
            panic!("нет движения")
        };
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
        let move_op = |log: &[Command]| {
            log.iter().rev().find_map(|c| match c {
                Command::Move { op, .. } => Some(*op),
                _ => None,
            })
        };
        s.send(Input::GoTo(Point::new(585.0, 500.0)));
        s.send(Input::Finished(move_op(&s.log).unwrap(), OpResult::Done));
        let first = save_op(&s.log).unwrap();
        s.send(Input::GoTo(Point::new(1385.0, 500.0)));
        s.send(Input::Finished(move_op(&s.log).unwrap(), OpResult::Done));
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
