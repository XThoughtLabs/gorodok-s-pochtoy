//! Задания в домиках: чистые правила по договору игр ([`contract::Game`]).
//!
//! У задания три раунда. Раунд строится из зерна задания, поэтому после перезапуска он
//! начинается заново с теми же данными. Что при этом звучит, решает [`crate::game`].

pub mod gears;
pub mod hide;
pub mod nuts;
pub mod pie;

use crate::content::Resident;
use contract::rng::Xorshift32;
use contract::{codes, Action, Event, Game, Rng, Status, Target, TargetId};
use contract::{Shape, Trigger, STEPS_PER_SECOND};

/// Раундов в каждом задании.
pub const ROUNDS: u8 = 3;
/// Пауза после раунда: видно, что получилось, и хозяин успевает порадоваться.
const REST: u32 = 5 * STEPS_PER_SECOND / 2;
/// После стольких промахов подряд показывается подсказка.
const MISSES: u8 = 2;

/// Предмет взят; число это его вид или размер.
pub const TAKEN: &str = "predmet-vzyat";
/// Нажато место, а в руке ничего нет.
pub const EMPTY_HAND: &str = "ruka-pusta";
/// Подсказка после двух промахов подряд.
pub const HINT: &str = "podskazka";
/// Начался следующий раунд.
pub const NEXT_ROUND: &str = "novyy-raund";
/// Куст с кузнечиком дрогнул.
pub const RUSTLE: &str = "kust-drozhit";

const FIRST_ITEM: u32 = 100;
const FIRST_PLACE: u32 = 200;

/// Цель «предмет»: его берут.
pub fn item(i: usize) -> TargetId {
    TargetId(FIRST_ITEM + i as u32)
}

/// Можно ли это взять и потянуть.
pub fn is_item(id: TargetId) -> bool {
    (FIRST_ITEM..FIRST_PLACE).contains(&id.0)
}

/// Цель «место»: туда кладут.
pub fn place(i: usize) -> TargetId {
    TargetId(FIRST_PLACE + i as u32)
}

fn index(id: TargetId, first: u32, count: usize) -> Option<usize> {
    let i = id.0.checked_sub(first)? as usize;
    (i < count).then_some(i)
}

fn item_index(id: TargetId, count: usize) -> Option<usize> {
    index(id, FIRST_ITEM, count)
}

fn place_index(id: TargetId, count: usize) -> Option<usize> {
    index(id, FIRST_PLACE, count)
}

/// Прямоугольная цель по середине и размеру.
fn target(id: TargetId, (cx, cy): (i32, i32), w: i32, h: i32) -> Target {
    Target {
        id,
        shape: Shape::Rect {
            x: cx - w / 2,
            y: cy - h / 2,
            w,
            h,
        },
        trigger: Trigger::OnRelease,
    }
}

fn shuffle<T>(list: &mut [T], rng: &mut dyn Rng) {
    for i in (1..list.len()).rev() {
        list.swap(i, rng.below(i as u32 + 1) as usize);
    }
}

/// Чем кончилась пауза после раунда.
enum Turn {
    Next,
    Finished,
}

/// Общее для всех заданий: номер раунда, пауза между раундами, промахи подряд.
#[derive(Clone, Debug)]
struct Rounds {
    seed: u32,
    round: u8,
    rest: Option<u32>,
    misses: u8,
    hints: u32,
    finished: bool,
}

impl Rounds {
    fn new(round: u8) -> Rounds {
        Rounds {
            seed: 0,
            round: round.min(ROUNDS - 1),
            rest: None,
            misses: 0,
            hints: 0,
            finished: false,
        }
    }

    /// Генератор, который уже прошёл все прежние раунды: `skip` тратит столько же чисел,
    /// сколько тратит один раунд.
    fn deal<T>(&self, mut one: impl FnMut(&mut dyn Rng, Option<T>) -> T) -> T {
        let mut rng = Xorshift32::new(self.seed);
        let mut round = one(&mut rng, None);
        for _ in 0..self.round {
            round = one(&mut rng, Some(round));
        }
        round
    }

    /// Можно ли сейчас что-то делать.
    fn live(&self) -> bool {
        self.rest.is_none() && !self.finished
    }

    fn hit(&mut self) {
        self.misses = 0;
    }

    /// Промах. `true`, если пора подсказать.
    fn miss(&mut self) -> bool {
        self.misses += 1;
        let hint = self.misses >= MISSES;
        if hint {
            self.misses = 0;
            self.hints += 1;
        }
        hint
    }

    fn done(&mut self) -> Event {
        self.rest = Some(REST);
        Event::with(codes::ROUND_DONE, self.round as i32 + 1)
    }

    fn step(&mut self) -> Option<Turn> {
        let left = self.rest.as_mut()?;
        *left -= 1;
        if *left > 0 {
            return None;
        }
        self.rest = None;
        if self.round + 1 == ROUNDS {
            self.finished = true;
            Some(Turn::Finished)
        } else {
            self.round += 1;
            Some(Turn::Next)
        }
    }

