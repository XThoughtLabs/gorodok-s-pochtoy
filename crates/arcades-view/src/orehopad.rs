//! Сцена «Орехопада»: белка с корзинкой в своей кладовой.

use crate::holst::{Holst, Kartinka, BELYY};
use crate::obshchee::{self, plavno, vyskok, Geroy};
use arcades::orehopad::{Faza, Vid, KOLONKA_SHAG, KOLONKA_W, KOLONKA_X0, KOLONOK};

/// Откуда орех начинает падать и где край корзинки.
pub const VERH_Y: f32 = 300.0;
pub const KORZINKA_Y: f32 = 900.0;
const POL_Y: f32 = 1010.0;
/// Ширина ореха в воздухе и в корзинке.
const OREH: f32 = 134.0;
const OREH_V_KORZINKE: f32 = 88.0;
/// Где середина ореха в миг прилёта к корзинке и где она на полу.
const PRILYOT_Y: f32 = KORZINKA_Y - 60.0;
const NA_POLU_Y: f32 = POL_Y - 50.0;
/// Орехи: грецкий, лесной, жёлудь, шишка.
pub const OREHI: [&str; 4] = [
    "orehopad/oreh-1.png",
    "orehopad/oreh-2.png",
    "orehopad/oreh-3.png",
    "orehopad/oreh-4.png",
];
pub const KORZINKA: &str = "orehopad/korzinka.png";
/// Белка стоит слева от корзинки, чтобы орех не падал ей на голову.
const BELKA_SLEVA: f32 = 185.0;

fn oreh(vid: u8) -> &'static str {
    OREHI[usize::from(vid) % OREHI.len()]
}

pub fn seredina_kolonki(k: u8) -> f32 {
    (KOLONKA_X0 + KOLONKA_SHAG * i32::from(k) + KOLONKA_W / 2) as f32
}

/// Где в корзинке лежит орех номер `i`: сдвиг от середины её края и поворот.
fn mesto_v_korzinke(i: usize) -> (f32, f32, f32) {
    const MESTA: [(f32, f32, f32); 5] = [
        (-62.0, 4.0, -0.5),
        (54.0, 2.0, 0.7),
        (-4.0, 8.0, 0.1),
        (-34.0, -30.0, 0.9),
        (28.0, -32.0, -0.3),
    ];
    let (x, y, ugol) = MESTA[i % MESTA.len()];
    (x, y - 26.0 * (i / MESTA.len()) as f32, ugol)
}

/// За сколько секунд корзинка переезжает в другую колонку.
pub const PEREEZD: f32 = 0.15;

/// То, что сцена помнит сама для плавности. На игру не влияет.
#[derive(Clone, Debug, PartialEq)]
pub struct Stsena {
    /// Где корзинка нарисована сейчас.
    pub korzinka_x: f32,
    otkuda_x: f32,
    kuda: u8,
    /// Сколько секунд идёт переезд.
    proshlo: f32,
    /// В прошлом кадре орех ещё падал.
    padal: bool,
    /// Какие орехи пойманы, по порядку.
    pub poymany: Vec<u8>,
    /// Сколько секунд назад пойман последний орех.
    poyman_nazad: f32,
    belka: Geroy,
}

impl Default for Stsena {
    fn default() -> Self {
        Stsena {
            korzinka_x: seredina_kolonki(1),
            otkuda_x: seredina_kolonki(1),
            kuda: 1,
            proshlo: PEREEZD,
            padal: false,
            poymany: Vec::new(),
            poyman_nazad: 60.0,
            belka: Geroy::novyy("belka"),
        }
    }
}

