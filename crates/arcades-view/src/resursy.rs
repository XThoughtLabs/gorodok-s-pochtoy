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
pub const KARUSEL: Arkada = arkada!("karusel", 2.0);
pub const PODUSHKI: Arkada = arkada!("podushki", 3.0);

pub const ARKADY: [Arkada; 6] = [OREHOPAD, SHAR, PIROZHKI, SAD, KARUSEL, PODUSHKI];

/// Части музыки одной аркады: вступление, основа, два слоя, финал.
pub const CHASTI_MUZYKI: [&str; 5] = ["vstuplenie", "osnova", "poluchaetsya", "pochti", "final"];

/// Звук подсказки: он один на все аркады, событий о ней у игр нет.
pub const ZVUK_PODSKAZKI: &str = "podskazka";

/// Хозяева аркад в том же порядке: имена папок в `assets/geroi`.
pub const GEROI: [&str; 6] = ["belka", "drakonchik", "kot", "enot", "yozh", "lenivets"];

/// Позы для аркад: движение героя и кукла из `assets/arcades`, у которой оно есть.
/// Остальные движения есть у самих героев.
pub const POZY: &[(&str, &str)] = &[
    ("stoit-s-leykoy", "pozy/enot-s-leykoy"),
    ("idyot-s-leykoy", "pozy/enot-s-leykoy"),
    ("polivaet", "pozy/enot-s-leykoy"),
    ("derzhit-klyuch", "pozy/yozh-krutit-klyuch"),
    ("krutit-klyuch", "pozy/yozh-krutit-klyuch"),
    ("krutit-klyuch-odin", "pozy/yozh-krutit-klyuch"),
    ("tyanetsya", "pozy/kot-tyanetsya"),
    ("derzhitsya", "pozy/drakonchik-derzhitsya"),
    ("derzhitsya-paltsy", "pozy/drakonchik-derzhitsya"),
    ("na-chetyryoh", "pozy/lenivets-na-chetyryoh"),
    ("lezet-v-krovat", "pozy/lenivets-lezet-v-krovat"),
    ("oy", "pozy/belka-oy"),
];

/// В какой кукле у героя это движение: в позе для аркад или в нём самом.
pub fn kukla_dvizheniya(geroy: &'static str, dvizhenie: &str) -> &'static str {
    POZY.iter()
        .find(|(d, _)| *d == dvizhenie)
        .map_or(geroy, |(_, kukla)| kukla)
}

/// Все куклы аркад: шестеро героев и их позы.
pub fn kukly() -> Vec<&'static str> {
    let mut vse = GEROI.to_vec();
    for (_, kukla) in POZY {
        if !vse.contains(kukla) {
            vse.push(kukla);
        }
    }
    vse
}

/// Описание куклы, путь от папки `assets`.
pub fn fayl_kukly(kukla: &str) -> String {
    let papka = if kukla.starts_with("pozy/") {
        "arcades"
    } else {
        "geroi"
    };
    format!("{papka}/{kukla}/kukla.json")
}

/// Все картинки из `assets/arcades`, которые рисуют сцены.
pub const KARTINKI: &[&str] = &[
    "karusel/fon.jpg",
    "karusel/kolonna.png",
    "karusel/krysha.png",
    "karusel/loshadka-bok.png",
    "karusel/loshadka-pered.png",
    "karusel/loshadka-szadi.png",
    "karusel/niz.png",
    "karusel/shest.png",
    "karusel/shesterenka.png",
    "obshchee/knopka-igrat.png",
    "obshchee/knopka-nazad.png",
    "obshchee/koltso.png",
    "obshchee/krug.png",
    "obshchee/luchi.png",
    "obshchee/ramka.png",
    "obshchee/ruka.png",
    "obshchee/schyot.png",
    "obshchee/svet.png",
    "obshchee/ten.png",
    "obshchee/zvezda.png",
    "orehopad/fon.jpg",
    "orehopad/korzinka-pered.png",
    "orehopad/korzinka.png",
    "orehopad/luch.png",
    "orehopad/oreh-1.png",
    "orehopad/oreh-2.png",
    "orehopad/oreh-3.png",
    "orehopad/oreh-4.png",
    "pirozhki/doska.png",
    "pirozhki/fon.jpg",
    "pirozhki/korzina.png",
    "pirozhki/par.png",
    "pirozhki/rumyanyy-bok.png",
    "pirozhki/rumyanyy-niz.png",
    "pirozhki/rumyanyy-pered.png",
    "pirozhki/syroy-bok.png",
    "pirozhki/syroy-niz.png",
    "pirozhki/syroy-pered.png",
    "podushki/fon.jpg",
    "podushki/luna.png",
    "podushki/podushka-bok.png",
    "podushki/podushka-letit.png",
    "podushki/podushka-pered.png",
    "podushki/podushka-prodavlena.png",
    "podushki/spit.png",
    "sad/fon.jpg",
    "sad/kaplya.png",
    "sad/kust-bodryy.png",
    "sad/kust-butony.png",
    "sad/kust-ponik.png",
    "sad/kust-tsvety-1.png",
    "sad/kust-tsvety-2.png",
    "sad/kust-tsvety-3.png",
    "sad/kust-tsvety-4.png",
    "sad/kust-tsvety-5.png",
    "sad/kust-vyanet.png",
    "sad/leyka.png",
    "sad/tsvetok-1.png",
    "sad/tsvetok-2.png",
    "sad/tsvetok-3.png",
    "sad/tsvetok-4.png",
    "sad/tsvetok-5.png",
    "sad/tucha.png",
    "shar/fon.jpg",
    "shar/iskra.png",
    "shar/oblako.png",
    "shar/shar-pered.png",
    "shar/shar.png",
];