    fn status(&self) -> Status {
        if self.finished {
            Status::Finished {
                hints_after_misses: self.hints,
            }
        } else {
            Status::Running
        }
    }
}

/// Событие промаха: обычное или уже с подсказкой.
fn missed(hint: bool, value: i32) -> Event {
    Event::with(if hint { HINT } else { codes::SOFT_MISS }, value)
}

/// Задание одного из хозяев.
#[derive(Clone, Debug)]
pub enum Task {
    Hide(hide::Hide),
    Nuts(nuts::Nuts),
    Gears(gears::Gears),
    Pie(pie::Pie),
}

/// Одно и то же действие с любым заданием.
macro_rules! each {
    ($task:expr, $t:ident => $what:expr) => {
        match $task {
            Task::Hide($t) => $what,
            Task::Nuts($t) => $what,
            Task::Gears($t) => $what,
            Task::Pie($t) => $what,
        }
    };
}

/// Сколько ступеней сложности у задания этого хозяина; ноль, если задания нет. Задание
/// Дракончика это его аркада, полёт на шаре.
pub fn steps_of(r: Resident) -> u8 {
    match r {
        Resident::Enot | Resident::Belka | Resident::Yozh | Resident::Drakonchik => 3,
        Resident::Kot => 4,
        Resident::Lenivets => 0,
    }
}

impl Task {
    /// Начинает задание хозяина с нужного раунда. `None`, если в комнате делать нечего:
    /// Дракончик зовёт летать, а Ленивец днём спит.
    pub fn new(r: Resident, difficulty: u8, seed: u32, round: u8) -> Option<Task> {
        let mut task = match r {
            Resident::Enot => Task::Hide(hide::Hide::new(round)),
            Resident::Belka => Task::Nuts(nuts::Nuts::new(round)),
            Resident::Yozh => Task::Gears(gears::Gears::new(round)),
            Resident::Kot => Task::Pie(pie::Pie::new(round)),
            Resident::Drakonchik | Resident::Lenivets => return None,
        };
        let mut rng = Xorshift32::new(seed);
        each!(&mut task, t => t.start(difficulty, "", &mut rng));
        Some(task)
    }

    pub fn act(&mut self, action: Action) -> Vec<Event> {
        // Случай задан зерном, в ходе раунда жребия нет.
        each!(self, t => t.act(action, &mut Xorshift32::new(1)))
    }

    pub fn step(&mut self) -> Vec<Event> {
        each!(self, t => t.step(&mut Xorshift32::new(1)))
    }

    pub fn targets(&self) -> Vec<Target> {
        each!(self, t => t.targets())
    }

    pub fn hint(&self) -> Option<TargetId> {
        each!(self, t => t.hint())
    }

    /// Сколько раз после промахов пришлось подсказывать.
    pub fn hints_after_misses(&self) -> u32 {
        each!(self, t => t.rounds.hints)
    }

    pub fn status(&self) -> Status {
        each!(self, t => t.status())
    }

    pub fn round(&self) -> u8 {
        each!(self, t => t.rounds.round)
    }

