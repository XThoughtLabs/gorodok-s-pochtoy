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
/// Играет, пока житель сидит в углу.
pub const MUSIC_CORNER: &str = "muz-ugol";
pub const MUSIC_ALBUM: &str = "muz-albom";
pub const MUSIC_EVENING: &str = "muz-vecher";
pub const MUSIC_LULLABY: &str = "muz-kolybelnaya";
/// Письмо доставлено: играет, пока хозяин и голубь радуются.
pub const MUSIC_REWARD: &str = "muz-pismo-doshlo";
pub const PIGEON_NOTE: &str = "nota-golub-fleyta";
pub const YAWN: &str = "zevok-lenivca";
/// Кнопка «играть».
pub const PLAY: &str = "knopka-igrat";

/// Идут по кругу, пока движется тележка или житель.
pub const WHEELS: &str = "kolesa";
pub const STEPS: &str = "shagi";
/// Понуро идёт в угол.
pub const TRUDGE: &str = "shagi-ponurye";

/// Тихий фон места: слышно, где мы. Играет по кругу вместе с музыкой.
pub const AIR_SQUARE: &str = "fon-ploshchad";
pub const AIR_GARDEN: &str = "fon-sad";
pub const AIR_PANTRY: &str = "fon-kladovaya";
pub const AIR_WORKSHOP: &str = "fon-masterskaya";
pub const AIR_BAKERY: &str = "fon-pekarnya";
pub const AIR_FLIGHT: &str = "fon-shar";
pub const AIR_EVENING: &str = "fon-vecher";
pub const AIRS: [&str; 7] = [
    AIR_SQUARE,
    AIR_GARDEN,
    AIR_PANTRY,
    AIR_WORKSHOP,
    AIR_BAKERY,
    AIR_FLIGHT,
    AIR_EVENING,
];

/// Звуки одного события: они идут по очереди, чтобы не надоедать.
pub type Turn = &'static [&'static str];

