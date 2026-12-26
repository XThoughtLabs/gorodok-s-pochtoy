//! Сцена «Пирожки готовы»: кот-пекарь за столом, на прилавке доска для готовых.

use crate::holst::{Holst, Kartinka, Tsvet};
use crate::obshchee::{self, dyhanie, plavno, vyskok, Geroy};
use arcades::pirozhki::{Faza, Vid, KACHANIE, MEST, MESTO_X, MESTO_Y};
use std::f32::consts::{PI, TAU};

/// Фон чуть крупнее холста и прижат к нижнему краю: так стол оказывается под
/// пирожками.
const FON: &str = "pirozhki/fon.jpg";
const FON_K: f32 = 1.12;
/// Где на картинке фона начинается столешница и где устье печи (точки холста).
const STOL_NA_FONE: f32 = 530.0 / 864.0;
const PECH: (f32, f32) = (1082.0, 330.0);

/// Насколько рисунок пирожка ниже середины его зоны и какой он ширины.
const PIROZHOK_NIZHE: f32 = 38.0;
pub const PIROZHOK: f32 = 292.0;
pub const NA_DOSKE: f32 = 156.0;
const DOSKA_Y: f32 = 948.0;
/// Корзина кота: туда он убирает пирожок, который долго ждал.
pub const KORZINA_X: f32 = 720.0;
pub const KORZINA_Y: f32 = 578.0;
/// За сколько шагов до готовности пирожок начинает румяниться. Дольше нельзя:
/// ребёнок уже видит румяный пирожок, а по правилам он ещё сырой.
const RUMYANETS: f32 = 18.0;
pub const RUMYANYY: &str = "pirozhki/rumyanyy-pered.png";
pub const SYROY: &str = "pirozhki/syroy-pered.png";

/// Место пирожка номер `i` на доске, где их всего `vsego`: до трёх в один ряд,
/// больше в два, ближний ряд поверх дальнего.
pub fn mesto_na_doske(i: u32, vsego: u32) -> (f32, f32) {
    let v_ryad = |i: u32, n: u32, shag: f32| 960.0 + shag * (i as f32 - (n.max(1) - 1) as f32 / 2.0);
    if vsego <= 3 {
        return (v_ryad(i, vsego, 168.0), DOSKA_Y - 26.0);
    }
    let dalnih = vsego.div_ceil(2);
    if i < dalnih {
        (v_ryad(i, dalnih, 160.0), DOSKA_Y - 52.0)
    } else {
        (v_ryad(i - dalnih, vsego - dalnih, 160.0), DOSKA_Y - 2.0)
    }
}

/// То, что сцена помнит сама для плавности. На игру не влияет.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stsena {
    kot: Geroy,
    sobrano: u32,
    /// Сколько секунд назад последний пирожок лёг на доску.
    lyog_nazad: f32,
    /// Сколько шагов румяный пирожок уже показывал себя.
    gotov: f32,
}

impl Default for Stsena {
    fn default() -> Self {
        Stsena {
            kot: Geroy::novyy("kot"),
            sobrano: 0,
            lyog_nazad: 60.0,
            gotov: 0.0,
        }
    }
}

impl Stsena {
    pub fn obnovit(&mut self, v: &Vid, dt: f32) {
        self.lyog_nazad += dt.max(0.0);
        if v.sobrano != self.sobrano {
            self.sobrano = v.sobrano;
            self.lyog_nazad = 0.0;
        }
        if let Faza::Gotov { ostalos, .. } = v.faza {
            self.gotov = v.faza_vsego.saturating_sub(ostalos) as f32;
        }
        let dvizhenie = match v.faza {
            Faza::NaTarelku { .. } | Faza::Konets => Geroy::RAD,
            // Пирожок ещё сырой или остыл: кот что-то говорит ребёнку.
            Faza::Ubiraet { .. } => "govorit",
            _ if v.kachaetsya.iter().any(|&k| k > 0) => "govorit",
            Faza::Gotov { .. } => Geroy::MASHET,
            _ => Geroy::STOIT,
        };
        self.kot.delaet(dvizhenie, dt);
    }

