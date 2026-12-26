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
/// Где кот стоит за столом.
const KOT: (f32, f32) = (KORZINA_X - 10.0, 745.0);
const KOT_K: f32 = 1.08;
/// Вытянутая лапа кота от его ступней и насколько левее пирожка она ложится.
pub const LAPA: (f32, f32) = (250.0 * KOT_K, -222.0 * KOT_K);
const SBOKU: f32 = 70.0;
/// Насколько кот наклоняется к столу, когда тянется.
const NAKLON: f32 = 66.0;
/// Пирожок вот-вот остынет: за столько шагов кот начинает к нему красться.
const KRADYOTSYA: f32 = 110.0;
/// Доли уборки: кот дотянулся до пирожка, донёс его до корзины и отпустил.
const DOTYANULSYA: f32 = 0.18;
const OTPUSTIL: f32 = 0.84;
/// В движении «тянется» кот сначала стоит с поднятой лапой, потом вытягивает её
/// и держит вытянутой: секунды этих мигов.
const TYANETSYA: &str = "tyanetsya";
const VYTYAGIVAET: f32 = 5.0 / 12.0;
const VYTYANUL: f32 = 9.0 / 12.0;
const DERZHIT: f32 = 20.0 / 12.0;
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
    /// Где кот стоит сейчас и насколько наклонился к столу, от 0 до 1.
    kot_x: f32,
    naklon: f32,
    /// Тянется влево.
    vlevo: bool,
}

/// Где кот стоит, чтобы дотянуться до пирожка на этом месте, и смотрит ли влево.
fn u_pirozhka(mesto: u8) -> (f32, bool) {
    let x = MESTO_X[usize::from(mesto)] as f32;
    if x < KOT.0 {
        (x + SBOKU + LAPA.0, true)
    } else {
        (x - SBOKU - LAPA.0, false)
    }
}

impl Default for Stsena {
    fn default() -> Self {
        Stsena {
            kot: Geroy::novyy("kot"),
            sobrano: 0,
            lyog_nazad: 60.0,
            gotov: 0.0,
            kot_x: KOT.0,
            naklon: 0.0,
            vlevo: false,
        }
    }
}

impl Stsena {
    pub fn obnovit(&mut self, v: &Vid, dt: f32) {
        let dt = dt.max(0.0);
        self.lyog_nazad += dt;
        if v.sobrano != self.sobrano {
            self.sobrano = v.sobrano;
            self.lyog_nazad = 0.0;
        }
        if let Faza::Gotov { ostalos, .. } = v.faza {
            self.gotov = v.faza_vsego.saturating_sub(ostalos) as f32;
        }
        let idti = |x: &mut f32, kuda: f32| {
            // Сначала ровно, у самого места мягко.
            let ostalos = (kuda - *x).abs();
            let shag = (ostalos * dt * 7.0).clamp(30.0 * dt, 460.0 * dt).min(ostalos);
            *x += shag * (kuda - *x).signum();
        };
        self.naklon = 0.0;
        match v.faza {
            Faza::Gotov {
                mesto,
                ostalos,
                sam: false,
            } if (ostalos as f32) < KRADYOTSYA => {
                // Пирожок остывает: кот хитро подкрадывается к нему за столом.
                let (kuda, vlevo) = u_pirozhka(mesto);
                self.vlevo = vlevo;
                idti(&mut self.kot_x, kuda);
                let d = 1.0 - ostalos as f32 / KRADYOTSYA;
                self.kot = self.kot.v_dvizhenii(TYANETSYA, VYTYAGIVAET * d);
            }
            Faza::Ubiraet { mesto, ostalos } => {
                let d = 1.0 - ostalos as f32 / v.faza_vsego.max(1) as f32;
                let (u_nego, vlevo) = u_pirozhka(mesto);
                self.vlevo = vlevo;
                if d < DOTYANULSYA {
                    idti(&mut self.kot_x, u_nego);
                } else {
                    // Несёт, пока пирожок не окажется над корзиной.
                    let do_korziny = KORZINA_X - MESTO_X[usize::from(mesto)] as f32;
                    self.kot_x = u_nego + do_korziny * nesyot(d);
                }
                self.naklon = naklon_pri_uborke(d);
                let vremya = if d < DOTYANULSYA {
                    VYTYAGIVAET + (VYTYANUL - VYTYAGIVAET) * d / DOTYANULSYA
                } else {
                    VYTYANUL + (DERZHIT - VYTYANUL) * (d - DOTYANULSYA) / (1.0 - DOTYANULSYA)
                };
                self.kot = self.kot.v_dvizhenii(TYANETSYA, vremya);
            }
            _ => {
                idti(&mut self.kot_x, KOT.0);
                let idyot = (self.kot_x - KOT.0).abs() > 8.0;
                let dvizhenie = match v.faza {
                    Faza::NaTarelku { .. } | Faza::Konets => Geroy::RAD,
                    _ if idyot => Geroy::IDYOT,
                    // Пирожок ещё сырой: кот говорит об этом ребёнку.
                    _ if v.kachaetsya.iter().any(|&k| k > 0) => "govorit",
                    Faza::Gotov { .. } => Geroy::MASHET,
                    _ => Geroy::STOIT,
                };
                self.kot.delaet(dvizhenie, dt);
            }
        }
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
        let zerkalno = self.vlevo && self.kot.dvizhenie() == TYANETSYA;
        let kot_y = KOT.1 + NAKLON * self.naklon;
        self.kot.narisovat(h, self.kot_x, kot_y, KOT_K, zerkalno);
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
                let d = dolya(ostalos);
                // Пока лапа тянется, пирожок опускается на дощечку лицом вверх.
                let lezhit = (1.0 - d / DOTYANULSYA).max(0.0);
                let povorot = bok.round() + (bok - bok.round()) * lezhit;
                let (x, y, razmer) = v_lape(mesto, d);
                // Над корзиной кот его отпускает, и пирожок скрывается в ней.
                let p = ((d - OTPUSTIL) / (1.0 - OTPUSTIL)).clamp(0.0, 1.0);
                pirozhok(
                    h,
                    x,
                    y + (KORZINA_Y - 20.0 - y) * p * p - vysota * lezhit,
                    PIROZHOK * (razmer - 0.2 * p),
                    povorot,
                    1.0,
                    ((1.0 - p) * 3.0).min(1.0),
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

/// Какую часть дороги до корзины кот прошёл с пирожком. `d`: доля уборки.
fn nesyot(d: f32) -> f32 {
    plavno((d - DOTYANULSYA) / (OTPUSTIL - DOTYANULSYA))
}

/// Наклон кота в доле уборки `d`: наклонился, взял, выпрямился.
fn naklon_pri_uborke(d: f32) -> f32 {
    plavno(d / DOTYANULSYA) * (1.0 - plavno((d - DOTYANULSYA) / 0.16))
}

/// Пирожок, который убирает кот: лежит на столе, потом едет вместе с лапой.
/// Середина и размер в доле уборки `d`.
fn v_lape(mesto: u8, d: f32) -> (f32, f32, f32) {
    let x = MESTO_X[usize::from(mesto)] as f32;
    let vverh = 1.0 - naklon_pri_uborke(d.max(DOTYANULSYA));
    (
        x + (KORZINA_X - x) * nesyot(d),
        MESTO_Y as f32 + PIROZHOK_NIZHE - (NAKLON + 60.0) * vverh,
        1.0 - 0.35 * plavno((d - DOTYANULSYA) / 0.2),
    )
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
