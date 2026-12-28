//! Проверки ядра: пробежки по игре с оболочкой, которая отвечает сразу.

use super::*;
use crate::arcade::{self, Rules};
use crate::day::{self, Channel, Day, Keep, LOUDEST};
use crate::prank::{self, State};
use crate::tasks;
use contract::{rng::Xorshift32, Rng};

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
    /// Реплики длятся столько, сколько их записи; здесь остаток в шагах.
    recorded: bool,
    left: u32,
}

/// Сколько шагов длится запись: последнее число отсчётов в файле ogg.
fn length(code: &str) -> u32 {
    let path = format!(
        "{}/../../assets/rech/{code}.ogg",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let page = bytes.windows(4).rposition(|w| w == b"OggS").unwrap();
    let samples = u64::from_le_bytes(bytes[page + 6..page + 14].try_into().unwrap());
    (samples * STEPS_PER_SECOND as u64 / 44_100) as u32 + 10
}

/// Снимок дня, в котором письма кончились: на площади ничего не ждёт.
fn free_play() -> Snapshot {
    Snapshot {
        cart_x: town::START.x,
        cart_y: town::START.y,
        cart_left: false,
        life: Life {
            day: Day {
                phase: Phase::Free,
                ..Day::default()
            },
            keep: Keep {
                first_day_over: true,
                ..Keep::default()
            },
            ..Life::default()
        }
        .tidy(1),
    }
}

/// В чьём доме идёт задание по этому снимку.
fn at_home(s: &Snapshot) -> Option<Resident> {
    s.life.day.task.map(|t| t.who)
}

impl Shell {
    fn new(snapshot: Option<Snapshot>) -> Shell {
        let mut s = Shell {
            game: Game::new(snapshot, 1),
            log: Vec::new(),
            moving: None,
            saved: Vec::new(),
            fail_scene: None,
            fail_save: false,
            manual: false,
            talking: false,
            speaking: None,
            recorded: false,
            left: 0,
        };
        let first = s.game.begin();
        s.run(first);
        s
    }

    /// Площадь, где письма уже развезены.
    fn on_square() -> Shell {
        let mut s = Shell::new(Some(free_play()));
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
                Command::Say { op, lines, .. } => {
                    if self.talking {
                        if self.recorded {
                            self.left = lines.iter().map(|l| length(&l.code)).sum();
                        }
                        self.speaking = Some(op);
                    } else {
                        self.send(Input::Finished(op, OpResult::Silent));
                    }
                }
                Command::Save { op, snapshot, .. } => {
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

    fn visit(&mut self, r: Resident) {
        self.house(r);
        if self.moving.is_some() {
            self.arrive();
        }
        assert_eq!(self.game.scene(), Scene::House(r));
    }

    fn task(&self) -> &Task {
        self.game.task().expect("нет задания")
    }

    /// Проходит задание открытого дома. С `misses` ребёнок в каждом раунде сначала
    /// столько раз нажимает не туда.
    fn solve(&mut self, misses: u32) {
        if self.game.task().is_none() {
            // У Дракончика задание это полёт: туда и обратно.
            self.tap(town::TICKET);
            assert!(self.game.arcade().expect("нет аркады").task);
            self.play_arcade(misses);
            return;
        }
        let mut left = misses;
        let mut round = 0;
        for _ in 0..4000 {
            let task = self.task();
            if task.status() != contract::Status::Running {
                assert!(self.game.done().is_some());
                return;
            }
            if task.round() != round {
                round = task.round();
                left = misses;
            }
            let Some(right) = task.hint() else {
                self.steps(1);
                continue;
            };
            let place = |id: TargetId| id.0 >= 200;
            let hiding = matches!(task, Task::Hide(_));
            let wrong = task
                .targets()
                .iter()
                .map(|t| t.id)
                .rfind(|&id| id != right && (hiding || place(id)));
            let try_wrong = left > 0 && (hiding || place(right));
            match wrong.filter(|_| try_wrong) {
                Some(id) => {
                    left -= 1;
                    self.tap(id);
                }
                None => self.tap(right),
            }
        }
        panic!("задание не кончается");
    }

    /// Проходит открытую аркаду и уходит с похвалы. `style`: 0 ребёнок нажимает, что
    /// просят; 1 не нажимает ничего; дальше нажимает что попало и всё чаще ошибается.
    fn play_arcade(&mut self, style: u32) {
        self.finish_arcade(style);
        self.steps(arcade::PRAISE_AT_LEAST);
        self.tap(arcade::LEAVE);
        assert!(!matches!(self.game.scene(), Scene::Arcade(_)));
    }

    /// Ведёт палец по дороге, которую показывает рука.
    fn drag(&mut self, way: &[(i32, i32)]) {
        let mut at = way[0];
        for &(x, y) in way {
            while at != (x, y) {
                at.0 += (x - at.0).clamp(-20, 20);
                at.1 += (y - at.1).clamp(-20, 20);
                self.send(Input::Finger(Some(at)));
                self.steps(1);
            }
        }
        self.send(Input::Finger(None));
    }

    fn finish_arcade(&mut self, style: u32) {
        let mut rng = Xorshift32::new(style + 5);
        // Новые игры ждут ребёнка сколько угодно, поэтому совсем не нажимать в них нельзя.
        let Scene::Arcade(play) = self.game.scene() else {
            panic!("аркада не открыта");
        };
        let style = if play.mini().is_some() && style == 1 {
            self.steps(3 * arcade::QUIET);
            0
        } else {
            style
        };
        for i in 0..60 * 60 * 10 {
            let a = self.game.arcade().expect("нет аркады");
            if a.praise().is_some() {
                break;
            }
            let wanted = a.wanted();
            let mut wrong = a.targets();
            wrong.retain(|t| t.id != arcade::BACK && Some(t.id) != wanted);
            if let (Some(arcades::mini::POLYANA), Rules::Mini(m)) = (wanted, a.rules()) {
                let way = m.ruka();
                self.drag(&way);
                continue;
            }
            // Когда новая игра показывает ответ рукой, ребёнок её слушает.
            let helped = matches!(a.rules(), Rules::Mini(m) if m.hod.pomoshch());
            if style != 1 && i % 25 == 0 {
                let miss = !helped && !wrong.is_empty() && rng.below(6) < style;
                let id = match miss {
                    true => Some(wrong[rng.below(wrong.len() as u32) as usize].id),
                    false => wanted,
                };
                if let Some(id) = id {
                    self.tap(id);
                }
            }
            self.steps(1);
        }
        let a = self.game.arcade().expect("нет аркады");
        assert!(a.praise().is_some(), "{play:?} не кончается");
    }

    /// Проживает один день: письма, гулянье, ворчание, долгая тишина в каждом месте.
    fn day(&mut self, n: usize) {
        let mut step = n;
        for _ in 0..20 {
            step += 1;
            self.steps(3 * HINT);
            self.see_the_prank(n);
            self.steps(2 * HINT);
            if step.is_multiple_of(4) {
                self.tap(town::ALBUM);
                self.steps(3 * HINT);
                self.tap(town::ALBUM_GIFTS);
                let back = self.game.hint().unwrap_or(town::ALBUM_BACK);
                self.tap(back);
            }
            match self.game.life().day.phase {
                Phase::Choosing => {
                    let letters = self.game.life().day.letters.clone();
                    self.tap(town::letter_target(letters[step % letters.len()]));
                }
                Phase::Road(to) => {
                    let other = Resident::ALL[step % 5];
                    if other != to {
                        self.house(other);
                        if self.moving.is_some() {
                            self.arrive();
                        }
                    }
                    self.steps(3 * HINT);
                    self.house_day(to, step);
                }
                Phase::Free => {
                    for _ in 0..n % (POKES as usize + 1) {
                        self.tap(town::POST);
                    }
                    self.house_day(Resident::ALL[step % 5], step);
                }
                Phase::Morning | Phase::Evening | Phase::Night => break,
            }
            for _ in 0..n % (POKES as usize + 1) {
                self.house(Resident::Lenivets);
            }
        }
        let at = self.game.cart().at;
        for _ in 0..POKES {
            self.send(Input::GoTo(Point::new(at.x + 20.0, at.y - 120.0)));
        }
        if self.game.life().day.phase == Phase::Evening {
            self.evening(n);
        }
    }

    /// Вечер у Ленивца: сначала игра, потом гаснут окошки и всходит луна.
    fn evening(&mut self, n: usize) {
        if self.moving.is_some() {
            self.arrive();
        }
        self.house(Resident::Kot);
        assert!(self.moving.is_none(), "вечером ждёт один Ленивец");
        self.visit(Resident::Lenivets);
        self.steps(3 * HINT);
        self.play_from_the_shelf(Resident::Lenivets, n);
        assert_eq!(self.game.scene(), Scene::Evening);
        for left in (0..6).rev() {
            self.steps(HINT);
            let shown = self.game.hint().expect("рука показывает на окошко");
            self.tap(shown);
            assert_eq!(self.game.lit().len(), left);
        }
        assert_eq!(self.game.life().day.phase, Phase::Night);
        assert_eq!(self.game.scene(), Scene::Title);
        self.steps(3 * TITLE_HINT);
        let before = self.log.len();
        self.tap(town::NIGHT);
        assert!(matches!(self.log[before..], [Command::Sound(_)]));
    }

    /// Досматривает проказу. Каждый третий раз ребёнок кнопку не нажимает.
    fn see_the_prank(&mut self, n: usize) {
        for _ in 0..200 {
            let Some(who) = self.game.prank().map(Prank::who) else {
                return;
            };
            self.house(who);
            assert!(self.moving.is_none(), "{who:?} шалит, а дом открывается");
            if !n.is_multiple_of(3) && self.game.corner_button() == Some(CornerButton::Calls) {
                self.tap(town::CORNER);
            }
            self.steps(STEPS_PER_SECOND);
        }
        panic!("проказа не кончается: {:?}", self.game.prank());
    }

    fn house_day(&mut self, r: Resident, step: usize) {
        self.visit(r);
        for _ in 0..(step % 2) * POKES as usize {
            self.tap(town::HOST);
        }
        if self.game.task().is_some() {
            self.steps(3 * HINT);
            if let Some(id) = self.task().hint() {
                self.tap(id);
                self.steps(3 * HINT);
            }
        }
        self.solve(step as u32 % 4);
        self.steps(3 * HINT);
        assert!(self.game.shelf(), "{r:?} не зовёт играть");
        self.play_from_the_shelf(r, step);
        assert_eq!(self.game.scene(), Scene::Square);
    }

    /// Нажимает на большую картинку полки, а если она закрыта, то потом на маленькую.
    /// Каждый пятый раз сразу уходит.
    fn play_from_the_shelf(&mut self, r: Resident, step: usize) {
        let (big, slot) = self.game.shelf_big(r);
        if slot == Slot::Locked {
            self.tap(town::TICKET);
            assert_eq!(
                self.game.scene(),
                Scene::House(r),
                "закрытая игра открылась"
            );
        }
        if !step.is_multiple_of(5) {
            // Последняя из маленьких закрыта, и тогда ребёнок уходит в дверь.
            let small = TargetId(town::SHELF + 1 + step as u32 % u32::from(big.number));
            self.tap(if slot == Slot::Locked {
                small
            } else {
                town::TICKET
            });
        }
        if matches!(self.game.scene(), Scene::Arcade(_)) {
            self.play_arcade(self.log.len() as u32 % 6);
        }
        if matches!(self.game.scene(), Scene::House(_)) {
            self.tap(town::DOOR);
        }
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
        let mut s = Shell::new(snapshot.clone());
        s.talking = true;
        s.game = Game::new(snapshot, 1);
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
            if self.recorded && self.speaking.is_some() {
                self.left = self.left.saturating_sub(1);
                if self.left == 0 {
                    self.hush();
                }
            }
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
    assert_eq!(at_home(&s.saved[0]), None);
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
        assert_eq!(
            s.saved.last().and_then(at_home),
            day::has_game(r).then_some(r)
        );
        let opened = content::DOOR_OPENED;
        assert_eq!(s.sounds(), [r.note(), content::CART_STOPPED[0], opened[0]]);
        s.tap(town::HOST);
        assert!(s.log.contains(&Command::React(Actor::Resident(r))));
        s.log.clear();
        s.tap(town::DOOR);
        assert_eq!(s.sounds(), [opened[1], content::DOOR_CLOSED[0]]);
        assert_eq!(s.game.scene(), Scene::Square);
        assert_eq!(s.game.cart().at, town::house_stop(r));
        assert_eq!(s.saved.last().and_then(at_home), None);
    }
}

/// Колёса слышно, пока тележка едет, шаги, пока житель идёт, а фон меняется с местом.
#[test]
fn wheels_steps_and_the_air_follow_what_is_on_the_screen() {
    let mut s = Shell::on_square();
    assert_eq!(s.game.air(), Some(content::AIR_SQUARE));
    assert!(s.game.loops().is_empty());
    s.house(Resident::Enot);
    assert_eq!(s.game.loops(), [content::WHEELS]);
    s.arrive();
    assert_eq!(s.game.air(), Some(content::AIR_GARDEN));
    assert!(s.game.loops().is_empty());

    let used = |evening| {
        let houses = Resident::ALL.map(Scene::House);
        let arcades = Resident::ALL.map(|r| Scene::Arcade(Play::first(r)));
        let rest = [Scene::Title, Scene::Square, Scene::Evening, Scene::Album];
        let all = houses.into_iter().chain(arcades).chain(rest);
        all.filter_map(move |s| s.air(evening)).collect::<Vec<_>>()
    };
    let used = [used(false), used(true)].concat();
    for air in content::AIRS {
        assert!(used.contains(&air), "{air} нигде не слышно");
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
    assert_eq!(
        s.lines()[2..],
        ["golub-utro-1"],
        "в первый раз «ещё раз» не говорят"
    );

    let kept = s.saved.last().expect("есть снимок").clone();
    let mut again = Shell::with_voice(Some(kept));
    assert_eq!(again.lines(), ["golub-zastavka-1"]);
    again.tap(town::PLAY);
    assert_eq!(again.lines()[1..], ["golub-snova"]);
    again.hush();
    assert_eq!(again.lines()[2..], ["golub-zhdyom-pismo"]);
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
    let mut s = Shell::new(Some(free_play()));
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
        let before = s.lines().len();
        s.tap(town::DOOR);
        assert_eq!(s.lines()[before..], [format!("{}-poka", r.code())]);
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
    assert_eq!(s.lines().last(), Some(&"golub-poehali-2"));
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
                let quiet = said
                    .iter()
                    .all(|l| l.contains("-dnyom-") || *l == "golub-pochta");
                assert!(quiet, "{who:?}, нажатие {tap}: {said:?}");
            }
            let grumble = format!("{}-vorchit-{turn}", who.code());
            assert_eq!(poked(&mut s, who), [grumble]);
        }
    }
}

/// Фразы, которым место в игре ещё не найдено. В полной версии список пуст.
const NO_PLACE_YET: &[&str] = &[];

/// Все реплики, которые прозвучали в пробежке по всем местам игры за много дней.
fn everything_said() -> std::collections::BTreeSet<&'static str> {
    let mut said = std::collections::BTreeSet::new();
    let mut s = Shell::new(None);
    s.steps(4 * TITLE_HINT);
    for day in 0..90 {
        s.send(Input::Today(day));
        s.tap(town::PLAY);
        if day % 4 == 1 {
            // Закрыли и открыли в тот же день.
            said.extend(s.lines());
            s = Shell::new(s.saved.last().cloned());
            s.send(Input::Today(day));
            s.tap(town::PLAY);
        }
        s.day(day as usize);
        said.extend(s.lines());
        // Каждый вечер игру закрывают, утром открывают снова.
        let mut kept = s.saved.last().cloned().expect("есть снимок");
        kept.life.settings.letters = 1 + (day as u8 / 3) % 3;
        s = Shell::new(Some(kept));
        s.steps(2 * TITLE_HINT);
    }
    // На площади долго тихо, а в домах ждут новые игры.
    let mut s = Shell::new(Some(free_play()));
    s.tap(town::PLAY);
    s.steps(3 * HINT);
    said.extend(s.lines());
    // В круге остался один Ленивец.
    let mut kept = free_play();
    circle_waits_for(&mut kept, &[Resident::Lenivets]);
    let mut s = Shell::new(Some(kept));
    s.tap(town::PLAY);
    s.visit(Resident::Kot);
    s.solve(0);
    s.tap(town::DOOR);
    said.extend(s.lines());
    // И все игры подряд, то ловко, то с ошибками, то с долгой тишиной.
    for p in Play::all() {
        for style in 0..5 {
            said.extend(alone(p, style).lines());
        }
    }
    said
}

