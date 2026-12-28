//! Аркады на экране. Что рисовать, решают сцены из `arcades-view`; здесь картинки для них
//! и холст, на котором они рисуют.

use crate::art::Town;
use arcades_view::holst::{Chast, Holst, Kartinka, Kukla, Tsvet};
use arcades_view::{karusel, orehopad, pirozhki, podushki, sad, shar};
use arcades_view::{mini, obshchee, plitka, resursy};
use contract::Game as _;
use gorodok_core::arcade::{Arcade, Play, Rules};
use gorodok_core::circles::Slot;
use gorodok_core::content::Resident;
use kit::assets;
use kit::gfx::{Painter, PuppetSprite};
use kit::puppet::Placement;
use macroquad::color::Color;
use macroquad::texture::Texture2D;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

/// Сцена каждой аркады.
enum Scenery {
    Garden(sad::Stsena),
    Nuts(orehopad::Stsena),
    Carousel(karusel::Stsena),
    Pies(pirozhki::Stsena),
    Balloon(shar::Stsena),
    Pillows(podushki::Stsena),
    Mini(mini::Stsena),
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
            (Scenery::Mini($s), Rules::Mini($g)) => $what,
            _ => {}
        }
    };
}

impl Scenery {
    fn new(p: Play) -> Scenery {
        if let Some(m) = p.mini() {
            return Scenery::Mini(mini::Stsena::novaya(m));
        }
        match p.who {
            Resident::Enot => Scenery::Garden(Default::default()),
            Resident::Belka => Scenery::Nuts(Default::default()),
            Resident::Yozh => Scenery::Carousel(Default::default()),
            Resident::Kot => Scenery::Pies(Default::default()),
            Resident::Drakonchik => Scenery::Balloon(Default::default()),
            Resident::Lenivets => Scenery::Pillows(Default::default()),
        }
    }
}

/// Картинки полки с играми, пока открыта комната, или самой игры.
#[derive(Default)]
pub struct Stage {
    /// Картинки по пути от `assets/arcades`.
    pictures: BTreeMap<String, Texture2D>,
    /// Позы хозяина для аркады. Обычные движения есть у его куклы на площади.
    poses: BTreeMap<String, PuppetSprite>,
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
    fn kartinka_po_uglam(&mut self, k: &Kartinka, _: &[Tsvet; 4]) {
        self.kartinka(k);
    }
    fn kukla(&mut self, k: &Kukla) {
        self.puppets.insert(k.geroy.to_string());
    }
}

/// Как выглядит игра на полке.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Bright,
    /// Пока закрыта: побледнела, на ней замок.
    Locked,
}

impl Look {
    /// `open_all`: взрослый открыл все игры, и замков больше нет.
    pub fn of(slot: Slot, open_all: bool) -> Look {
        match slot {
            Slot::Locked if !open_all => Look::Locked,
            _ => Look::Bright,
        }
    }
}

/// Место картинки на полке: середина и размер.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// Чем закрашена закрытая игра: видно, что там за картинка, но она спит.
const FADED: Tsvet = Tsvet {
    r: 196,
    g: 188,
    b: 172,
    a: 0.58,
};
const PADLOCK: f32 = 128.0;

/// Плитка игры серединой в точке.
fn tile(h: &mut dyn Holst, p: Play, look: Look, at: Place, time: f32) {
    let Place { x, y, size: k } = at;
    let mut h = Chast { h, x, y, k };
    match look {
        Look::Bright => plitka::narisovat(&mut h, p.folder(), time),
        Look::Locked => {
            // Закрытая не движется.
            plitka::narisovat(&mut h, p.folder(), 0.0);
            let (w, tall) = (plitka::PLITKA_W as f32, plitka::PLITKA_H as f32);
            let edge = 14.0;
            let (w, tall) = (w - 2.0 * edge, tall - 2.0 * edge);
            h.pryamougolnik(-w / 2.0, -tall / 2.0, w, tall, FADED);
            h.kartinka(&Kartinka::nova(resursy::ZAMOK, 0.0, -14.0, PADLOCK));
        }
    }
}

