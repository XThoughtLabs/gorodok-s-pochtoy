//! Любая из тридцати шести игр вместе со своей сценой. Правила, подсказка и похвала те же,
//! что в городке: их ведёт ядро игры.

use arcades_view::holst::Holst;
use arcades_view::{karusel, mini, obshchee, orehopad, pirozhki, podushki, sad, shar};
use contract::{Event, Game};
use gorodok_core::arcade::{self, Arcade, Play, Rules};
use gorodok_core::content::Resident;
use std::collections::HashMap;

/// Рисует игру: холст, правила, длительность кадра и секунды с начала.
type Risunok = Box<dyn FnMut(&mut dyn Holst, &Rules, f32, f32)>;

pub struct Igra {
    pub pravila: Arcade,
    risunok: Risunok,
    /// Сколько раз уже звучало каждое событие: по этому звуки чередуются.
    zvuchalo: HashMap<&'static str, usize>,
}

impl Igra {
    /// Начинает игру; вторым возвращаются события её старта.
    pub fn novaya(p: Play, stupen: u8, zerno: u32) -> (Igra, Vec<Event>) {
        let (pravila, sobytiya) = Arcade::new(p, stupen.saturating_sub(1), zerno, false);
        let igra = Igra {
            pravila,
            risunok: risunok(p),
            zvuchalo: HashMap::new(),
        };
        (igra, sobytiya)
    }

    /// Звук события; `None`, если оно беззвучное.
    pub fn zvuk(&mut self, p: Play, s: &Event) -> Option<&'static str> {
        let raz = self.zvuchalo.entry(s.code).or_default();
        let kod = arcade::sound(p, s, *raz)?;
        *raz += 1;
        Some(kod)
    }

    pub fn narisovat(&mut self, h: &mut dyn Holst, dt: f32) {
        let a = &self.pravila;
        let vremya = a.seconds();
        (self.risunok)(h, a.rules(), dt, vremya);
        let doroga = a.hand_path();
        if doroga.len() > 1 {
            obshchee::ruka_po_doroge(h, &doroga, vremya);
        } else if let Some(t) = a.targets().iter().find(|t| Some(t.id) == a.hint()) {
            obshchee::podskazka(h, &t.shape, vremya);
        }
        if let Some(t) = a.praise() {
            obshchee::pohvala(h, t);
        }
        obshchee::knopka_nazad(h);
    }
}

/// У каждой игры своя сцена, а рисуются они одинаково.
fn risunok(p: Play) -> Risunok {
    macro_rules! stsena {
        ($stsena:expr, $vid:path) => {{
            let mut s = $stsena;
            Box::new(move |h, pravila, dt, vremya| {
                if let $vid(g) = pravila {
                    s.obnovit(g.view(), dt);
                    s.narisovat(h, g.view(), vremya);
                }
            })
        }};
    }
    if let Some(m) = p.mini() {
        return stsena!(mini::Stsena::novaya(m), Rules::Mini);
    }
    match p.who {
        Resident::Enot => stsena!(sad::Stsena::default(), Rules::Garden),
        Resident::Belka => stsena!(orehopad::Stsena::default(), Rules::Nuts),
        Resident::Yozh => stsena!(karusel::Stsena::default(), Rules::Carousel),
        Resident::Kot => stsena!(pirozhki::Stsena::default(), Rules::Pies),
        Resident::Drakonchik => stsena!(shar::Stsena::default(), Rules::Balloon),
        Resident::Lenivets => stsena!(podushki::Stsena::default(), Rules::Pillows),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use arcades::mini::robot::Robot;
    use arcades_view::holst::{Kartinka, Kukla, Tsvet};
    use contract::rng::Xorshift32;

    /// Проходит игру до конца похвалы. Прежние аркады кончаются и сами, в новых играет робот.
    pub fn proyti(p: Play, mut shag: impl FnMut(&mut Igra, &[Event])) {
        let (mut igra, mut sobytiya) = Igra::novaya(p, 2, 5);
        let (mut robot, mut rng) = (Robot::novyy(true), Xorshift32::new(5));
        for _ in 0..60 * 60 * 10 {
            shag(&mut igra, &sobytiya);
            if igra.pravila.over() {
                return;
            }
            sobytiya.clear();
            if let Rules::Mini(m) = igra.pravila.rules() {
                let zhest = robot.hod(m, &mut rng);
                igra.pravila.finger(zhest.palets);
                if let Some(id) = zhest.nazhal {
                    sobytiya = igra.pravila.act(id);
                }
            }
            sobytiya.extend(igra.pravila.step());
        }
        panic!("{p:?}: игра не кончается");
    }

    /// Холст, который только считает.
    #[derive(Default)]
    struct Schet(u32);

    impl Holst for Schet {
        fn pryamougolnik(&mut self, _: f32, _: f32, _: f32, _: f32, _: Tsvet) {
            self.0 += 1;
        }
        fn kartinka(&mut self, _: &Kartinka) {
            self.0 += 1;
        }
        fn kartinka_po_uglam(&mut self, _: &Kartinka, _: &[Tsvet; 4]) {
            self.0 += 1;
        }
        fn kukla(&mut self, _: &Kukla) {
            self.0 += 1;
        }
    }

    #[test]
    fn kazhdaya_igra_zapuskaetsya_risuetsya_i_prohoditsya() {
        for p in Play::all() {
            let mut shagov = 0;
            proyti(p, |igra, sobytiya| {
                assert!(shagov > 0 || !sobytiya.is_empty(), "{p:?}: старт и музыка");
                shagov += 1;
                if shagov % 60 == 0 {
                    let mut h = Schet::default();
                    igra.narisovat(&mut h, 1.0 / 60.0);
                    // Фон, предметы и кнопка: сцена взята от этой игры.
                    assert!(h.0 > 3, "{p:?}");
                }
            });
        }
    }
}
