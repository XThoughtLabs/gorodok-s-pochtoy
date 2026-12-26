//! Аркада на экране: слова хозяина, звуки, подсказка после тишины и возврат.
//!
//! Аркаду дом предлагает один раз за посещение, после задания и награды. В счёт игр дня
//! она не идёт и в сохранение не пишется: к этому времени задание уже записано. Только у
//! Дракончика полёт это и есть задание, поэтому после него летит марка.

use super::*;
use crate::arcade::{self, Arcade};
use arcades::{karusel, muzyka, orehopad, pirozhki, podushki, sad, shar};
use contract::{codes, Event, Status};

/// Ёж хвалит скорость карусели не чаще, чем раз в столько шагов.
const FASTER_APART: u64 = 6 * STEPS_PER_SECOND as u64;

impl Game {
    /// Готовит аркаду, пока занавес закрыт. Её первые события прозвучат, когда сцену
    /// станет видно.
    pub(super) fn set_arcade(&mut self, r: Resident) {
        let task = self.life.day.task.filter(|t| t.who == r);
        // Игре по желанию зерно нужно любое, лишь бы разное: в сохранение она не пишется.
        let seed = task.map_or(self.life.keep.rng ^ self.last_op, |t| t.seed);
        let step = self.life.keep.levels[r.index()].step;
        let (arcade, first) = Arcade::new(r, step, seed, task.is_some());
        self.arcade = Some(arcade);
        self.first_events = first;
        self.faster_at = None;
        self.sad_told = false;
    }

    pub(super) fn arcade_opened(&mut self, r: Resident, out: &mut Vec<Command>) {
        let first = std::mem::take(&mut self.first_events);
        self.arcade_events(r, first, out);
    }

    pub(super) fn act_in_arcade(&mut self, r: Resident, id: TargetId, out: &mut Vec<Command>) {
        match id {
            arcade::BACK | arcade::LEAVE => {
                out.push(Command::Sound(content::DOOR));
                self.leave_arcade(r, out);
            }
            _ => {
                let events = self.arcade.as_mut().map(|a| a.act(id));
                self.arcade_events(r, events.unwrap_or_default(), out);
            }
        }
    }

    /// После полёта за искорками домой: там Дракончик благодарит. После игры по желанию
    /// сразу на площадь.
    fn leave_arcade(&mut self, r: Resident, out: &mut Vec<Command>) {
        let task = self.arcade.as_ref().is_some_and(|a| a.task);
        let scene = if task { Scene::House(r) } else { Scene::Square };
        self.open(scene, out);
    }

    pub(super) fn arcade_step(&mut self, r: Resident, out: &mut Vec<Command>) {
        let Some(a) = &mut self.arcade else { return };
        let events = a.step();
        let hint = a.hint_begins();
        let over = a.over();
        self.arcade_events(r, events, out);
        if hint {
            self.sound(content::HINT, out);
            self.say(&format!("{}-podskazka", arcade::lines_of(r)), None, out);
        }
        // Последние слова хозяин договаривает.
        if over && self.speech.quiet() {
            self.leave_arcade(r, out);
        }
    }

    /// Переводит события в звуки, музыку и слова.
    fn arcade_events(&mut self, r: Resident, events: Vec<Event>, out: &mut Vec<Command>) {
        let own = arcade::lines_of(r);
        let finished = events.iter().any(|e| e.code == codes::FINISHED);
        for e in events {
            let turn = self.turns.entry(e.code).or_default();
            if let Some(code) = arcade::sound(r, &e, *turn) {
                *turn += 1;
                out.push(Command::Sound(code));
            }
            match e.code {
                muzyka::EV_MUZYKA => out.push(Command::Layers(e.value)),
                orehopad::EV_START
                | karusel::EV_START
                | pirozhki::EV_START
                | shar::EV_START
                | podushki::EV_START => self.say(&format!("{own}-start"), None, out),
                // «Кустик загрустил!» говорится, когда первый куст и правда поник.
                sad::EV_PONIK => {
                    if !std::mem::replace(&mut self.sad_told, true) {
                        self.say(&format!("{own}-start"), None, out);
                    }
                }
                // Вслух считают не все; у кого слов нет, у того только звук.
                orehopad::EV_SCHET => {
                    self.say(&format!("{}-schet-{}", r.code(), e.value), None, out);
                }
                orehopad::EV_OREH_LEGKIY
                | karusel::EV_YOZH
                | pirozhki::EV_GOTOV_LEGKIY
                | shar::EV_ISKRA_LEGKAYA
                | podushki::EV_SAM
                | sad::EV_PONIK_LEGKIY => self.say(&format!("{own}-pomoshch"), None, out),
                sad::EV_RASTSVEL if !finished => {
                    self.say(&format!("{own}-tsvetyot"), None, out);
                }
                sad::EV_BODRYY | sad::EV_TSVETYOT => {
                    // Нажали не на тот куст. Если грустного сейчас нет, спрашивать не о чем.
                    if self.arcade.as_ref().is_some_and(|a| a.wanted().is_some()) {
                        self.say_once(&format!("{own}-vesyolyy"), out);
                    }
                }
                karusel::EV_BYSTREE => {
                    let long_ago = self
                        .faster_at
                        .is_none_or(|at| self.clock - at >= FASTER_APART);
                    if long_ago && self.speech.quiet() {
                        self.faster_at = Some(self.clock);
                        self.say(&format!("{own}-bystree"), None, out);
                    }
                }
                pirozhki::EV_SYROY => self.say_once(&format!("{own}-rano"), out),
                // «Пять!» звучит в тот же миг, поэтому конец говорится вслед.
                codes::FINISHED => self.arcade_finished(r, &format!("{own}-konets"), out),
                _ => {}
            }
        }
    }

    /// Фраза в ответ на частое нажатие: пока она звучит, заново не начинается.
    fn say_once(&mut self, code: &str, out: &mut Vec<Command>) {
        if !self.speech.saying(code) {
            self.say(code, None, out);
        }
    }

    fn arcade_finished(&mut self, r: Resident, words: &str, out: &mut Vec<Command>) {
        out.push(Command::Finale);
        self.then(words);
        let Some(a) = &self.arcade else { return };
        if let (true, Status::Finished { hints_after_misses }) = (a.task, a.status()) {
            // Полёт засчитан сразу: если игру закроют на похвале, награда не пропадёт.
            self.count_task(r, hints_after_misses, out);
        }
    }
}
