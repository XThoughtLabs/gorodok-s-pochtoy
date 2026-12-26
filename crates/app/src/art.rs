//! Картинки городка. Площадь и герои загружаются один раз и остаются в памяти, фон
//! комнаты живёт, пока комната открыта.

use gorodok_core::content::Resident;
use kit::assets::{self, Manifest};
use kit::gfx::PuppetSprite;
use macroquad::texture::Texture2D;

/// Кадров в картинке фонтана.
pub const FOUNTAIN_FRAMES: usize = 8;

pub mod anim {
    //! Движения кукол, которые нужны площади и комнатам.
    pub const IDLE: &str = "dyshit-morgaet";
    pub const HAPPY: &str = "raduetsya";
    pub const WAVE: &str = "mashet";
    pub const TALK: &str = "govorit";
    pub const DOZE: &str = "dremlet";
}

pub struct Bell {
    pub frame: Texture2D,
    pub bell: Texture2D,
    pub rope: Texture2D,
    /// Ось качания долями картинки.
    pub axis: [f32; 2],
}

pub struct Town {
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
    pub flowers: Texture2D,
    pub bench: Texture2D,
    pub lamp: Texture2D,
    pub door: Texture2D,
    pub name: Texture2D,
    pub play: Texture2D,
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

/// Коды всех картинок площади: по ним проверяется список файлов.
#[cfg(test)]
pub fn town_codes() -> Vec<String> {
    let mut codes: Vec<String> = [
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
        "klumba",
        "skameyka",
        "fonar",
        "dver",
        "nazvanie",
        "knopka-igrat",
    ]
    .map(str::to_string)
    .to_vec();
    codes.extend(Resident::ALL.map(house_code));
    codes.extend((1..=FOUNTAIN_FRAMES).map(|i| format!("fontan-{i}")));
    codes
}

fn path<'a>(manifest: &'a Manifest, code: &str) -> Result<&'a str, String> {
    manifest
        .images
        .get(code)
        .map(String::as_str)
        .ok_or_else(|| format!("manifest: net kartinki {code}"))
}

async fn image(manifest: &Manifest, code: &str) -> Result<Texture2D, String> {
    assets::load_texture(path(manifest, code)?).await
}

fn point(manifest: &Manifest, name: &str) -> Result<[f32; 2], String> {
    manifest
        .points
        .get(name)
        .copied()
        .ok_or_else(|| format!("manifest: net tochki {name}"))
}

async fn hero(manifest: &Manifest, code: &str, need: &[&str]) -> Result<PuppetSprite, String> {
    let file = manifest
        .puppets
        .get(code)
        .ok_or_else(|| format!("manifest: net geroya {code}"))?;
    let sprite = PuppetSprite::load(file).await?;
    match need.iter().find(|a| !sprite.puppet.has_animation(a)) {
        Some(a) => Err(format!("{code}: net dvizheniya {a}")),
        None => Ok(sprite),
    }
}

/// Движения, без которых житель на площадь не выйдет.
pub fn needed_animations(r: Option<Resident>) -> &'static [&'static str] {
    match r {
        None => &[anim::IDLE, anim::HAPPY, anim::WAVE],
        Some(Resident::Lenivets) => &[anim::IDLE, anim::HAPPY, anim::TALK, anim::DOZE],
        Some(_) => &[anim::IDLE, anim::HAPPY],
    }
}

impl Town {
    /// Загружает площадь и героев. `progress` получает долю от 0 до 1 и рисует кадр.
    pub async fn load(
        manifest: &Manifest,
        mut progress: impl AsyncFnMut(f32),
    ) -> Result<Town, String> {
        let m = manifest;
        let ground = image(m, "fon-ploshchad").await?;
        progress(0.1).await;
        let mut houses = Vec::new();
        let mut smoke = Vec::new();
        for r in Resident::ALL {
            let code = house_code(r);
            houses.push(image(m, &code).await?);
            smoke.push(m.points.get(&format!("{code}/dym")).copied());
        }
        progress(0.25).await;
        let mut fountain = Vec::new();
        for i in 1..=FOUNTAIN_FRAMES {
            fountain.push(image(m, &format!("fontan-{i}")).await?);
        }
        let bell = Bell {
            frame: image(m, "kolokol-rama").await?,
            bell: image(m, "kolokol-tolko-kolokol").await?,
            rope: image(m, "kolokol-veryovka-speredi").await?,
            axis: point(m, "kolokol/os")?,
        };
        progress(0.4).await;
        let mut residents = Vec::new();
        for (i, r) in Resident::ALL.into_iter().enumerate() {
            residents.push(hero(m, r.code(), needed_animations(Some(r))).await?);
            progress(0.45 + 0.08 * i as f32).await;
        }
        Ok(Town {
            ground,
            houses,
            smoke,
            post: image(m, "pochta").await?,
            fountain,
            tree: image(m, "derevo").await?,
            bird: image(m, "ptichka").await?,
            perch: point(m, "derevo/ptichka")?,
            bell,
            cart: image(m, "telezhka").await?,
            cart_front: image(m, "telezhka-pered").await?,
            corner: image(m, "ugol").await?,
            stool: image(m, "taburetka").await?,
            sign: image(m, "tablichka").await?,
            flowers: image(m, "klumba").await?,
            bench: image(m, "skameyka").await?,
            lamp: image(m, "fonar").await?,
            door: image(m, "dver").await?,
            name: image(m, "nazvanie").await?,
            play: image(m, "knopka-igrat").await?,
            pigeon: hero(m, "golub", needed_animations(None)).await?,
            residents,
        })
    }
}

/// Загружает фон комнаты.
pub async fn load_room(manifest: &Manifest, r: Resident) -> Result<Texture2D, String> {
    image(manifest, &room_code(r)).await
}
