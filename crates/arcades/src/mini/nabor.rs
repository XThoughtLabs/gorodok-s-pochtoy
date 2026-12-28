//! Тридцать игр: чья какая, на каком месте и с какими числами.

use super::dorozhka::Karta;
use super::poymay::Polyot;
use super::protri::Oblast;
use super::{dorozhka, povtori, poymay, protri, schet, vyberi};

/// Вид правил и числа игры.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nastroyka {
    Protri(protri::Chisla),
    Poymay(poymay::Chisla),
    Vyberi(vyberi::Chisla),
    Razlozhi,
    Pary,
    Kartinka,
    Uzor,
    Schet(schet::Chisla),
    Povtori(povtori::Chisla),
    Dorozhka(dorozhka::Chisla),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Igra {
    /// Папка в `assets/arcades`, имя музыки и начало кодов реплик.
    pub kod: &'static str,
    /// Чья игра: имя папки в `assets/geroi`.
    pub hozyain: &'static str,
    /// Которая она в домике: от двух до шести. Первая это прежняя аркада.
    pub mesto: u8,
    pub nastroyka: Nastroyka,
    /// Таблица «событие и звук» (`zvuki.json`).
    pub zvuki: &'static str,
}

const fn oblast(x: i32, y: i32, w: i32, h: i32, oval: bool) -> Oblast {
    Oblast { x, y, w, h, oval }
}

/// Створки окна в теплице: места на её картинке.
const STEKLA: protri::Chisla = [
    oblast(186, 158, 450, 536, false),
    oblast(696, 158, 534, 536, false),
    oblast(1288, 158, 460, 536, false),
];
/// Чайник, колокольчик, труба.
const MED: protri::Chisla = [
    oblast(485, 270, 660, 672, true),
    oblast(575, 260, 480, 729, true),
    oblast(395, 400, 840, 347, true),
];
const NEBO: protri::Chisla = [oblast(240, 200, 1180, 640, false); 3];

