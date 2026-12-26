//! Аркады на экране. Что рисовать, решают сцены из `arcades-view`; здесь картинки для них
//! и холст, на котором они рисуют.

use crate::art::Town;
use crate::band;
use arcades_view::holst::{Chast, Holst, Kartinka, Kukla, Tsvet};
use arcades_view::{karusel, orehopad, pirozhki, podushki, sad, shar};
use arcades_view::{obshchee, plitka, resursy};
use contract::Game as _;
use gorodok_core::arcade::{self, Arcade, Rules};
use gorodok_core::content::Resident;
use kit::assets;
use kit::gfx::{Painter, PuppetSprite};
use kit::puppet::Placement;
use macroquad::color::Color;
use macroquad::texture::Texture2D;
use std::collections::{BTreeMap, BTreeSet};

/// Сцена каждой аркады.
enum Scenery {
    Garden(sad::Stsena),
    Nuts(orehopad::Stsena),
    Carousel(karusel::Stsena),
    Pies(pirozhki::Stsena),
    Balloon(shar::Stsena),
    Pillows(podushki::Stsena),
}

/// Одно и то же действие со сценой и её правилами. Чужие правила к сцене не подходят.
macro_rules! each {
    ($scenery:expr, $rules:expr, ($s:ident, $g:ident) => $what:expr) => {
        match ($scenery, $rules) {
            (Scenery::Garden($s), Rules::Garden($g)) => $what,
            (Scenery::Nuts($s), Rules::Nuts($g)) => $what,
            (Scenery::Carousel($s), Rules::Carousel($g)) => $what,
            (Scenery::Pies($s), Rules::Pies($g)) => $what,
            (Scenery::Balloon($s), Rules::Balloon($g)) => $what,
            (Scenery::Pillows($s), Rules::Pillows($g)) => $what,
            _ => {}
        }
    };
}

impl Scenery {
    fn new(r: Resident) -> Scenery {
        match r {
            Resident::Enot => Scenery::Garden(Default::default()),
            Resident::Belka => Scenery::Nuts(Default::default()),
            Resident::Yozh => Scenery::Carousel(Default::default()),
            Resident::Kot => Scenery::Pies(Default::default()),
            Resident::Drakonchik => Scenery::Balloon(Default::default()),
            Resident::Lenivets => Scenery::Pillows(Default::default()),
        }
    }
}

/// Картинки аркады одного жителя. Плитка с ней висит в его комнате, поэтому часть картинок
/// загружена раньше самой аркады.
#[derive(Default)]
pub struct Stage {
    who: Option<Resident>,
    /// Картинки по пути от `assets/arcades`.
    pictures: BTreeMap<&'static str, Texture2D>,
    /// Позы хозяина для аркады. Обычные движения есть у его куклы на площади.
    poses: BTreeMap<&'static str, PuppetSprite>,
    scenery: Option<Scenery>,
}

/// Собирает коды картинок и кукол, которые просит рисунок.
#[derive(Default)]
struct Wanted {
    pictures: BTreeSet<String>,
    puppets: BTreeSet<String>,
}

impl Holst for Wanted {
    fn pryamougolnik(&mut self, _: f32, _: f32, _: f32, _: f32, _: Tsvet) {}
    fn kartinka(&mut self, k: &Kartinka) {
        self.pictures.insert(k.kod.to_string());
    }
    fn kukla(&mut self, k: &Kukla) {
        self.puppets.insert(k.geroy.to_string());
    }
}

/// Плитка аркады серединой в точке.
fn tile(h: &mut dyn Holst, r: Resident, x: f32, y: f32, k: f32, time: f32) {
    plitka::narisovat(&mut Chast { h, x, y, k }, band::number(r), time);
}

/// Картинки и позы плитки.
fn tile_needs(r: Resident) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut wanted = Wanted::default();
    // Плитка движется: пирожок поворачивается, и каждая его сторона это своя картинка.
    for i in 0..240 {
        tile(&mut wanted, r, 0.0, 0.0, 1.0, i as f32 * 0.1);
    }
    let mut poses = poses(r);
    poses.retain(|k| wanted.puppets.contains(*k));
    let mut pictures = arcade_pictures(r);
    pictures.retain(|k| wanted.pictures.contains(*k));
    (pictures, poses)
}

