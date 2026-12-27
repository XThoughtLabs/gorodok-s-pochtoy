//! Площадь: утро, конверты, дорога с письмом, гулянье.

use super::*;
use crate::circles::Mark;
use crate::prank::State;

/// Нажатия на одного героя подряд: кто, сколько, когда было последнее.
type Pokes = Option<(Speaker, u32, u64)>;

impl Game {
    /// Площадь видно: показать награду, начать утро или напомнить, на чём остановились.
    pub(super) fn square_opened(&mut self, out: &mut Vec<Command>) {
        let reward = self.life.reward_shown();
        if self.life.is_new_date(self.today) {
            self.life.morning(self.today);
            // Из альбома могли вернуться уже утром, а музыку площадь включила вечернюю.
            out.push(self.music());
        }
        let first = !std::mem::replace(&mut self.greeted, true) && self.continued;
        let mut told = false;
        if let Some(r) = reward.filter(|r| r.letter) {
            // Игру закрыли раньше, чем марка прозвучала в доме: показываем её здесь.
            if !self.stamp_told {
                self.then_show("golub-marka", Cue::Stamp(r.who));
            }
            if r.gift {
                self.wrapped = Some(r.who);
                self.then_show("golub-podarok", Cue::Gift(r.who));
            }
            told = true;
        }
        if reward.is_some() && self.life.day.phase == Phase::Evening {
            out.push(Command::React(Actor::Sunset));
            out.push(self.music());
        }
        if self.life.day.phase != Phase::Morning {
            self.celebrate();
        }
        match self.life.day.phase {
            Phase::Morning => self.good_morning(out),
            _ if first && !told => {
                self.say("golub-snova", None, out);
                self.remind(true);
            }
            Phase::Choosing if told => {
                self.envelopes_appear(out);
                self.then("golub-eshchyo");
            }
            Phase::Free if told => self.then("golub-gulyaem"),
            Phase::Evening if reward.is_some() => {
                self.lenivets_is_left();
                self.then("golub-vecher");
            }
            _ => {}
        }
        self.offer_more_letters(out);
        self.save(out);
    }

    /// Взрослый прибавил писем, когда они уже кончились: почта предлагает ещё.
    pub(super) fn offer_more_letters(&mut self, out: &mut Vec<Command>) {
        if std::mem::take(&mut self.more_letters) && self.life.offer_more() {
            self.envelopes_appear(out);
            self.then("golub-eshchyo");
            self.save(out);
        }
    }

    fn good_morning(&mut self, out: &mut Vec<Command>) {
        self.life.show_letters();
        self.envelopes_appear(out);
        self.say("golub-utro", None, out);
        self.celebrate();
        self.lenivets_is_left();
        self.then("golub-pisma");
    }

    /// Круг мини-игр пройден у всех, а праздника ещё не было. Он мог закончиться и вечером
    /// у Ленивца, тогда празднуют утром.
    fn celebrate(&mut self) {
        if self.life.keep.circles.party_due() {
            self.then_show("golub-krug", Cue::Party);
        }
    }

    fn lenivets_is_left(&mut self) {
        if self.life.keep.circles.evening_for_lenivets() {
            self.then("golub-krug-lenivets");
        }
    }

    fn envelopes_appear(&mut self, out: &mut Vec<Command>) {
        out.push(Command::React(Actor::Envelopes));
        self.sound(content::LETTERS_SHOWN, out);
    }

    /// Дата сменилась, пока игра была открыта: день закрывается при ближайшем нажатии.
    pub(super) fn day_is_over(&mut self, out: &mut Vec<Command>) -> bool {
        if !self.life.is_new_date(self.today) {
            return false;
        }
        self.open(Scene::Square, out);
        true
    }

    /// Что голубь скажет, когда долго тихо.
    pub(super) fn square_reminder(&mut self, out: &mut Vec<Command>) {
        self.sound(content::HINT, out);
        if self.corner_button() == Some(CornerButton::Calls) {
            self.pointing = true;
            self.then("golub-knopka");
            return;
        }
        self.remind(false);
    }

    /// Напоминает, что делать дальше. После перезапуска ещё и называет адресата.
    fn remind(&mut self, after_start: bool) {
        self.pointing = !after_start;
        match self.life.day.phase {
            Phase::Morning | Phase::Night => {}
            Phase::Choosing => self.then("golub-zhdyom-pismo"),
            Phase::Road(r) if after_start => self.then(&format!("golub-komu-{}", r.code())),
            Phase::Road(_) => self.then("golub-zhdyom-doroga"),
            Phase::Free if self.lit_house().is_some() => self.then("golub-fonarik"),
            Phase::Free => self.then("golub-zhdyom-gulyaem"),
            Phase::Evening => self.then("golub-vecher"),
        }
    }

    /// Дом с фонариком, куда можно ехать: хозяин не шалит. В первый раз голубь просто
    /// зовёт гулять, а показывает на фонарик, если и потом долго тихо.
    fn lit_house(&self) -> Option<Resident> {
        if self.next_hint <= 2 * HINT {
            return None;
        }
        let away = self.prank().map(Prank::who);
        let mut all = Resident::ALL.into_iter();
        all.find(|r| away != Some(*r) && self.life.mark(*r) == Mark::Lantern)
    }

