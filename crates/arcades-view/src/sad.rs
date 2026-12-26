//! Сцена «Полей сад»: енот с лейкой и его кусты.

use crate::holst::{Holst, Kartinka, BELYY};
use crate::obshchee::{self, plavno, Geroy};
use arcades::sad::{mesta, Faza, Vid, KACHANIE, KUSTOV};

/// За сколько секунд куст никнет, оживает от воды и распускает цветы.
const NIKNET: f32 = 0.65;
const OZHIVAET: f32 = 0.9;
const TSVETUT: f32 = 0.5;
/// Какую часть дождика тучка приплывает.
const TUCHA_PRIPLYLA: f32 = 0.2;
/// Какую часть полива енот идёт к кусту.
const IDYOT: f32 = 0.35;
/// Земля под кустом: насколько она ниже середины его зоны нажатия.
pub const ZEMLYA: f32 = 130.0;
/// Точек холста в одной точке картинки куста.
const KUST: f32 = 0.86;
const ENOT: f32 = 0.68;
/// Лапа енота от его ступней и насколько он поднимает лейку, когда льёт.
const LAPA: (f32, f32) = (98.0, -100.0);
const PODNYAL: f32 = 88.0;

/// Куст в одном из своих видов: картинка, её ширина и высота.
struct VidKusta(&'static str, f32, f32);

const BODRYY: VidKusta = VidKusta("sad/kust-bodryy.png", 313.0, 308.0);
const VYANET: VidKusta = VidKusta("sad/kust-vyanet.png", 323.0, 281.0);
const PONIK: VidKusta = VidKusta("sad/kust-ponik.png", 300.0, 226.0);
const BUTONY: VidKusta = VidKusta("sad/kust-butony.png", 308.0, 311.0);
/// Цветы у каждого куста свои.
const TSVETY: [&str; KUSTOV] = [
    "sad/kust-tsvety-1.png",
    "sad/kust-tsvety-2.png",
    "sad/kust-tsvety-3.png",
    "sad/kust-tsvety-4.png",
    "sad/kust-tsvety-5.png",
];
const TSVETOK: [&str; KUSTOV] = [
    "sad/tsvetok-1.png",
    "sad/tsvetok-2.png",
    "sad/tsvetok-3.png",
    "sad/tsvetok-4.png",
    "sad/tsvetok-5.png",
];

/// Где енот ждёт, пока его не позвали: впереди, между кустами ближнего ряда.
fn doma(kustov: u32) -> (f32, f32) {
    let x = match kustov {
        0 | 1 => 640.0,
        2 => 960.0,
        4 => 800.0,
        _ => 720.0,
    };
    (x, 1020.0)
}

/// Где енот стоит, когда поливает куст с серединой зоны в (`x`, `y`).
fn u_kusta((x, y): (i32, i32)) -> (f32, f32) {
    (x as f32 - 238.0, y as f32 + ZEMLYA + 8.0)
}

/// То, что сцена помнит сама для плавности. На игру не влияет.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stsena {
    /// Насколько увял каждый куст, от 0 до 1.
    pub vyalost: [f32; KUSTOV],
    /// Насколько распустились цветы, от 0 до 1.
    pub tsvetenie: [f32; KUSTOV],
    /// В каком порядке кусты расцветали: цветок в счёте того же цвета.
    pub poryadok: [Option<u8>; KUSTOV],
    enot: Geroy,
    sobrano: u32,
    /// Сколько секунд назад расцвёл последний куст.
    rastsvel_nazad: f32,
}

impl Default for Stsena {
    fn default() -> Self {
        Stsena {
            vyalost: [0.0; KUSTOV],
            tsvetenie: [0.0; KUSTOV],
            poryadok: [None; KUSTOV],
            enot: Geroy::novyy("enot"),
            sobrano: 0,
            rastsvel_nazad: 60.0,
        }
    }
}

