//! Проказа на площади: кто начал, что говорят голубь и житель, что делает кнопка.

use super::*;
use crate::prank::State;

/// Кнопка «Иди в угут». Она на площади всегда.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornerButton {
    /// Кто-то нашалил и ждёт: кнопка зовёт.
    Calls,
    /// Никто не ждёт, но нажать можно.
    Ready,
    /// Ещё говорят, или житель уже наказан: нажатая, она только качается.
    Busy,
}

impl Game {
    /// Проказа, которая идёт на площади.
    pub fn prank(&self) -> Option<&Prank> {
        self.prank.as_ref()
    }

    /// Кнопка «Иди в угут»: `None`, если её нет. Пока письмо в тележке, на её месте висит
    /// конверт.
    pub fn corner_button(&self) -> Option<CornerButton> {
        if self.scene != Scene::Square || matches!(self.life.day.phase, Phase::Road(_)) {
            return None;
        }
        let free = |p: &Prank| p.innocent() || p.scolded().is_some();
        Some(match &self.prank {
            Some(p) if p.calls() => CornerButton::Calls,
            Some(p) if !free(p) => CornerButton::Busy,
            _ if self.speech.mandatory() => CornerButton::Busy,
            _ => CornerButton::Ready,
        })
    }

    /// Житель шалит, идёт или сидит в углу: ребёнок смотрит, торопить его незачем.
    pub(super) fn prank_plays(&self) -> bool {
        let here = self.scene == Scene::Square && !matches!(self.life.day.phase, Phase::Road(_));
        here && self.prank.as_ref().is_some_and(|p| !p.calls())
    }

    /// Ребёнок занялся другим: время проказы стоит, её слова обрываются и потом прозвучат
    /// заново. Ответ того, кто не шалил, не повторяется.
    pub(super) fn prank_waits(&mut self, out: &mut Vec<Command>) {
        if let Some(p) = &mut self.prank {
            p.leave();
        }
        out.extend(self.speech.drop_mandatory().map(Command::Cancel));
    }

    /// Наступил вечер или новый день: житель тихо оказывается дома.
    pub(super) fn prank_cancelled(&mut self, out: &mut Vec<Command>) {
        let now = self.life.day.prank;
        if self.prank.as_ref().is_some_and(|p| now != Some(p.who())) {
            self.prank_waits(out);
            let quiet = self.prank.take().map(|p| p.state()) == Some(State::InCorner);
            if quiet && self.scene == Scene::Square && self.opening.is_none() {
                out.push(Scene::Square.music());
            }
        }
    }

    /// Шаг проказы. Она идёт, только пока ребёнок на площади без письма.
    pub(super) fn prank_step(&mut self, out: &mut Vec<Command>) {
        if self.scene != Scene::Square || matches!(self.life.day.phase, Phase::Road(_)) {
            return;
        }
        let Some(p) = &mut self.prank else {
            self.prank_begins(out);
            return;
        };
        if p.come_back() {
            match p.state() {
                State::Waits | State::Objected => self.sound(content::CORNER_CALLS, out),
                State::InCorner => out.push(Command::Music(Some(content::MUSIC_CORNER))),
                State::FirstPair | State::SecondPair | State::Promises | State::Oops => {
                    self.prank_words(out)
                }
                _ => {}
            }
            return;
        }
        let over = p.step();
        let (state, deed) = (p.state(), p.deed());
        if let Some(sounds) = deed {
            self.sound(sounds, out);
        }
        let said = !self.speech.mandatory();
        let next = match state {
            State::Comes if over => State::Plays,
            State::Plays if over => State::Waits,
            State::Waits | State::Objected if over => State::Oops,
            State::FirstPair if said => State::Objected,
            State::SecondPair if said => State::ToCorner,
            State::ToCorner if over && said => State::InCorner,
            State::InCorner if over => State::Promises,
            State::Promises if said => State::Returns,
            State::Oops if said => State::Fixes,
            State::Returns if over => State::Fixes,
            State::Fixes if over => State::GoesHome,
            State::GoesHome if over => {
                self.prank = None;
                self.life.day.prank = None;
                self.save(out);
                return;
            }
            _ => return,
        };
        self.prank_goes(next, out);
    }

    /// Жребий выпал, и голубь всё рассказал: житель выходит шалить. Просьбу выбрать письмо
    /// он не дожидается, иначе ребёнок уехал бы раньше, чем его увидит.
    fn prank_begins(&mut self, out: &mut Vec<Command>) {
        let Some(who) = self.life.prank_due() else {
            return;
        };
        if !self.speech.told() || self.moving.is_some() || self.entering.is_some() {
            return;
        }
        self.life.prank_begins();
        self.prank = Some(Prank::new(who, self.cart.at));
        self.sound(content::SURPRISE, out);
        self.save(out);
    }

    fn prank_goes(&mut self, state: State, out: &mut Vec<Command>) {
        let Some(p) = &mut self.prank else { return };
        p.go(state);
        match state {
            State::Waits => self.sound(content::CORNER_CALLS, out),
            State::InCorner => {
                self.sound(content::STOOL, out);
                out.push(Command::Music(Some(content::MUSIC_CORNER)));
            }
            State::Promises => out.push(Scene::Square.music()),
            State::Returns => self.sound(content::JUMPED_OFF, out),
            State::Fixes => self.sound(content::FIXED, out),
            _ => {}
        }
        self.prank_words(out);
    }

    /// Слова этого состояния.
    fn prank_words(&mut self, out: &mut Vec<Command>) {
        let Some(p) = &self.prank else { return };
        let (state, who) = (p.state(), p.who().code());
        let refuses = format!("{who}-ne-hochetsya");
        let codes = match state {
            State::Plays => {
                self.then(&format!("{who}-shalost"));
                return;
            }
            State::Waits => {
                self.then("golub-knopka");
                return;
            }
            State::FirstPair => vec!["golub-idi-v-ugut-1".to_string(), refuses],
            State::SecondPair => vec!["golub-idi-v-ugut-2".to_string()],
            // Говорит то же самое, но уже идёт.
            State::ToCorner => vec![refuses],
            State::Promises => vec![format!("{who}-ne-budu")],
            State::Oops => vec![format!("{who}-oy")],
            _ => return,
        };
        self.say_in_turn(&codes, out);
    }

    /// Одна запись из нескольких реплик подряд.
    fn say_in_turn(&mut self, codes: &[String], out: &mut Vec<Command>) {
        let talk = Talk {
            lines: codes.iter().filter_map(|c| lines::line(c)).collect(),
            instead: None,
            cue: None,
        };
        out.extend(self.speech.say(talk).map(Command::Cancel));
    }

    /// Кнопка нажата. Кто шалит, возражает, а после второго раза идёт в угол. Если никто не
    /// шалит, отвечает тот, чей дом ближе к тележке, и остаётся где был.
    pub(super) fn press_corner(&mut self, out: &mut Vec<Command>) {
        if self.corner_button() == Some(CornerButton::Busy) {
            out.push(Command::React(Actor::CornerButton));
            self.sound(content::NOT_NOW, out);
        } else if let Some(next) = self.prank.as_ref().and_then(Prank::scolded) {
            self.prank_goes(next, out);
        } else {
            // Кто вот-вот выйдет шалить, тоже молчит: обещать ему рано.
            let away = self.prank.as_ref().map(Prank::who);
            let away = away.or(self.life.prank_due());
            let who = town::nearest_house(self.cart.at, away).code();
            let codes = ["golub-idi-v-ugut-1".to_string(), format!("{who}-ne-budu")];
            self.say_in_turn(&codes, out);
        }
    }
}
