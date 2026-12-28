//! Очередь речи: в каждый миг говорит кто-то один (раздел 15 архитектуры).
//!
//! Здесь только порядок. Когда сцену уже видно и когда игра стоит на паузе, решает
//! ядро; звук и счёт времени ведёт оболочка.

use crate::content::Resident;
use crate::game::Op;
use crate::lines::{Line, Role, Speaker};

/// Одна или несколько реплик подряд с одним итогом. Пара «Иди в угут!» и «А мне же не
/// хочется!» это одна запись.
#[derive(Clone, Debug, PartialEq)]
pub struct Talk {
    pub lines: Vec<&'static Line>,
    /// Короткий звук вместо слов, пока записи голоса нет.
    pub instead: Option<&'static str>,
    /// Что показать в миг, когда запись зазвучит.
    pub cue: Option<Cue>,
}

/// Показ, привязанный к началу слов.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// Марка летит в альбом.
    Stamp(Resident),
    /// На площади появляется подарок.
    Gift(Resident),
    /// В комнате появляется картинка аркады.
    Ticket,
    /// Круг мини-игр пройден: на площади праздник.
    Party,
}

impl Talk {
    /// Роль записи: роль её первой реплики.
    fn role(&self) -> Role {
        self.lines.first().map_or(Role::Feedback, |l| l.role)
    }