/// Нажатие на голубя: его нотка, потом воркует.
pub const PIGEON: Turn = &[PIGEON_NOTE, "golub-1", "golub-2"];
/// Дверь дома: вошли или собрались уезжать.
pub const DOOR_OPENED: Turn = &["dver-otkrylas-1", "dver-otkrylas-2"];
/// Уехали.
pub const DOOR_CLOSED: Turn = &["dver-zakrylas-1", "dver-zakrylas-2"];
/// Из дома в мини-игру и обратно.
pub const PASSAGE: Turn = &["perehod-1", "perehod-2"];
pub const CART: Turn = &["telezhka-din-din", "telezhka-din-din-2"];
pub const CART_STOPPED: Turn = &["telezhka-vstala"];
/// Птичка подпрыгивает и поёт.
pub const BIRD: Turn = &[
    "pryzhok-pruzhinka",
    "pryzhok-pruzhinka-2",
    "pryzhok-pruzhinka-3",
];
pub const BIRD_SONG: Turn = &["ptica-1", "ptica-2"];
pub const BELL: Turn = &[
    "kolokol-1",
    "kolokol-2",
    "kolokol-3",
    "kolokol-4",
    "kolokol-5",
    "kolokol-6",
    "kolokol-7",
    "kolokol-8",
];
pub const FOUNTAIN: Turn = &[
    "lesenka-1",
    "lesenka-2",
    "lesenka-3",
    "lesenka-4",
    "lesenka-5",
    "lesenka-6",
    "lesenka-7",
    "lesenka-8",
];
/// Конверты появились на площади.
pub const LETTERS_SHOWN: Turn = &["pisma-poyavilis"];
/// Конверт прыгает в тележку.
pub const LETTER_TAKEN: Turn = &["pismo-v-telezhku"];
/// Приехали не к тому: мягко, без осуждения.
pub const NOT_NOW: Turn = &["ne-seychas-1", "ne-seychas-2"];
/// Хозяин раскрывает письмо.
pub const LETTER_OPENED: Turn = &["pismo-raskryto-1", "pismo-raskryto-2"];
/// Письмо доставлено: почта ставит штемпель.
pub const DELIVERED: Turn = &["shtempel-1", "shtempel-2"];
pub const STAMP: Turn = &["marka-chpok", "marka-chpok-2"];
pub const GIFT: Turn = &["podarok", "podarok-2"];
/// Праздник: круг мини-игр пройден у всех.
pub const PARTY: Turn = &["vse-ispravleno"];
/// Предмет взят.
pub const TAKEN: Turn = &["predmet-vzyat-1", "predmet-vzyat-2", "predmet-vzyat-3"];
/// Не туда: предмет катится обратно.
pub const MISS: Turn = &["neudacha-1", "neudacha-2", "neudacha-3"];
/// И сам катится на место.
pub const ROLLS_BACK: Turn = &["katitsya-nazad-1", "katitsya-nazad-2"];
pub const HINT: Turn = &["podskazka"];
pub const ROUND: Turn = &["raund-1", "raund-2"];
pub const BUSH: Turn = &["kust-1", "kust-2", "kust-3"];
pub const GRASSHOPPER: Turn = &["kuznechik-1", "kuznechik-2"];
pub const NUT: Turn = &[
    "oreh-v-korzinku-1",
    "oreh-v-korzinku-2",
    "oreh-v-korzinku-3",
];
pub const GEAR: Turn = &["shesterenka-1", "shesterenka-2"];
/// Собранный механизм сделал пол-оборота.
pub const MECHANISM: Turn = &["mehanizm"];
pub const FOUNTAIN_FIXED: Turn = &["fontan"];
pub const CAROUSEL_FIXED: Turn = &["karusel-pochinena"];
pub const CLOCK_FIXED: Turn = &["chasy"];
pub const ALBUM_OPENED: Turn = &["albom-otkryt"];
pub const ALBUM_CLOSED: Turn = &["albom-zakryt"];
/// Окошки гаснут: ноты колыбельной по порядку.
pub const WINDOWS: Turn = &[
    "okoshko-1",
    "okoshko-2",
    "okoshko-3",
    "okoshko-4",
    "okoshko-5",
    "okoshko-6",
];
pub const MOON: Turn = &["luna"];
pub const CRICKET: Turn = &["nochnoy-sverchok-1", "nochnoy-sverchok-2"];
/// Кнопка «Иди в угут» появилась и зовёт.
pub const CORNER_CALLS: Turn = &["knopka-zovet-bubenchik"];
/// Житель вышел шалить.
pub const SURPRISE: Turn = &["udivlenie"];
/// Садится в углу на табуретку, потом спрыгивает с неё.
pub const STOOL: Turn = &["taburetka"];
pub const JUMPED_OFF: Turn = &["prizemlenie-1", "prizemlenie-2"];
/// Сами проказы: лейка, топоток с маркой, ключ, огонёк, подушка. Кот просто ест.
pub const WATERING: Turn = &["leyka"];
pub const SCURRY: Turn = &["topotok-s-dobychey"];
pub const KEY: Turn = &["klyuch"];
pub const PUFF: Turn = &["pyh-1", "pyh-2"];
pub const PILLOW: Turn = &["podushka-1", "podushka-2"];
/// Проказа исправлена.
pub const FIXED: Turn = &["vse-ispravleno"];
pub const YUM: Turn = &["nyam-1", "nyam-2", "nyam-3"];

/// Все короткие звуки, которые может назвать ядро.
pub fn effects() -> Vec<&'static str> {
    let turns = [
        PIGEON,
        DOOR_OPENED,
        DOOR_CLOSED,
        PASSAGE,
        CART,
        CART_STOPPED,
        BIRD,
        BIRD_SONG,
        BELL,
        FOUNTAIN,
        LETTERS_SHOWN,
        LETTER_TAKEN,
        NOT_NOW,
        LETTER_OPENED,
        DELIVERED,
        STAMP,
        GIFT,
        TAKEN,
        MISS,
        ROLLS_BACK,
        HINT,
        ROUND,
        BUSH,
        GRASSHOPPER,
        NUT,
        GEAR,
        MECHANISM,
        FOUNTAIN_FIXED,
        CAROUSEL_FIXED,
        CLOCK_FIXED,
        YUM,
        CORNER_CALLS,
        SURPRISE,
        STOOL,
        JUMPED_OFF,
        WATERING,
        SCURRY,
        KEY,
        PUFF,
        PILLOW,
        FIXED,
        WINDOWS,
        MOON,
        CRICKET,
        ALBUM_OPENED,
        ALBUM_CLOSED,
    ];
    let mut all = vec![PLAY, YAWN, WHEELS, STEPS, TRUDGE];
    all.extend(turns.into_iter().flatten());
    all.extend(Resident::ALL.map(Resident::note));
    all.extend(crate::arcade::effects());
    all.sort_unstable();
    all.dedup();
    all
}
