//! Сцена «Полей сад» простыми фигурами.

use crate::holst::{Chast, Holst, Tsvet};
use crate::obshchee::{mesto_schyota, plavno, BELYY, TYOMNYY, ZOLOTOY};
use arcades::sad::{mesta, Faza, Vid, KACHANIE, KUSTOV};

const NEBO: Tsvet = Tsvet::rgb(170, 215, 245);
const TRAVA_DALNYAYA: Tsvet = Tsvet::rgb(150, 205, 120);
const TRAVA: Tsvet = Tsvet::rgb(170, 218, 135);
const ZEMLYA: Tsvet = Tsvet::rgb(150, 110, 75);
const STEBEL: Tsvet = Tsvet::rgb(125, 90, 55);
/// Листья бодрого и поникшего куста.
pub const LISTYA: Tsvet = Tsvet::rgb(60, 150, 75);
pub const VYALYE: Tsvet = Tsvet::rgb(186, 164, 84);
const VODA: Tsvet = Tsvet::rgb(70, 145, 225);
const TUCHA: Tsvet = Tsvet::rgb(140, 155, 180);
const ENOT: Tsvet = Tsvet::rgb(140, 145, 155);
const ENOT_SVETLYY: Tsvet = Tsvet::rgb(225, 226, 230);
const LEYKA: Tsvet = Tsvet::rgb(60, 120, 200);
/// Цветы у каждого куста свои.
pub const TSVETY: [Tsvet; KUSTOV] = [
    Tsvet::rgb(240, 95, 120),
    Tsvet::rgb(250, 170, 60),
    Tsvet::rgb(170, 110, 220),
    Tsvet::rgb(245, 130, 190),
    Tsvet::rgb(235, 80, 70),
];

/// За сколько секунд куст никнет, оживает от воды и распускает цветы.
const NIKNET: f32 = 0.65;
const OZHIVAET: f32 = 0.9;
const TSVETUT: f32 = 0.5;
/// Какую часть дождика тучка приплывает.
const TUCHA_PRIPLYLA: f32 = 0.2;
/// Какую часть полива енот идёт к кусту.
const IDYOT: f32 = 0.35;
/// На сколько середина рисунка куста выше середины его зоны нажатия: поникший
/// куст свисает вниз и всё равно остаётся внутри зоны.
pub const KUST_VYSHE: f32 = 30.0;

/// Где енот ждёт, пока его не позвали: впереди, между кустами ближнего ряда.
fn doma(kustov: u32) -> (f32, f32) {
    let x = match kustov {
        0 | 1 => 640.0,
        2 => 960.0,
        4 => 800.0,
        _ => 720.0,
    };
    (x, 1000.0)
}

/// Где енот стоит, когда поливает куст с серединой зоны в (`x`, `y`).
fn u_kusta((x, y): (i32, i32)) -> (f32, f32) {
    (x as f32 - 150.0, y as f32 + 100.0)
}

/// То, что сцена помнит сама для плавности. На игру не влияет.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stsena {
    /// Насколько увял каждый куст, от 0 до 1.
    pub vyalost: [f32; KUSTOV],
    /// Насколько распустились цветы, от 0 до 1.
    pub tsvetenie: [f32; KUSTOV],
    /// В каком порядке кусты расцветали: цветок в счёте того же цвета.
    pub poryadok: [Option<u8>; KUSTOV],
}

impl Stsena {
    /// Увядание и цветение плавно идут туда, куда ведут правила: без прыжка,
    /// даже если куста коснулись в самый первый миг.
    pub fn obnovit(&mut self, v: &Vid, dt: f32) {
        let dt = dt.max(0.0);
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
    }