/// Одна игра с полки от начала до конца. Взрослый открыл их все.
fn alone(p: Play, style: u32) -> Shell {
    let mut kept = free_play();
    kept.life.keep.circles.open_all = true;
    if p.who == Resident::Lenivets {
        kept.life.day = at_sunset().life.day;
    }
    let mut s = Shell::new(Some(kept));
    s.tap(town::PLAY);
    s.visit(p.who);
    if s.game.life().day.task.is_some() {
        s.solve(0);
    }
    s.log.clear();
    s.tap(TargetId(town::SHELF + u32::from(p.number)));
    assert_eq!(s.game.scene(), Scene::Arcade(p));
    s.play_arcade(style);
    s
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
    let grumbles = |s: &Shell| s.lines().iter().filter(|l| l.contains("vorchit")).count();
    assert_eq!(s.lines()[2..], ["golub-vorchit-1"], "договаривает");
    s.hush();
    // Между нажатиями на голубя нажат колокол: уже не подряд.
    for id in [town::POST, town::POST, town::BELL, town::POST] {
        s.tap(id);
    }
    assert_eq!(grumbles(&s), 1);
    // Долгий перерыв тоже не подряд.
    s.tap(town::POST);
    s.steps(POKES_APART as u32 + 1);
    s.tap(town::POST);
    assert_eq!(grumbles(&s), 1);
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
    assert_eq!(s.sounds(), content::PIGEON[..2]);
}

#[test]
fn speech_starts_only_when_the_scene_is_seen() {
    let mut game = Game::new(None, 1);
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
    assert_eq!(&bells[..8], content::BELL);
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
    assert!(s.game.targets().len() > 2);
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
    assert_eq!(s.saved.last().and_then(at_home), Some(Resident::Enot));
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
    let square = s.saved.last().unwrap().clone();
    s.saved.clear();
    s.fail_save = true;
    s.house(Resident::Enot);
    assert_eq!(s.game.scene(), Scene::House(Resident::Enot));
    s.fail_save = false;
    s.tap(town::DOOR);
    assert_eq!(s.saved.len(), 1);
    assert_eq!(at_home(&s.saved[0]), None);
    assert_eq!(s.saved[0].life.day, square.life.day);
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
    s.house(Resident::Kot);
    s.arrive();
    let kept = s.saved.last().expect("есть снимок").clone();
    let mut again = Shell::new(Some(kept));
    assert_eq!(again.game.scene(), Scene::Title);
    again.tap(town::PLAY);
    assert_eq!(again.game.scene(), Scene::House(Resident::Kot));
    assert!(again.saved.is_empty(), "то же состояние не пишется заново");
    again.tap(town::DOOR);
    assert_eq!(again.game.cart().at, town::house_stop(Resident::Kot));
}

#[test]
fn strange_snapshot_is_brought_to_a_legal_state() {
    let s = Snapshot {
        cart_x: f32::MAX,
        cart_y: -5.0,
        cart_left: true,
        life: Life {
            day: Day {
                task: Some(crate::day::Started {
                    who: Resident::Lenivets,
                    letter: true,
                    round: 9,
                    seed: 0,
                }),
                ..Day::default()
            },
            ..Life::default()
        },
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
        assert_eq!(Game::new(Some(kept.clone()), 1).snapshot(), kept, "шаг {i}");
    }
}

/// Кому днём бывают письма.
const BY_DAY: [Resident; 5] = [
    Resident::Enot,
    Resident::Belka,
    Resident::Yozh,
    Resident::Kot,
    Resident::Drakonchik,
];

/// Утро обычного дня: на площади три конверта, первый этому жителю.
fn letters_day(to: Resident) -> Shell {
    let mut kept = free_play();
    let others = BY_DAY.into_iter().filter(|r| *r != to).take(2);
    kept.life.day = Day {
        phase: Phase::Choosing,
        letters: [to].into_iter().chain(others).collect(),
        date: Some(100),
        ..Day::default()
    };
    let mut s = Shell::new(Some(kept));
    s.send(Input::Today(100));
    s.tap(town::PLAY);
    assert_eq!(s.game.life().day.phase, Phase::Choosing);
    s.log.clear();
    s
}

/// Выбирает первое письмо и доезжает до адресата.
fn bring_letter(s: &mut Shell) -> Resident {
    let to = s.game.life().day.letters[0];
    s.tap(town::letter_target(to));
    assert_eq!(s.game.life().day.phase, Phase::Road(to));
    s.visit(to);
    to
}

#[test]
fn letter_goes_from_the_square_to_the_stamp() {
    BY_DAY.into_iter().for_each(letter_goes_to);
}

