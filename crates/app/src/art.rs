//! Картинки городка. Площадь и герои загружаются один раз и остаются в памяти, фон
//! комнаты живёт, пока комната открыта.

use arcades_view::resursy;
use gorodok_core::content::Resident;
use gorodok_core::tasks::nuts;
use kit::assets::{self, Manifest};
use kit::gfx::{load_font, Font, PuppetLoading, PuppetSprite};
use macroquad::texture::Texture2D;
use std::collections::{BTreeMap, VecDeque};

/// Кадров в картинке фонтана.
pub const FOUNTAIN_FRAMES: usize = 8;

pub mod anim {
    //! Движения кукол, которые нужны заставке, площади и комнатам.
    pub const IDLE: &str = "dyshit-morgaet";
    pub const HAPPY: &str = "raduetsya";
    pub const WAVE: &str = "mashet";
    pub const WALK: &str = "idyot";
    pub const TALK: &str = "govorit";
    pub const DOZE: &str = "dremlet";
    /// Понуро идёт в угол; лицо надутое.
    pub const TRUDGE: &str = "idyot-v-ugol";
    /// Дракончик пыхает огоньком.
    pub const PUFF: &str = "pyhaet-ogonkom";
    /// Лицо, с которым герой говорит, и лицо, когда он ворчит.
    pub const CALM_FACE: &str = "spokoynoe";
    pub const CROSS_FACE: &str = "nadulsya";
}

pub struct Bell {
    pub frame: Texture2D,
    pub bell: Texture2D,
    pub rope: Texture2D,
    /// Ось качания долями картинки.
    pub axis: [f32; 2],
}

/// Предметы писем и заданий.
pub struct Props {
    pub envelope: Texture2D,
    pub stamp: Texture2D,
    pub hand: Texture2D,
    pub star: Texture2D,
    /// Фонарик над домом: горит и ещё не горит.
    pub lantern: Texture2D,
    pub dark_lantern: Texture2D,
    pub gift: Texture2D,
    pub bush: Texture2D,
    pub grasshopper: Texture2D,
    /// По видам: грецкий, лесной, шишка, жёлудь.
    pub nuts: Vec<Texture2D>,
    pub basket: Texture2D,
    pub gear: Texture2D,
    pub socket: Texture2D,
    pub carousel: Texture2D,
    pub clock: Texture2D,
    pub hour_hand: Texture2D,
    pub minute_hand: Texture2D,
    pub pie: Texture2D,
    pub cut_pie: Texture2D,
    pub piece: Texture2D,
    pub plate: Texture2D,
}

pub struct Town {
    pub props: Props,
    pub ground: Texture2D,
    pub houses: Vec<Texture2D>,
    /// Откуда идёт дым, долями картинки дома.
    pub smoke: Vec<Option<[f32; 2]>>,
    pub post: Texture2D,
    pub fountain: Vec<Texture2D>,
    pub tree: Texture2D,
    pub bird: Texture2D,
    /// Где сидит птичка: середина её низа долями картинки дерева.
    pub perch: [f32; 2],
    pub bell: Bell,
    pub cart: Texture2D,
    pub cart_front: Texture2D,
    pub corner: Texture2D,
    pub stool: Texture2D,
    pub sign: Texture2D,
    pub moon: Texture2D,
    pub album: Texture2D,
    pub garland: Texture2D,
    /// Кнопка «назад», та же, что в аркадах.
    pub back: Texture2D,
    /// Шрифт настроек взрослого и чисел в альбоме.
    pub font: Font,
    pub flowers: Texture2D,
    pub bench: Texture2D,
    pub lamp: Texture2D,
    pub door: Texture2D,
    pub pigeon: PuppetSprite,
    pub residents: Vec<PuppetSprite>,
}

fn house_code(r: Resident) -> String {
    format!("dom-{}", r.code())
}

/// Код фона комнаты.
pub fn room_code(r: Resident) -> String {
    format!("fon-{}", r.code())
}