/// Картинки и позы полки жителя.
fn shelf_needs(r: Resident) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut wanted = Wanted::default();
    let at = Place {
        x: 0.0,
        y: 0.0,
        size: 1.0,
    };
    // Первая плитка движется: пирожок поворачивается, и каждая его сторона это своя
    // картинка.
    for i in 0..240 {
        let time = i as f32 * 0.1;
        tile(&mut wanted, Play::first(r), Look::Bright, at, time);
    }
    for p in Play::all().filter(|p| p.who == r) {
        tile(&mut wanted, p, Look::Locked, at, 0.0);
    }
    plitka::doska(&mut wanted, 0.0, 0.0, 800.0, 800.0, 1.0);
    // Обычные движения есть у куклы жителя на площади.
    wanted.puppets.retain(|k| k.contains('/'));
    (wanted.pictures, wanted.puppets)
}

/// Все картинки игры.
fn game_pictures(p: Play) -> BTreeSet<String> {
    let own = format!("{}/", p.folder());
    let common = |k: &&&str| k.starts_with(&own) || k.starts_with("obshchee/");
    let mini = p
        .mini()
        .map_or(Vec::new(), |m| mini::oblik::kartinki(m.kod));
    let all = resursy::KARTINKI.iter().filter(common).copied().chain(mini);
    all.map(str::to_string).collect()
}

/// Куклы поз хозяина для этой игры. В новых играх он стоит, говорит и радуется, а это
/// умеет и обычная кукла.
fn poses(p: Play) -> BTreeSet<String> {
    let own = format!("pozy/{}-", p.who.code());
    let mut all = resursy::kukly();
    all.retain(|k| p.mini().is_none() && k.starts_with(&own));
    all.into_iter().map(str::to_string).collect()
}

impl Stage {
    /// Убирает из памяти всё.
    pub fn clear(&mut self) {
        *self = Stage::default();
    }

    /// Оставляет в памяти только эти картинки и позы и загружает недостающие.
    async fn hold(
        &mut self,
        pictures: BTreeSet<String>,
        poses: BTreeSet<String>,
    ) -> Result<(), String> {
        self.scenery = None;
        self.pictures.retain(|code, _| pictures.contains(code));
        self.poses.retain(|pose, _| poses.contains(pose));
        for code in pictures {
            if let Entry::Vacant(place) = self.pictures.entry(code) {
                let file = format!("arcades/{}", place.key());
                place.insert(assets::load_texture(&file).await?);
            }
        }
        for pose in poses {
            if let Entry::Vacant(place) = self.poses.entry(pose) {
                let file = resursy::fayl_kukly(place.key());
                place.insert(PuppetSprite::load(&file).await?);
            }
        }
        Ok(())
    }

    /// Полка с играми для комнаты.
    pub async fn load_shelf(&mut self, r: Resident) -> Result<(), String> {
        let (pictures, poses) = shelf_needs(r);
        self.hold(pictures, poses).await
    }

    /// Вся игра.
    pub async fn load_arcade(&mut self, p: Play) -> Result<(), String> {
        self.hold(game_pictures(p), poses(p)).await?;
        self.scenery = Some(Scenery::new(p));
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
        let path = a.hand_path();
        if path.len() > 1 {
            obshchee::ruka_po_doroge(&mut screen, &path, time);
        } else if let Some(t) = a.targets().iter().find(|t| Some(t.id) == hint) {
            obshchee::podskazka(&mut screen, &t.shape, time);
        }
        if let Some(seconds) = a.praise() {
            obshchee::pohvala(&mut screen, seconds);
        }
        obshchee::knopka_nazad(&mut screen);
    }