fn letter_goes_to(to: Resident) {
    let mut s = letters_day(to);
    let who = to.code();
    s.tap(town::letter_target(to));
    assert_eq!(s.lines(), [format!("golub-komu-{who}")]);
    let targets = s.game.targets();
    let gone = |t: &Target| t.id == town::POST || town::letter_of(t.id).is_some();
    assert!(
        !targets.iter().any(gone),
        "почта и конверты молчат в дороге"
    );
    s.log.clear();
    s.visit(to);
    assert!(s.lines().contains(&format!("{who}-pismo").as_str()));
    s.log.clear();
    s.solve(0);
    let lines = s.lines();
    // Полёт Дракончика это и есть его первая игра, поэтому он сразу посылает к друзьям.
    let invites = match to {
        Resident::Drakonchik => format!("{who}-druzya"),
        _ => format!("{who}-poigraem"),
    };
    assert_eq!(lines[lines.len() - 2..], ["golub-marka-1", &invites]);
    assert!(s.log.contains(&Command::React(Actor::Ticket)));
    assert!(s.log.contains(&Command::React(Actor::Stamp(to))));
    assert!(s.log.contains(&Command::Music(Some(content::MUSIC_REWARD))));
    s.log.clear();
    s.tap(town::DOOR);
    assert_eq!(
        s.lines(),
        [
            format!("{who}-poka").as_str(),
            "golub-podarok-1",
            "golub-eshchyo-1"
        ]
    );
    assert!(s.log.contains(&Command::React(Actor::Gift(to))));
    assert_eq!(s.game.life().day.phase, Phase::Choosing);
    assert_eq!(s.game.life().day.letters.len(), 3);
}

#[test]
fn stranger_does_not_take_the_letter_and_the_road_goes_on() {
    for other in Resident::ALL.into_iter().filter(|r| r.at_home_by_day()) {
        let to = match other {
            Resident::Kot => Resident::Drakonchik,
            _ => Resident::Kot,
        };
        let mut s = letters_day(to);
        s.tap(town::letter_target(to));
        s.log.clear();
        s.house(other);
        s.arrive();
        assert_eq!(s.game.scene(), Scene::Square);
        let ne_mne = format!("{}-ne-mne", other.code());
        assert_eq!(s.lines().last(), Some(&ne_mne.as_str()));
        assert_eq!(s.game.life().day.phase, Phase::Road(to));
        s.visit(to);
        assert!(s.game.life().day.task.is_some_and(|t| t.letter));
    }
}

/// Игру закрывают после любой записи: марка всё равно одна, день идёт дальше.
#[test]
fn stamp_is_given_exactly_once_wherever_the_game_is_killed() {
    for to in [Resident::Kot, Resident::Drakonchik] {
        stamp_is_given_once(to);
    }
}

fn stamp_is_given_once(to: Resident) {
    let mut s = letters_day(to);
    s.saved.clear();
    bring_letter(&mut s);
    s.solve(1);
    s.tap(town::DOOR);
    let places = std::mem::take(&mut s.saved);
    let rounds = if to == Resident::Kot { 2 } else { 0 };
    assert_eq!(places.len(), 4 + rounds, "{to:?}");
    for (n, kept) in places.into_iter().enumerate() {
        let mut again = Shell::new(Some(kept));
        again.send(Input::Today(100));
        again.tap(town::PLAY);
        if again.game.life().day.phase == Phase::Choosing && again.game.life().day.games == 0 {
            again.tap(town::letter_target(to));
        }
        if again.game.life().day.games == 0 {
            if again.game.scene() == Scene::Square {
                again.visit(to);
            }
            again.solve(0);
            again.tap(town::DOOR);
        }
        let life = again.game.life();
        assert_eq!(life.keep.stamps.iter().sum::<u16>(), 1, "запись {n}");
        assert_eq!(life.keep.stamps[to.index()], 1);
        assert_eq!((life.day.games, life.day.reward), (1, None));
        assert_eq!(life.day.phase, Phase::Choosing);
    }
}

#[test]
fn reward_cut_short_is_shown_on_the_square_at_the_next_launch() {
    for to in [Resident::Kot, Resident::Drakonchik] {
        reward_is_shown_next_time(to);
    }
}

fn reward_is_shown_next_time(to: Resident) {
    let mut s = letters_day(to);
    bring_letter(&mut s);
    s.solve(0);
    let kept = s.saved.last().cloned().unwrap();
    assert!(kept.life.day.reward.is_some());
    let mut again = Shell::new(Some(kept));
    again.send(Input::Today(100));
    again.log.clear();
    again.tap(town::PLAY);
    assert_eq!(again.game.scene(), Scene::Square);
    assert_eq!(
        again.lines(),
        ["golub-marka-1", "golub-podarok-1", "golub-eshchyo-1"]
    );
    assert!(again.log.contains(&Command::React(Actor::Stamp(to))));
}

#[test]
fn interrupted_task_starts_again_from_the_same_round() {
    let mut s = letters_day(Resident::Kot);
    let to = bring_letter(&mut s);
    while s.task().round() < 1 {
        match s.task().hint() {
            Some(id) => s.tap(id),
            None => s.steps(1),
        }
    }
    let hint = s.task().hint();
    let mut again = Shell::new(s.saved.last().cloned());
    again.send(Input::Today(100));
    again.tap(town::PLAY);
    assert_eq!(again.game.scene(), Scene::House(to));
    assert_eq!(again.task().round(), 1);
    assert_eq!(again.task().hint(), hint);
    assert_eq!(again.game.life(), s.game.life());
}

#[test]
fn leaving_before_the_end_keeps_the_letter_and_counts_nothing() {
    let mut s = letters_day(Resident::Kot);
    let to = bring_letter(&mut s);
    s.steps(10);
    s.tap(town::DOOR);
    let day = &s.game.life().day;
    assert_eq!((day.phase, day.games), (Phase::Road(to), 0));
    assert_eq!(day.task, None);
}

#[test]
fn house_that_did_not_open_changes_nothing_in_the_day() {
    // С письмом, при выборе письма, в свободной игре и при возврате в прерванное задание.
    let mut on_road = letters_day(Resident::Kot);
    let to = on_road.game.life().day.letters[0];
    on_road.tap(town::letter_target(to));
    for mut s in [on_road, letters_day(Resident::Kot), Shell::on_square()] {
        let before = s.game.life().day.clone();
        s.fail_scene = Some(Scene::House(to));
        s.house(to);
        s.arrive();
        assert_eq!(s.game.scene(), Scene::Square);
        assert_eq!(s.game.life().day, before);
        s.fail_scene = None;
        s.visit(to);
        let kept = s.saved.last().cloned();
        let mut again = Shell::new(kept);
        again.send(Input::Today(100));
        again.fail_scene = Some(Scene::House(to));
        if before.date.is_some() {
            again.tap(town::PLAY);
            assert_eq!(again.game.scene(), Scene::Square);
            assert_eq!(again.game.life().day, before);
        }
    }
}

#[test]
fn new_date_closes_the_day_everywhere() {
    // На площади день закрывает ближайшее нажатие.
    let mut s = letters_day(Resident::Kot);
    let to = s.game.life().day.letters[0];
    s.tap(town::letter_target(to));
    s.send(Input::Today(101));
    assert_eq!(s.game.life().day.phase, Phase::Road(to));
    s.log.clear();
    s.house(to);
    assert!(s.moving.is_none());
    // Площадь открывается заново: оболочка успевает загрузить картинки шалуна.
    assert!(s.log.iter().any(|c| matches!(
        c,
        Command::OpenScene {
            scene: Scene::Square,
            ..
        }
    )));
    assert_eq!(s.game.life().day.date, Some(101));
    assert_eq!(s.game.life().day.phase, Phase::Choosing);
    assert!(s.lines()[0].starts_with("golub-utro"));

    // Начатое задание доигрывается, марка остаётся, потом утро.
    let to = bring_letter(&mut s);
    s.send(Input::Today(102));
    s.solve(0);
    s.log.clear();
    s.tap(town::DOOR);
    let life = s.game.life();
    assert_eq!(life.keep.stamps[to.index()], 1);
    assert_eq!((life.day.date, life.day.games), (Some(102), 0));
    assert!(s.lines().iter().any(|l| l.starts_with("golub-utro")));

    // Возврат из паузы закрывает день сразу, даже посреди задания.
    let to = bring_letter(&mut s);
    s.send(Input::Pause);
    s.send(Input::Today(103));
    s.send(Input::Resume);
    assert_eq!(s.game.scene(), Scene::Square);
    assert_eq!(s.game.life().day.phase, Phase::Choosing);
    assert!(s.game.life().keep.stamps[to.index()] <= 1);

    // Запуск на другой день начинается с утра, и прерванное задание забыто.
    bring_letter(&mut s);
    let mut again = Shell::new(s.saved.last().cloned());
    again.send(Input::Today(104));
    again.tap(town::PLAY);
    assert_eq!(again.game.scene(), Scene::Square);
    assert_eq!(again.game.life().day.date, Some(104));

    // Часы перевели назад: день прежний.
    again.send(Input::Today(50));
    again.tap(town::BELL);
    assert_eq!(again.game.life().day.date, Some(104));
}

#[test]
fn hand_shows_the_way_at_once_only_on_the_first_day() {
    let mut s = Shell::new(None);
    s.tap(town::PLAY);
    let to = s.game.life().day.letters[0];
    assert_eq!(s.game.hint(), Some(town::letter_target(to)));
    s.tap(town::letter_target(to));
    assert_eq!(s.game.hint(), Some(town::house_target(to)));

    let mut s = letters_day(Resident::Kot);
    let to = s.game.life().day.letters[0];
    assert_eq!(s.game.hint(), None);
    s.steps(HINT);
    assert_eq!(s.game.hint(), Some(town::letter_target(to)));
    assert_eq!(s.lines(), ["golub-zhdyom-pismo"]);
    s.tap(town::BELL);
    assert_eq!(s.game.hint(), None, "после нажатия рука убирается");
}

#[test]
fn carried_thing_reaches_the_task() {
    let mut s = Shell::on_square();
    s.visit(Resident::Kot);
    let from = s.task().hint().unwrap();
    let to = crate::tasks::place(0);
    s.send(Input::Action(Action::Transfer { from, to }));
    let Task::Pie(pie) = s.task() else { panic!() };
    assert!(contract::Game::view(pie).guests[0].served);
}

/// Дом, где задание только что пройдено, и хозяин зовёт играть.
fn invited(r: Resident) -> Shell {
    let mut s = Shell::on_square();
    s.visit(r);
    s.solve(0);
    assert!(s.game.ticket());
    s.log.clear();
    s
}

