//! Дом: хозяин встречает, просит о помощи, задание идёт, марка летит в альбом.

use super::*;
use crate::tasks;
use contract::{codes, Event, Status};

/// Нажатия на одного героя подряд: кто, сколько, когда было последнее.
type Pokes = Option<(Speaker, u32, u64)>;

/// Что чинит Ёж: окончание реплик и звук починенной вещи.
const REPAIRS: [(&str, content::Turn); 3] = [
    ("fontan", content::FOUNTAIN_FIXED),
    ("karusel", content::CAROUSEL_FIXED),
    ("chasy", content::CLOCK_FIXED),
];

impl Game {
    /// Задание хозяина: новое или прерванное.
    pub(super) fn start_task(&mut self, r: Resident) -> Option<Task> {
        let t = self.life.enter(r)?;
        let step = self.life.keep.levels[r.index()].step;
        Task::new(r, step, t.seed, t.round)
    }

    /// Какую вещь Ёж чинит сейчас: 0 фонтан, 1 карусель, 2 часы.
    pub fn repair(&self) -> usize {
        // Пройденное задание уже посчитано.
        let passed = self.done.is_some() as u8;
        self.life.keep.repairs.wrapping_sub(passed) as usize % REPAIRS.len()
    }

    /// Просьба о помощи.
    fn request(&self, r: Resident) -> String {
        match r {
            Resident::Yozh => format!("yozh-prosba-{}", REPAIRS[self.repair()].0),
            _ => format!("{}-prosba", r.code()),
        }
    }

    pub(super) fn host_greets(&mut self, r: Resident, out: &mut Vec<Command>) {
        let started = self.life.day.task;
        if started.is_some_and(|t| t.letter) {
            self.sound(content::LETTER_OPENED, out);
            self.say(&format!("{}-pismo", r.code()), None, out);
        } else {
            self.say(&format!("{}-gosti", r.code()), None, out);
        }
        if self.task.is_some() {
            let request = self.request(r);
            self.then(&request);
        }
    }

    pub(super) fn house_hint(&self) -> Option<TargetId> {
        if !self.pointing {
            return None;
        }
        match &self.task {
            Some(t) if t.status() == Status::Running => t.hint(),
            _ => Some(town::DOOR),
        }
    }

    /// Подсказка после долгой тишины: слова голубя и рука.
    pub(super) fn house_reminder(&mut self, r: Resident, out: &mut Vec<Command>) {
        self.pointing = true;
        self.sound(content::HINT, out);
        if self
            .task
            .as_ref()
            .is_some_and(|t| t.status() == Status::Running)
        {
            self.help(r, out);
        }
    }

    /// Голубь подсказывает, что делать дальше.
    fn help(&mut self, r: Resident, out: &mut Vec<Command>) {
        let holding = self.task.as_ref().is_some_and(Task::holding);
        let next = if holding { 2 } else { 1 };
        match r {
            Resident::Enot => self.say("golub-kuznechik", None, out),
            Resident::Belka => self.say(&format!("golub-orehi-{next}"), None, out),
            Resident::Yozh => self.say(&format!("golub-shesterenka-{next}"), None, out),
            Resident::Kot => self.say(&format!("golub-pirog-{next}"), None, out),
            Resident::Drakonchik | Resident::Lenivets => {}
        }
    }

    pub(super) fn act_in_house(
        &mut self,
        r: Resident,
        id: TargetId,
        before: Pokes,
        out: &mut Vec<Command>,
    ) {
        match id {
            town::DOOR if self.leaving => self.open(Scene::Square, out),
            town::DOOR => {
                out.push(Command::React(Actor::Resident(r)));
                out.push(Command::Sound(content::DOOR));
                self.leaving = true;
                // Просьба, которая ещё ждёт, уезжающему уже не нужна.
                out.extend(self.speech.clear().map(Command::Cancel));
                self.say(&format!("{}-poka", r.code()), None, out);
            }
            town::HOST => {
                self.pokes = before;
                self.poke(Speaker::Resident(r), r.note(), None, out);
            }
            _ => self.play(Action::Target(id), out),
        }
    }

    /// Действие в задании.
    pub(super) fn play(&mut self, action: Action, out: &mut Vec<Command>) {
        let Scene::House(r) = self.scene else { return };
        let events = self.task.as_mut().map(|t| t.act(action));
        if events.as_ref().is_some_and(|e| !e.is_empty()) {
            // Ребёнок передумал уезжать.
            self.leaving = false;
        }
        for e in events.unwrap_or_default() {
            self.task_event(r, e, out);
        }
    }