    /// Вместе с этими словами на площади появится награда: без них её не увидят.
    fn shows_reward(&self) -> bool {
        matches!(self.cue, Some(Cue::Stamp(_) | Cue::Gift(_) | Cue::Party))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Speech {
    now: Option<(Op, Talk)>,
    /// Кто ждёт. Инструкция ждёт одна; отзывы копятся, только если их поставили друг за
    /// другом нарочно ([`Speech::then`]).
    queue: Vec<Talk>,
}

impl Speech {
    /// Новая фраза в ответ на событие. Отзыв, который звучит, она обрывает. Возвращает
    /// оборванную операцию.
    pub fn say(&mut self, talk: Talk) -> Option<Op> {
        if talk.lines.is_empty() {
            return None;
        }
        let new = talk.role();
        let cut = match self.now.as_ref().map(|(_, t)| t.role()) {
            Some(Role::Feedback) => true,
            Some(Role::Instruction) => new != Role::Feedback,
            Some(Role::Mandatory) | None => false,
        };
        // Прежний отзыв ждать больше не будет: ребёнок не слушает пять похвал подряд. Но
        // награду он увидит всё равно.
        self.queue.retain(|t| match t.role() {
            Role::Mandatory => true,
            Role::Instruction => new == Role::Feedback,
            Role::Feedback => t.shows_reward(),
        });
        self.queue.push(talk);
        // Обязательная идёт первой, остальные по порядку.
        self.queue.sort_by_key(|t| t.role() != Role::Mandatory);
        if cut {
            self.now.take().map(|(op, _)| op)
        } else {
            None
        }
    }

    /// Фраза вслед за той, что уже сказана или ждёт: похвала, а потом новая просьба.
    pub fn then(&mut self, talk: Talk) {
        if talk.lines.is_empty() {
            return;
        }
        if talk.role() == Role::Instruction {
            self.queue.retain(|t| t.role() != Role::Instruction);
        }
        self.queue.push(talk);
    }

    /// Следующая запись, если сейчас тихо.
    pub fn take_next(&mut self) -> Option<Talk> {
        (self.now.is_none() && !self.queue.is_empty()).then(|| self.queue.remove(0))
    }

    pub fn started(&mut self, op: Op, talk: Talk) {
        self.now = Some((op, talk));
    }

    /// Итог от оболочки. `false`, если такая запись сейчас не звучит.
    pub fn finished(&mut self, op: Op) -> bool {
        self.now.take_if(|(o, _)| *o == op).is_some()
    }

    /// Никто не говорит и не ждёт.
    pub fn quiet(&self) -> bool {
        self.now.is_none() && self.queue.is_empty()
    }

    /// Всё уже рассказано: осталась разве что просьба, за ней ребёнка ничто не удивит.
    pub fn told(&self) -> bool {
        let mut left = self.now.iter().map(|(_, t)| t).chain(&self.queue);
        left.all(|t| t.role() == Role::Instruction)
    }

    /// Звучит или ждёт обязательная реплика.
    pub fn mandatory(&self) -> bool {
        self.now
            .iter()
            .map(|(_, t)| t)
            .chain(&self.queue)
            .any(|t| t.role() == Role::Mandatory)
    }

    /// Говорит ли сейчас этот герой такую реплику: код начинается с `prefix`.
    pub fn saying(&self, prefix: &str) -> bool {
        self.now
            .as_ref()
            .is_some_and(|(_, t)| t.lines.iter().any(|l| l.code.starts_with(prefix)))
    }

    pub fn speaking(&self, who: Speaker) -> bool {
        self.now
            .as_ref()
            .is_some_and(|(_, t)| t.lines.iter().any(|l| l.who == who))
    }

    /// Пауза: отзывы больше не нужны, прерванная просьба прозвучит заново, а награда, до
    /// которой не дошло, ещё покажется. Возвращает оборванную операцию.
    pub fn pause(&mut self) -> Option<Op> {
        self.queue
            .retain(|t| t.role() != Role::Feedback || t.shows_reward());
        self.now.take().map(|(op, talk)| {
            if talk.role() != Role::Feedback {
                self.queue.insert(0, talk);
            }
            op
        })
    }

    /// Ребёнок занялся другим: обязательная пара прозвучит заново, когда он вернётся.
    /// Возвращает оборванную операцию.
    pub fn drop_mandatory(&mut self) -> Option<Op> {
        self.queue.retain(|t| t.role() != Role::Mandatory);
        let cut = self.now.take_if(|(_, t)| t.role() == Role::Mandatory);
        cut.map(|(op, _)| op)
    }

    /// Смена сцены: реплики прежней сцены в новой не звучат.
    pub fn clear(&mut self) -> Option<Op> {
        self.queue.clear();
        self.now.take().map(|(op, _)| op)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::line;

    const PRAISE: &str = "enot-uspeh-1";
    const PRAISE_2: &str = "enot-uspeh-2";
    const ASK: &str = "enot-raund";
    const ASK_2: &str = "enot-mimo-1";
    const MUST: &str = "golub-idi-v-ugut-1";

    fn talk(code: &str) -> Talk {
        Talk {
            lines: vec![line(code).unwrap()],
            instead: None,
            cue: None,
        }
    }

    fn op(number: u32) -> Op {
        Op {
            number,
            generation: 1,
        }
    }

    /// Начинает следующую запись, если тихо, и возвращает код того, кто говорит.
    fn now(s: &mut Speech, number: u32) -> Option<&'static str> {
        if let Some(t) = s.take_next() {
            s.started(op(number), t);
        }
        s.now.as_ref().map(|(_, t)| t.lines[0].code.as_str())
    }

    #[test]
    fn praise_gives_way_to_any_new_phrase() {
        for new in [PRAISE_2, ASK, MUST] {
            let mut s = Speech::default();
            s.say(talk(PRAISE));
            now(&mut s, 1);
            assert_eq!(s.say(talk(new)), Some(op(1)), "{new}");
            assert_eq!(now(&mut s, 2), Some(new));
        }
    }

    #[test]
    fn instruction_is_cut_only_by_an_instruction_or_a_must() {
        let mut s = Speech::default();
        s.say(talk(ASK));
        now(&mut s, 1);
        assert_eq!(s.say(talk(PRAISE)), None);
        assert_eq!(s.say(talk(PRAISE_2)), None);
        assert_eq!(now(&mut s, 2), Some(ASK));
        s.finished(op(1));
        assert_eq!(now(&mut s, 2), Some(PRAISE_2), "ждёт только новый отзыв");
        s.say(talk(ASK));
        now(&mut s, 3);
        assert_eq!(s.say(talk(ASK_2)), Some(op(3)));
        now(&mut s, 4);
        assert_eq!(s.say(talk(MUST)), Some(op(4)));
    }

    #[test]
    fn mandatory_line_is_never_cut_and_goes_first() {
        let mut s = Speech::default();
        s.say(talk(MUST));
        now(&mut s, 1);
        for other in [MUST, PRAISE, ASK] {
            assert_eq!(s.say(talk(other)), None, "{other}");
        }
        assert!(s.mandatory());
        s.finished(op(1));
        assert_eq!(now(&mut s, 2), Some(MUST));
        s.finished(op(2));
        assert_eq!(now(&mut s, 3), Some(ASK));
        assert!(!s.mandatory());
    }

    #[test]
    fn following_phrase_waits_for_the_praise() {
        let mut s = Speech::default();
        s.say(talk(PRAISE));
        s.then(talk(ASK));
        assert_eq!(now(&mut s, 1), Some(PRAISE));
        s.then(talk(ASK_2));
        s.finished(op(1));
        assert_eq!(now(&mut s, 2), Some(ASK_2), "старая просьба уже не нужна");
        s.finished(op(2));
        assert_eq!(now(&mut s, 3), None);
        assert!(s.quiet());
    }

    #[test]
    fn pause_brings_back_the_request_but_not_the_praise() {
        let mut s = Speech::default();
        s.say(talk(ASK));
        now(&mut s, 1);
        s.then(talk(PRAISE));
        assert_eq!(s.pause(), Some(op(1)));
        assert!(!s.finished(op(1)), "поздний итог не в счёт");
        assert_eq!(now(&mut s, 2), Some(ASK));
        s.finished(op(2));
        assert!(s.quiet());
        s.say(talk(PRAISE));
        now(&mut s, 3);
        s.pause();
        assert!(s.quiet());
    }

    #[test]
    fn reward_that_waits_is_shown_whatever_comes_first() {
        for new in [PRAISE_2, ASK, MUST] {
            let mut s = Speech::default();
            s.say(talk(PRAISE));
            now(&mut s, 1);
            s.then(Talk {
                cue: Some(Cue::Gift(Resident::Kot)),
                ..talk("golub-podarok-1")
            });
            s.pause();
            s.say(talk(new));
            let mut said = Vec::new();
            for n in 2..5 {
                said.extend(now(&mut s, n));
                s.finished(op(n));
            }
            said.sort();
            let mut want = [new, "golub-podarok-1"];
            want.sort();
            assert_eq!(said, want);
        }
    }

    #[test]
    fn empty_talk_is_not_queued() {
        let mut s = Speech::default();
        let empty = Talk {
            lines: vec![],
            instead: None,
            cue: None,
        };
        s.say(empty.clone());
        s.then(empty);
        assert!(s.quiet());
    }
}
