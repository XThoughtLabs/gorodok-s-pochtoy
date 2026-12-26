//! Таблица «событие → звук» из `assets/arcades/<игра>/zvuki.json`.
//!
//! Файл это один объект JSON из пар «строка: строка». В коде звука `{n}`
//! заменяется числом события: `"schet": "lesenka-{n}"`.

use arcades::dogovor::Event;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tablitsa {
    pary: Vec<(String, String)>,
}

impl Tablitsa {
    pub fn iz_json(tekst: &str) -> Result<Self, String> {
        let mut z = tekst.trim_start_matches('\u{feff}').chars().peekable();
        let mut pary = Vec::new();
        let probely = |z: &mut std::iter::Peekable<std::str::Chars>| {
            while z.peek().is_some_and(|c| c.is_whitespace()) {
                z.next();
            }
        };
        let stroka = |z: &mut std::iter::Peekable<std::str::Chars>| -> Result<String, String> {
            if z.next() != Some('"') {
                return Err("ожидалась строка в кавычках".to_string());
            }
            let mut s = String::new();
            loop {
                match z.next() {
                    Some('"') => return Ok(s),
                    Some('\\') => return Err("обратная черта в строках не поддерживается".to_string()),
                    Some(c) => s.push(c),
                    None => return Err("строка не закрыта".to_string()),
                }
            }
        };
        probely(&mut z);
        if z.next() != Some('{') {
            return Err("файл должен начинаться с {".to_string());
        }
        probely(&mut z);
        if z.peek() == Some(&'}') {
            z.next();
        } else {
            loop {
                probely(&mut z);
                let klyuch = stroka(&mut z)?;
                probely(&mut z);
                if z.next() != Some(':') {
                    return Err(format!("после «{klyuch}» ожидалось двоеточие"));
                }
                probely(&mut z);
                let znachenie = stroka(&mut z)?;
                if pary.iter().any(|(k, _)| *k == klyuch) {
                    return Err(format!("событие «{klyuch}» записано дважды"));
                }
                pary.push((klyuch, znachenie));
                probely(&mut z);
                match z.next() {
                    Some(',') => continue,
                    Some('}') => break,
                    _ => return Err("ожидалась запятая или }".to_string()),
                }
            }
        }
        probely(&mut z);
        if z.next().is_some() {
            return Err("лишний текст после }".to_string());
        }
        Ok(Tablitsa { pary })
    }

    /// Код звука для события; `None`, если событие беззвучное.
    pub fn zvuk(&self, sobytie: &Event) -> Option<String> {
        self.pary
            .iter()
            .find(|(k, _)| k == sobytie.code)
            .map(|(_, v)| v.replace("{n}", &sobytie.n.to_string()))
    }

    pub fn sobytiya(&self) -> impl Iterator<Item = &str> {
        self.pary.iter().map(|(k, _)| k.as_str())
    }
}