#[test]
fn arcade_for_fun_counts_nothing_and_leads_to_the_square() {
    for r in BY_DAY {
        let mut s = invited(r);
        let before = s.game.life().clone();
        assert_eq!(before.day.games, 1);
        s.tap(TargetId(town::SHELF + 1));
        assert_eq!(s.game.scene(), Scene::Arcade(Play::first(r)));
        assert!(!s.game.arcade().unwrap().task);
        s.play_arcade(0);
        assert_eq!(s.game.scene(), Scene::Square);
        let mut keep = before.keep;
        assert_eq!(keep.circles.pass(r, 1), r != Resident::Drakonchik);
        assert_eq!(s.game.life().keep, keep, "{r:?}");
        assert_eq!(s.game.life().day.games, 1);
        // Музыка: вступление, слои, конец.
        let at = |c: &Command| s.log.iter().position(|x| x == c).expect("нет музыки");
        let begin = at(&Command::ArcadeMusic(Play::first(r)));
        assert!(begin < at(&Command::Layers(2)) && at(&Command::Layers(2)) < at(&Command::Finale));
        let lines = s.lines();
        let konets = format!("{}-konets", Play::first(r).lines());
        assert!(lines.iter().any(|l| l.starts_with(&konets)), "{lines:?}");
        assert!(!lines.iter().any(|l| l.ends_with("-spasibo-1")));
    }
}

/// Дом, где первый круг пройден и ждёт вторая игра.
fn second_circle(r: Resident) -> Shell {
    let mut kept = free_play();
    kept.life.keep.circles.open_next();
    let mut s = Shell::new(Some(kept));
    s.tap(town::PLAY);
    s.visit(r);
    s.solve(0);
    s.log.clear();
    s
}

fn small(number: u8) -> TargetId {
    TargetId(town::SHELF + u32::from(number))
}

#[test]
fn shelf_opens_the_next_game_only_after_all_the_friends() {
    let r = Resident::Enot;
    let mut s = second_circle(r);
    assert_eq!(s.game.shelf_big(r), (Play::new(r, 2), Slot::New));
    contract::check_targets(&s.game.targets()).unwrap();
    s.tap(town::TICKET);
    assert_eq!(s.game.scene(), Scene::Arcade(Play::new(r, 2)));
    s.play_arcade(0);
    assert_eq!(s.game.scene(), Scene::Square);
    assert_eq!(s.lines().last(), Some(&"enot-druzya"));
    let kept = s.saved.last().unwrap();
    assert_eq!(kept.life.keep.circles.passed(r), 2, "пройденное записано");
    // Третья закрыта, пока вторые не пройдены у всех, а первые две можно повторять.
    s.visit(r);
    s.solve(0);
    assert_eq!(s.game.shelf_big(r), (Play::new(r, 3), Slot::Locked));
    for locked in [town::TICKET, small(3), small(6)] {
        s.log.clear();
        s.tap(locked);
        assert_eq!(s.game.scene(), Scene::House(r));
        assert_eq!(s.lines(), ["enot-druzya"]);
        let shakes = Command::React(Actor::Thing(locked));
        assert!(s.log.contains(&shakes));
    }
    s.steps(HINT);
    s.steps(HINT);
    assert_eq!(s.game.hint(), Some(town::DOOR), "рука на закрытую не зовёт");
    s.tap(small(2));
    s.play_arcade(0);
    assert_eq!(s.game.life().keep.circles.passed(r), 2);
}

#[test]
fn game_left_half_way_can_be_chosen_again_at_once() {
    let r = Resident::Kot;
    let mut s = second_circle(r);
    for left in 1..=3 {
        s.tap(town::TICKET);
        assert_eq!(s.game.hint(), None);
        s.steps(300);
        s.log.clear();
        s.tap(arcade::BACK);
        assert_eq!(s.game.scene(), Scene::House(r));
        assert!(s.game.shelf(), "после {left} раза полка на месте");
        let none: [&str; 0] = [];
        assert_eq!(s.lines(), none, "здороваться незачем");
        assert_eq!(s.game.life().keep.circles.passed(r), 1);
    }
    // После третьего раза рука показывает каждый шаг.
    s.tap(town::TICKET);
    s.steps(200);
    assert!(s.game.hint().is_some());
    s.play_arcade(0);
    assert_eq!(s.game.life().keep.circles.passed(r), 2);
}

#[test]
fn replay_leads_back_to_the_shelf_while_the_new_game_waits() {
    let r = Resident::Belka;
    let mut s = second_circle(r);
    s.tap(small(1));
    s.play_arcade(0);
    assert_eq!(s.game.scene(), Scene::House(r));
    assert_eq!(s.game.shelf_big(r).1, Slot::New);
    s.tap(town::DOOR);
    assert_eq!(s.game.scene(), Scene::Square);
}

#[test]
fn hand_offers_the_arcade_once_and_then_shows_the_door() {
    let mut s = invited(Resident::Belka);
    assert_eq!(s.game.hint(), None);
    s.steps(HINT);
    assert_eq!(s.game.hint(), Some(town::TICKET));
    let none: [&str; 0] = [];
    assert_eq!(s.lines(), none, "хозяин зовёт один раз, дальше только рука");
    s.steps(2 * HINT);
    assert_eq!(s.game.hint(), Some(town::DOOR));
    assert_eq!(s.lines(), none);
    s.tap(town::DOOR);
    assert_eq!(s.game.scene(), Scene::Square);
    // У Дракончика картинка и есть задание: рука всё время показывает на неё.
    s.visit(Resident::Drakonchik);
    s.steps(4 * HINT);
    assert_eq!(s.game.hint(), Some(town::TICKET));
}

#[test]
fn flight_left_half_way_comes_back_to_the_room_and_begins_anew() {
    let to = Resident::Drakonchik;
    let mut s = letters_day(to);
    bring_letter(&mut s);
    let started = s.game.life().clone();
    s.tap(town::TICKET);
    s.steps(600);
    s.log.clear();
    s.tap(arcade::BACK);
    assert_eq!(s.game.scene(), Scene::House(to));
    assert_eq!(s.lines(), ["drakonchik-prosba-2"], "здороваться незачем");
    assert!(s.game.ticket());
    assert_eq!(s.game.life().day, started.day);
    // Закрыли посреди полёта: снова комната с письмом, и полёт тот же.
    s.tap(town::TICKET);
    s.steps(600);
    let mut again = Shell::new(s.saved.last().cloned());
    again.send(Input::Today(100));
    again.tap(town::PLAY);
    assert_eq!(again.game.scene(), Scene::House(to));
    assert_eq!(again.game.life().day.task, started.day.task);
    again.solve(0);
    assert_eq!(again.game.life().keep.stamps[to.index()], 1);
    s.tap(arcade::BACK);
    s.tap(town::DOOR);
    assert_eq!(s.game.life().day.phase, Phase::Road(to));
    assert_eq!(s.game.life().day.games, 0);
}

#[test]
fn arcade_that_did_not_open_leads_to_the_square_and_keeps_the_reward() {
    let to = Resident::Kot;
    let mut s = letters_day(to);
    bring_letter(&mut s);
    s.solve(0);
    s.fail_scene = Some(Scene::Arcade(Play::first(to)));
    s.log.clear();
    s.tap(town::TICKET);
    assert_eq!(s.game.scene(), Scene::Square);
    assert_eq!(s.lines(), ["golub-podarok-1", "golub-eshchyo-1"]);
    assert_eq!(s.game.life().keep.stamps[to.index()], 1);
}

#[test]
fn shelf_does_not_wait_in_the_next_house_when_the_way_back_failed() {
    let r = Resident::Kot;
    let mut s = second_circle(r);
    s.tap(town::TICKET);
    s.fail_scene = Some(Scene::House(r));
    s.tap(arcade::BACK);
    assert_eq!(s.game.scene(), Scene::Square);
    s.fail_scene = None;
    s.visit(Resident::Enot);
    assert!(!s.game.shelf(), "сначала задание");
    s.solve(0);
    assert!(s.game.shelf());
}

#[test]
fn last_count_is_finished_before_the_last_words() {
    let mut s = invited(Resident::Belka);
    s.tap(town::TICKET);
    s.talking = true;
    s.log.clear();
    while s.game.arcade().is_some_and(|a| a.praise().is_none()) {
        if let Some(id) = s.game.arcade().and_then(Arcade::wanted) {
            s.tap(id);
        }
        s.steps(1);
        if !s.lines().ends_with(&["belka-schet-5"]) && s.speaking.is_some() {
            s.hush();
        }
    }
    assert_eq!(s.lines().last(), Some(&"belka-schet-5"));
    s.hush();
    assert_eq!(s.lines().last(), Some(&"belka-oreh-konets"));
    s.hush();
    assert_eq!(s.lines().last(), Some(&"belka-druzya"));
    // Похвала кончается сама, но хозяин договаривает.
    s.steps(2 * arcade::PRAISE_AT_MOST);
    assert_eq!(s.game.scene(), Scene::Arcade(Play::first(Resident::Belka)));
    s.hush();
    s.steps(1);
    assert_eq!(s.game.scene(), Scene::Square);
}

#[test]
fn last_bush_is_praised_with_the_whole_garden() {
    let mut s = invited(Resident::Enot);
    s.tap(town::TICKET);
    s.log.clear();
    s.play_arcade(0);
    let lines = s.lines();
    assert_eq!(lines[0], "enot-sad-start");
    let one = lines.iter().filter(|l| l.contains("-tsvetyot-")).count();
    let bushes = s
        .sounds()
        .iter()
        .filter(|c| c.starts_with("kolokol-"))
        .count();
    assert_eq!(one + 1, bushes, "{lines:?}");
    assert!(lines.contains(&"enot-sad-konets"));
}

#[test]
fn arcade_stands_still_while_the_game_is_paused() {
    let mut s = invited(Resident::Yozh);
    s.tap(town::TICKET);
    s.steps(100);
    let before = s.game.arcade().unwrap().seconds();
    s.send(Input::Pause);
    s.steps(100);
    assert!(s.game.targets().is_empty());
    s.send(Input::Resume);
    assert_eq!(s.game.arcade().unwrap().seconds(), before);
    assert_eq!(s.game.scene(), Scene::Arcade(Play::first(Resident::Yozh)));
}

/// Дом с заданием, где каждая реплика длится столько, сколько её запись.
fn recorded_visit(r: Resident) -> Shell {
    let mut s = Shell::on_square();
    s.game.life.day.phase = Phase::Choosing;
    s.game.life.day.letters = vec![r];
    s.tap(town::letter_target(r));
    s.visit(r);
    s.talking = true;
    s.recorded = true;
    s
}

/// Доводит задание до последнего предмета: дальше пауза, после неё хозяин благодарит.
fn until_the_last_item(s: &mut Shell) {
    for _ in 0..400 {
        if s.game.done().is_some() {
            return;
        }
        if let Some(id) = s.task().hint() {
            s.tap(id);
        }
        s.steps(STEPS_PER_SECOND);
    }
    panic!("задание не кончается");
}

