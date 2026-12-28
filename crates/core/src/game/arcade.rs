//! Аркада на экране: слова хозяина, звуки, подсказка после тишины и возврат.
//!
//! Полку с играми дом показывает после задания и награды. В счёт заданий дня игра с полки
//! не идёт. Пройденная засчитывается в круг мини-игр и сразу пишется. Только у Дракончика
//! первый полёт это и есть задание, поэтому после него летит марка.

use super::*;
use crate::arcade::{self, Arcade, Play, Rules};
use arcades::{karusel, mini, muzyka, orehopad, pirozhki, podushki, sad, shar};
use contract::{codes, Event, Status};

/// Ёж хвалит скорость карусели не чаще, чем раз в столько шагов.
const FASTER_APART: u64 = 6 * STEPS_PER_SECOND as u64;

impl Game {
    /// Готовит аркаду, пока занавес закрыт. Её первые события прозвучат, когда сцену
    /// станет видно.
    pub(super) fn set_arcade(&mut self, p: Play) {
        let r = p.who;
        let task = self.life.day.task.filter(|t| t.who == r);
        // Игре по желанию зерно нужно любое, лишь бы разное: в сохранение она не пишется.
        let seed = task.map_or(self.life.keep.rng ^ self.last_op, |t| t.seed);
        let step = match p.number {
            1 => self.life.keep.levels[r.index()].step,
            n => self.life.keep.circles.step(r, n),
        };
        let (mut arcade, first) = Arcade::new(p, step, seed, task.is_some());
        arcade.hand = self.life.keep.circles.needs_hand(r, p.number);
        self.arcade = Some(arcade);
        self.first_events = first;
        self.faster_at = None;
        self.sad_told = false;
    }

    pub(super) fn arcade_opened(&mut self, p: Play, out: &mut Vec<Command>) {
        let first = std::mem::take(&mut self.first_events);
        self.arcade_events(p, first, out);
    }

    pub(super) fn act_in_arcade(&mut self, p: Play, id: TargetId, out: &mut Vec<Command>) {
        match id {
            arcade::BACK | arcade::LEAVE => self.leave_arcade(p, out),
            _ => {
                let events = self.arcade.as_mut().map(|a| a.act(id));
                self.arcade_events(p, events.unwrap_or_default(), out);
            }
        }
    }

    /// После полёта за искорками домой: там Дракончик благодарит. Брошенную игру и повтор,
    /// если новая ещё ждёт, можно сразу сменить: снова полка. Остальное кончается на
    /// площади, а у Ленивца гасят окошки.
    fn leave_arcade(&mut self, p: Play, out: &mut Vec<Command>) {
        let r = p.who;
        let Some(a) = &self.arcade else { return };
        let (task, passed) = (a.task, a.praise().is_some());
        let circles = &mut self.life.keep.circles;
        if !passed {
            circles.drop(r, p.number);
        }
        self.back_to_shelf = !task && (!passed || circles.new_game(r).is_some());
        let scene = match task || self.back_to_shelf {
            true => Scene::House(r),
            false => self.way_out(r),
        };
        self.open(scene, out);
    }

    pub(super) fn arcade_step(&mut self, p: Play, out: &mut Vec<Command>) {
        let Some(a) = &mut self.arcade else { return };
        let events = a.step();
        let hint = a.hint_begins();
        let over = a.over();
        self.arcade_events(p, events, out);
        if hint {
            self.sound(content::HINT, out);
            self.say(&p.hint_words(), None, out);
        }
        // Последние слова хозяин договаривает.
        if over && self.speech.quiet() {
            self.leave_arcade(p, out);
        }
    }

    /// Переводит события в звуки, музыку и слова.
    fn arcade_events(&mut self, p: Play, events: Vec<Event>, out: &mut Vec<Command>) {
        let own = p.lines();
        let who = p.who.code();
        let finished = events.iter().any(|e| e.code == codes::FINISHED);
        for e in events {
            let turn = self.turns.entry(e.code).or_default();
            if let Some(code) = arcade::sound(p, &e, *turn) {
                *turn += 1;
                out.push(Command::Sound(code));
            }
            match e.code {
                muzyka::EV_MUZYKA => out.push(Command::Layers(e.value)),
                orehopad::EV_START
                | karusel::EV_START
                | pirozhki::EV_START
                | shar::EV_START
                | podushki::EV_START
                | mini::EV_START => self.say(&format!("{own}-start"), None, out),
                // «Кустик загрустил!» говорится, когда первый куст и правда поник.
                sad::EV_PONIK => {
                    if !std::mem::replace(&mut self.sad_told, true) {
                        self.say(&format!("{own}-start"), None, out);
                    }
                }
                // Вслух считают до пяти, дальше только звук. В саду Енот вместо счёта
                // называет цветы.
                orehopad::EV_SCHET | mini::EV_SCHET if p != Play::first(Resident::Enot) => {
                    self.say(&format!("{who}-schet-{}", e.value), None, out);
                }
                // После последнего кона хозяин сразу говорит, что всё готово.
                mini::EV_KON if !self.last_round(e.value) => {
                    self.say(&format!("{who}-horosho"), None, out);
                }
                mini::EV_POMOSHCH => self.say(&p.hint_words(), None, out),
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
                codes::FINISHED => self.arcade_finished(p, &format!("{own}-konets"), out),
                _ => {}
            }
        }
    }

    /// Последний ли это кон новой мини-игры.
    fn last_round(&self, number: i32) -> bool {
        let rules = self.arcade.as_ref().map(Arcade::rules);
        matches!(rules, Some(Rules::Mini(m)) if number >= i32::from(m.hod.konov))
    }

    fn arcade_finished(&mut self, p: Play, words: &str, out: &mut Vec<Command>) {
        out.push(Command::Finale);
        self.then(words);
        let Some(a) = &self.arcade else { return };
        let (task, status) = (a.task, a.status());
        let circles = &mut self.life.keep.circles;
        let was = circles.complete();
        if circles.pass(p.who, p.number) && circles.complete() == was && !task {
            // Круг ещё не закрыт: хозяин посылает к друзьям.
            self.then(&format!("{}-druzya", p.who.code()));
        }
        // Засчитано сразу: если игру закроют на похвале, ничего не пропадёт.
        if let (true, Status::Finished { hints_after_misses }) = (task, status) {
            self.count_task(p.who, hints_after_misses, out);
        } else {
            self.save(out);
        }
    }
}