/// Коды всех картинок площади: сначала дома, они нужны уже заставке.
pub fn town_codes() -> Vec<String> {
    let mut codes = Resident::ALL.map(house_code).to_vec();
    codes.extend((1..=FOUNTAIN_FRAMES).map(|i| format!("fontan-{i}")));
    codes.extend(
        [
            "fon-ploshchad",
            "pochta",
            "derevo",
            "ptichka",
            "kolokol-rama",
            "kolokol-tolko-kolokol",
            "kolokol-veryovka-speredi",
            "telezhka",
            "telezhka-pered",
            "ugol",
            "taburetka",
            "tablichka",
            "luna",
            "albom",
            "flazhki",
            "knopka-nazad",
            "klumba",
            "skameyka",
            "fonar",
            "dver",
            "konvert",
            "marka",
            "ruka",
            "zvezda",
            "fonarik-gorit",
            "fonarik",
            "podarok-korobka",
            "kust",
            "kuznechik",
            "oreh-1",
            "oreh-2",
            "oreh-3",
            "oreh-4",
            "korzinka",
            "shesterenka",
            "gnezdo",
            "karusel",
            "chasy",
            "strelka-chasovaya",
            "strelka-minutnaya",
            "pirog",
            "pirog-nadrezannyy",
            "kusochek",
            "tarelka",
        ]
        .map(str::to_string),
    );
    codes
}

fn path<'a>(manifest: &'a Manifest, code: &str) -> Result<&'a str, String> {
    manifest
        .images
        .get(code)
        .map(String::as_str)
        .ok_or_else(|| format!("manifest: net kartinki {code}"))
}

/// Загружает картинку по коду.
pub async fn image(manifest: &Manifest, code: &str) -> Result<Texture2D, String> {
    assets::load_texture(path(manifest, code)?).await
}

fn point(manifest: &Manifest, name: &str) -> Result<[f32; 2], String> {
    manifest
        .points
        .get(name)
        .copied()
        .ok_or_else(|| format!("manifest: net tochki {name}"))
}

/// Начинает загрузку героя: `None` это голубь.
async fn hero(manifest: &Manifest, who: Option<Resident>) -> Result<PuppetLoading, String> {
    let code = who.map_or("golub", Resident::code);
    let file = manifest
        .puppets
        .get(code)
        .ok_or_else(|| format!("manifest: net geroya {code}"))?;
    PuppetLoading::start(file).await
}

/// Проверяет, что у героя есть все движения.
fn complete(sprite: PuppetSprite, who: Option<Resident>) -> Result<PuppetSprite, String> {
    let missing = needed_animations(who)
        .iter()
        .find(|a| !sprite.puppet.has_animation(a));
    match missing {
        Some(a) => {
            let code = who.map_or("golub", Resident::code);
            Err(format!("{code}: net dvizheniya {a}"))
        }
        None => Ok(sprite),
    }
}

/// Голубь: он на экране с первого кадра заставки.
pub async fn load_pigeon(manifest: &Manifest) -> Result<PuppetSprite, String> {
    let mut loading = hero(manifest, None).await?;
    while !loading.next().await? {}
    complete(loading.finish(), None)
}

/// Движения, без которых герой не выйдет ни в заставку, ни на площадь.
pub fn needed_animations(r: Option<Resident>) -> &'static [&'static str] {
    match r {
        None => &[anim::IDLE, anim::HAPPY, anim::WAVE, anim::WALK, anim::TALK],
        Some(Resident::Lenivets) => &[
            anim::IDLE,
            anim::HAPPY,
            anim::WAVE,
            anim::TALK,
            anim::WALK,
            anim::TRUDGE,
            anim::DOZE,
        ],
        Some(Resident::Drakonchik) => &[
            anim::IDLE,
            anim::HAPPY,
            anim::WAVE,
            anim::TALK,
            anim::WALK,
            anim::TRUDGE,
            anim::PUFF,
        ],
        Some(_) => &[
            anim::IDLE,
            anim::HAPPY,
            anim::WAVE,
            anim::TALK,
            anim::WALK,
            anim::TRUDGE,
        ],
    }
}