const WITH_TASKS: [Resident; 4] = [
    Resident::Enot,
    Resident::Belka,
    Resident::Yozh,
    Resident::Kot,
];

#[test]
fn nobody_is_cut_short_after_the_last_item() {
    for r in WITH_TASKS {
        let mut s = recorded_visit(r);
        until_the_last_item(&mut s);
        s.log.clear();
        s.steps(40 * STEPS_PER_SECOND);
        assert!(s.game.ticket(), "{r:?}");
        let cut = s.log.iter().any(|c| matches!(c, Command::Cancel(_)));
        assert!(!cut, "{r:?}: {:?}", s.lines());
        let calls = s.lines().iter().filter(|l| l.contains("poigraem")).count();
        assert_eq!(calls, 1, "{r:?} зовёт играть один раз");
    }
}

#[test]
fn door_right_after_the_last_item_keeps_the_reward() {
    for r in WITH_TASKS {
        for presses in [1, 2] {
            let mut s = recorded_visit(r);
            until_the_last_item(&mut s);
            let kept = s.saved.last().unwrap().clone();
            assert_eq!(kept.life.keep.stamps[r.index()], 1, "{r:?}: запись отстала");
            s.log.clear();
            for _ in 0..presses {
                s.tap(town::DOOR);
                s.steps(5);
            }
            s.steps(12 * STEPS_PER_SECOND);
            assert_eq!(s.game.scene(), Scene::Square, "{r:?}");
            assert_eq!(s.game.life().keep.stamps[r.index()], 1);
            assert_eq!(s.game.life().day.games, 1);
            let lines = s.lines();
            let invited = lines.iter().any(|l| l.contains("poigraem"));
            assert!(!invited, "{r:?}: {lines:?}");
            let stamps = |c: &&Command| matches!(c, Command::React(Actor::Stamp(_)));
            assert_eq!(s.log.iter().filter(stamps).count(), 1, "{r:?}");
        }
    }
}

#[test]
fn pause_on_the_way_does_not_open_a_wrong_house() {
    let mut s = Shell::on_square();
    s.game.life.day.phase = Phase::Choosing;
    s.game.life.day.letters = vec![Resident::Kot];
    s.tap(town::letter_target(Resident::Kot));
    s.house(Resident::Belka);
    s.send(Input::Pause);
    s.send(Input::Resume);
    assert_eq!(s.game.scene(), Scene::Square);
    assert_eq!(*s.lines().last().unwrap(), "belka-ne-mne");
    assert_eq!(s.game.life().day.phase, Phase::Road(Resident::Kot));

    // Конверт выбрали, пока голубь говорил «Приехали!» у другого дома.
    let mut s = Shell::talking_square();
    s.game.life.day.phase = Phase::Choosing;
    s.game.life.day.letters = vec![Resident::Kot];
    s.house(Resident::Belka);
    s.arrive();
    s.tap(town::letter_target(Resident::Kot));
    while s.speaking.is_some() {
        s.hush();
    }
    assert_eq!(s.game.scene(), Scene::Square);
}

#[test]
fn impatient_taps_do_not_restart_the_advice() {
    let mut s = recorded_visit(Resident::Belka);
    s.steps(20 * STEPS_PER_SECOND);
    s.log.clear();
    for _ in 0..3 {
        s.tap(tasks::place(0));
        s.steps(STEPS_PER_SECOND / 2);
    }
    assert_eq!(s.lines(), ["golub-orehi-1"]);
}

#[test]
fn fed_guest_is_the_one_who_is_glad() {
    let mut s = recorded_visit(Resident::Kot);
    let last = s.task().targets().iter().map(|t| t.id).max().unwrap();
    s.tap(tasks::pie::PIE);
    s.log.clear();
    s.tap(last);
    let glad = Command::React(Actor::Thing(last));
    assert!(s.log.contains(&glad), "{:?}", s.log);
}

/// Площадь с голосом, на которой житель вот-вот начнёт шалить.
fn mischief(who: Resident) -> Shell {
    let mut s = Shell::talking_square();
    s.game.life.day.prank = Some(who);
    s.log.clear();
    s
}

fn state(s: &Shell) -> Option<State> {
    s.game.prank().map(Prank::state)
}

/// Ведёт игру до этого состояния; реплики кончаются через секунду.
fn until(s: &mut Shell, want: Option<State>) {
    for _ in 0..200 * STEPS_PER_SECOND {
        if state(s) == want {
            return;
        }
        s.steps(1);
        if s.speaking.is_some() && s.game.clock.is_multiple_of(STEPS_PER_SECOND as u64) {
            s.hush();
        }
    }
    panic!("не дождались {want:?}, идёт {:?}", state(s));
}

#[test]
fn two_presses_send_the_prankster_to_the_corner() {
    for who in Resident::ALL {
        let mut s = mischief(who);
        let name = who.code();
        until(&mut s, Some(State::Waits));
        let words = [format!("{name}-shalost"), "golub-knopka".to_string()];
        assert_eq!(s.lines(), words);
        let kept = &s.saved.last().unwrap().life;
        assert_eq!(kept.day.pranksters, [who]);
        assert_eq!(kept.keep.last_prank, Some(who));
        assert_eq!(s.game.corner_button(), Some(CornerButton::Calls));

        s.log.clear();
        s.tap(town::CORNER);
        assert_eq!(state(&s), Some(State::FirstPair));
        let pair = [
            "golub-idi-v-ugut-1".to_string(),
            format!("{name}-ne-hochetsya"),
        ];
        assert_eq!(s.lines(), pair);
        // Пока говорят, кнопка только качается.
        assert_eq!(s.game.corner_button(), Some(CornerButton::Busy));
        s.tap(town::CORNER);
        assert!(s.log.contains(&Command::React(Actor::CornerButton)));
        assert_eq!(state(&s), Some(State::FirstPair));
        s.hush();
        s.steps(1);
        assert_eq!(state(&s), Some(State::Objected));

        s.log.clear();
        s.tap(town::CORNER);
        assert_eq!(s.lines(), ["golub-idi-v-ugut-2"]);
        s.hush();
        s.steps(1);
        // Говорит то же, но уже идёт.
        assert_eq!(state(&s), Some(State::ToCorner));
        assert_eq!(s.lines()[1..], [format!("{name}-ne-hochetsya")]);
        assert_eq!(s.game.corner_button(), Some(CornerButton::Busy));
        until(&mut s, Some(State::InCorner));
        assert_eq!(s.game.prank().unwrap().at().0, town::STOOL);
        s.log.clear();
        until(&mut s, None);
        assert_eq!(s.lines(), [format!("{name}-ne-budu")]);
        assert!(s.log.contains(&Scene::Square.music()));
        assert_eq!(s.saved.last().unwrap().life.day.prank, None);
        s.steps(5 * STEPS_PER_SECOND);
        assert!(s.game.prank().is_none(), "вторая проказа подряд");
        assert_eq!(s.game.corner_button(), Some(CornerButton::Ready));
    }
}

#[test]
fn prank_without_a_press_ends_by_itself_after_a_minute() {
    let mut s = mischief(Resident::Kot);
    until(&mut s, Some(State::Waits));
    s.steps(prank::PATIENCE - 1);
    assert_eq!(state(&s), Some(State::Waits));
    s.steps(1);
    assert_eq!(state(&s), Some(State::Oops));
    assert_eq!(*s.lines().last().unwrap(), "kot-oy");
    until(&mut s, None);
    // После возражения минута идёт заново.
    let mut s = mischief(Resident::Kot);
    until(&mut s, Some(State::Waits));
    s.steps(prank::PATIENCE - 10);
    s.tap(town::CORNER);
    s.hush();
    s.steps(prank::PATIENCE - 10);
    assert_eq!(state(&s), Some(State::Objected));
    s.steps(20);
    assert_eq!(state(&s), Some(State::Oops));
}

#[test]
fn prank_stands_still_while_the_child_is_busy() {
    let ways: [fn(&mut Shell); 3] = [
        |s| {
            s.send(Input::Pause);
            s.send(Input::Resume);
        },
        |s| {
            while s.speaking.is_some() {
                s.hush();
            }
            s.talking = false;
            s.visit(Resident::Belka);
            s.steps(prank::PATIENCE * 2);
            s.tap(town::DOOR);
            s.tap(town::DOOR);
            assert_eq!(s.game.scene(), Scene::Square);
            s.talking = true;
        },
        |s| {
            s.game.life.day.letters = vec![Resident::Belka];
            s.game.life.day.phase = Phase::Choosing;
            s.tap(town::letter_target(Resident::Belka));
            assert_eq!(s.game.corner_button(), None, "на её месте конверт");
            s.steps(prank::PATIENCE * 2);
            s.game.life.day.phase = Phase::Choosing;
            s.speaking.take();
            s.game.speech.clear();
        },
    ];
    for (i, away) in ways.into_iter().enumerate() {
        for (from, then, words) in [
            (State::Comes, State::Plays, None),
            (State::Plays, State::Waits, None),
            (State::Waits, State::Waits, None),
            (
                State::FirstPair,
                State::FirstPair,
                Some("golub-idi-v-ugut-1"),
            ),
            (State::Objected, State::Objected, None),
            (
                State::SecondPair,
                State::SecondPair,
                Some("golub-idi-v-ugut-2"),
            ),
            (State::ToCorner, State::InCorner, None),
            (State::InCorner, State::InCorner, None),
            (State::Promises, State::Promises, Some("yozh-ne-budu")),
            (State::Returns, State::Fixes, None),
            (State::Fixes, State::GoesHome, None),
        ] {
            let mut s = mischief(Resident::Yozh);
            for wait in [State::Waits, State::Objected] {
                if from as u8 > wait as u8 {
                    until(&mut s, Some(wait));
                    s.tap(town::CORNER);
                }
            }
            until(&mut s, Some(from));
            while s.speaking.is_some() && words.is_none() {
                s.hush();
            }
            away(&mut s);
            s.log.clear();
            s.steps(2);
            assert_eq!(state(&s), Some(then), "способ {i}, было {from:?}");
            if let Some(words) = words {
                assert_eq!(s.lines()[0], words, "способ {i}: слова звучат заново");
            }
            until(&mut s, if then as u8 <= 5 { Some(then) } else { None });
        }
    }
}