/// Все картинки аркады.
fn arcade_pictures(r: Resident) -> Vec<&'static str> {
    let own = format!("{}/", arcade::folder(r));
    let used = |k: &&str| k.starts_with(&own) || k.starts_with("obshchee/");
    resursy::KARTINKI.iter().copied().filter(used).collect()
}

/// Куклы поз этого жителя.
fn poses(r: Resident) -> Vec<&'static str> {
    let own = format!("pozy/{}-", r.code());
    let mut all: Vec<_> = resursy::kukly();
    all.retain(|k| k.starts_with(&own));
    all
}

impl Stage {
    /// Оставляет в памяти только картинки этого жителя.
    pub fn clear(&mut self, keep: Option<Resident>) {
        self.scenery = None;
        if self.who != keep {
            *self = Stage {
                who: keep,
                ..Stage::default()
            };
        }
    }

    async fn add(
        &mut self,
        pictures: &[&'static str],
        poses: &[&'static str],
    ) -> Result<(), String> {
        for code in pictures {
            if !self.pictures.contains_key(code) {
                let picture = assets::load_texture(&format!("arcades/{code}")).await?;
                self.pictures.insert(code, picture);
            }
        }
        for pose in poses {
            if !self.poses.contains_key(pose) {
                let sprite = PuppetSprite::load(&resursy::fayl_kukly(pose)).await?;
                self.poses.insert(pose, sprite);
            }
        }
        Ok(())
    }

    /// Плитка для комнаты.
    pub async fn load_ticket(&mut self, r: Resident) -> Result<(), String> {
        self.clear(Some(r));
        let (pictures, poses) = tile_needs(r);
        self.add(&pictures, &poses).await
    }

    /// Вся аркада.
    pub async fn load_arcade(&mut self, r: Resident) -> Result<(), String> {
        self.clear(Some(r));
        self.add(&arcade_pictures(r), &poses(r)).await?;
        self.scenery = Some(Scenery::new(r));
        Ok(())
    }

    /// Ход времени на экране: герой идёт, корзинка едет.
    pub fn update(&mut self, a: &Arcade, seconds: f32) {
        if let Some(s) = &mut self.scenery {
            each!(s, a.rules(), (s, g) => s.obnovit(g.view(), seconds));
        }
    }

    pub fn draw(&self, painter: &mut Painter, art: &Town, a: &Arcade) {
        let Some(s) = &self.scenery else { return };
        let time = a.seconds();
        let mut screen = Screen {
            painter,
            stage: self,
            art,
        };
        each!(s, a.rules(), (s, g) => s.narisovat(&mut screen, g.view(), time));
        let hint = a.hint();
        if let Some(t) = a.targets().iter().find(|t| Some(t.id) == hint) {
            obshchee::podskazka(&mut screen, &t.shape, time);
        }
        if let Some(seconds) = a.praise() {
            obshchee::pohvala(&mut screen, seconds);
        }
        obshchee::knopka_nazad(&mut screen);
    }

    /// Плитка аркады в комнате: середина, размер и время.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_ticket(
        &self,
        painter: &mut Painter,
        art: &Town,
        r: Resident,
        x: f32,
        y: f32,
        size: f32,
        time: f32,
    ) {
        let mut screen = Screen {
            painter,
            stage: self,
            art,
        };
        tile(&mut screen, r, x, y, size, time);
    }
}

/// Холст для сцен аркад.
struct Screen<'a> {
    painter: &'a mut Painter,
    stage: &'a Stage,
    art: &'a Town,
}

fn color(t: Tsvet) -> Color {
    Color::new(
        t.r as f32 / 255.0,
        t.g as f32 / 255.0,
        t.b as f32 / 255.0,
        t.a,
    )
}

