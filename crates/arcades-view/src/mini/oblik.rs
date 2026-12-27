//! Облик каждой игры: фон, где стоит хозяин и какие картинки ей нужны.

/// Картинки без общих (`obshchee`): те загружены всегда.
type Kartinki = &'static [&'static str];

#[derive(Debug)]
pub struct Oblik {
    pub kod: &'static str,
    pub fon: &'static str,
    /// Видимая часть фона: левый край, верх и сторона в долях. Весь фон: (0, 0, 1).
    pub kusok: (f32, f32, f32),
    /// Точка между ступнями хозяина и его размер.
    pub geroy: (f32, f32, f32),
    /// Предметы игры. Какой из них для чего, знает рисунок её вида.
    pub kartinki: Kartinki,
}

const SPRAVA: (f32, f32, f32) = (1588.0, 1036.0, 0.8);
const VES: (f32, f32, f32) = (0.0, 0.0, 1.0);
/// Кухня поближе: столешница оказывается под мисками и тортом.
const STOL: (f32, f32, f32) = (0.08, 0.0, 0.84);

/// Пути картинок из папки новых игр.
macro_rules! v {
    ($($imya:literal),* $(,)?) => { &[$(concat!("veshchi/", $imya)),*] };
}

const fn o(
    kod: &'static str,
    fon: &'static str,
    kusok: (f32, f32, f32),
    geroy: (f32, f32, f32),
    kartinki: Kartinki,
) -> Oblik {
    Oblik {
        kod,
        fon,
        kusok,
        geroy,
        kartinki,
    }
}

const SAD: &str = "sad/fon.jpg";
const KLADOVAYA: &str = "orehopad/fon.jpg";
const MASTERSKAYA: &str = "karusel/fon.jpg";
const PEKARNYA: &str = "pirozhki/fon.jpg";
const NEBO: &str = "shar/fon.jpg";
const SPALNYA: &str = "podushki/fon.jpg";
const LES: &str = "veshchi/fon-les.jpg";
const TEPLITSA: &str = "veshchi/fon-teplitsa.jpg";
const LUZHAYKA: &str = "veshchi/fon-luzhayka.jpg";
const KOTELNAYA: &str = "veshchi/fon-kotelnaya.jpg";
const NOCH: &str = "veshchi/fon-noch-nebo.jpg";
const POLYANA: &str = "veshchi/fon-noch-polyana.jpg";

