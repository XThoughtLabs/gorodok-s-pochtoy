//! Реплики: слова, роли и голоса. Таблицу `assets/data/lines.json` пишет инструмент
//! подготовки из утверждённого списка, в коде слов нет.

use crate::content::Resident;
use serde::Deserialize;
use std::sync::LazyLock;

/// Кто говорит.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "String")]
pub enum Speaker {
    Pigeon,
    Resident(Resident),
}

impl From<String> for Speaker {
    fn from(code: String) -> Speaker {
        // Незнакомых имён в таблице нет, это проверяет тест.
        Resident::ALL
            .into_iter()
            .find(|r| r.code() == code)
            .map_or(Speaker::Pigeon, Speaker::Resident)
    }
}

impl Speaker {
    pub fn code(self) -> &'static str {
        match self {
            Speaker::Pigeon => "golub",
            Speaker::Resident(r) => r.code(),
        }
    }
}

/// Что можно делать с репликой, когда говорить хочет ещё кто-то.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Не теряется и не обрывается, обрывает остальные.
    Mandatory,
    /// Что делать сейчас. Ждёт своей очереди, заменяется только новой инструкцией.
    Instruction,
    /// Похвала или ответ. Уступает новой реплике.
    Feedback,
}

#[derive(Debug, PartialEq, Deserialize)]
pub struct Line {
    pub code: String,
    pub who: Speaker,
    pub text: String,
    pub role: Role,
}

impl Line {
    /// Говорит с надутым лицом: ворчит или не хочет в угол.
    pub fn cross(&self) -> bool {
        self.code.contains("-vorchit-") || self.code.ends_with("-ne-hochetsya")
    }
}

static LINES: LazyLock<Vec<Line>> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/lines.json");
    serde_json::from_str(text).unwrap_or_default()
});

pub fn all() -> &'static [Line] {
    &LINES
}

/// Реплика по коду.
pub fn line(code: &str) -> Option<&'static Line> {
    all().iter().find(|l| l.code == code)
}

/// Варианты одной фразы: сама реплика или все `код-1`, `код-2` и дальше по порядку.
pub fn variants(code: &str) -> Vec<&'static Line> {
    if let Some(l) = line(code) {
        return vec![l];
    }
    all()
        .iter()
        .filter(|l| {
            l.code
                .strip_prefix(code)
                .and_then(|rest| rest.strip_prefix('-'))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn table_is_read_and_codes_do_not_repeat() {
        assert_eq!(all().len(), 367);
        let codes: HashSet<_> = all().iter().map(|l| &l.code).collect();
        assert_eq!(codes.len(), all().len());
    }

    #[test]
    fn every_code_begins_with_the_name_of_the_speaker() {
        for l in all() {
            let name = format!("{}-", l.who.code());
            assert!(l.code.starts_with(&name), "{}", l.code);
            assert!(!l.text.is_empty(), "{}", l.code);
        }
    }

    #[test]
    fn variants_are_only_the_numbered_lines_of_the_code() {
        let codes = |c| -> Vec<&str> { variants(c).iter().map(|l| l.code.as_str()).collect() };
        assert_eq!(
            codes("golub-utro"),
            ["golub-utro-1", "golub-utro-2", "golub-utro-3"]
        );
        assert_eq!(codes("enot-gosti"), ["enot-gosti"]);
        assert!(codes("golub-komu").is_empty(), "дальше не число");
        assert!(codes("golub").is_empty());
    }
}