impl Holst for Screen<'_> {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, t: Tsvet) {
        self.painter.rect(x, y, w, h, color(t));
    }

    fn kartinka(&mut self, k: &Kartinka) {
        let Some(picture) = self.stage.pictures.get(k.kod) else {
            return;
        };
        let corners = k.ugly(picture.height() / picture.width().max(1.0));
        let [u, v, w, h] = k.kusok;
        self.painter.quad(
            Some(picture),
            corners.map(|(x, y)| [x, y]),
            [u, v, u + w, v + h],
            [color(k.tsvet); 4],
        );
    }

    fn kukla(&mut self, k: &Kukla) {
        let hero = Resident::ALL.iter().find(|r| r.code() == k.geroy);
        let sprite = match hero {
            Some(r) => Some(&self.art.residents[r.index()]),
            None => self.stage.poses.get(k.geroy),
        };
        let Some(sprite) = sprite else { return };
        let place = Placement {
            x: k.x,
            y: k.y,
            scale: k.k,
            flip: k.zerkalno,
        };
        let tint = Color::new(1.0, 1.0, 1.0, k.vidimost);
        self.painter
            .puppet(sprite, k.dvizhenie, k.vremya, &place, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::{Shape, STEPS_PER_SECOND};
    use gorodok_core::town;

    /// Сцена с начала до похвалы просит только те картинки и позы, которые для неё
    /// загружены.
    #[test]
    fn everything_an_arcade_draws_is_loaded_for_it() {
        for r in Resident::ALL {
            let (mut a, _) = Arcade::new(r, 2, 11, false);
            let mut stage = Stage {
                scenery: Some(Scenery::new(r)),
                ..Stage::default()
            };
            let mut asked = Wanted::default();
            let mut steps = 0;
            while !a.over() {
                a.step();
                stage.update(&a, 1.0 / STEPS_PER_SECOND as f32);
                if steps % 30 == 0 {
                    if let Some(id) = a.wanted().filter(|_| steps % 1200 < 600) {
                        a.act(id);
                    }
                }
                if steps % 7 == 0 {
                    let s = stage.scenery.as_ref().unwrap();
                    each!(s, a.rules(), (s, g) => s.narisovat(&mut asked, g.view(), a.seconds()));
                }
                steps += 1;
            }
            let have = arcade_pictures(r);
            for code in &asked.pictures {
                assert!(have.contains(&code.as_str()), "{r:?}: {code}");
            }
            assert!(asked.pictures.len() > 4, "{r:?}");
            let have = poses(r);
            for code in &asked.puppets {
                assert!(have.contains(&code.as_str()) || *code == r.code(), "{code}");
            }
            assert!(!asked.puppets.is_empty(), "{r:?}: хозяина не видно");
            let (pictures, poses) = tile_needs(r);
            assert!(pictures.len() > 2, "{r:?}");
            let mut asked = Wanted::default();
            for i in 0..60 * 60 {
                tile(&mut asked, r, 0.0, 0.0, 1.0, i as f32 / 60.0);
            }
            for code in &asked.pictures {
                assert!(pictures.contains(&code.as_str()), "{r:?}: {code}");
            }
            assert_eq!(poses.len(), (r == Resident::Drakonchik) as usize, "{r:?}");
        }
    }

    #[test]
    fn tile_and_back_button_are_where_they_are_pressed() {
        assert_eq!(town::TICKET_SIZE, (plitka::PLITKA_W, plitka::PLITKA_H));
        let (x, y, r) = arcade::BACK_AT;
        let (nx, ny, nr) = (obshchee::NAZAD_X, obshchee::NAZAD_Y, obshchee::NAZAD_R);
        assert_eq!((x as f32, y as f32, r as f32), (nx, ny, nr));
        assert!(matches!(
            Arcade::new(Resident::Kot, 0, 1, false).0.targets()[0].shape,
            Shape::Circle { .. }
        ));
    }

    #[test]
    fn core_and_scenes_read_the_same_sound_table() {
        let mut want = arcades_view::zvuki::kody_vseh_arkad().unwrap();
        want.retain(|c| c != resursy::ZVUK_PODSKAZKI);
        let mut have = arcade::effects();
        have.retain(|c| *c != resursy::ZVUK_PODSKAZKI);
        assert_eq!(have, want);
    }
}