#[test]
fn restart_evening_and_new_day_end_the_prank_quietly() {
    let mut s = mischief(Resident::Enot);
    until(&mut s, Some(State::Waits));
    let kept = s.saved.last().unwrap().clone();
    let mut again = Shell::new(Some(kept));
    again.tap(town::PLAY);
    again.steps(20 * STEPS_PER_SECOND);
    assert!(again.game.prank().is_none());
    assert_eq!(again.game.life().day.pranksters, [Resident::Enot]);

    s.send(Input::Today(5));
    s.tap(town::BELL);
    assert_eq!(s.game.life().day.phase, Phase::Choosing);
    assert_ne!(s.game.prank().map(Prank::who), Some(Resident::Enot));
    assert_eq!(s.game.corner_button(), Some(CornerButton::Ready));
}

#[test]
fn house_of_the_prankster_is_closed_and_gets_no_letters() {
    let mut s = mischief(Resident::Belka);
    until(&mut s, Some(State::Waits));
    s.hush();
    s.house(Resident::Belka);
    assert!(s.moving.is_none());
    assert_eq!(*s.lines().last().unwrap(), "golub-zanyat-ona");
    for _ in 0..50 {
        s.game.life.day.letters.clear();
        s.game.life.show_letters();
        assert!(!s.game.life.day.letters.contains(&Resident::Belka));
    }
}

#[test]
fn button_without_a_prank_is_answered_by_the_nearest_neighbour() {
    for who in Resident::ALL {
        let mut s = Shell::talking_square();
        s.game.cart.at = town::house_stop(who);
        s.log.clear();
        for _ in 0..3 {
            assert_eq!(s.game.corner_button(), Some(CornerButton::Ready));
            s.tap(town::CORNER);
            let words = [
                "golub-idi-v-ugut-1".to_string(),
                format!("{}-ne-budu", who.code()),
            ];
            assert_eq!(s.lines(), words);
            // Пока они говорят, кнопка только качается.
            s.log.clear();
            s.tap(town::CORNER);
            assert!(s.lines().is_empty());
            assert!(s.log.contains(&Command::React(Actor::CornerButton)));
            s.hush();
            s.steps(1);
            s.log.clear();
        }
        assert!(s.game.prank().is_none(), "{who:?} никуда не идёт");
        assert_eq!(s.game.life().day.pranksters, []);
    }
}

#[test]
fn button_is_on_the_square_and_only_the_letter_takes_its_place() {
    let mut s = Shell::on_square();
    let there = |s: &Shell| s.game.targets().iter().any(|t| t.id == town::CORNER);
    for phase in [Phase::Choosing, Phase::Free, Phase::Evening] {
        s.game.life.day.phase = phase;
        assert!(there(&s), "{phase:?}");
    }
    s.game.life.day.phase = Phase::Road(Resident::Kot);
    assert!(!there(&s) && s.game.corner_button().is_none());
    s.game.life.day.phase = Phase::Free;
    s.tap(town::ALBUM);
    assert_eq!(s.game.corner_button(), None);
}

#[test]
fn letter_or_a_pause_cuts_the_innocent_answer() {
    let mut s = Shell::talking_square();
    s.game.life.day.letters = vec![Resident::Belka];
    s.game.life.day.phase = Phase::Choosing;
    s.tap(town::CORNER);
    s.log.clear();
    s.tap(town::letter_target(Resident::Belka));
    assert!(
        s.lines()[0].starts_with("golub-komu-belka"),
        "{:?}",
        s.lines()
    );

    let mut s = Shell::talking_square();
    s.tap(town::CORNER);
    s.send(Input::Pause);
    s.log.clear();
    s.send(Input::Resume);
    s.steps(5);
    assert!(s.lines().is_empty());
    assert_eq!(s.game.corner_button(), Some(CornerButton::Ready));
}

#[test]
fn prankster_may_be_caught_in_the_act() {
    let mut s = mischief(Resident::Kot);
    until(&mut s, Some(State::Comes));
    s.log.clear();
    s.tap(town::CORNER);
    // Кот ещё ничего не сделал, а дома его нет: отвечает сосед.
    assert_eq!(s.lines(), ["golub-idi-v-ugut-1", "enot-ne-budu"]);
    assert_eq!(state(&s), Some(State::Comes));
    assert_eq!(s.game.corner_button(), Some(CornerButton::Busy));
    until(&mut s, Some(State::Plays));
    s.hush();
    assert_eq!(s.game.corner_button(), Some(CornerButton::Ready));
    s.log.clear();
    s.tap(town::CORNER);
    assert_eq!(state(&s), Some(State::FirstPair));
    assert_eq!(s.lines(), ["golub-idi-v-ugut-1", "kot-ne-hochetsya"]);
    s.hush();
    s.steps(1);
    assert_eq!(
        state(&s),
        Some(State::Objected),
        "в угол только со второго раза"
    );
}

#[test]
fn prank_begins_while_the_pigeon_asks_to_choose_a_letter() {
    let mut s = Shell::talking_square();
    s.game.say("golub-marka", None, &mut Vec::new());
    s.game.then("golub-eshchyo");
    s.game.life.day.prank = Some(Resident::Kot);
    s.steps(5);
    assert!(
        s.speaking.is_some() && s.game.prank().is_none(),
        "марка важнее"
    );
    s.hush();
    s.steps(2);
    assert!(s.speaking.is_some());
    assert_eq!(state(&s), Some(State::Comes));
}

#[test]
fn three_pranks_a_day_by_different_neighbours() {
    for norm in 1..=3 {
        let mut life = free_play().life;
        life.settings.letters = norm;
        let mut last = None;
        for date in 1..200 {
            life.morning(Some(date));
            life.show_letters();
            let mut today = Vec::new();
            while life.day.phase != Phase::Evening {
                let who = life.prank_due().expect("шалит кто-то ещё");
                assert!(last != Some(who) && !today.contains(&who));
                assert!(!life.day.letters.contains(&who), "ему везут письмо");
                life.prank_begins();
                assert_eq!(life.prank_due(), None);
                life.day.prank = None;
                last = Some(who);
                today.push(who);
                // Иногда ребёнок заходит в гости и без письма.
                let by_letter = life.day.phase == Phase::Choosing && date % 5 != 0;
                let to = if by_letter {
                    life.day.letters[0]
                } else {
                    Resident::Kot
                };
                assert!(!by_letter || life.choose(to));
                life.enter(to);
                life.finish(0);
                life.reward_shown();
            }
            assert_eq!(today.len(), 3);
            assert_eq!(life.day.prank, None, "вечером не шалят");
        }
    }
}

#[test]
fn very_first_morning_is_quiet_and_unseen_prank_waits_for_its_turn() {
    let mut life = Life::default().tidy(5);
    life.morning(Some(1));
    life.show_letters();
    assert_eq!(life.prank_due(), None);
    let to = life.day.letters[0];
    life.choose(to);
    life.enter(to);
    life.finish(0);
    life.reward_shown();
    let who = life.prank_due().expect("после первой игры уже шалят");
    // До шалости не дошло: ребёнок сразу поехал дальше.
    life.enter(Resident::Kot);
    life.finish(0);
    life.reward_shown();
    assert_eq!(life.prank_due(), Some(who));
    // Второй день начинается с шалости, и её хозяин письма не ждёт.
    life.morning(Some(2));
    life.show_letters();
    let who = life.prank_due().expect("утром шалят");
    assert!(!life.day.letters.contains(&who));
}

#[test]
fn unfinished_prank_gives_way_to_the_next_one_after_a_game() {
    let mut s = mischief(Resident::Enot);
    until(&mut s, Some(State::Waits));
    while s.speaking.is_some() {
        s.hush();
    }
    s.talking = false;
    // Зашёл в гости и вышел: Енот всё ещё ждёт.
    s.visit(Resident::Yozh);
    s.tap(town::DOOR);
    assert_eq!(s.game.prank().map(Prank::who), Some(Resident::Enot));
    s.visit(Resident::Yozh);
    s.solve(0);
    s.tap(town::DOOR);
    assert_eq!(s.game.scene(), Scene::Square);
    s.steps(2);
    let next = s.game.prank().map(Prank::who);
    assert!(next.is_some() && next != Some(Resident::Enot), "{next:?}");
    assert_eq!(state(&s), Some(State::Comes));
    assert_eq!(s.game.life().day.pranksters.len(), 2);
}

/// Сохранения версий 1.0–1.2: там вместо списка было «сегодня уже шалили».
#[test]
fn save_with_one_prank_a_day_is_still_read() {
    for (pranked, last, due) in [
        (false, "null", Some(Resident::Kot)),
        (true, "\"kot\"", None),
    ] {
        let json = format!(
            r#"{{"day":{{"date":5,"phase":"Free","games":1,"prank":"kot","pranked":{pranked}}},
                "keep":{{"rng":7,"stamps":[1,2,0,0,0,0],"first_day_over":true,"last_prank":{last}}}}}"#
        );
        let life: Life = serde_json::from_str(&json).unwrap();
        let life = life.tidy(1);
        assert_eq!(life.keep.stamps[..2], [1, 2]);
        assert_eq!(life.prank_due(), due);
        assert_eq!(life.day.prank, due);
    }
}

/// Вечер пятого дня: письма доставлены, тележка на площади.
/// Круг, в котором новая игра осталась только у этих жителей.
fn circle_waits_for(snapshot: &mut Snapshot, left: &[Resident]) {
    for r in Resident::ALL {
        if !left.contains(&r) {
            assert!(snapshot.life.keep.circles.pass(r, 1));
        }
    }
}

fn parties(s: &Shell) -> usize {
    let party = |c: &&Command| **c == Command::React(Actor::Party);
    s.log.iter().filter(party).count()
}

#[test]
fn passed_circle_is_celebrated_once_on_the_square() {
    let mut snapshot = free_play();
    circle_waits_for(&mut snapshot, &[]);
    let mut s = Shell::new(Some(snapshot));
    s.talking = true;
    s.tap(town::PLAY);
    while s.speaking.is_some() {
        s.hush();
    }
    assert_eq!(parties(&s), 1);
    assert!(s.lines().iter().any(|l| l.starts_with("golub-krug-")));
    assert!(s.sounds().contains(&content::PARTY[0]));
    let saved = s.saved.last().cloned().expect("есть снимок");
    assert!(!saved.life.keep.circles.party_due());
    assert_eq!(saved.life.keep.circles.complete(), 1);
    // Возвращение на площадь и новый запуск праздник не повторяют.
    s.talking = false;
    s.visit(Resident::Kot);
    s.tap(town::DOOR);
    assert_eq!(parties(&s), 1);
    let mut s = Shell::new(Some(saved));
    s.tap(town::PLAY);
    assert_eq!(parties(&s), 0);
}

