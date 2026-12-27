//! Вечер: окошки гаснут одно за другим, всходит луна, голубь прощается до завтра. Потом
//! игра возвращается на ночную заставку.

use super::*;

impl Game {
    /// Городок спит. На ночной заставке никто не зовёт: кнопка «играть» начинает новый день,
    /// на нажатие мимо неё отвечает сверчок.
    pub fn asleep(&self) -> bool {
        self.life.asleep(self.today)
    }

    /// Музыка сцены. На закате площадь звучит тише, чем днём.
    pub(super) fn music(&self) -> Command {
        match self.scene {
            Scene::Title if self.asleep() => Command::Music(Some(content::MUSIC_LULLABY)),
            Scene::Square if self.life.day.phase == Phase::Evening => {
                Command::Music(Some(content::MUSIC_EVENING))
            }
            scene => scene.music(),
        }
    }

    /// Куда ведёт дверь: вечером от Ленивца идут гасить окошки, иначе на площадь.
    pub(super) fn way_out(&self, r: Resident) -> Scene {
        if r == Resident::Lenivets && self.life.day.phase == Phase::Evening {
            Scene::Evening
        } else {
            Scene::Square
        }
    }

    /// В чьих домах ещё горит свет.
    pub fn lit(&self) -> &[Resident] {
        &self.lit
    }

    pub(super) fn evening_targets(&self) -> Vec<Target> {
        if self.lit.is_empty() {
            return town::night_targets();
        }
        let mut all = town::square_targets(Phase::Evening, &[]);
        all.retain(|t| town::house_of(t.id).is_some_and(|r| self.lit.contains(&r)));
        all
    }

    pub(super) fn act_in_the_evening(&mut self, id: TargetId, out: &mut Vec<Command>) {
        let Some(r) = town::house_of(id) else {
            self.sound(content::CRICKET, out);
            return;
        };
        self.lit.retain(|l| *l != r);
        out.push(Command::React(Actor::Window(r)));
        // Каждое следующее окошко это следующая нота колыбельной.
        let note = Resident::ALL.len() - 1 - self.lit.len();
        out.push(Command::Sound(content::WINDOWS[note]));
        if !self.lit.is_empty() {
            self.say("lenivets-pogaslo", None, out);
            return;
        }
        self.life.day.phase = Phase::Night;
        out.push(Command::React(Actor::Moon));
        self.sound(content::MOON, out);
        self.say("lenivets-konets", None, out);
        // «Все письма доехали» без единого письма было бы неправдой.
        self.then(match self.life.day.delivered.is_empty() {
            true => "golub-poka-2",
            false => "golub-poka",
        });
        self.save(out);
    }

    /// Окошки погасли, все попрощались: на ночную заставку.
    pub(super) fn evening_is_over(&self) -> bool {
        self.scene == Scene::Evening && self.lit.is_empty()
    }

    /// Долго тихо: голубь напоминает про окошко, на него показывает рука.
    pub(super) fn evening_reminder(&mut self, out: &mut Vec<Command>) {
        if !self.lit.is_empty() {
            self.pointing = true;
            self.sound(content::HINT, out);
            self.then("golub-okoshko");
        }
    }

    pub(super) fn evening_hint(&self) -> Option<TargetId> {
        let next = self.lit.first().filter(|_| self.pointing)?;
        Some(town::house_target(*next))
    }
}