/// Облики в том же порядке, что игры в `arcades::mini::IGRY`.
pub static OBLIKI: [Oblik; 30] = [
    // Хозяин ниже подоконника: третья створка вся открыта.
    o(
        "enot-teplitsa",
        TEPLITSA,
        VES,
        (1545.0, 1066.0, 0.74),
        v!["gubka.png", "puzyr.png", "tochka.png"],
    ),
    o(
        "enot-teni",
        SAD,
        VES,
        SPRAVA,
        v![
            "babochka-1.png",
            "ptitsa.png",
            "lyagushka.png",
            "pchela.png",
            "gusenitsa.png",
            "korovka.png",
            "kartochka.png",
            "ramka.png",
        ],
    ),
    o(
        "enot-babochki",
        SAD,
        VES,
        SPRAVA,
        v![
            "babochka-1.png",
            "babochka-2.png",
            "babochka-3.png",
            "babochka.png",
            "babochka-bok-1.png",
            "babochka-bok-2.png",
            "babochka-bok-3.png",
            "kartochka.png",
            "rubashka.png",
        ],
    ),
    o(
        "enot-urozhay",
        SAD,
        VES,
        SPRAVA,
        v![
            "pomidor.png",
            "morkov.png",
            "ogurets.png",
            "yabloko.png",
            "kartochka.png",
            "korzina.png",
            "galochka.png",
            "korzina-pered.png",
        ],
    ),
    o(
        "enot-ulitka",
        LUZHAYKA,
        VES,
        SPRAVA,
        v![
            "ulitka.png",
            "domik-ulitki.png",
            "romashka.png",
            "grib.png",
            "liniya.png",
            "tochka.png",
        ],
    ),
    o(
        "belka-listochki",
        LES,
        VES,
        (1610.0, 1040.0, 0.8),
        v![
            "list-1.png",
            "list-2.png",
            "list-3.png",
            "list-iznanka-1.png",
            "list-iznanka-2.png",
            "list-bok-3.png",
            "korzina.png",
            "korzina-pered.png",
        ],
    ),
    o(
        "belka-shishka",
        KLADOVAYA,
        VES,
        SPRAVA,
        &[
            "orehopad/oreh-1.png",
            "orehopad/oreh-2.png",
            "orehopad/oreh-3.png",
            "orehopad/oreh-4.png",
            "veshchi/grib.png",
            "veshchi/list-1.png",
            "veshchi/yagoda-krasnaya.png",
            "veshchi/kartochka.png",
            "veshchi/ramka.png",
        ],
    ),
    o(
        "belka-kartinka",
        KLADOVAYA,
        VES,
        SPRAVA,
        v!["kartinka-belki.jpg", "ramka.png"],
    ),
    o(
        "belka-busy",
        KLADOVAYA,
        VES,
        SPRAVA,
        v![
            "yagoda-krasnaya.png",
            "yagoda-sinyaya.png",
            "yagoda-zolotaya.png",
            "liniya.png",
        ],
    ),
    o(
        "belka-dyatel",
        LES,
        VES,
        SPRAVA,
        v![
            "pen-1.png",
            "pen-2.png",
            "pen-3.png",
            "dyatel.png",
            "dyatel-stuchit.png",
            "dyatel-rad.png",
            "tochka.png",
        ],
    ),
    o(
        "yozh-blesk",
        MASTERSKAYA,
        VES,
        SPRAVA,
        v!["chaynik.png", "kolokolchik.png", "truba-muz.png", "tryapka.png"],
    ),
    o(
        "yozh-gayki",
        MASTERSKAYA,
        VES,
        SPRAVA,
        v![
            "gayka.png",
            "bolt.png",
            "pruzhina.png",
            "gayka-bok.png",
            "bolt-shlyapka.png",
            "yashchik.png",
            "yashchik-pered.png",
        ],
    ),
    o(
        "yozh-chasy",
        MASTERSKAYA,
        VES,
        SPRAVA,
        v!["kartinka-chasov.jpg", "ramka.png"],
    ),
    o(
        "yozh-girlyanda",
        MASTERSKAYA,
        VES,
        SPRAVA,
        v!["lampochka.png", "liniya.png"],
    ),
    o(
        "yozh-truby",
        MASTERSKAYA,
        VES,
        SPRAVA,
        v![
            "sharik.png",
            "voronka.png",
            "kolokolchik.png",
            "kolokolchik-zvenit.png",
            "liniya.png",
            "tochka.png",
        ],
    ),
    o(
        "kot-puzyri",
        PEKARNYA,
        STOL,
        SPRAVA,
        v![
            "puzyr.png",
            "lohan.png",
            "chashka.png",
            "chashka-vverh.png",
            "miska.png",
            "tarelka.png",
            "tarelki.png",
        ],
    ),
    o(
        "kot-frukty",
        PEKARNYA,
        STOL,
        SPRAVA,
        v![
            "yabloko.png",
            "grusha.png",
            "apelsin.png",
            "yabloko-bok.png",
            "grusha-bok.png",
            "miska.png",
            "miska-pered.png",
        ],
    ),
    o(
        "kot-pirozhnye",
        PEKARNYA,
        STOL,
        SPRAVA,
        v![
            "ekler.png",
            "keks.png",
            "plyushka.png",
            "korzinochka.png",
            "kryshka.png",
            "tarelka.png",
            "doska.png",
        ],
    ),
    o(
        "kot-tort",
        PEKARNYA,
        STOL,
        SPRAVA,
        v![
            "klubnika.png",
            "tort.png",
            "kartochka.png",
            "galochka.png",
            "doska.png",
        ],
    ),
    o(
        "kot-orkestr",
        PEKARNYA,
        STOL,
        SPRAVA,
        v![
            "kastryulya.png",
            "skovoroda.png",
            "kastryulka.png",
            "kastryulka-prygaet.png",
            "tarelki.png",
            "lozhka.png",
            "tochka.png",
        ],
    ),
    o(
        "drakonchik-tuchi",
        NEBO,
        VES,
        SPRAVA,
        v![
            "tucha.png",
            "oblachko.png",
            "solntse.png",
            "raduga.png",
            "zmey.png",
        ],
    ),
    o(
        "drakonchik-teni",
        NEBO,
        VES,
        SPRAVA,
        &[
            "veshchi/samolyot.png",
            "shar/shar.png",
            "veshchi/raketa.png",
            "veshchi/sova.png",
            "veshchi/zmey.png",
            "veshchi/kartochka.png",
            "veshchi/ramka.png",
        ],
    ),
    o(
        "drakonchik-ogonki",
        KOTELNAYA,
        VES,
        SPRAVA,
        v!["dvertsa.png", "dvertsa-otkryta.png", "ogonyok-belyy.png"],
    ),
    o(
        "drakonchik-fonariki",
        POLYANA,
        VES,
        SPRAVA,
        v![
            "fonar.png",
            "fonar-gorit.png",
            "kartochka.png",
            "galochka.png",
            "liniya.png",
        ],
    ),
    o(
        "drakonchik-salyut",
        NOCH,
        VES,
        SPRAVA,
        v![
            "raketa.png",
            "raketa-2.png",
            "raketa-3.png",
            "tochka.png",
            "liniya.png",
        ],
    ),
    o(
        "lenivets-svetlyachki",
        POLYANA,
        VES,
        (1610.0, 1040.0, 0.8),
        v![
            "svetlyachok.png",
            "svetlyachok-2.png",
            "fonar.png",
            "fonar-gorit.png",
        ],
    ),
    o(
        "lenivets-igrushki",
        SPALNYA,
        VES,
        SPRAVA,
        v![
            "mishka.png",
            "myach.png",
            "kubik.png",
            "mishka-szadi.png",
            "myach-bok.png",
            "kubik-ugol.png",
            "korzina-igrushek.png",
            "korzina-igrushek-pered.png",
        ],
    ),
    o(
        "lenivets-son",
        SPALNYA,
        VES,
        SPRAVA,
        v!["kartinka-sna.jpg", "ramka.png"],
    ),
    o(
        "lenivets-busy",
        SPALNYA,
        VES,
        SPRAVA,
        v!["zvezda.png", "luna.png", "oblachko.png", "liniya.png"],
    ),
    o(
        "lenivets-zvyozdy",
        NOCH,
        VES,
        SPRAVA,
        v![
            "zvezda.png",
            "domik.png",
            "kovshik.png",
            "mishka.png",
            "liniya.png",
            "tochka.png",
        ],
    ),
];

/// Облик игры по её коду. Есть у каждой игры, это проверяет тест.
pub fn oblik(kod: &str) -> &'static Oblik {
    OBLIKI.iter().find(|o| o.kod == kod).unwrap_or(&OBLIKI[0])
}

/// Все картинки игры, кроме общих: фон и предметы.
pub fn kartinki(kod: &str) -> Vec<&'static str> {
    let o = oblik(kod);
    std::iter::once(o.fon).chain(o.kartinki.iter().copied()).collect()
}
