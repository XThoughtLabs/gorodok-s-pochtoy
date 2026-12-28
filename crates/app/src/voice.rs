//! Голос: проигрывает реплики, которые назвало ядро, и считает, когда они кончатся.
//!
//! Движок не говорит, когда звук начался и кончился, поэтому конец это оценка: кадр
//! запуска, запас на буфер вывода и длина записи (раздел 15 архитектуры). Записи может и
//! не быть. Тогда игра идёт дальше без слов, но обязательная реплика всё равно длится:
//! герой открывает рот, и видно, что он говорит.

use gorodok_core::content;
use gorodok_core::game::{Op, OpResult};
use gorodok_core::lines::{Line, Role, Speaker};
use kit::sound::Sounds;

/// Запас на буфер вывода.
const BUFFER: f32 = 0.15;
/// Пауза между репликами одной пары.
const BETWEEN: f32 = 0.2;
/// Сколько длится обязательная реплика без записи: начало и каждая буква.
const SILENT_START: f32 = 0.5;
const SILENT_LETTER: f32 = 0.07;

#[derive(Debug, PartialEq)]
enum State {
    /// Ждёт пауза перед репликой или загрузка записи.
    Waiting(f32),
    /// Сколько секунд осталось.
    Speaking(f32),
}

struct Talk {
    op: Op,
    lines: Vec<&'static Line>,
    /// Которая реплика идёт.
    at: usize,
    state: State,
    /// Сколько секунд идёт эта реплика.
    age: f32,
    /// Прозвучала хоть одна запись.
    heard: bool,
}

#[derive(Default)]
pub struct Voice {
    talk: Option<Talk>,
}

impl Voice {
    /// Начинает говорить. Прежние слова ядро уже отменило.
    pub fn say(&mut self, op: Op, lines: Vec<&'static Line>) {
        self.talk = Some(Talk {
            op,
            lines,
            at: 0,
            state: State::Waiting(0.0),
            age: 0.0,
            heard: false,
        });
    }

    pub fn cancel(&mut self, op: Op, sounds: &mut Sounds) {
        if self.talk.take_if(|t| t.op == op).is_some() {
            sounds.stop_voice();
        }
    }

    /// Реплика, которую пора начать.
    pub fn due(&self) -> Option<&'static Line> {
        let t = self.talk.as_ref()?;
        match t.state {
            State::Waiting(left) if left <= 0.0 => t.lines.get(t.at).copied(),
            _ => None,
        }
    }

    /// Начинает реплику, которая ждала. `recorded`: длина записи, если она есть. `loading`:
    /// сколько её загружали; это время войдёт в следующий [`Voice::tick`], а запись ещё не
    /// звучала.
    pub fn begin(&mut self, recorded: Option<f32>, loading: f32) {
        let Some(t) = &mut self.talk else { return };
        let Some(line) = t.lines.get(t.at) else {
            return;
        };
        let seconds = match recorded {
            Some(s) => s + BUFFER + loading,
            None if line.role == Role::Mandatory => {
                SILENT_START + SILENT_LETTER * line.text.chars().count() as f32
            }
            None => 0.0,
        };
        t.heard |= recorded.is_some();
        t.age = 0.0;
        t.state = State::Speaking(seconds);
    }

    /// Ход времени. Возвращает итог, когда сказано всё.
    pub fn tick(&mut self, seconds: f32) -> Option<(Op, OpResult)> {
        let t = self.talk.as_mut()?;
        match &mut t.state {
            State::Waiting(left) => *left -= seconds,
            State::Speaking(left) => {
                *left -= seconds;
                t.age += seconds;
                if *left <= 0.0 {
                    t.at += 1;
                    if t.at >= t.lines.len() {
                        let result = if t.heard {
                            OpResult::Done
                        } else {
                            OpResult::Silent
                        };
                        let op = t.op;
                        self.talk = None;
                        return Some((op, result));
                    }
                    t.state = State::Waiting(BETWEEN);
                }
            }
        }
        None
    }

    /// Кто сейчас говорит, что и сколько уже секунд.
    pub fn speaking(&self) -> Option<(&'static Line, f32)> {
        let t = self.talk.as_ref()?;
        match t.state {
            State::Speaking(left) if left > 0.0 => Some((t.lines.get(t.at)?, t.age)),
            _ => None,
        }
    }
}

/// Остаётся ли запись этой реплики в памяти, когда открывается сцена с жителем `host`.
/// Голубь говорит везде, поэтому его записи не выгружаются.
pub fn stays(line: &Line, host: Option<content::Resident>) -> bool {
    match line.who {
        Speaker::Pigeon => true,
        Speaker::Resident(r) => Some(r) == host,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gorodok_core::lines::line;

    const OP: Op = Op {
        number: 5,
        generation: 1,
    };

    fn voice(codes: &[&str]) -> Voice {
        let mut v = Voice::default();
        v.say(OP, codes.iter().map(|c| line(c).unwrap()).collect());
        v
    }

    /// Ведёт разговор до конца шагами в 1/60 секунды: итог, секунды, порядок реплик.
    fn run(v: &mut Voice, recorded: Option<f32>) -> (OpResult, f32, Vec<&'static str>) {
        let mut order = Vec::new();
        for step in 0..6000 {
            if let Some(l) = v.due() {
                order.push(l.code.as_str());
                v.begin(recorded, 0.0);
            }
            if let Some((op, result)) = v.tick(1.0 / 60.0) {
                assert_eq!(op, OP);
                return (result, (step + 1) as f32 / 60.0, order);
            }
        }
        panic!("разговор не кончился");
    }

    #[test]
    fn recorded_line_lasts_as_long_as_its_recording() {
        let (result, seconds, order) = run(&mut voice(&["golub-snova"]), Some(2.0));
        assert_eq!((result, order), (OpResult::Done, vec!["golub-snova"]));
        assert!((seconds - 2.15).abs() < 0.05, "{seconds}");
    }

    #[test]
    fn slow_loading_does_not_cut_the_end_of_the_line() {
        let mut v = voice(&["golub-snova"]);
        v.begin(Some(2.0), 0.6);
        assert_eq!(v.tick(0.6 + 1.99), None);
        assert_eq!(v.tick(0.2), Some((OP, OpResult::Done)));
    }

    #[test]
    fn line_without_a_recording_ends_at_once_and_a_mandatory_one_is_seen() {
        let (result, seconds, _) = run(&mut voice(&["golub-snova"]), None);
        assert_eq!(result, OpResult::Silent);
        assert!(seconds < 0.05);

        let mut v = voice(&["golub-idi-v-ugut-1", "kot-ne-hochetsya"]);
        let (result, seconds, order) = run(&mut v, None);
        assert_eq!(result, OpResult::Silent);
        assert_eq!(order, ["golub-idi-v-ugut-1", "kot-ne-hochetsya"]);
        assert!((2.0..5.0).contains(&seconds), "{seconds}");
    }

    #[test]
    fn mouth_moves_only_while_the_line_sounds() {
        let mut v = voice(&["golub-snova"]);
        assert!(v.speaking().is_none(), "запись ещё не загружена");
        v.begin(Some(1.0), 0.0);
        v.tick(0.5);
        let (line, age) = v.speaking().unwrap();
        assert_eq!((line.who, age), (Speaker::Pigeon, 0.5));
        v.tick(1.0);
        assert!(v.speaking().is_none());
    }
}