    pub fn narisovat(&self, h: &mut dyn Holst, v: &Vid, vremya: f32) {
        h.pryamougolnik(0.0, 0.0, 1920.0, 300.0, NEBO);
        h.krug(1600.0, 90.0, 60.0, ZOLOTOY.s_prozrachnostyu(0.9));
        h.oval(500.0, 330.0, 900.0, 110.0, TRAVA_DALNYAYA);
        h.oval(1500.0, 330.0, 800.0, 90.0, TRAVA_DALNYAYA);
        h.pryamougolnik(0.0, 300.0, 1920.0, 780.0, TRAVA);
        // Счёт: цветки, по одному на каждый куст.
        for i in 0..v.kustov {
            let (x, y) = mesto_schyota(i, v.kustov);
            if i < v.sobrano {
                let kust = self.poryadok[i as usize].map_or(i as usize, usize::from);
                tsvetok(h, x, y, 46.0, TSVETY[kust]);
            } else {
                h.krug(x, y, 40.0, BELYY.s_prozrachnostyu(0.5));
            }
        }
        let kusty = mesta(v.kustov);
        // Где сейчас енот и льёт ли он воду.
        let gde = |k: Option<u8>| k.map_or(doma(v.kustov), |k| u_kusta(kusty[usize::from(k)]));
        let mut enot = gde(v.enot_u);
        let mut lyot = false;
        if let Faza::Polivaet { kust, ostalos } = v.faza {
            let d = 1.0 - ostalos as f32 / v.faza_vsego.max(1) as f32;
            let k = gde(Some(kust));
            let p = plavno(d / IDYOT);
            enot = (enot.0 + (k.0 - enot.0) * p, enot.1 + (k.1 - enot.1) * p);
            lyot = d >= IDYOT;
            if !lyot {
                // Переваливается на ходу.
                enot.1 -= 10.0 * (vremya * 14.0).sin().abs();
            }
        }
        // Дальнее рисуем раньше ближнего.
        let mut poryadok: Vec<(f32, Option<u8>)> = (0u8..)
            .zip(kusty)
            .map(|(k, m)| (m.1 as f32 + 50.0, Some(k)))
            .collect();
        poryadok.push((enot.1, None));
        poryadok.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, kto) in poryadok {
            let Some(k) = kto else {
                narisovat_enota(h, enot.0, enot.1, lyot, vremya);
                continue;
            };
            let (x, y) = kusty[usize::from(k)];
            let (x, y) = (x as f32, y as f32 - KUST_VYSHE);
            let (vyalost, tsvetenie) = (
                plavno(self.vyalost[usize::from(k)]),
                plavno(self.tsvetenie[usize::from(k)]),
            );
            let s = v.kachaetsya[usize::from(k)] as f32;
            let shelest = 14.0 * (s * 0.8).sin() * s / KACHANIE as f32;
            // Бодрые кусты чуть дышат на ветру, поникший стоит неподвижно.
            let veter = 4.0 * (vremya * 1.3 + f32::from(k)).sin() * (1.0 - vyalost);
            kust(
                &mut Chast { h, x, y, k: 1.0 },
                vyalost,
                tsvetenie,
                shelest + veter,
                TSVETY[usize::from(k)],
            );
            if let Faza::Dozhdik { kust, ostalos } = v.faza {
                if kust == k {
                    let d = 1.0 - ostalos as f32 / v.faza_vsego.max(1) as f32;
                    // Тучка приплывает, льёт и тает.
                    let vidno = (d * 6.0).min((1.0 - d) * 6.0).min(1.0);
                    tuchka(h, x, y - 190.0, vidno, vremya);
                }
            }
        }
    }
}

/// Куст, середина бодрого куста в точке (0, 0). `vyalost` и `tsvetenie` от 0
/// до 1, `naklon`: сдвиг верхушки вбок.
pub fn kust(h: &mut dyn Holst, vyalost: f32, tsvetenie: f32, naklon: f32, tsvet: Tsvet) {
    let listya = LISTYA.smes(VYALYE, vyalost);
    let ten = listya.smes(TYOMNYY, 0.25);
    h.oval(0.0, 112.0, 120.0, 22.0, ZEMLYA);
    h.liniya(0.0, 108.0, naklon * 0.5, 20.0 + 40.0 * vyalost, 16.0, STEBEL);
    // Шапка листьев: (вбок, вверх, радиус). Поникшая ниже, у́же и свисает.
    const SHAPKA: [(f32, f32, f32); 7] = [
        (-72.0, 14.0, 46.0),
        (72.0, 14.0, 46.0),
        (-46.0, -36.0, 52.0),
        (46.0, -36.0, 52.0),
        (0.0, -66.0, 54.0),
        (0.0, 4.0, 60.0),
        (0.0, -30.0, 50.0),
    ];
    let mesto = |x: f32, y: f32| {
        let vysota = 1.0 - 0.45 * vyalost;
        let sboku = x.abs() / 72.0;
        (
            x * (1.0 - 0.12 * vyalost) + naklon * (0.4 - y / 100.0),
            y * vysota + vyalost * (42.0 + 34.0 * sboku),
        )
    };
    for (i, &(x, y, r)) in SHAPKA.iter().enumerate() {
        let (px, py) = mesto(x, y);
        let r = r * (1.0 - 0.18 * vyalost);
        h.krug(px, py + 6.0, r, ten);
        let svetlee = if i >= 4 { listya.smes(BELYY, 0.10) } else { listya };
        h.krug(px, py, r * 0.94, svetlee);
    }
    if vyalost > 0.0 {
        // Повисшие листики.
        for x in [-88.0f32, -30.0, 34.0, 90.0] {
            let (px, py) = mesto(x, 20.0);
            h.oval(px, py + 26.0, 9.0, 22.0 * vyalost, ten);
        }
    }
    if tsvetenie > 0.0 {
        for (x, y) in [
            (-66.0, 6.0),
            (64.0, 10.0),
            (-40.0, -46.0),
            (44.0, -42.0),
            (2.0, -84.0),
            (0.0, -8.0),
        ] {
            let (px, py) = mesto(x, y);
            tsvetok(h, px, py, 30.0 * tsvetenie, tsvet);
        }
    }
}