impl Stsena {
    /// Увядание и цветение плавно идут туда, куда ведут правила: без прыжка,
    /// даже если куста коснулись в самый первый миг.
    pub fn obnovit(&mut self, v: &Vid, dt: f32) {
        let dt = dt.max(0.0);
        if v.sobrano < self.sobrano {
            // Началась новая игра.
            *self = Self::default();
        }
        let k_tseli = |seychas: &mut f32, tsel: f32, sekund: f32| {
            let shag = dt / sekund;
            *seychas = if *seychas < tsel {
                (*seychas + shag).min(tsel)
            } else {
                (*seychas - shag).max(tsel)
            };
        };
        for k in 0..KUSTOV {
            let nash = |kust: u8| usize::from(kust) == k;
            let dolya = |ostalos: u32| 1.0 - ostalos as f32 / v.faza_vsego.max(1) as f32;
            let ponik = match v.faza {
                Faza::Ponik { kust, .. } => nash(kust),
                // Куст оживает, когда на него попала вода.
                Faza::Polivaet { kust, ostalos } => nash(kust) && dolya(ostalos) < IDYOT,
                Faza::Dozhdik { kust, ostalos } => nash(kust) && dolya(ostalos) < TUCHA_PRIPLYLA,
                _ => false,
            };
            if ponik {
                k_tseli(&mut self.vyalost[k], 1.0, NIKNET);
            } else {
                k_tseli(&mut self.vyalost[k], 0.0, OZHIVAET);
            }
            k_tseli(
                &mut self.tsvetenie[k],
                f32::from(u8::from(v.rastsvel[k])),
                TSVETUT,
            );
        }
        for k in (0u8..).zip(v.rastsvel).filter_map(|(k, da)| da.then_some(k)) {
            if !self.poryadok.contains(&Some(k)) {
                if let Some(mesto) = self.poryadok.iter_mut().find(|m| m.is_none()) {
                    *mesto = Some(k);
                }
            }
        }
        self.rastsvel_nazad += dt;
        if v.sobrano != self.sobrano {
            self.sobrano = v.sobrano;
            self.rastsvel_nazad = 0.0;
        }
        let dvizhenie = match v.faza {
            Faza::Polivaet { ostalos, .. } if 1.0 - ostalos as f32 / (v.faza_vsego.max(1) as f32) < IDYOT => {
                Geroy::IDYOT
            }
            Faza::Konets => Geroy::RAD,
            _ if self.rastsvel_nazad < 1.5 => Geroy::RAD,
            _ => Geroy::STOIT,
        };
        self.enot.delaet(dvizhenie, dt);
    }

    pub fn narisovat(&self, h: &mut dyn Holst, v: &Vid, vremya: f32) {
        h.kartinka(&Kartinka::fon("sad/fon.jpg"));
        let kusty = mesta(v.kustov);
        // Где сейчас енот, куда смотрит и льёт ли он воду.
        let gde = |k: Option<u8>| k.map_or(doma(v.kustov), |k| u_kusta(kusty[usize::from(k)]));
        let mut enot = gde(v.enot_u);
        let mut nazad = false;
        // Насколько лейка наклонена, от 0 до 1.
        let mut lyot = 0.0;
        if let Faza::Polivaet { kust, ostalos } = v.faza {
            let d = 1.0 - ostalos as f32 / v.faza_vsego.max(1) as f32;
            let k = gde(Some(kust));
            nazad = d < IDYOT && k.0 < enot.0;
            let p = plavno(d / IDYOT);
            enot = (enot.0 + (k.0 - enot.0) * p, enot.1 + (k.1 - enot.1) * p);
            lyot = ((d - IDYOT) * 10.0).min((1.0 - d) * 10.0).clamp(0.0, 1.0);
        }
        // Дальнее рисуем раньше ближнего.
        let mut poryadok: Vec<(f32, Option<u8>)> = (0u8..)
            .zip(kusty)
            .map(|(k, m)| (m.1 as f32 + ZEMLYA, Some(k)))
            .collect();
        poryadok.push((enot.1, None));
        poryadok.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, kto) in poryadok {
            let Some(k) = kto else {
                self.enot_s_leykoy(h, enot, nazad, lyot, vremya);
                continue;
            };
            let i = usize::from(k);
            let (x, y) = (kusty[i].0 as f32, kusty[i].1 as f32 + ZEMLYA);
            let (vyalost, tsvetenie) = (plavno(self.vyalost[i]), plavno(self.tsvetenie[i]));
            let s = v.kachaetsya[i] as f32;
            let shelest = 14.0 * (s * 0.8).sin() * s / KACHANIE as f32;
            // Бодрые кусты чуть дышат на ветру, поникший стоит неподвижно.
            let veter = 3.0 * (vremya * 1.3 + f32::from(k)).sin() * (1.0 - vyalost);
            obshchee::ten(h, x, y - 4.0, 330.0, 0.9);
            kust(h, x, y, vyalost, tsvetenie, shelest + veter, k);
            if v.rastsvel[i] && self.poryadok.iter().rfind(|m| m.is_some()) == Some(&Some(k)) {
                obshchee::bryzgi(h, x, y - 140.0, 230.0, self.rastsvel_nazad / 0.9);
            }
            if let Faza::Dozhdik { kust, ostalos } = v.faza {
                if kust == k {
                    let d = 1.0 - ostalos as f32 / v.faza_vsego.max(1) as f32;
                    tuchka(h, x, y - 310.0, d, vremya);
                }
            }
        }
        // Счёт: цветки, по одному на каждый куст.
        obshchee::schyot(h, v.sobrano, v.kustov, 92.0, BELYY, self.rastsvel_nazad, |i| {
            let i = i as usize % KUSTOV;
            TSVETOK[self.poryadok[i].map_or(i, usize::from)]
        });
    }

    /// Енот с лейкой, `gde`: его ступни.
    fn enot_s_leykoy(&self, h: &mut dyn Holst, gde: (f32, f32), nazad: bool, lyot: f32, vremya: f32) {
        let (x, y) = gde;
        let storona = if nazad { -1.0 } else { 1.0 };
        obshchee::ten(h, x, y - 2.0, 270.0, 0.9);
        self.enot.narisovat(h, x, y, ENOT, nazad);
        // На картинке носик лейки слева, ручка справа. Зеркально она льёт вправо.
        let na_hodu = if self.enot.dvizhenie() == Geroy::IDYOT {
            5.0 * (vremya * 12.0).sin()
        } else {
            0.0
        };
        let (lx, ly) = (x + LAPA.0 * storona, y + LAPA.1 - PODNYAL * lyot + na_hodu);
        h.kartinka(
            &Kartinka::nova("sad/leyka.png", lx, ly, 156.0)
                .opora(0.9, 0.3)
                .k(-storona, 1.0)
                .ugol(storona * (-0.55 + 0.65 * lyot)),
        );
        if lyot >= 1.0 {
            let (nx, ny) = (lx + 126.0, ly + 62.0);
            for i in 0..9u8 {
                let f = f32::from(i);
                let t = (vremya * 1.9 + f / 9.0).fract();
                h.kartinka(
                    &Kartinka::nova(
                        "sad/kaplya.png",
                        nx + (24.0 + 22.0 * (f % 4.0)) * t,
                        ny - 14.0 * (f % 3.0) + 130.0 * t * t,
                        19.0,
                    )
                    .ugol(-0.5 * (1.0 - t))
                    .vidimost((1.0 - t) * 4.0),
                );
            }
        }
    }
}