    pub fn narisovat(&self, h: &mut dyn Holst, v: &Vid, vremya: f32) {
        let fon = Kartinka::nova(FON, 960.0, 1080.0, 1920.0 * FON_K);
        h.kartinka(&fon.opora(0.5, 1.0));
        h.kartinka(
            &Kartinka::nova(
                "obshchee/svet.png",
                PECH.0,
                PECH.1,
                520.0 + 40.0 * (vremya * 3.1).sin() * (vremya * 1.9).cos(),
            )
            .tsvet(Tsvet::rgb(255, 190, 110).s_prozrachnostyu(0.55 + 0.15 * (vremya * 2.3).sin())),
        );
        let proshlo = |ostalos: u32| v.faza_vsego.saturating_sub(ostalos) as f32;
        let dolya = |ostalos: u32| proshlo(ostalos) / v.faza_vsego.max(1) as f32;

        // Стол закрывает кота по пояс: поверх кота ещё раз рисуем низ фона.
        self.kot.narisovat(h, KORZINA_X - 10.0, 745.0, 1.08, false);
        h.kartinka(
            &fon.opora(0.5, 1.0)
                .kusok([0.0, STOL_NA_FONE, 1.0, 1.0 - STOL_NA_FONE]),
        );
        obshchee::ten(h, KORZINA_X, KORZINA_Y + 48.0, 230.0, 0.8);
        h.kartinka(&Kartinka::nova(
            "pirozhki/korzina.png",
            KORZINA_X,
            KORZINA_Y,
            200.0,
        ));
        prilavok(h);
        for i in 0..v.tsel {
            let (x, y) = mesto_na_doske(i, v.tsel);
            if i < v.sobrano {
                let k = if i + 1 == v.sobrano {
                    // Лёг и мягко спружинил.
                    let t = self.lyog_nazad;
                    1.0 + 0.16 * (t * 16.0).cos() * (1.0 - t / 0.5).max(0.0)
                } else {
                    1.0
                };
                obshchee::ten(h, x, y + 28.0, NA_DOSKE * 1.05, 0.7);
                h.kartinka(&Kartinka::nova(RUMYANYY, x, y, NA_DOSKE).k(2.0 - k, k));
            } else {
                h.kartinka(
                    &Kartinka::nova(RUMYANYY, x, y, NA_DOSKE)
                        .tsvet(Tsvet::rgb(90, 50, 20).s_prozrachnostyu(0.22)),
                );
            }
        }

        // Пирожки на столе, каждый на своей дощечке.
        for m in 0..MEST {
            let (x, y) = (MESTO_X[usize::from(m)] as f32, MESTO_Y as f32 + PIROZHOK_NIZHE);
            obshchee::ten(h, x, y + 62.0, 400.0, 0.8);
            h.kartinka(&Kartinka::nova("pirozhki/doska.png", x, y + 38.0, 350.0));
            if !v.na_stole(m) {
                continue;
            }
            let mut rumyanets = 0.0;
            let mut razmer = 1.0;
            let mut podprygnul = 0.0;
            let mut povorot = 0.0;
            match v.faza {
                Faza::Pechyotsya { mesto, ostalos } => {
                    if mesto == m {
                        // Румянец начинается чуть раньше готовности, чтобы цвет не прыгал.
                        rumyanets = 0.4 * (1.0 - ostalos as f32 / RUMYANETS).max(0.0);
                    }
                    if v.posledniy.is_some_and(|i| i.mesto == m) {
                        // Новый пирожок ложится на пустое место.
                        razmer = vyskok(proshlo(ostalos) / 22.0);
                    }
                }
                Faza::Gotov { mesto, ostalos, sam } if mesto == m => {
                    (podprygnul, povorot, rumyanets) = pokaz(proshlo(ostalos), vremya);
                    siyanie(h, x, y, plavno(proshlo(ostalos) / 14.0), vremya, sam);
                }
                _ => {}
            }
            let k = v.kachaetsya[usize::from(m)] as f32 / KACHANIE as f32;
            if k > 0.0 {
                // Сырой пирожок от касания переворачивается и ложится обратно.
                povorot = 1.0 - k;
                podprygnul = 40.0 * (PI * k).sin();
            }
            pirozhok(h, x, y - podprygnul, PIROZHOK * razmer, povorot, rumyanets, 1.0);
            if rumyanets > 0.5 {
                par(h, x, y - 90.0 - podprygnul, vremya);
            }
        }

        // Пирожок в пути, поверх всего. Он улетает с той высоты и тем боком,
        // какими его застало касание.
        let (vysota, bok, _) = pokaz(self.gotov, vremya);
        match v.faza {
            Faza::NaTarelku { mesto, ostalos } => {
                let d = plavno(dolya(ostalos));
                let (kx, ky) = mesto_na_doske(v.sobrano, v.tsel);
                let (x, y) = duga(mesto, kx, ky, d, 190.0);
                let shirina = PIROZHOK + (NA_DOSKE - PIROZHOK) * d;
                let rumyanets = pokaz(self.gotov + proshlo(ostalos), vremya).2;
                pirozhok(
                    h,
                    x,
                    y - vysota * (1.0 - d),
                    shirina,
                    bok + (2.0 - bok) * d,
                    rumyanets,
                    1.0,
                );
            }
            Faza::Ubiraet { mesto, ostalos } => {
                let d = plavno(dolya(ostalos));
                let (x, y) = duga(mesto, KORZINA_X, KORZINA_Y - 26.0, d, 120.0);
                // У самой корзины пирожок скрывается в ней.
                let vidimost = ((1.0 - d) * 5.0).min(1.0);
                pirozhok(
                    h,
                    x,
                    y - vysota * (1.0 - d),
                    PIROZHOK * (1.0 - 0.6 * d),
                    bok + d,
                    1.0,
                    vidimost,
                );
            }
            _ => {}
        }
        if v.sobrano > 0 {
            let (x, y) = mesto_na_doske(v.sobrano - 1, v.tsel);
            obshchee::bryzgi(h, x, y, 170.0, self.lyog_nazad / 0.8);
        }
    }
}