    /// Доска под полкой: левый верхний угол, размер и насколько она видна.
    pub fn draw_board(
        &self,
        painter: &mut Painter,
        art: &Town,
        (x, y, w, h): (f32, f32, f32, f32),
        seen: f32,
    ) {
        let mut screen = Screen {
            painter,
            stage: self,
            art,
        };
        plitka::doska(&mut screen, x, y, w, h, seen);
    }

    /// Игра на полке в комнате.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_tile(
        &self,
        painter: &mut Painter,
        art: &Town,
        p: Play,
        look: Look,
        at: Place,
        time: f32,
    ) {
        let mut screen = Screen {
            painter,
            stage: self,
            art,
        };
        tile(&mut screen, p, look, at, time);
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
        self.kartinka_po_uglam(k, &[k.tsvet; 4]);
    }

    fn kartinka_po_uglam(&mut self, k: &Kartinka, tints: &[Tsvet; 4]) {
        let Some(picture) = self.stage.pictures.get(k.kod) else {
            return;
        };
        let corners = k.ugly(picture.height() / picture.width().max(1.0));
        let [u, v, w, h] = k.kusok;
        self.painter.quad(
            Some(picture),
            corners.map(|(x, y)| [x, y]),
            [u, v, u + w, v + h],
            tints.map(color),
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
    use arcades::mini::robot::Robot;
    use arcades::mini::Pole;
    use contract::rng::Xorshift32;
    use contract::{Shape, STEPS_PER_SECOND};
    use gorodok_core::{arcade, town};
    use kit::canvas::Viewport;
    use kit::gesture::Gestures;

    /// Проходит игру и собирает всё, что она рисует.
    fn asked_by(p: Play, seed: u32) -> Wanted {
        let (mut a, _) = Arcade::new(p, 2, seed, false);
        let mut stage = Stage {
            scenery: Some(Scenery::new(p)),
            ..Stage::default()
        };
        let mut asked = Wanted::default();
        let (mut robot, mut rng) = (Robot::novyy(seed.is_multiple_of(2)), Xorshift32::new(seed));
        let mut steps = 0u32;
        while !a.over() {
            let gesture = match a.rules() {
                Rules::Mini(m) => robot.hod(m, &mut rng),
                _ => Default::default(),
            };
            a.finger(gesture.palets);
            // В прежние аркады то играет, то ждёт помощи.
            let old = p.mini().is_none() && steps.is_multiple_of(30) && steps % 1200 < 600;
            if let Some(id) = gesture.nazhal.or(a.wanted().filter(|_| old)) {
                a.act(id);
            }
            a.step();
            stage.update(&a, 1.0 / STEPS_PER_SECOND as f32);
            if steps.is_multiple_of(7) {
                let s = stage.scenery.as_ref().unwrap();
                each!(s, a.rules(), (s, g) => s.narisovat(&mut asked, g.view(), a.seconds()));
            }
            steps += 1;
            assert!(steps < 60 * 60 * 10, "{p:?} не кончается");
        }
        asked
    }

    /// Сцена с начала до похвалы просит только те картинки и позы, которые для неё
    /// загружены.
    #[test]
    fn everything_a_game_draws_is_loaded_for_it() {
        let check = |p: Play, seed| {
            let asked = asked_by(p, seed);
            let have = game_pictures(p);
            let lost: Vec<_> = asked.pictures.difference(&have).collect();
            assert!(lost.is_empty(), "{p:?}: {lost:?}");
            assert!(asked.pictures.len() > 4, "{p:?}");
            let have = poses(p);
            for code in &asked.puppets {
                assert!(have.contains(code) || code == p.who.code(), "{code}");
            }
            assert!(!asked.puppets.is_empty(), "{p:?}: хозяина не видно");
        };
        std::thread::scope(|threads| {
            for r in Resident::ALL {
                threads.spawn(move || {
                    for p in Play::all().filter(|p| p.who == r) {
                        check(p, 11);
                        check(p, 12);
                    }
                });
            }
        });
    }

    #[test]
    fn everything_on_the_shelf_is_loaded_for_it() {
        for r in Resident::ALL {
            let (pictures, poses) = shelf_needs(r);
            let at = Place {
                x: 0.0,
                y: 0.0,
                size: 1.0,
            };
            let mut asked = Wanted::default();
            for p in Play::all().filter(|p| p.who == r) {
                assert!(pictures.iter().any(|k| k.starts_with(p.folder())), "{p:?}");
                // Живая только первая плитка, остальные готовые снимки.
                let frames = if p.number == 1 { 1200 } else { 1 };
                for i in 0..frames {
                    tile(&mut asked, p, Look::Bright, at, i as f32 / 20.0);
                }
                tile(&mut asked, p, Look::Locked, at, 0.0);
            }
            let lost: Vec<_> = asked.pictures.difference(&pictures).collect();
            assert!(lost.is_empty(), "{r:?}: {lost:?}");
            assert_eq!(poses.len(), (r == Resident::Drakonchik) as usize, "{r:?}");
        }
    }

    /// Палец лёг раньше, чем игра начала слушать, и ни разу не поднялся, а на край экрана
    /// то и дело ложится рука, которая держит планшет.
    #[test]
    fn finger_that_is_never_lifted_plays_to_the_end() {
        let mut games = 0;
        for p in Play::all() {
            let (mut a, _) = Arcade::new(p, 0, 3, false);
            let Rules::Mini(m) = a.rules() else { continue };
            if !matches!(m.pole, Pole::Protri(_) | Pole::Dorozhka(_)) {
                continue;
            }
            games += 1;
            let mut hands = Gestures::new();
            hands.set_point_target(Some(town::GROUND));
            let (view, mut at) = (Viewport::fit(1920.0, 1080.0), (960, 540));
            assert_eq!(a.targets().len(), 1, "игра ещё не слушает");
            hands.press(1, 960.0, 540.0, &a.targets(), 0);
            let (mut robot, mut rng) = (Robot::novyy(false), Xorshift32::new(3));
            for step in 1.. {
                let Rules::Mini(m) = a.rules() else {
                    unreachable!()
                };
                at = robot.hod(m, &mut rng).palets.unwrap_or(at);
                hands.press(2, 150.0, 800.0, &a.targets(), step);
                hands.adopt(&[(1, (at.0 as f32, at.1 as f32))], &view, &a.targets());
                a.finger(hands.holder().map(|_| at));
                a.step();
                if a.over() {
                    break;
                }
                assert!(step < 60 * 60 * 5, "{p:?} не кончается");
            }
        }
        assert_eq!(games, 6);
    }

    #[test]
    fn grown_up_takes_the_padlocks_away() {
        assert_eq!(Look::of(Slot::Locked, false), Look::Locked);
        assert_eq!(Look::of(Slot::Locked, true), Look::Bright);
        assert_eq!(Look::of(Slot::New, false), Look::Bright);
        assert_eq!(Look::of(Slot::Passed, false), Look::Bright);
    }

    #[test]
    fn tile_and_back_button_are_where_they_are_pressed() {
        let size = (plitka::PLITKA_W, plitka::PLITKA_H);
        assert_eq!(town::TICKET_SIZE, size);
        // Картинки на полке той же формы, что и одна большая.
        let form = size.0 as f32 / size.1 as f32;
        for t in town::shelf_targets() {
            let (_, _, w, h) = t.shape.bounds();
            assert!((w as f32 / h as f32 - form).abs() < 0.01, "{w}×{h}");
        }
        let (x, y, r) = arcade::BACK_AT;
        let (nx, ny, nr) = (obshchee::NAZAD_X, obshchee::NAZAD_Y, obshchee::NAZAD_R);
        assert_eq!((x as f32, y as f32, r as f32), (nx, ny, nr));
        let (a, _) = Arcade::new(Play::first(Resident::Kot), 0, 1, false);
        assert!(matches!(a.targets()[0].shape, Shape::Circle { .. }));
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