    /// Лежит ли у ребёнка в руке взятый предмет.
    pub fn holding(&self) -> bool {
        match self {
            Task::Hide(_) => false,
            Task::Nuts(t) => t.view().held.is_some(),
            Task::Gears(t) => t.view().held.is_some(),
            Task::Pie(t) => t.view().held,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town;
    use contract::check_targets;

    pub const HOSTS: [Resident; 4] = [
        Resident::Enot,
        Resident::Belka,
        Resident::Yozh,
        Resident::Kot,
    ];

    fn every() -> impl Iterator<Item = (Resident, u8, u32)> {
        HOSTS.into_iter().flat_map(|r| {
            (0..steps_of(r)).flat_map(move |d| (1..40).map(move |seed| (r, d, seed * 7919)))
        })
    }

    fn wait(task: &mut Task) -> Vec<Event> {
        let mut seen = Vec::new();
        for _ in 0..=REST {
            seen.extend(task.step());
        }
        seen
    }

    /// Проходит задание по его же подсказкам; возвращает коды событий.
    fn play(task: &mut Task) -> Vec<&'static str> {
        let mut seen = Vec::new();
        for _ in 0..200 {
            if task.status() != Status::Running {
                break;
            }
            match task.hint() {
                Some(id) => {
                    assert!(task.targets().iter().any(|t| t.id == id), "{id:?}");
                    seen.extend(task.act(Action::Target(id)));
                }
                None => seen.extend(wait(task)),
            }
        }
        seen.iter().map(|e| e.code).collect()
    }

    #[test]
    fn hints_alone_lead_to_the_end_in_three_rounds_without_a_miss() {
        for (r, d, seed) in every() {
            let mut task = Task::new(r, d, seed, 0).unwrap();
            let seen = play(&mut task);
            let count = |code| seen.iter().filter(|c| **c == code).count();
            assert_eq!(
                task.status(),
                Status::Finished {
                    hints_after_misses: 0
                },
                "{r:?} {d} {seed}"
            );
            assert_eq!(count(codes::ROUND_DONE), 3);
            assert_eq!(count(NEXT_ROUND), 2);
            assert_eq!(count(codes::FINISHED), 1);
            assert_eq!(count(codes::SOFT_MISS) + count(HINT), 0);
            assert!(task.targets().is_empty() && task.hint().is_none());
            assert!(task.step().is_empty(), "после конца тихо");
        }
    }

    #[test]
    fn targets_with_the_door_and_the_host_follow_the_size_rule_at_every_moment() {
        for (r, d, seed) in every() {
            let mut task = Task::new(r, d, seed, 0).unwrap();
            while task.status() == Status::Running {
                let mut all = town::room_targets(r);
                all.extend(task.targets());
                assert_eq!(check_targets(&all), Ok(()), "{r:?} {d} {seed}");
                match task.hint() {
                    Some(id) => drop(task.act(Action::Target(id))),
                    None => drop(wait(&mut task)),
                }
            }
        }
    }

    /// Описание раунда без того, что ребёнок уже сделал.
    fn dealt(task: &Task) -> String {
        match task {
            Task::Hide(t) => format!("{} {}", t.view().bushes.len(), t.view().secret),
            Task::Nuts(t) => {
                let v = t.view();
                let kinds: Vec<u8> = v.nuts.iter().map(|n| n.kind).collect();
                format!("{kinds:?} {:?}", v.baskets)
            }
            Task::Gears(t) => {
                let v = t.view();
                let sizes: Vec<u8> = v.gears.iter().map(|g| g.size).collect();
                format!("{sizes:?} {:?}", v.sockets)
            }
            Task::Pie(t) => {
                let who: Vec<_> = t.view().guests.iter().map(|g| g.who).collect();
                format!("{who:?}")
            }
        }
    }

    #[test]
    fn restart_deals_the_same_round_again() {
        for (r, d, seed) in every() {
            let mut task = Task::new(r, d, seed, 0).unwrap();
            for round in 0..ROUNDS {
                let again = Task::new(r, d, seed, round).unwrap();
                assert_eq!(dealt(&again), dealt(&task), "{r:?} {d} {seed} {round}");
                assert_eq!(again.round(), round);
                while task.round() == round && task.status() == Status::Running {
                    match task.hint() {
                        Some(id) => drop(task.act(Action::Target(id))),
                        None => drop(wait(&mut task)),
                    }
                }
            }
        }
    }

    #[test]
    fn two_misses_in_a_row_give_a_hint_and_nothing_is_ever_lost() {
        for (r, d, seed) in every() {
            let mut task = Task::new(r, d, seed, 0).unwrap();
            let mut taps = 0u32;
            let mut rng = Xorshift32::new(seed);
            let mut row = 0;
            let mut hints = 0;
            // Нажимаем куда попало: задание всё равно кончается, подсказка приходит ровно
            // на втором промахе подряд.
            while task.status() == Status::Running {
                let all = task.targets();
                if all.is_empty() {
                    wait(&mut task);
                    continue;
                }
                taps += 1;
                assert!(taps < 5000, "{r:?} {d} {seed}: не кончается");
                let id = all[rng.below(all.len() as u32) as usize].id;
                for e in task.act(Action::Target(id)) {
                    match e.code {
                        codes::SOFT_MISS => {
                            row += 1;
                            assert_eq!(row, 1);
                        }
                        HINT => {
                            assert_eq!(row, 1);
                            row = 0;
                            hints += 1;
                        }
                        codes::CORRECT => row = 0,
                        _ => {}
                    }
                }
            }
            assert_eq!(
                task.status(),
                Status::Finished {
                    hints_after_misses: hints
                }
            );
        }
    }

    #[test]
    fn carrying_by_finger_is_the_same_as_two_taps() {
        for (r, d, seed) in every().filter(|(r, ..)| *r != Resident::Enot) {
            let mut tapped = Task::new(r, d, seed, 0).unwrap();
            let mut carried = tapped.clone();
            while tapped.status() == Status::Running {
                let Some(from) = tapped.hint() else {
                    wait(&mut tapped);
                    wait(&mut carried);
                    continue;
                };
                let mut seen = tapped.act(Action::Target(from));
                assert!(tapped.holding());
                let to = tapped.hint().unwrap();
                seen.extend(tapped.act(Action::Target(to)));
                assert_eq!(carried.act(Action::Transfer { from, to }), seen);
            }
            assert_eq!(carried.status(), tapped.status());
        }
    }
}