/// Куст, ступающий корнями на (`x`, `y`). `vyalost` и `tsvetenie` от 0 до 1,
/// `naklon`: сдвиг верхушки вбок, `nomer`: какие у куста цветы.
pub fn kust(h: &mut dyn Holst, x: f32, y: f32, vyalost: f32, tsvetenie: f32, naklon: f32, nomer: u8) {
    let tsvety = VidKusta(TSVETY[usize::from(nomer) % KUSTOV], 320.0, 315.0);
    // Из какого вида в какой куст переходит сейчас и насколько перешёл.
    let (iz, v, dolya) = match (vyalost, tsvetenie) {
        (_, t) if t > 0.5 => (BUTONY, tsvety, t * 2.0 - 1.0),
        (_, t) if t > 0.0 => (BODRYY, BUTONY, t * 2.0),
        (u, _) if u > 0.5 => (VYANET, PONIK, u * 2.0 - 1.0),
        (u, _) => (BODRYY, VYANET, u * 2.0),
    };
    // Размер меняется вместе с видом, поэтому один вид не торчит из-под другого.
    let (w, vys) = (iz.1 + (v.1 - iz.1) * dolya, iz.2 + (v.2 - iz.2) * dolya);
    let raspustilsya = 1.0 + 0.02 * (std::f32::consts::PI * tsvetenie).sin();
    for (sloy, a) in [(&iz, 1.0), (&v, dolya)] {
        if a > 0.0 && (dolya < 1.0 || a == 1.0 && std::ptr::eq(sloy, &v)) {
            h.kartinka(
                &Kartinka::nova(sloy.0, x, y, sloy.1 * KUST)
                    .opora(0.5, 1.0)
                    .k(w / sloy.1 * raspustilsya, vys / sloy.2 * raspustilsya)
                    .ugol(naklon / 280.0)
                    .vidimost(a),
            );
        }
    }
}

/// Тучка приплывает, льёт и тает. `d`: доля дождика от 0 до 1.
fn tuchka(h: &mut dyn Holst, x: f32, y: f32, d: f32, vremya: f32) {
    let vidno = (d * 6.0).min((1.0 - d) * 6.0).min(1.0);
    let x = x - 260.0 * (1.0 - plavno(d * 5.0));
    for i in 0..10u8 {
        let f = f32::from(i);
        let t = (vremya * 1.6 + f * 0.37).fract();
        h.kartinka(
            &Kartinka::nova("sad/kaplya.png", x - 88.0 + 19.0 * f, y + 40.0 + 180.0 * t, 18.0)
                .vidimost(vidno * (1.0 - t) * 4.0 * f32::from(u8::from(d > TUCHA_PRIPLYLA * 0.8))),
        );
    }
    h.kartinka(&Kartinka::nova("sad/tucha.png", x, y, 270.0).vidimost(vidno));
}
