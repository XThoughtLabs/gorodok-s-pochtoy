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
            // Без письма Дракончик не просит о помощи, а зовёт полетать.
            Resident::Drakonchik if self.life.day.task.is_some_and(|t| !t.letter) => {
                "drakonchik-poigraem".to_string()
            }
            _ => format!("{}-prosba", r.code()),
        }
    }

    pub(super) fn host_greets(&mut self, r: Resident, out: &mut Vec<Command>) {
        if std::mem::take(&mut self.back_to_shelf) {
            // Полка уже стоит, выбирать можно молча.
            return;
        }
        if self.done.is_some() {
            // Вернулись из полёта с искорками.
            self.thank(r, out);
            return;
        }
        if r == Resident::Lenivets {
            // Вечером: сначала можно пройти по подушкам, а можно сразу к окошкам.
            self.say("lenivets-vstrecha", None, out);
            self.then_show(&self.invitation(r), Cue::Ticket);
            return;
        }
        let started = self.life.day.task;
        if self.came_from == Scene::Arcade(Play::first(r)) {
            // Полёт прервали: здороваться второй раз незачем.
        } else if started.is_some_and(|t| t.letter) {
            self.sound(content::LETTER_OPENED, out);
            self.say(&format!("{}-pismo", r.code()), None, out);
        } else {
            self.say(&format!("{}-gosti", r.code()), None, out);
        }
        if started.is_none() {
            return;
        }
        let request = self.request(r);
        if self.task.is_some() {
            self.then(&request);
        } else {
            self.then_show(&request, Cue::Ticket);
        }
    }

    /// Картинка аркады появляется вместе со словами хозяина.
    pub(super) fn show_ticket(&mut self, out: &mut Vec<Command>) {
        if !std::mem::replace(&mut self.ticket, true) {
            out.push(Command::React(Actor::Ticket));
        }
    }

    pub(super) fn house_hint(&self) -> Option<TargetId> {
        if !self.pointing {
            return None;
        }
        if let Some(t) = self.task.as_ref().filter(|t| t.status() == Status::Running) {
            return t.hint();
        }
        match self.scene {
            // Об игре по желанию рука напоминает один раз, потом показывает на дверь.
            _ if self.ticket && self.life.day.task.is_some() => Some(town::TICKET),
            Scene::House(r) if self.shelf() && self.ticket_reminders == 1 => {
                let locked = self.shelf_big(r).1 == Slot::Locked;
                Some(if locked { town::DOOR } else { town::TICKET })
            }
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
        } else if self.task.is_none() && self.life.day.task.is_some() {
            let request = self.request(r);
            self.then_show(&request, Cue::Ticket);
        } else if self.ticket {
            // Зовёт хозяин один раз за заход, дальше напоминает только рука.
            self.ticket_reminders += 1;
        }
    }

    /// Голубь подсказывает, что делать дальше.
    fn help(&mut self, r: Resident, out: &mut Vec<Command>) {
        let holding = self.task.as_ref().is_some_and(Task::holding);
        let next = if holding { 2 } else { 1 };
        match r {
            Resident::Enot => self.say_once("golub-kuznechik", out),
            Resident::Belka => self.say_once(&format!("golub-orehi-{next}"), out),
            Resident::Yozh => self.say_once(&format!("golub-shesterenka-{next}"), out),
            Resident::Kot => self.say_once(&format!("golub-pirog-{next}"), out),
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
            town::DOOR if self.leaving => self.leave_house(out),
            town::DOOR => {
                out.push(Command::React(Actor::Resident(r)));
                self.sound(content::DOOR_OPENED, out);
                self.leaving = true;
                // Просьба, которая ещё ждёт, уезжающему уже не нужна.
                out.extend(self.speech.clear().map(Command::Cancel));
                self.say(&format!("{}-poka", r.code()), None, out);
            }
            town::HOST => {
                self.pokes = before;
                self.poke(Speaker::Resident(r), r.note(), None, out);
            }
            town::TICKET if !self.shelf() => self.open(Scene::Arcade(Play::first(r)), out),
            town::TICKET => self.act_on_shelf(self.shelf_big(r).0, id, out),
            TargetId(n) if self.shelf() => {
                let number = n.saturating_sub(town::SHELF) as u8;
                self.act_on_shelf(Play::new(r, number), id, out);
            }
            _ => self.play(Action::Target(id), out),
        }
    }

    pub(super) fn leave_house(&mut self, out: &mut Vec<Command>) {
        let Scene::House(r) = self.scene else { return };
        self.open(self.way_out(r), out);
    }

    /// Действие в задании.
    pub(super) fn play(&mut self, action: Action, out: &mut Vec<Command>) {
        let Scene::House(r) = self.scene else { return };
        let at = match action {
            Action::Target(id) | Action::Transfer { to: id, .. } => id,
        };
        let events = self.task.as_mut().map(|t| t.act(action));
        if events.as_ref().is_some_and(|e| !e.is_empty()) {
            // Ребёнок передумал уезжать.
            self.leaving = false;
        }
        for e in events.unwrap_or_default() {
            self.task_event(r, e, Some(at), out);
        }
    }

    pub(super) fn task_step(&mut self, out: &mut Vec<Command>) {
        let Scene::House(r) = self.scene else { return };
        if self.leaving {
            // Хозяин прощается: новый раунд и «Поиграем?» его не перебивают.
            return;
        }
        let events = self.task.as_mut().map(Task::step);
        for e in events.unwrap_or_default() {
            self.task_event(r, e, None, out);
        }
    }

    /// Переводит событие задания в звуки, слова и движения. `at` это место, которое нажали.
    fn task_event(&mut self, r: Resident, e: Event, at: Option<TargetId>, out: &mut Vec<Command>) {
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
                out.push(Command::React(Actor::Thing(match (r, at) {
                    // У Кота число это сколько гостей уже с пирогом, а рад тот, кому дали.
                    (Resident::Kot, Some(guest)) => guest,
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
                if i == tasks::ROUNDS as usize {
                    // Засчитано сразу: дверь и закрытие игры награду уже не отнимут.
                    let hints = self.task.as_ref().map_or(0, Task::hints_after_misses);
                    self.count_task(r, hints, out);
                }
            }
            tasks::NEXT_ROUND => {
                if let (Some(t), Some(task)) = (&mut self.life.day.task, &self.task) {
                    t.round = task.round();
                }
                self.then(&format!("{who}-raund"));
                self.save(out);
            }
            codes::FINISHED => self.thank(r, out),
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
            self.sound(content::ROLLS_BACK, out);
        }
        if e.code == tasks::HINT {
            self.pointing = true;
            self.sound(content::HINT, out);
            self.help(r, out);
            return;
        }
        match r {
            Resident::Yozh if e.value > 0 => self.say_once("yozh-mimo-bolshaya", out),
            Resident::Yozh => self.say_once("yozh-mimo-malenkaya", out),
            _ => self.say_once(&format!("{}-mimo", r.code()), out),
        }
    }

    /// Задание пройдено. Доставка, марка, подарок и счёт игр уходят в одну запись.
    pub(super) fn count_task(&mut self, r: Resident, hints: u32, out: &mut Vec<Command>) {
        debug_assert_eq!(self.life.day.task.map(|t| t.who), Some(r));
        self.done = self.life.finish(hints);
        self.stamp_told = !self.done.is_some_and(|d| d.letter);
        self.save(out);
    }

    /// Хозяин благодарит, марка летит в альбом, потом он зовёт поиграть. Похвалу за последний
    /// раунд он сначала договаривает.
    fn thank(&mut self, r: Resident, out: &mut Vec<Command>) {
        out.push(Command::React(Actor::Resident(r)));
        if r == Resident::Yozh {
            let (repair, fixed) = REPAIRS[self.repair()];
            self.sound(fixed, out);
            self.then(&format!("yozh-gotovo-{repair}"));
            self.then("yozh-spasibo");
        } else {
            self.then(&format!("{}-spasibo", r.code()));
        }
        if self.done.is_some_and(|d| d.letter) {
            self.sound(content::DELIVERED, out);
            out.push(Command::Music(Some(content::MUSIC_REWARD)));
            self.then_show("golub-marka", Cue::Stamp(r));
        }
        self.then_show(&self.invitation(r), Cue::Ticket);
    }

    /// Чем хозяин зовёт к полке: в новую игру, а если её сегодня нет, то к друзьям.
    fn invitation(&self, r: Resident) -> String {
        match self.shelf_big(r) {
            (_, Slot::Locked) => format!("{}-druzya", r.code()),
            (p, _) => p.invites(),
        }
    }

    /// Нажата картинка на полке.
    fn act_on_shelf(&mut self, p: Play, id: TargetId, out: &mut Vec<Command>) {
        if self.life.keep.circles.can_play(p.who, p.number) {
            self.open(Scene::Arcade(p), out);
            return;
        }
        // Закрытая качается, а хозяин говорит, как её открыть.
        out.push(Command::React(Actor::Thing(id)));
        self.sound(content::NOT_NOW, out);
        self.say_once(&format!("{}-druzya", p.who.code()), out);
    }
}