/// Цветок из пяти лепестков радиусом `r`.
fn tsvetok(h: &mut dyn Holst, x: f32, y: f32, r: f32, tsvet: Tsvet) {
    for i in 0..5 {
        let ugol = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
        h.krug(
            x + r * 0.58 * ugol.cos(),
            y + r * 0.58 * ugol.sin(),
            r * 0.42,
            tsvet,
        );
    }
    h.krug(x, y, r * 0.34, ZOLOTOY);
}

fn tuchka(h: &mut dyn Holst, x: f32, y: f32, vidno: f32, vremya: f32) {
    let t = TUCHA.s_prozrachnostyu(0.95 * vidno);
    for i in 0..10 {
        let faza = (vremya * 1.6 + i as f32 * 0.37).fract();
        let kx = x - 72.0 + 16.0 * i as f32;
        let ky = y + 30.0 + 190.0 * faza;
        h.liniya(
            kx,
            ky,
            kx - 3.0,
            ky + 22.0,
            5.0,
            VODA.s_prozrachnostyu(0.8 * vidno),
        );
    }
    h.oval(x, y, 105.0, 34.0, t);
    h.krug(x - 40.0, y - 20.0, 38.0, t);
    h.krug(x + 24.0, y - 30.0, 46.0, t);
}

/// Енот с лейкой, (`x`, `y`): его ступни.
fn narisovat_enota(h: &mut dyn Holst, x: f32, y: f32, lyot: bool, vremya: f32) {
    // Полосатый хвост.
    for i in 0..5 {
        let t = if i % 2 == 0 { ENOT } else { TYOMNYY };
        h.krug(x - 48.0 - 13.0 * i as f32, y - 34.0 - 9.0 * i as f32, 15.0, t);
    }
    h.oval(x, y - 44.0, 40.0, 48.0, ENOT);
    h.oval(x + 4.0, y - 38.0, 24.0, 34.0, ENOT_SVETLYY);
    let (gx, gy) = (x + 4.0, y - 112.0);
    for storona in [-1.0f32, 1.0] {
        h.krug(gx + storona * 34.0, gy - 32.0, 15.0, ENOT);
        h.krug(gx + storona * 34.0, gy - 32.0, 7.0, ENOT_SVETLYY);
    }
    h.oval(gx, gy, 50.0, 42.0, ENOT);
    h.oval(gx, gy + 16.0, 30.0, 20.0, ENOT_SVETLYY);
    for storona in [-1.0f32, 1.0] {
        h.oval(gx + storona * 20.0, gy - 4.0, 19.0, 14.0, TYOMNYY);
        h.krug(gx + storona * 20.0, gy - 5.0, 6.0, BELYY);
    }
    h.krug(gx, gy + 10.0, 6.0, TYOMNYY);
    // Лейка: когда льёт, наклонена носиком к кусту.
    let (lx, ly) = (x + 52.0, y - 62.0);
    let nos = if lyot {
        (lx + 62.0, ly + 2.0)
    } else {
        (lx + 56.0, ly - 28.0)
    };
    h.liniya(x + 26.0, y - 60.0, lx, ly - 4.0, 12.0, ENOT);
    h.pryamougolnik(lx - 22.0, ly - 20.0, 44.0, 42.0, LEYKA);
    h.oval(lx, ly - 20.0, 22.0, 7.0, LEYKA.smes(TYOMNYY, 0.4));
    h.liniya(lx + 16.0, ly + 8.0, nos.0, nos.1, 9.0, LEYKA);
    if lyot {
        for i in 0..8 {
            let t = (vremya * 2.2 + i as f32 / 8.0).fract();
            let kx = nos.0 + 6.0 + (26.0 + 7.0 * (i % 4) as f32) * t;
            let ky = nos.1 + 8.0 + 62.0 * t * t;
            h.oval(kx, ky, 5.0, 8.0, VODA.s_prozrachnostyu(0.9 * (1.0 - 0.5 * t)));
        }
    }
}