const FONT: &str = "shrift/nunito-800.ttf";

enum Job {
    Font,
    Picture(String),
    Hero(Resident),
}

/// Загрузка площади по одной картинке за раз, пока идёт заставка.
pub struct Loading {
    jobs: VecDeque<Job>,
    pictures: BTreeMap<String, Texture2D>,
    /// Житель, у которого загружены ещё не все части.
    hero: Option<PuppetLoading>,
    font: Option<Font>,
    residents: Vec<PuppetSprite>,
    pub pigeon: PuppetSprite,
}

impl Loading {
    /// Порядок загрузки: дом и его житель, по порядку выхода в заставке, потом остальное.
    pub fn new(pigeon: PuppetSprite) -> Loading {
        let mut codes = town_codes();
        let rest = codes.split_off(Resident::ALL.len());
        let mut jobs = VecDeque::new();
        for (house, r) in codes.into_iter().zip(Resident::ALL) {
            jobs.push_back(Job::Picture(house));
            jobs.push_back(Job::Hero(r));
        }
        jobs.extend(rest.into_iter().map(Job::Picture));
        jobs.push_back(Job::Font);
        Loading {
            jobs,
            pictures: BTreeMap::new(),
            hero: None,
            font: None,
            residents: Vec::new(),
            pigeon,
        }
    }

    /// Загружает одну картинку. Возвращает `false`, когда загружать больше нечего. После
    /// ошибки можно позвать ещё раз: загрузка продолжится с того же места.
    pub async fn step(&mut self, manifest: &Manifest) -> Result<bool, String> {
        match self.jobs.front() {
            None => return Ok(false),
            Some(Job::Font) => self.font = Some(load_font(FONT).await?),
            Some(Job::Picture(code)) => {
                let picture = image(manifest, code).await?;
                self.pictures.insert(code.clone(), picture);
            }
            Some(&Job::Hero(r)) => {
                let mut loading = match self.hero.take() {
                    Some(l) => l,
                    None => hero(manifest, Some(r)).await?,
                };
                let part = loading.next().await;
                if part != Ok(true) {
                    self.hero = Some(loading);
                    return part.map(|_| true);
                }
                self.residents.push(complete(loading.finish(), Some(r))?);
            }
        }
        self.jobs.pop_front();
        Ok(true)
    }

    /// Дом и его житель, если загружены оба.
    pub fn home(&self, i: usize) -> Option<(&Texture2D, &PuppetSprite)> {
        let house = self.pictures.get(&house_code(*Resident::ALL.get(i)?))?;
        Some((house, self.residents.get(i)?))
    }

