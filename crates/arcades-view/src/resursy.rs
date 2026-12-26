//! Список аркад и их файлы из `assets/arcades`.

/// Всё, что нужно знать об аркаде, чтобы её запустить и озвучить.
#[derive(Clone, Copy, Debug)]
pub struct Arkada {
    /// Код аркады: папка в `assets/arcades` и имя её музыки.
    pub kod: &'static str,
    /// Числа настройки (`chisla.txt`).
    pub chisla: &'static str,
    /// Таблица «событие → звук» (`zvuki.json`).
    pub zvuki: &'static str,
    /// Через сколько секунд после начала вступления запускаются петли музыки
    /// (поле `osnova_cherez` в списке звуков).
    pub osnova_cherez: f32,
}

macro_rules! arkada {
    ($kod:literal, $cherez:literal) => {
        Arkada {
            kod: $kod,
            chisla: include_str!(concat!("../../../assets/arcades/", $kod, "/chisla.txt")),
            zvuki: include_str!(concat!("../../../assets/arcades/", $kod, "/zvuki.json")),
            osnova_cherez: $cherez,
        }
    };
}

pub const OREHOPAD: Arkada = arkada!("orehopad", 2.0);
pub const SHAR: Arkada = arkada!("shar", 2.5);
pub const PIROZHKI: Arkada = arkada!("pirozhki", 2.5);
pub const SAD: Arkada = arkada!("sad", 2.0);

pub const ARKADY: [Arkada; 4] = [OREHOPAD, SHAR, PIROZHKI, SAD];

/// Больше пяти предметов в этих аркадах не собирают.
pub const NAIBOLSHIY_SCHYOT: u32 = 5;

/// Части музыки одной аркады: вступление, основа, два слоя, финал.
pub const CHASTI_MUZYKI: [&str; 5] = ["vstuplenie", "osnova", "poluchaetsya", "pochti", "final"];

/// Звук подсказки: он один на все аркады, событий о ней у игр нет.
pub const ZVUK_PODSKAZKI: &str = "podskazka";