    pub(super) fn task_step(&mut self, out: &mut Vec<Command>) {
        let Scene::House(r) = self.scene else { return };
        let events = self.task.as_mut().map(Task::step);
        for e in events.unwrap_or_default() {
            self.task_event(r, e, out);
        }
    }

    /// Переводит событие задания в звуки, слова и движения.
    fn task_event(&mut self, r: Resident, e: Event, out: &mut Vec<Command>) {
        let who = r.code();
        let i = e.value.max(0) as usize;
        match e.code {
            tasks::TAKEN => {
                self.sound(content::TAKEN, out);
            }
            tasks::EMPTY_HAND => {
                self.sound(content::NOT_NOW, out);
                self.pointing = true;
                self.help(r, out);
            }
            tasks::RUSTLE => {
                // Кузнечик не перебивает тех, кто говорит, но куст дрожит всегда.
                if self.speech.quiet() {
                    self.sound(content::GRASSHOPPER, out);
                }
            }
            codes::CORRECT => {
                out.push(Command::React(Actor::Thing(match r {
                    Resident::Kot => tasks::place(i.saturating_sub(1)),
                    _ => tasks::item(i),
                })));
                let sounds = match r {
                    Resident::Enot => content::GRASSHOPPER,
                    Resident::Belka => content::NUT,
                    Resident::Yozh => content::GEAR,
                    _ => content::YUM,
                };
                self.sound(sounds, out);
                match r {
                    Resident::Kot => self.say(&format!("kot-schet-{i}"), None, out),
                    _ => self.say(&format!("{who}-uspeh"), None, out),
                }
            }
            codes::SOFT_MISS | tasks::HINT => self.missed(r, e, out),
            codes::ROUND_DONE => {
                out.push(Command::React(Actor::Round));
                out.push(Command::React(Actor::Resident(r)));
                self.sound(content::ROUND, out);
                match r {
                    Resident::Kot => self.then("kot-uspeh"),
                    Resident::Yozh => self.sound(content::MECHANISM, out),
                    _ => {}
                }
            }
            tasks::NEXT_ROUND => {
                if let (Some(t), Some(task)) = (&mut self.life.day.task, &self.task) {
                    t.round = task.round();
                }
                self.then(&format!("{who}-raund"));
                self.save(out);
            }
            codes::FINISHED => self.finished_task(r, out),
            _ => {}
        }
    }

    /// Промах: предмет катится назад, хозяин не ругает, а подсказывает.
    fn missed(&mut self, r: Resident, e: Event, out: &mut Vec<Command>) {
        if r == Resident::Enot {
            self.sound(content::BUSH, out);
            let bush = tasks::item(e.value.max(0) as usize);
            out.push(Command::React(Actor::Thing(bush)));
        } else {
            self.sound(content::MISS, out);
        }
        if e.code == tasks::HINT {
            self.pointing = true;
            self.sound(content::HINT, out);
            self.help(r, out);
            return;
        }
        match r {
            Resident::Yozh if e.value > 0 => self.say("yozh-mimo-bolshaya", None, out),
            Resident::Yozh => self.say("yozh-mimo-malenkaya", None, out),
            _ => self.say(&format!("{}-mimo", r.code()), None, out),
        }
    }

    /// Задание пройдено. Доставка, марка, подарок и счёт игр уходят в одну запись.
    fn finished_task(&mut self, r: Resident, out: &mut Vec<Command>) {
        let hints = match self.task.as_ref().map(Task::status) {
            Some(Status::Finished { hints_after_misses }) => hints_after_misses,
            _ => 0,
        };
        let (repair, fixed) = REPAIRS[self.repair()];
        self.done = self.life.finish(hints);
        self.save(out);
        out.push(Command::React(Actor::Resident(r)));
        if r == Resident::Yozh {
            self.sound(fixed, out);
            self.say(&format!("yozh-gotovo-{repair}"), None, out);
            self.then("yozh-spasibo");
        } else {
            self.say(&format!("{}-spasibo", r.code()), None, out);
        }
        if self.done.is_some_and(|d| d.letter) {
            out.push(Command::Music(Some(content::MUSIC_REWARD)));
            self.stamp_told = false;
            self.then_show("golub-marka", Cue::Stamp(r));
        }
    }
}
