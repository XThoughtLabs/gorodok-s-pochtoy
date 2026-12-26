//! Жители и коды звуков. Код звука это имя в списке файлов игры.

use serde::{Deserialize, Serialize};

/// Жители шести домов. Голубь живёт на почте и сюда не входит.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Resident {
    Enot,
    Belka,
    Yozh,
    Kot,
    Drakonchik,
    Lenivets,
}

impl Resident {
    pub const ALL: [Resident; 6] = [
        Resident::Enot,
        Resident::Belka,
        Resident::Yozh,
        Resident::Kot,
        Resident::Drakonchik,
        Resident::Lenivets,
    ];

    /// Код в списке файлов: кукла `enot`, дом `dom-enot`, комната `fon-enot`.
    pub fn code(self) -> &'static str {
        match self {
            Resident::Enot => "enot",
            Resident::Belka => "belka",
            Resident::Yozh => "yozh",
            Resident::Kot => "kot",
            Resident::Drakonchik => "drakonchik",
            Resident::Lenivets => "lenivets",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// Открыт ли дом днём. Ленивец днём дремлет.
    pub fn at_home_by_day(self) -> bool {
        self != Resident::Lenivets
    }

    /// Нотка жителя.
    pub fn note(self) -> &'static str {
        match self {
            Resident::Enot => "nota-enot-struna",
            Resident::Belka => "nota-belka-ksilofon",
            Resident::Yozh => "nota-ezh-treshchotka",
            Resident::Kot => "nota-kot-akkordeon",
            Resident::Drakonchik => "nota-drakonchik-tuba",
            Resident::Lenivets => "nota-lenivec-chelesta",
        }
    }

    /// Музыка его дома.
    pub fn music(self) -> &'static str {
        match self {
            Resident::Enot => "muz-dom-enot",
            Resident::Belka => "muz-dom-belka",
            Resident::Yozh => "muz-dom-yozh",
            Resident::Kot => "muz-dom-kot",
            Resident::Drakonchik => "muz-dom-drakonchik",
            Resident::Lenivets => "muz-dom-lenivets",
        }
    }
}

/// Мелодия начала: идёт один раз, песенка заставки вступает поверх её хвоста.
pub const MUSIC_INTRO: &str = "muz-nachalo";
pub const MUSIC_TITLE: &str = "muz-zastavka";
pub const MUSIC_SQUARE: &str = "muz-ploshchad";
pub const PIGEON_NOTE: &str = "nota-golub-fleyta";
pub const YAWN: &str = "zevok-lenivca";
/// Кнопка «играть» и дверь отвечают колоколом почты.
pub const PLAY: &str = "kolokol-8";
pub const DOOR: &str = "podskazka";
pub const CART: [&str; 2] = ["telezhka-din-din", "telezhka-din-din-2"];
pub const BIRD: [&str; 3] = [
    "pryzhok-pruzhinka",
    "pryzhok-pruzhinka-2",
    "pryzhok-pruzhinka-3",
];
pub const BELL: [&str; 8] = [
    "kolokol-1",
    "kolokol-2",
    "kolokol-3",
    "kolokol-4",
    "kolokol-5",
    "kolokol-6",
    "kolokol-7",
    "kolokol-8",
];
pub const FOUNTAIN: [&str; 8] = [
    "lesenka-1",
    "lesenka-2",
    "lesenka-3",
    "lesenka-4",
    "lesenka-5",
    "lesenka-6",
    "lesenka-7",
    "lesenka-8",
];

/// Все короткие звуки, которые может назвать ядро.
pub fn effects() -> Vec<&'static str> {
    let mut all = vec![PIGEON_NOTE, YAWN, DOOR];
    all.extend(CART);
    all.extend(BIRD);
    all.extend(BELL);
    all.extend(FOUNTAIN);
    all.extend(Resident::ALL.map(Resident::note));
    all
}
