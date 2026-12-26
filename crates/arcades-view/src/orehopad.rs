//! Сцена «Орехопада» простыми фигурами.

use crate::holst::{Holst, Tsvet};
use crate::obshchee::{mesto_schyota, BELYY, ZOLOTOY};
use arcades::orehopad::{Faza, Vid, KOLONKA_SHAG, KOLONKA_W, KOLONKA_X0, KOLONKA_Y, KOLONOK};

const STENA: Tsvet = Tsvet::rgb(244, 222, 184);
const POLKA: Tsvet = Tsvet::rgb(214, 180, 130);
const POL: Tsvet = Tsvet::rgb(170, 125, 85);
pub const KORZINKA: Tsvet = Tsvet::rgb(150, 95, 50);
const KORZINKA_SVET: Tsvet = Tsvet::rgb(196, 140, 80);
pub const OREHI: [Tsvet; 4] = [
    Tsvet::rgb(160, 100, 50),
    Tsvet::rgb(190, 130, 60),
    Tsvet::rgb(130, 80, 45),
    Tsvet::rgb(205, 150, 90),
];
const SHAPOCHKA: Tsvet = Tsvet::rgb(95, 65, 40);

/// Откуда орех начинает падать и где линия корзинки.
pub const VERH_Y: f32 = 300.0;
pub const KORZINKA_Y: f32 = 900.0;
const POL_Y: f32 = 1000.0;
const OREH_R: f32 = 60.0;
/// Где середина ореха в миг прилёта к корзинке и где она на полу.
const PRILYOT_Y: f32 = KORZINKA_Y - OREH_R;
const NA_POLU_Y: f32 = POL_Y - 40.0;

pub fn seredina_kolonki(k: u8) -> f32 {
    (KOLONKA_X0 + KOLONKA_SHAG * i32::from(k) + KOLONKA_W / 2) as f32
}

/// За сколько секунд корзинка переезжает в другую колонку.
pub const PEREEZD: f32 = 0.15;

/// То, что сцена помнит сама для плавности. На игру не влияет.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stsena {
    /// Где корзинка нарисована сейчас.
    pub korzinka_x: f32,
    otkuda_x: f32,
    kuda: u8,
    /// Сколько секунд идёт переезд.
    proshlo: f32,
    /// В прошлом кадре орех ещё падал.
    padal: bool,
}

impl Default for Stsena {
    fn default() -> Self {
        Stsena {
            korzinka_x: seredina_kolonki(1),
            otkuda_x: seredina_kolonki(1),
            kuda: 1,
            proshlo: PEREEZD,
            padal: false,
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
    }

    pub fn narisovat(&self, h: &mut dyn Holst, v: &Vid, vremya: f32) {
        // Кладовая: стена, полки, пол.
        h.pryamougolnik(0.0, 0.0, 1920.0, 1080.0, STENA);
        h.pryamougolnik(0.0, 215.0, 1920.0, 25.0, POLKA);
        h.pryamougolnik(0.0, POL_Y, 1920.0, 80.0, POL);
        // Три дорожки: по ним падают орехи, их и нажимает ребёнок.
        for k in 0..KOLONOK {
            let x = (KOLONKA_X0 + KOLONKA_SHAG * i32::from(k)) as f32;
            let svet = if k == v.korzinka { 0.38 } else { 0.22 };
            h.pryamougolnik(
                x,
                KOLONKA_Y as f32,
                KOLONKA_W as f32,
                POL_Y - KOLONKA_Y as f32,
                BELYY.s_prozrachnostyu(svet),
            );
        }
        // Счёт: пустые и полные места для орехов.
        for i in 0..v.tsel {
            let (x, y) = mesto_schyota(i, v.tsel);
            if i < v.poymano {
                oreh(h, x, y, 40.0, 0, false, 1.0);
            } else {
                h.krug(x, y, 40.0, POLKA);
            }
        }
        let korzinka_x = self.korzinka_x;
        let mut v_korzinke = None;
        match v.faza {
            Faza::Padaet(o) => {
                let dolya = o.proshlo as f32 / o.vsego.max(1) as f32;
                let x = if o.legkiy {
                    korzinka_x
                } else {
                    seredina_kolonki(o.kolonka)
                };
                let y = VERH_Y + (PRILYOT_Y - VERH_Y) * dolya;
                oreh(h, x, y, OREH_R, o.vid, o.legkiy, 1.0);
            }
            Faza::Pauza(ostalos) => {
                if let Some(i) = v.posledniy {
                    if i.poyman {
                        // Орех лежит в корзинке и ездит вместе с ней.
                        v_korzinke = Some(i.vid);
                    } else {
                        // Орех долетает до пола и тихо тает.
                        let dolya = ostalos as f32 / v.pauza_vsego.max(1) as f32;
                        let upal = (v.pauza_vsego.saturating_sub(ostalos) as f32 / 8.0).min(1.0);
                        let y = PRILYOT_Y + (NA_POLU_Y - PRILYOT_Y) * upal;
                        oreh(h, seredina_kolonki(i.kolonka), y, OREH_R, i.vid, false, dolya);
                    }
                }
            }
            Faza::Konets => v_korzinke = v.posledniy.map(|i| i.vid),
            Faza::NeNachata => {}
        }
        if let Some(vid) = v_korzinke {
            let prygaet = 6.0 * (vremya * 6.0).sin().abs();
            oreh(
                h,
                korzinka_x,
                KORZINKA_Y - 30.0 - prygaet,
                OREH_R * 0.8,
                vid,
                false,
                1.0,
            );
        }
        korzinka(h, korzinka_x);
    }
}

fn korzinka(h: &mut dyn Holst, x: f32) {
    h.oval(x, KORZINKA_Y + 20.0, 150.0, 34.0, KORZINKA);
    h.pryamougolnik(x - 130.0, KORZINKA_Y + 20.0, 260.0, 70.0, KORZINKA);
    h.oval(x, KORZINKA_Y + 90.0, 130.0, 26.0, KORZINKA);
    for i in 0..3 {
        h.pryamougolnik(
            x - 120.0,
            KORZINKA_Y + 36.0 + 20.0 * i as f32,
            240.0,
            8.0,
            KORZINKA_SVET,
        );
    }
    h.oval(x, KORZINKA_Y + 20.0, 124.0, 22.0, Tsvet::rgb(95, 60, 35));
}

fn oreh(h: &mut dyn Holst, x: f32, y: f32, r: f32, vid: u8, legkiy: bool, vidimost: f32) {
    if legkiy {
        // Облегчённый орех светится: его видно издалека.
        h.krug(x, y, r * 1.7, ZOLOTOY.s_prozrachnostyu(0.35 * vidimost));
    }
    let tsvet = OREHI[usize::from(vid) % OREHI.len()].s_prozrachnostyu(vidimost);
    h.oval(x, y + r * 0.1, r * 0.85, r, tsvet);
    h.oval(
        x,
        y - r * 0.6,
        r * 0.9,
        r * 0.45,
        SHAPOCHKA.s_prozrachnostyu(vidimost),
    );
    h.pryamougolnik(
        x - r * 0.08,
        y - r * 1.25,
        r * 0.16,
        r * 0.3,
        SHAPOCHKA.s_prozrachnostyu(vidimost),
    );
    h.krug(
        x - r * 0.3,
        y - r * 0.05,
        r * 0.14,
        BELYY.s_prozrachnostyu(0.5 * vidimost),
    );
}