/// Готовый пирожок подпрыгивает и показывает румяные бока. Что с ним через
/// `proshlo` шагов: насколько он поднялся, повернулся и подрумянился.
fn pokaz(proshlo: f32, vremya: f32) -> (f32, f32, f32) {
    let d = (proshlo / 48.0).min(1.0);
    let dyshit = 9.0 * dyhanie(vremya) * plavno((proshlo - 40.0) / 20.0);
    (
        85.0 * (PI * d).sin() + dyshit,
        plavno(d),
        0.4 + 0.6 * plavno(proshlo / 14.0),
    )
}

/// Ближний прилавок и доска для готовых пирожков. Прилавок это та же
/// столешница с фона, только ближе и крупнее.
fn prilavok(h: &mut dyn Holst) {
    let kusok = [0.11, STOL_NA_FONE, 0.78, 150.0 / 864.0];
    h.kartinka(
        &Kartinka::nova(FON, 960.0, 850.0, 1920.0 / kusok[2])
            .opora(0.5, 0.0)
            .kusok(kusok),
    );
    obshchee::ten(h, 960.0, DOSKA_Y + 82.0, 760.0, 0.9);
    h.kartinka(&Kartinka::nova("pirozhki/doska.png", 960.0, DOSKA_Y, 660.0));
}

/// Путь от места на столе к точке (`kx`, `ky`) с подъёмом посередине.
fn duga(mesto: u8, kx: f32, ky: f32, d: f32, podyom: f32) -> (f32, f32) {
    let (x0, y0) = (
        MESTO_X[usize::from(mesto)] as f32,
        MESTO_Y as f32 + PIROZHOK_NIZHE,
    );
    (
        x0 + (kx - x0) * d,
        y0 + (ky - y0) * d - podyom * 4.0 * d * (1.0 - d),
    )
}

/// Пирожок серединой в точке. `povorot`: сколько оборотов он сделал вокруг
/// себя, 0 и 1 это вид спереди. `rumyanets`: 0 сырой, 1 румяный.
pub fn pirozhok(
    h: &mut dyn Holst,
    x: f32,
    y: f32,
    shirina: f32,
    povorot: f32,
    rumyanets: f32,
    vidimost: f32,
) {
    // Ширина видов на картинках: спереди, сбоку, снизу.
    const VIDY: [f32; 3] = [343.0, 161.0, 341.0];
    let (s, c) = (povorot * TAU).sin_cos();
    let vid = match (c.abs() >= s.abs(), c >= 0.0) {
        (true, true) => 0,
        (false, _) => 1,
        (true, false) => 2,
    };
    // Видимая ширина меняется плавно, поэтому смена картинок не заметна.
    let vidno = VIDY[0] * c.abs() + VIDY[1] * s.abs();
    let storona = if vid == 1 && s < 0.0 { -1.0 } else { 1.0 };
    let mut sloy = |kody: [&'static str; 3], a: f32| {
        h.kartinka(
            &Kartinka::nova(kody[vid], x, y, shirina * VIDY[vid] / VIDY[0])
                .k(storona * vidno / VIDY[vid], 1.0)
                .vidimost(a),
        );
    };
    if rumyanets < 1.0 {
        sloy(
            [SYROY, "pirozhki/syroy-bok.png", "pirozhki/syroy-niz.png"],
            vidimost,
        );
    }
    if rumyanets > 0.0 {
        sloy(
            [RUMYANYY, "pirozhki/rumyanyy-bok.png", "pirozhki/rumyanyy-niz.png"],
            vidimost * rumyanets,
        );
    }
}

/// Тёплый свет вокруг румяного пирожка: дышит медленно, не мигает.
fn siyanie(h: &mut dyn Holst, x: f32, y: f32, d: f32, vremya: f32, sam: bool) {
    let puls = 0.5 + 0.5 * (vremya * 2.5).sin();
    let sila = if sam { 1.0 } else { 0.8 };
    h.kartinka(
        &Kartinka::nova("obshchee/svet.png", x, y, 560.0 + 40.0 * puls)
            .k(1.0, 0.8)
            .vidimost(sila * d),
    );
}

/// Струйки пара поднимаются и тают.
fn par(h: &mut dyn Holst, x: f32, y: f32, vremya: f32) {
    for i in 0..6u8 {
        let f = f32::from(i);
        let t = (vremya * 0.6 + f / 6.0).fract();
        let dx = -56.0 + 56.0 * (f % 3.0) + 14.0 * (t * 6.0 + f).sin();
        let vidno = 0.9 * (1.0 - t) * (t * 6.0).min(1.0);
        h.kartinka(
            &Kartinka::nova("pirozhki/par.png", x + dx, y - 110.0 * t, 60.0 + 50.0 * t)
                .k(0.7, 1.3)
                .vidimost(vidno),
        );
    }
}