impl Stsena {
    /// Корзинка едет к своей колонке за `PEREEZD` секунд. По правилам она
    /// переезжает сразу, поэтому в миг, когда орех долетел, рисунок догоняет
    /// правила: пойманный орех всегда в корзинке, мимо неё всегда мимо.
    pub fn obnovit(&mut self, v: &Vid, dt: f32) {
        let padaet = matches!(v.faza, Faza::Padaet(_));
        let doletel = self.padal && !padaet;
        self.padal = padaet;
        self.poyman_nazad += dt.max(0.0);
        self.poymany.truncate(v.poymano as usize);
        while self.poymany.len() < v.poymano as usize {
            self.poymany.push(v.posledniy.map_or(0, |i| i.vid));
            self.poyman_nazad = 0.0;
        }
        if v.korzinka != self.kuda {
            self.otkuda_x = self.korzinka_x;
            self.kuda = v.korzinka;
            self.proshlo = 0.0;
        }
        self.proshlo = if doletel {
            PEREEZD
        } else {
            (self.proshlo + dt.max(0.0)).min(PEREEZD)
        };
        // Быстро трогается, мягко тормозит.
        let ostalos = 1.0 - self.proshlo / PEREEZD;
        let kuda_x = seredina_kolonki(self.kuda);
        self.korzinka_x = kuda_x + (self.otkuda_x - kuda_x) * ostalos * ostalos;
        let dvizhenie = match (v.faza, v.posledniy) {
            (Faza::Konets, _) => Geroy::RAD,
            (Faza::Pauza(_), Some(i)) if i.poyman => Geroy::RAD,
            // Орех упал мимо: белка хватается за голову.
            (Faza::Pauza(_), Some(_)) => "oy",
            _ => Geroy::STOIT,
        };
        self.belka.delaet(dvizhenie, dt);
    }