#[test]
fn circle_closed_at_the_sloths_is_celebrated_in_the_morning() {
    let mut snapshot = at_sunset();
    circle_waits_for(&mut snapshot, &[]);
    snapshot.life.day.phase = Phase::Night;
    let mut s = Shell::new(Some(snapshot));
    s.talking = true;
    s.send(Input::Today(6));
    s.tap(town::PLAY);
    while s.speaking.is_some() {
        s.hush();
    }
    assert_eq!(parties(&s), 1);
    let said = s.lines();
    let at = |start: &str| said.iter().position(|l| l.starts_with(start)).unwrap();
    assert!(at("golub-utro") < at("golub-krug-"));
    assert!(at("golub-krug-") < at("golub-pisma"));
}

#[test]
fn only_the_sloth_is_left_and_the_pigeon_says_so() {
    let mut snapshot = free_play();
    circle_waits_for(&mut snapshot, &[Resident::Lenivets]);
    let mut s = Shell::new(Some(snapshot));
    s.tap(town::PLAY);
    assert_eq!(s.game.life().day.phase, Phase::Free);
    s.visit(Resident::Kot);
    s.solve(0);
    s.log.clear();
    s.tap(town::DOOR);
    assert_eq!(s.game.life().day.phase, Phase::Evening);
    assert!(s.log.contains(&Command::React(Actor::Sunset)));
    assert!(s.lines().contains(&"golub-krug-lenivets"));
    // Вечером фонарик горит у него.
    let mark = s.game.life().mark(Resident::Lenivets);
    assert_eq!(mark, crate::circles::Mark::Lantern);
}

#[test]
fn reminder_shows_the_house_with_a_lantern() {
    let mut snapshot = free_play();
    circle_waits_for(&mut snapshot, &[Resident::Yozh, Resident::Lenivets]);
    let mut s = Shell::new(Some(snapshot));
    s.tap(town::PLAY);
    assert_eq!(s.lines().last(), Some(&"golub-zhdyom-gulyaem"));
    s.steps(HINT);
    assert_eq!(s.game.hint(), None, "сначала просто зовёт");
    s.steps(2 * HINT);
    assert_eq!(s.lines().last(), Some(&"golub-fonarik"));
    assert_eq!(s.game.hint(), Some(town::house_target(Resident::Yozh)));
}

#[test]
fn adult_opens_the_next_circle_or_all_the_games() {
    let mut s = Shell::on_square();
    let circles = |s: &Shell| s.saved.last().unwrap().life.keep.circles.clone();
    s.send(Input::Pause);
    s.send(Input::Resume);
    s.send(Input::Parent(Parent::NextCircle));
    s.send(Input::Pause);
    let c = circles(&s);
    assert_eq!((c.complete(), c.waiting().len()), (1, 6));
    assert!(!c.party_due(), "праздник только за пройденное");
    s.send(Input::Parent(Parent::AllGames(true)));
    s.send(Input::Resume);
    s.send(Input::Pause);
    assert!(circles(&s).open_all);
    assert_eq!(circles(&s).complete(), 1, "круг от этого не двигается");
    s.send(Input::Parent(Parent::AllGames(false)));
    s.send(Input::Resume);
    s.send(Input::Pause);
    assert!(!circles(&s).open_all);
}

fn at_sunset() -> Snapshot {
    let mut snapshot = free_play();
    snapshot.life.day = Day {
        phase: Phase::Evening,
        date: Some(5),
        games: 3,
        delivered: vec![Resident::Kot],
        ..Day::default()
    };
    snapshot
}

/// Все дома, кроме последних `left`, уже спят.
fn put_out(s: &mut Shell, left: usize) {
    while s.game.lit().len() > left {
        s.house(s.game.lit()[0]);
    }
}

fn at_the_windows() -> Shell {
    let mut s = Shell::new(Some(at_sunset()));
    s.send(Input::Today(5));
    s.tap(town::PLAY);
    s.visit(Resident::Lenivets);
    s.tap(town::DOOR);
    assert_eq!(s.game.scene(), Scene::Evening);
    s
}

#[test]
fn evening_begins_after_the_last_reward_and_only_the_sloth_opens() {
    let mut snapshot = at_sunset();
    snapshot.life.day.phase = Phase::Free;
    snapshot.life.day.games = 2;
    let mut s = Shell::new(Some(snapshot));
    s.send(Input::Today(5));
    s.tap(town::PLAY);
    s.visit(Resident::Kot);
    s.solve(0);
    s.log.clear();
    if s.game.scene() != Scene::Square {
        s.tap(town::DOOR);
    }
    assert_eq!(s.game.scene(), Scene::Square);
    assert!(s.log.contains(&Command::React(Actor::Sunset)));
    let music = |c: &&Command| matches!(c, Command::Music(Some(_)));
    let last = s.log.iter().rfind(music);
    assert_eq!(last, Some(&Command::Music(Some(content::MUSIC_EVENING))));
    for r in Resident::ALL.into_iter().filter(|r| r.at_home_by_day()) {
        s.house(r);
        assert!(s.moving.is_none(), "{r:?} уже собирается спать");
    }
    s.visit(Resident::Lenivets);
}

#[test]
fn evening_arcade_is_offered_once_and_is_not_counted() {
    let mut s = Shell::new(Some(at_sunset()));
    s.send(Input::Today(5));
    s.tap(town::PLAY);
    s.visit(Resident::Lenivets);
    assert_eq!(s.lines()[s.lines().len() - 1], "lenivets-poigraem");
    s.tap(town::TICKET);
    assert_eq!(
        s.game.scene(),
        Scene::Arcade(Play::first(Resident::Lenivets))
    );
    assert_eq!(s.game.life().day.games, 3);
    s.tap(arcade::BACK);
    assert_eq!(s.game.scene(), Scene::House(Resident::Lenivets));
    assert!(s.game.shelf(), "брошенную игру можно начать снова");
    s.tap(town::TICKET);
    s.play_arcade(0);
    assert_eq!(s.game.scene(), Scene::Evening);
    assert_eq!(s.game.life().day.phase, Phase::Evening);
}

#[test]
fn windows_go_out_note_by_note_and_the_moon_rises_after_the_last() {
    let mut s = at_the_windows();
    s.log.clear();
    for (i, r) in Resident::ALL.into_iter().rev().enumerate() {
        s.house(r);
        let from = s
            .log
            .iter()
            .position(|c| *c == Command::React(Actor::Window(r)));
        assert_eq!(
            s.log[from.unwrap() + 1],
            Command::Sound(content::WINDOWS[i])
        );
        let moon = s.log.contains(&Command::React(Actor::Moon));
        assert_eq!(moon, i == 5);
        s.house(r);
    }
    let said = s.lines();
    assert!(said[said.len() - 2].starts_with("lenivets-konets"));
    assert!(said[said.len() - 1].starts_with("golub-poka"));
    assert_eq!(s.saved.last().unwrap().life.day.phase, Phase::Night);
    assert_eq!(s.game.scene(), Scene::Title);
    assert!(
        !s.log.iter().skip(1).any(|c| *c == Command::Music(None)),
        "колыбельная не рвётся"
    );
}

#[test]
fn interrupted_goodbye_starts_again_from_all_the_windows() {
    let mut s = at_the_windows();
    put_out(&mut s, 2);
    let mut s = Shell::new(s.saved.last().cloned());
    s.send(Input::Today(5));
    s.tap(town::PLAY);
    assert_eq!(s.game.scene(), Scene::Square);
    s.visit(Resident::Lenivets);
    s.tap(town::DOOR);
    assert_eq!(s.game.lit().len(), 6);
}

#[test]
fn sleeping_town_answers_with_a_cricket_until_the_new_day() {
    let mut s = at_the_windows();
    put_out(&mut s, 0);
    let night = s.saved.last().cloned();
    for mut s in [s, Shell::new(night)] {
        s.send(Input::Today(5));
        s.log.clear();
        s.steps(20 * TITLE_HINT);
        assert_eq!(s.log, [], "ночью никто не зовёт");
        let before = s.game.life().clone();
        for _ in 0..3 {
            s.tap(town::NIGHT);
        }
        let cricket = |c: &Command| matches!(c, Command::Sound(x) if content::CRICKET.contains(x));
        assert!(s.log.len() == 3 && s.log.iter().all(cricket));
        assert_eq!(*s.game.life(), before);
        s.log.clear();
        s.send(Input::Today(6));
        assert_eq!(s.log, [Command::Music(Some(content::MUSIC_TITLE))]);
        s.steps(TITLE_HINT);
        assert!(s.lines()[0].starts_with("golub-zastavka"));
        s.tap(town::PLAY);
        assert_eq!(s.game.scene(), Scene::Square);
        assert_eq!(s.game.life().day.phase, Phase::Choosing);
    }
}

#[test]
fn play_button_at_night_starts_a_new_day_on_the_same_date() {
    let mut s = at_the_windows();
    put_out(&mut s, 0);
    let night = s.saved.last().cloned();
    let stamps = s.game.life().keep.clone();
    for mut s in [s, Shell::new(night)] {
        s.send(Input::Today(5));
        s.log.clear();
        s.tap(town::PLAY);
        assert_eq!(s.log[0], Command::Sound(content::PLAY));
        assert!(!s.log.contains(&Command::Music(Some(content::MUSIC_TITLE))));
        assert_eq!(s.game.scene(), Scene::Square);
        let life = s.game.life();
        assert_eq!(life.day.phase, Phase::Choosing);
        assert_eq!((life.day.date, life.day.games), (Some(5), 0));
        assert!(!life.day.letters.is_empty() && life.day.delivered.is_empty());
        assert_eq!(life.keep.days, stamps.days + 1);
        assert_eq!(life.keep.stamps, stamps.stamps);
        // Новый день записан: после закрытия игры ночь не возвращается.
        let mut s = Shell::new(s.saved.last().cloned());
        s.send(Input::Today(5));
        assert!(!s.game.asleep());
    }
}

#[test]
fn goodbye_plays_to_the_end_even_after_midnight() {
    let mut s = at_the_windows();
    put_out(&mut s, 3);
    s.send(Input::Today(6));
    put_out(&mut s, 0);
    assert_eq!(s.game.scene(), Scene::Title);
    assert_eq!(s.game.life().day.phase, Phase::Night);
    assert!(!s.game.asleep(), "утро уже наступило");
    s.tap(town::PLAY);
    assert_eq!(s.game.life().day.phase, Phase::Choosing);
}

#[test]
fn evening_that_does_not_load_still_ends_the_day_later() {
    let mut s = Shell::new(Some(at_sunset()));
    s.send(Input::Today(5));
    s.tap(town::PLAY);
    s.fail_scene = Some(Scene::House(Resident::Lenivets));
    s.house(Resident::Lenivets);
    if s.moving.is_some() {
        s.arrive();
    }
    assert_eq!(
        s.game.scene(),
        Scene::Evening,
        "окошки можно погасить и без комнаты"
    );
}

