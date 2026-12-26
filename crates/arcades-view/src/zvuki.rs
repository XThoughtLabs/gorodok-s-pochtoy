//! Таблица «событие → звук» из `assets/arcades/<игра>/zvuki.json`.
//!
//! Файл это один объект JSON из пар «строка: строка». В коде звука `{n}`
//! заменяется числом события: `"schet": "lesenka-{n}"`. Запись `{1-3}`
//! значит «три варианта по очереди»: `"oreh-tyuk": "oreh-v-korzinku-{1-3}"`.

use crate::resursy::{ARKADY, ZVUK_PODSKAZKI};
use arcades::NAIBOLSHIY_SCHYOT;
use contract::Event;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tablitsa {
    pary: Vec<(String, String)>,
}

/// Таблица, которая помнит, сколько раз прозвучало каждое событие: у каждого
/// варианты идут по своей очереди.
#[derive(Clone, Debug, Default)]
pub struct Ozvuchka {
    tablitsa: Tablitsa,
    zvuchalo: HashMap<&'static str, u32>,
}

impl Ozvuchka {
    pub fn novaya(tablitsa: Tablitsa) -> Self {
        Ozvuchka {
            tablitsa,
            zvuchalo: HashMap::new(),
        }
    }

    /// Код звука для события; `None`, если событие беззвучное.
    pub fn zvuk(&mut self, sobytie: &Event) -> Option<String> {
        let raz = self.zvuchalo.entry(sobytie.code).or_default();
        let kod = self.tablitsa.zvuk(sobytie, *raz)?;
        *raz = raz.wrapping_add(1);
        Some(kod)
    }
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

    /// Код звука для события; `None`, если событие беззвучное. `raz`: какой
    /// по счёту раз звучит, с нуля; по нему берётся вариант.
    pub fn zvuk(&self, sobytie: &Event, raz: u32) -> Option<String> {
        let (_, kod) = self.pary.iter().find(|(k, _)| k == sobytie.code)?;
        Some(match varianty(kod) {
            Some((do_, ot, po, posle)) => format!("{do_}{}{posle}", ot + raz % (po - ot + 1)),
            None => kod.replace("{n}", &sobytie.value.to_string()),
        })
    }

    /// Все коды звуков, которые таблица может назвать: их и надо загрузить.
    /// Число при событии берётся от 1 до `n_do`.
    pub fn vse_kody(&self, n_do: u32) -> Vec<String> {
        let mut kody = Vec::new();
        for (_, kod) in &self.pary {
            if let Some((do_, ot, po, posle)) = varianty(kod) {
                kody.extend((ot..=po).map(|i| format!("{do_}{i}{posle}")));
            } else if kod.contains("{n}") {
                kody.extend((1..=n_do).map(|n| kod.replace("{n}", &n.to_string())));
            } else {
                kody.push(kod.clone());
            }
        }
        kody.sort();
        kody.dedup();
        kody
    }

    pub fn sobytiya(&self) -> impl Iterator<Item = &str> {
        self.pary.iter().map(|(k, _)| k.as_str())
    }
}

/// Коды звуков всех аркад вместе с подсказкой, без повторов.
pub fn kody_vseh_arkad() -> Result<Vec<String>, String> {
    let mut kody = vec![ZVUK_PODSKAZKI.to_string()];
    for a in ARKADY {
        let tablitsa = Tablitsa::iz_json(a.zvuki).map_err(|e| format!("{}: {e}", a.kod))?;
        kody.extend(tablitsa.vse_kody(NAIBOLSHIY_SCHYOT as u32));
    }
    kody.sort();
    kody.dedup();
    Ok(kody)
}

/// Разбирает `начало{1-3}конец` на части.
fn varianty(kod: &str) -> Option<(&str, u32, u32, &str)> {
    let (do_, ostatok) = kod.split_once('{')?;
    let (vnutri, posle) = ostatok.split_once('}')?;
    let (ot, po) = vnutri.split_once('-')?;
    let (ot, po) = (ot.parse::<u32>().ok()?, po.parse::<u32>().ok()?);
    (ot <= po && po - ot < 100).then_some((do_, ot, po, posle))
}