    pub fn narisovat(&self, h: &mut dyn Holst, v: &Vid, vremya: f32) {
        h.kartinka(&Kartinka::fon("orehopad/fon.jpg"));
        // Три дорожки света: по ним падают орехи, их и нажимает ребёнок.
        for k in 0..KOLONOK {
            let yarkost = if k == v.korzinka { 0.6 } else { 0.28 };
            h.kartinka(
                &Kartinka::nova("orehopad/luch.png", seredina_kolonki(k), 620.0, KOLONKA_W as f32)
                    .vidimost(yarkost),
            );
        }
        obshchee::schyot(h, v.poymano, v.tsel, 82.0, BELYY, self.poyman_nazad - 0.35, |i| {
            // На первых ступенях падают только грецкие, на третьей разные.
            let zhdyom = if v.stupen >= 3 { i as u8 } else { 0 };
            oreh(self.poymany.get(i as usize).copied().unwrap_or(zhdyom))
        });

        // Белка вместе с корзинкой перепрыгивает с дорожки на дорожку.
        let x = self.korzinka_x;
        let pryzhok = 46.0 * (std::f32::consts::PI * self.proshlo / PEREEZD).sin();
        obshchee::ten(h, x - 60.0, POL_Y + 42.0, 560.0, 1.0);
        self.belka
            .narisovat(h, x - BELKA_SLEVA, POL_Y + 26.0 - pryzhok, 0.94, false);
        let korzinka = |kod| {
            Kartinka::nova(kod, x + 5.0, KORZINKA_Y - pryzhok, 310.0)
                .opora(0.5, 0.466)
                .ugol(0.03 * (self.poyman_nazad * 14.0).sin() * (1.0 - self.poyman_nazad).max(0.0))
        };
        h.kartinka(&korzinka(KORZINKA));
        let svezhiy = matches!((v.faza, v.posledniy), (Faza::Pauza(_) | Faza::Konets, Some(i)) if i.poyman);
        for (i, &vid) in self.poymany.iter().enumerate() {
            let (dx, dy, ugol) = mesto_v_korzinke(i);
            let mut k =
                Kartinka::nova(oreh(vid), x + dx, KORZINKA_Y + dy - pryzhok, OREH_V_KORZINKE).ugol(ugol);
            if svezhiy && i + 1 == self.poymany.len() {
                // Пойманный орех кувыркается и ложится к остальным.
                let d = (self.poyman_nazad / 0.4).min(1.0);
                let m = plavno(d);
                k.x = x + dx * m;
                k.y = PRILYOT_Y + (KORZINKA_Y + dy - PRILYOT_Y) * m - 90.0 * (std::f32::consts::PI * d).sin();
                k.shirina = OREH + (OREH_V_KORZINKE - OREH) * m;
                // Вертится в ту же сторону, что и падал, и с того же места.
                let s = ugol_prilyota(vid);
                let mut lyazhet = ugol;
                while (lyazhet - s) * s.signum() < std::f32::consts::PI {
                    lyazhet += std::f32::consts::TAU * s.signum();
                }
                k.ugol = s + (lyazhet - s) * m;
                k.k.0 = (std::f32::consts::TAU * d).cos();
            }
            h.kartinka(&k);
        }

        match v.faza {
            Faza::Padaet(o) => {
                let dolya = o.proshlo as f32 / o.vsego.max(1) as f32;
                let x = if o.legkiy { x } else { seredina_kolonki(o.kolonka) };
                let y = VERH_Y + (PRILYOT_Y - VERH_Y) * dolya;
                obshchee::ten(
                    h,
                    x,
                    POL_Y + 20.0,
                    90.0 + 90.0 * dolya,
                    if o.legkiy { 0.0 } else { dolya },
                );
                if o.legkiy {
                    siyanie(h, x, y, vremya);
                }
                let k = vyskok(o.proshlo as f32 / 18.0);

                h.kartinka(
                    &Kartinka::nova(oreh(o.vid), x, y, OREH)
                        .k(k, k)
                        .ugol(ugol_prilyota(o.vid) * dolya),
                );
            }
            Faza::Pauza(ostalos) => {
                if let Some(i) = v.posledniy.filter(|i| !i.poyman) {
                    // Орех падает на пол, подпрыгивает, катится и тихо тает.
                    let dolya = ostalos as f32 / v.pauza_vsego.max(1) as f32;
                    let t = v.pauza_vsego.saturating_sub(ostalos) as f32 / 60.0;
                    let upal = (t / 0.13).min(1.0);
                    let otskok = 70.0 * (((t - 0.13) * 8.0).clamp(0.0, std::f32::consts::PI)).sin();
                    let y = PRILYOT_Y + (NA_POLU_Y - PRILYOT_Y) * upal - otskok;
                    let katitsya = 60.0 * (t - 0.13).max(0.0);
                    let x = seredina_kolonki(i.kolonka) + katitsya;
                    obshchee::ten(h, x, POL_Y + 12.0, 170.0, dolya);
                    h.kartinka(
                        &Kartinka::nova(oreh(i.vid), x, y, OREH)
                            .ugol(ugol_prilyota(i.vid) + katitsya / 50.0)
                            .vidimost(dolya * 1.5),
                    );
                }
            }
            Faza::Konets | Faza::NeNachata => {}
        }
        h.kartinka(&korzinka("orehopad/korzinka-pered.png"));
        if svezhiy {
            obshchee::bryzgi(h, x, KORZINKA_Y - 30.0, 210.0, (self.poyman_nazad - 0.3) / 0.7);
        }
    }
}

/// На какой угол орех успевает повернуться, пока падает. Орехи крутятся в
/// разные стороны, каждый по-своему.
fn ugol_prilyota(vid: u8) -> f32 {
    let storona = if vid.is_multiple_of(2) { 1.0 } else { -1.0 };
    storona * std::f32::consts::TAU * 1.25
}

/// Облегчённый орех светится: его видно издалека.
fn siyanie(h: &mut dyn Holst, x: f32, y: f32, vremya: f32) {
    let d = obshchee::dyhanie(vremya);
    h.kartinka(&Kartinka::nova("obshchee/svet.png", x, y, 330.0 + 40.0 * d));
    for i in 0..3u8 {
        let ugol = vremya * 1.8 + f32::from(i) * std::f32::consts::TAU / 3.0;
        h.kartinka(
            &Kartinka::nova(
                "obshchee/zvezda.png",
                x + 100.0 * ugol.cos(),
                y + 100.0 * ugol.sin(),
                38.0,
            )
            .ugol(ugol),
        );
    }
}