const fn karta(doroga: &'static [(i32, i32)], tupiki: &'static [(usize, &'static [(i32, i32)])]) -> Karta {
    Karta { doroga, tupiki }
}

const SAD: dorozhka::Chisla = dorozhka::Chisla {
    gladko: true,
    karty: [
        karta(
            &[
                (330, 340),
                (680, 330),
                (980, 430),
                (980, 640),
                (690, 700),
                (400, 790),
                (470, 960),
                (800, 970),
                (1200, 900),
            ],
            &[],
        ),
        karta(
            &[
                (320, 920),
                (320, 660),
                (560, 540),
                (830, 580),
                (1010, 760),
                (1250, 780),
                (1330, 570),
                (1220, 380),
                (980, 330),
            ],
            &[(3, &[(730, 380), (450, 310)])],
        ),
        karta(
            &[
                (320, 340),
                (600, 330),
                (650, 550),
                (380, 640),
                (340, 890),
                (620, 930),
                (850, 800),
                (890, 580),
                (1130, 500),
                (1330, 660),
                (1290, 910),
            ],
            &[(1, &[(850, 290), (1120, 280)]), (6, &[(1020, 950)])],
        ),
    ],
};

const TRUBY: dorozhka::Chisla = dorozhka::Chisla {
    gladko: false,
    karty: [
        karta(
            &[
                (380, 330),
                (380, 540),
                (800, 540),
                (800, 770),
                (1180, 770),
                (1180, 960),
            ],
            &[],
        ),
        karta(
            &[
                (700, 330),
                (700, 520),
                (360, 520),
                (360, 760),
                (760, 760),
                (760, 960),
                (1200, 960),
            ],
            &[(1, &[(1080, 520), (1080, 710)])],
        ),
        karta(
            &[
                (360, 330),
                (700, 330),
                (700, 550),
                (380, 550),
                (380, 770),
                (720, 770),
                (720, 970),
                (1070, 970),
                (1070, 730),
                (1330, 730),
                (1330, 960),
            ],
            &[(1, &[(1050, 330), (1050, 500)]), (4, &[(380, 980)])],
        ),
    ],
};

/// Созвездия: дом, ковш и мишка.
const ZVYOZDY: dorozhka::Chisla = dorozhka::Chisla {
    gladko: false,
    karty: [
        karta(
            &[(480, 860), (480, 540), (810, 300), (1140, 540), (1140, 860)],
            &[],
        ),
        karta(
            &[
                (320, 400),
                (560, 360),
                (740, 480),
                (900, 640),
                (880, 890),
                (1240, 920),
                (1290, 660),
            ],
            &[],
        ),
        karta(
            &[
                (560, 940),
                (430, 720),
                (580, 550),
                (500, 330),
                (690, 400),
                (900, 400),
                (1090, 330),
                (1010, 550),
                (1160, 720),
                (1030, 940),
                (795, 970),
            ],
            &[],
        ),
    ],
};

macro_rules! igra {
    ($kod:literal, $hozyain:literal, $mesto:literal, $nastroyka:expr) => {
        Igra {
            kod: $kod,
            hozyain: $hozyain,
            mesto: $mesto,
            nastroyka: $nastroyka,
            zvuki: include_str!(concat!("../../../../assets/arcades/", $kod, "/zvuki.json")),
        }
    };
}

use Nastroyka as N;

const fn poymay(polyot: Polyot, vidov: u8) -> Nastroyka {
    N::Poymay(poymay::Chisla { polyot, vidov })
}
const fn vyberi(vidov: u8) -> Nastroyka {
    N::Vyberi(vyberi::Chisla { vidov })
}
const fn schet(na_meste: bool) -> Nastroyka {
    N::Schet(schet::Chisla { na_meste })
}
const fn povtori(predmetov: u8) -> Nastroyka {
    N::Povtori(povtori::Chisla { predmetov })
}

/// Все новые игры: по домикам, в домике по порядку.
pub static IGRY: [Igra; 30] = [
    igra!("enot-teplitsa", "enot", 2, N::Protri(STEKLA)),
    igra!("enot-teni", "enot", 3, vyberi(6)),
    igra!("enot-babochki", "enot", 4, N::Pary),
    igra!("enot-urozhay", "enot", 5, schet(false)),
    igra!("enot-ulitka", "enot", 6, N::Dorozhka(SAD)),
    igra!("belka-listochki", "belka", 2, poymay(Polyot::Vniz, 3)),
    igra!("belka-shishka", "belka", 3, vyberi(7)),
    igra!("belka-kartinka", "belka", 4, N::Kartinka),
    igra!("belka-busy", "belka", 5, N::Uzor),
    igra!("belka-dyatel", "belka", 6, povtori(3)),
    igra!("yozh-blesk", "yozh", 2, N::Protri(MED)),
    igra!("yozh-gayki", "yozh", 3, N::Razlozhi),
    igra!("yozh-chasy", "yozh", 4, N::Kartinka),
    igra!("yozh-girlyanda", "yozh", 5, N::Uzor),
    igra!("yozh-truby", "yozh", 6, N::Dorozhka(TRUBY)),
    igra!("kot-puzyri", "kot", 2, poymay(Polyot::Vverh, 3)),
    igra!("kot-frukty", "kot", 3, N::Razlozhi),
    igra!("kot-pirozhnye", "kot", 4, N::Pary),
    igra!("kot-tort", "kot", 5, schet(false)),
    igra!("kot-orkestr", "kot", 6, povtori(4)),
    igra!("drakonchik-tuchi", "drakonchik", 2, N::Protri(NEBO)),
    igra!("drakonchik-teni", "drakonchik", 3, vyberi(5)),
    igra!("drakonchik-ogonki", "drakonchik", 4, N::Pary),
    igra!("drakonchik-fonariki", "drakonchik", 5, schet(true)),
    igra!("drakonchik-salyut", "drakonchik", 6, povtori(3)),
    igra!("lenivets-svetlyachki", "lenivets", 2, poymay(Polyot::Kruzhit, 1)),
    igra!("lenivets-igrushki", "lenivets", 3, N::Razlozhi),
    igra!("lenivets-son", "lenivets", 4, N::Kartinka),
    igra!("lenivets-busy", "lenivets", 5, N::Uzor),
    igra!("lenivets-zvyozdy", "lenivets", 6, N::Dorozhka(ZVYOZDY)),
];

/// Игра жителя по её месту в домике, от двух до шести.
pub fn nayti(hozyain: &str, mesto: u8) -> Option<&'static Igra> {
    IGRY.iter().find(|i| i.hozyain == hozyain && i.mesto == mesto)
}

pub fn po_kodu(kod: &str) -> Option<&'static Igra> {
    IGRY.iter().find(|i| i.kod == kod)
}
