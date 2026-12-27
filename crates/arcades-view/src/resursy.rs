//! Список аркад и мини-игр и их файлы из `assets/arcades`.

use arcades::mini::IGRY;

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

/// То же `osnova_cherez` у тридцати мини-игр, в порядке [`IGRY`].
const OSNOVA_MINI: [(&str, f32); 30] = [
    ("enot-teplitsa", 2.069),
    ("enot-teni", 2.727),
    ("enot-babochki", 2.5),
    ("enot-urozhay", 2.0),
    ("enot-ulitka", 2.5),
    ("belka-listochki", 2.609),
    ("belka-shishka", 1.905),
    ("belka-kartinka", 2.143),
    ("belka-busy", 2.0),
    ("belka-dyatel", 1.818),
    ("yozh-blesk", 1.935),
    ("yozh-gayki", 2.143),
    ("yozh-chasy", 2.0),
    ("yozh-girlyanda", 2.4),
    ("yozh-truby", 2.069),
    ("kot-puzyri", 2.727),
    ("kot-frukty", 1.905),
    ("kot-pirozhnye", 3.214),
    ("kot-tort", 2.0),
    ("kot-orkestr", 1.818),
    ("drakonchik-tuchi", 2.857),
    ("drakonchik-teni", 2.069),
    ("drakonchik-ogonki", 2.222),
    ("drakonchik-fonariki", 2.0),
    ("drakonchik-salyut", 1.818),
    ("lenivets-svetlyachki", 5.0),
    ("lenivets-igrushki", 3.0),
    ("lenivets-son", 5.455),
    ("lenivets-busy", 4.737),
    ("lenivets-zvyozdy", 5.714),
];

/// Коды всех игр: шесть аркад, за ними тридцать мини-игр.
pub fn kody_igr() -> impl Iterator<Item = &'static str> {
    let arkady = ARKADY.iter().map(|a| a.kod);
    arkady.chain(IGRY.iter().map(|i| i.kod))
}

/// Через сколько секунд после начала вступления игры `kod` запускаются петли её музыки.
pub fn osnova_cherez(kod: &str) -> f32 {
    let arkada = ARKADY.iter().find(|a| a.kod == kod).map(|a| a.osnova_cherez);
    let mini = || OSNOVA_MINI.iter().find(|m| m.0 == kod).map(|m| m.1);
    // Все игры в списках есть, это проверяет тест.
    arkada.or_else(mini).unwrap_or(2.0)
}

/// Замочек на игре, которая ещё закрыта: его рисует полка в домике.
pub const ZAMOK: &str = "veshchi/zamochek.png";

/// Картинка мини-игры для полки в домике: снимок самой игры, путь от `assets/arcades`.
pub fn plitka_mini(kod: &str) -> String {
    format!("{kod}/plitka.jpg")
}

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

/// Все картинки из `assets/arcades`, которые рисуют шесть аркад. Картинки мини-игр
/// перечисляет `mini::oblik::kartinki`.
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