    pub(super) fn square_hint(&self) -> Option<TargetId> {
        let day = &self.life.day;
        // В первый день рука показывает сразу, без ожидания.
        let now = self.pointing || self.life.first_day();
        if self.corner_button() == Some(CornerButton::Calls) && now {
            return Some(town::CORNER);
        }
        match day.phase {
            Phase::Choosing if now => day.letters.first().map(|r| town::letter_target(*r)),
            Phase::Road(r) if now => Some(town::house_target(r)),
            Phase::Evening if now => Some(town::house_target(Resident::Lenivets)),
            Phase::Free if self.pointing => self.lit_house().map(town::house_target),
            _ => None,
        }
    }

    pub(super) fn act_on_square(&mut self, id: TargetId, before: Pokes, out: &mut Vec<Command>) {
        if self.day_is_over(out) {
            return;
        }
        let toy = match id {
            town::FOUNTAIN => Some((Actor::Fountain, content::FOUNTAIN)),
            town::TREE => Some((Actor::Bird, content::BIRD)),
            town::BELL => Some((Actor::Bell, content::BELL)),
            _ => None,
        };
        if id == town::CORNER {
            self.press_corner(out);
        } else if let Some((actor, sounds)) = toy {
            out.push(Command::React(actor));
            self.sound(sounds, out);
            if id == town::TREE {
                self.sound(content::BIRD_SONG, out);
            }
        } else if id == town::ALBUM {
            self.sound(content::ALBUM_OPENED, out);
            self.open(Scene::Album, out);
        } else if id == town::POST {
            self.pokes = before;
            let words = (self.life.day.phase == Phase::Free).then_some("golub-pochta");
            let coo = self.next_sound(content::PIGEON);
            self.poke(Speaker::Pigeon, coo, words, out);
        } else if let Some(r) = town::letter_of(id) {
            self.take_letter(r, out);
        } else if let Some(r) = town::house_of(id) {
            self.go_to_house(r, before, out);
        }
    }

    fn take_letter(&mut self, r: Resident, out: &mut Vec<Command>) {
        if !self.life.choose(r) {
            return;
        }
        self.prank_waits(out);
        if self.prank.as_ref().map(Prank::state) == Some(State::InCorner) {
            // Дорога веселее угла. Музыка угла вернётся вместе с ребёнком.
            out.push(self.music());
        }
        // Дом, у которого стоит тележка, теперь откроется, только если письмо туда.
        self.entering.take_if(|h| *h != r);
        out.push(Command::React(Actor::Letter(r)));
        self.sound(content::LETTER_TAKEN, out);
        self.say(&format!("golub-komu-{}", r.code()), None, out);
        self.save(out);
    }

    fn go_to_house(&mut self, r: Resident, before: Pokes, out: &mut Vec<Command>) {
        if self.prank.as_ref().is_some_and(|p| p.who() == r) {
            // Хозяин шалит на площади, дома никого.
            self.sound(content::NOT_NOW, out);
            let she = r == Resident::Belka;
            let code = if she {
                "golub-zanyat-ona"
            } else {
                "golub-zanyat-on"
            };
            self.say_once(code, out);
        } else if self.life.day.phase == Phase::Evening && r != Resident::Lenivets {
            // Вечером все уже собираются спать, ждёт один Ленивец.
            out.push(Command::React(Actor::Resident(r)));
            out.push(Command::Sound(r.note()));
            self.say_once("golub-vecher", out);
        } else if self.life.day.phase != Phase::Evening && !r.at_home_by_day() {
            // Днём ленивец дремлет, тележка к нему не едет.
            self.pokes = before;
            let who = Speaker::Resident(r);
            self.poke(who, content::YAWN, Some("lenivets-dnyom"), out);
        } else if self.entering == Some(r) {
            // Второе нажатие: ждать, пока голубь договорит, не нужно.
            self.enter_house(r, out);
        } else {
            out.push(Command::React(Actor::Resident(r)));
            out.push(Command::Sound(r.note()));
            self.drive(town::house_stop(r), Some(r), out);
        }
    }

    /// Тележка приехала: на свободное место или к дому.
    pub(super) fn arrived(&mut self, house: Option<Resident>, out: &mut Vec<Command>) {
        let Some(r) = house else {
            self.save(out);
            return;
        };
        if self.turns_away(r, out) {
            self.save(out);
        } else {
            self.entering = Some(r);
            self.say("golub-priehali", None, out);
        }
    }

    /// Письмо другому: хозяин не открывает, а подсказывает.
    fn turns_away(&mut self, r: Resident, out: &mut Vec<Command>) -> bool {
        let away = matches!(self.life.day.phase, Phase::Road(to) if to != r);
        if away {
            out.push(Command::React(Actor::Resident(r)));
            self.sound(content::NOT_NOW, out);
            self.say(&format!("{}-ne-mne", r.code()), None, out);
        }
        away
    }

    /// Тележка у дома: дверь открывается, если письмо в ней не другому. Проверка нужна и
    /// здесь: дорогу могла оборвать пауза, тогда [`Game::arrived`] не вызывался.
    pub(super) fn enter_house(&mut self, r: Resident, out: &mut Vec<Command>) {
        self.entering = None;
        if !self.turns_away(r, out) {
            self.open(Scene::House(r), out);
        }
    }
}