#[test]
fn album_opens_from_any_moment_of_the_day_and_changes_nothing() {
    for phase in [
        Phase::Choosing,
        Phase::Road(Resident::Kot),
        Phase::Free,
        Phase::Evening,
    ] {
        let mut snapshot = free_play();
        snapshot.life.day.date = Some(5);
        snapshot.life.day.phase = phase;
        snapshot.life.day.letters = vec![Resident::Enot, Resident::Belka];
        let mut s = Shell::new(Some(snapshot));
        s.send(Input::Today(5));
        s.tap(town::PLAY);
        let before = s.game.life().clone();
        s.tap(town::ALBUM);
        assert_eq!(s.game.scene(), Scene::Album);
        assert_eq!(*s.lines().last().unwrap(), "golub-albom");
        for t in s.game.targets().into_iter().skip(1) {
            let count = s.log.len();
            s.tap(t.id);
            assert!(s.log.len() > count, "место альбома молчит");
        }
        assert_eq!(s.game.hint(), None);
        s.steps(HINT);
        assert_eq!(s.game.hint(), Some(town::ALBUM_BACK));
        s.tap(town::ALBUM_BACK);
        assert_eq!(s.game.scene(), Scene::Square);
        assert_eq!(*s.game.life(), before);
    }
}

#[test]
fn gift_is_wrapped_only_until_the_pigeon_shows_it() {
    let mut snapshot = free_play();
    snapshot.life.keep.gifts[Resident::Kot.index()] = 1;
    snapshot.life.day.date = Some(5);
    snapshot.life.day.reward = Some(Reward {
        who: Resident::Kot,
        letter: true,
        gift: true,
        next: Phase::Free,
    });
    let mut s = Shell::with_voice(Some(snapshot));
    s.send(Input::Today(5));
    s.tap(town::PLAY);
    assert_eq!(s.game.wrapped(), Some(Resident::Kot));
    // Голубя перебили: ушли в альбом. Подарок уже стоит на площади.
    s.tap(town::ALBUM);
    s.tap(town::ALBUM_BACK);
    assert_eq!(s.game.wrapped(), None);
}

#[test]
fn corner_button_and_a_letter_do_not_steal_the_gift() {
    for button in [true, false] {
        let mut snapshot = free_play();
        snapshot.life.keep.gifts[Resident::Kot.index()] = 1;
        snapshot.life.day.date = Some(5);
        snapshot.life.day.letters = vec![Resident::Belka];
        snapshot.life.day.reward = Some(Reward {
            who: Resident::Kot,
            letter: true,
            gift: true,
            next: Phase::Choosing,
        });
        let mut s = Shell::with_voice(Some(snapshot));
        s.send(Input::Today(5));
        s.tap(town::PLAY);
        assert!(s.lines().last().unwrap().starts_with("golub-marka"));
        s.tap(if button {
            town::CORNER
        } else {
            town::letter_target(Resident::Belka)
        });
        while s.speaking.is_some() {
            s.hush();
        }
        assert!(s.log.contains(&Command::React(Actor::Gift(Resident::Kot))));
        assert_eq!(s.game.wrapped(), None);
    }
}

/// Взрослый: пауза, настройка, возврат. Сбросы приходят уже после возврата.
fn adult(s: &mut Shell, act: Parent) {
    s.send(Input::Pause);
    s.send(Input::Resume);
    s.send(Input::Parent(act));
}

#[test]
fn letters_and_volume_are_kept_and_never_leave_their_limits() {
    let mut s = Shell::on_square();
    s.send(Input::Pause);
    for (n, kept) in [(0, 1), (2, 2), (9, 3)] {
        s.send(Input::Parent(Parent::Letters(n)));
        assert_eq!(s.saved.last().unwrap().life.settings.letters, kept);
    }
    for c in [Channel::Voice, Channel::Music, Channel::Effects] {
        for (n, kept) in [(0, 0), (3, 3), (200, LOUDEST)] {
            s.send(Input::Parent(Parent::Volume(c, n)));
            assert_eq!(s.saved.last().unwrap().life.settings.volume(c), kept);
        }
    }
}

/// Взрослый поставил игру, сразу убавил музыку и вышел.
#[test]
fn settings_made_before_the_first_play_are_kept_and_the_pigeon_still_introduces_himself() {
    for reset in [false, true] {
        let mut s = Shell::with_voice(None);
        if reset {
            s.tap(town::PLAY);
            adult(&mut s, Parent::ResetGame);
        }
        s.hush();
        s.send(Input::Pause);
        s.send(Input::Parent(Parent::Volume(Channel::Music, 0)));
        assert_eq!(s.saved.last().unwrap().life.settings.music, 0);
        s.send(Input::Parent(Parent::Volume(Channel::Music, LOUDEST)));
        let kept = s.saved.last().cloned().unwrap();
        assert_eq!(kept.life.settings.music, LOUDEST, "обычная громкость тоже");
        let again = Shell::with_voice(Some(kept));
        assert_eq!(again.lines(), ["golub-znakomstvo"]);
    }
}

#[test]
fn letters_added_in_free_play_are_offered_at_once() {
    let mut snapshot = free_play();
    snapshot.life.settings.letters = 1;
    snapshot.life.day.date = Some(5);
    snapshot.life.day.delivered = vec![Resident::Kot];
    snapshot.life.day.games = 1;
    for in_album in [false, true] {
        let mut s = Shell::new(Some(snapshot.clone()));
        s.send(Input::Today(5));
        s.tap(town::PLAY);
        if in_album {
            s.tap(town::ALBUM);
        }
        s.send(Input::Pause);
        s.send(Input::Parent(Parent::Letters(3)));
        assert_eq!(s.game.life().day.phase, Phase::Free);
        s.send(Input::Resume);
        if in_album {
            s.tap(town::ALBUM_BACK);
        }
        assert_eq!(s.game.life().day.phase, Phase::Choosing);
        assert!(s.log.contains(&Command::React(Actor::Envelopes)));
        assert_eq!(s.saved.last().unwrap().life.day.phase, Phase::Choosing);
        // Ничего не прибавили: конверты не появляются из ниоткуда.
        let mut same = Shell::new(Some(snapshot.clone()));
        same.send(Input::Today(5));
        same.tap(town::PLAY);
        adult(&mut same, Parent::Volume(Channel::Music, 2));
        assert_eq!(same.game.life().day.phase, Phase::Free);
    }
}

#[test]
fn morning_met_in_the_album_begins_with_the_music_of_the_day() {
    let mut snapshot = at_sunset();
    snapshot.life.day.date = Some(5);
    let mut s = Shell::new(Some(snapshot));
    s.send(Input::Today(5));
    s.tap(town::PLAY);
    s.tap(town::ALBUM);
    s.send(Input::Today(6));
    s.tap(town::ALBUM_BACK);
    let last = s.log.iter().rfind(|c| matches!(c, Command::Music(_)));
    assert_eq!(last, Some(&Command::Music(Some(content::MUSIC_SQUARE))));
}

#[test]
fn road_with_a_letter_has_its_own_music_while_someone_sits_in_the_corner() {
    let mut s = mischief(Resident::Enot);
    s.game.life.day.phase = Phase::Choosing;
    s.game.life.day.letters = vec![Resident::Kot];
    until(&mut s, Some(State::Waits));
    s.tap(town::CORNER);
    until(&mut s, Some(State::Objected));
    s.tap(town::CORNER);
    until(&mut s, Some(State::InCorner));
    s.log.clear();
    s.tap(town::letter_target(Resident::Kot));
    let square = Command::Music(Some(content::MUSIC_SQUARE));
    assert!(s.log.contains(&square), "{:?}", s.log);
}

#[test]
fn adult_wakes_the_sleeping_town_even_when_the_clock_went_back() {
    let mut snapshot = at_sunset();
    snapshot.life.day.phase = Phase::Night;
    snapshot.life.day.date = Some(900);
    let mut s = Shell::new(Some(snapshot));
    s.send(Input::Today(5));
    s.tap(town::NIGHT);
    assert_eq!(s.game.scene(), Scene::Title);
    adult(&mut s, Parent::Wake);
    assert!(!s.game.asleep());
    s.tap(town::PLAY);
    assert_eq!(s.game.life().day.phase, Phase::Choosing);
    assert_eq!(s.game.life().day.date, Some(5));
    // Днём будить некого.
    let before = s.game.life().clone();
    adult(&mut s, Parent::Wake);
    assert_eq!(*s.game.life(), before);
}

#[test]
fn reset_of_the_day_keeps_stamps_and_reset_of_the_game_keeps_nothing() {
    let mut snapshot = free_play();
    snapshot.life.day.date = Some(5);
    snapshot.life.day.games = 2;
    snapshot.life.keep.stamps[1] = 4;
    snapshot.life.settings.music = 1;
    let circles = &mut snapshot.life.keep.circles;
    for r in Resident::ALL {
        circles.pass(r, 1);
    }
    assert_eq!(circles.new_game(Resident::Kot), None, "сегодня уже играли");
    for act in [Parent::ResetDay, Parent::ResetGame] {
        let mut s = Shell::new(Some(snapshot.clone()));
        s.send(Input::Today(5));
        s.tap(town::PLAY);
        s.log.clear();
        adult(&mut s, act);
        let both = |c: &Command| matches!(c, Command::Save { both: true, .. });
        assert!(s.log.iter().any(both), "переписываются оба файла");
        let day = act == Parent::ResetDay;
        let place = if day { Scene::Square } else { Scene::Title };
        assert_eq!(s.game.scene(), place);
        let life = s.game.life();
        assert_eq!(life.day.games, 0);
        assert_eq!(life.keep.stamps[1], if day { 4 } else { 0 });
        assert_eq!(life.settings.music, if day { 1 } else { LOUDEST });
        assert_eq!(life.keep.first_day_over, day);
        let new = life.keep.circles.new_game(Resident::Kot);
        assert_eq!(new, Some(if day { 2 } else { 1 }), "новый день, новая игра");
        // День заново начинается, как любое утро, с шалости. Самый первый без неё.
        assert_eq!(life.day.prank.is_some(), day);
        let kept = s.saved.last().unwrap();
        assert_eq!(kept.life.keep.stamps, life.keep.stamps);
        s.log.clear();
        s.tap(if day { town::BELL } else { town::PLAY });
        assert_eq!(s.game.scene(), Scene::Square);
        assert!(!s.log.iter().any(both), "оба файла переписываются один раз");
    }
}

#[test]
fn failed_rewrite_after_a_reset_is_tried_again() {
    let mut s = Shell::on_square();
    s.fail_save = true;
    adult(&mut s, Parent::ResetDay);
    s.fail_save = false;
    s.log.clear();
    s.tap(town::ALBUM);
    s.tap(town::ALBUM_BACK);
    assert!(s
        .log
        .iter()
        .any(|c| matches!(c, Command::Save { both: true, .. })));
}