    /// Собирает площадь, когда загружено всё.
    pub fn finish(mut self, manifest: &Manifest) -> Result<Town, String> {
        let font = self.font.take().ok_or("ne zagruzhen shrift")?;
        let mut take = |code: &str| {
            self.pictures
                .remove(code)
                .ok_or_else(|| format!("ne zagruzhena {code}"))
        };
        let codes = Resident::ALL.map(house_code);
        let houses = codes.iter().map(|c| take(c)).collect::<Result<_, _>>()?;
        let smoke = codes
            .iter()
            .map(|c| manifest.points.get(&format!("{c}/dym")).copied())
            .collect();
        let fountain = (1..=FOUNTAIN_FRAMES)
            .map(|i| take(&format!("fontan-{i}")))
            .collect::<Result<_, _>>()?;
        let props = Props {
            envelope: take("konvert")?,
            stamp: take("marka")?,
            hand: take("ruka")?,
            star: take("zvezda")?,
            lantern: take("fonarik-gorit")?,
            dark_lantern: take("fonarik")?,
            gift: take("podarok-korobka")?,
            bush: take("kust")?,
            grasshopper: take("kuznechik")?,
            nuts: (1..=nuts::KINDS)
                .map(|i| take(&format!("oreh-{i}")))
                .collect::<Result<_, _>>()?,
            basket: take("korzinka")?,
            gear: take("shesterenka")?,
            socket: take("gnezdo")?,
            carousel: take("karusel")?,
            clock: take("chasy")?,
            hour_hand: take("strelka-chasovaya")?,
            minute_hand: take("strelka-minutnaya")?,
            pie: take("pirog")?,
            cut_pie: take("pirog-nadrezannyy")?,
            piece: take("kusochek")?,
            plate: take("tarelka")?,
        };
        Ok(Town {
            props,
            ground: take("fon-ploshchad")?,
            houses,
            smoke,
            post: take("pochta")?,
            fountain,
            tree: take("derevo")?,
            bird: take("ptichka")?,
            perch: point(manifest, "derevo/ptichka")?,
            bell: Bell {
                frame: take("kolokol-rama")?,
                bell: take("kolokol-tolko-kolokol")?,
                rope: take("kolokol-veryovka-speredi")?,
                axis: point(manifest, "kolokol/os")?,
            },
            cart: take("telezhka")?,
            cart_front: take("telezhka-pered")?,
            corner: take("ugol")?,
            stool: take("taburetka")?,
            sign: take("tablichka")?,
            moon: take("luna")?,
            album: take("albom")?,
            garland: take("flazhki")?,
            back: take("knopka-nazad")?,
            font,
            flowers: take("klumba")?,
            bench: take("skameyka")?,
            lamp: take("fonar")?,
            door: take("dver")?,
            pigeon: self.pigeon,
            residents: self.residents,
        })
    }
}

/// Загружает фон комнаты.
pub async fn load_room(manifest: &Manifest, r: Resident) -> Result<Texture2D, String> {
    image(manifest, &room_code(r)).await
}

/// Картинки проказы: они в памяти, только пока сегодня кто-то шалит.
pub struct PrankArt {
    pub who: Resident,
    /// Сидит в углу на табуретке с надутым лицом.
    pub sitting: Texture2D,
    /// Енот с лейкой, Ёж с ключом. Остальные шалят обычной куклой.
    pub pose: Option<PuppetSprite>,
    /// Колесо, закопчённый конверт и огонёк или подушка. Марка и пирог есть в [`Props`].
    pub things: Vec<Texture2D>,
}

/// Коды картинок проказы и кукла, если нужна особая.
fn prank_needs(who: Resident) -> (Vec<String>, Option<&'static str>) {
    let (things, pose): (&[&str], _) = match who {
        Resident::Enot => (&[], Some("pozy/enot-s-leykoy")),
        Resident::Yozh => (&["koleso"], Some("pozy/yozh-krutit-klyuch")),
        Resident::Drakonchik => (&["konvert-v-sazhe", "ogonyok"], None),
        Resident::Lenivets => (&["podushka"], None),
        Resident::Belka | Resident::Kot => (&[], None),
    };
    let mut codes = vec![format!("sidit-{}", who.code())];
    codes.extend(things.iter().map(|c| c.to_string()));
    (codes, pose)
}

pub async fn load_prank(manifest: &Manifest, who: Resident) -> Result<PrankArt, String> {
    let (codes, pose) = prank_needs(who);
    let sitting = image(manifest, &codes[0]).await?;
    let mut things = Vec::new();
    for code in &codes[1..] {
        things.push(image(manifest, code).await?);
    }
    let pose = match pose {
        Some(p) => Some(PuppetSprite::load(&resursy::fayl_kukly(p)).await?),
        None => None,
    };
    Ok(PrankArt {
        who,
        sitting,
        pose,
        things,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prank_pictures_and_poses_are_in_the_game() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/");
        let text = std::fs::read_to_string(format!("{root}manifest.json")).unwrap();
        let manifest: Manifest = serde_json::from_str(&text).unwrap();
        for who in Resident::ALL {
            let (codes, pose) = prank_needs(who);
            for code in codes {
                assert!(manifest.images.contains_key(&code), "{code}");
            }
            if let Some(p) = pose {
                let file = format!("{root}{}", resursy::fayl_kukly(p));
                assert!(std::path::Path::new(&file).exists(), "{file}");
            }
        }
    }
}
