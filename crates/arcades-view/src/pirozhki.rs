//! Сцена «Пирожки готовы» простыми фигурами.

use crate::holst::{Chast, Holst, Tsvet};
use crate::obshchee::{plavno, BELYY, TYOMNYY, ZOLOTOY};
use arcades::pirozhki::{Faza, Vid, KACHANIE, MEST, MESTO_X, MESTO_Y};

const STENA: Tsvet = Tsvet::rgb(248, 226, 196);
const PLITKA: Tsvet = Tsvet::rgb(236, 205, 168);
const STOL: Tsvet = Tsvet::rgb(196, 146, 98);
const STOL_KRAY: Tsvet = Tsvet::rgb(160, 112, 72);
const DOSKA: Tsvet = Tsvet::rgb(168, 118, 76);
const TARELKA: Tsvet = Tsvet::rgb(250, 250, 252);
const TARELKA_KRAY: Tsvet = Tsvet::rgb(120, 165, 205);
const PECH: Tsvet = Tsvet::rgb(150, 90, 75);
const OGON: Tsvet = Tsvet::rgb(255, 165, 70);
const KOT: Tsvet = Tsvet::rgb(235, 160, 90);
const KOT_POLOSA: Tsvet = Tsvet::rgb(200, 120, 60);
const KORZINA: Tsvet = Tsvet::rgb(140, 95, 60);
/// Сырое тесто и румяная корочка.
pub const SYROE: Tsvet = Tsvet::rgb(250, 238, 208);
pub const RUMYANOE: Tsvet = Tsvet::rgb(214, 132, 48);

/// Где начинается стол и где стоит тарелка.
const STOL_Y: f32 = 430.0;
const TARELKA_Y: f32 = 945.0;
/// Во сколько раз пирожок на тарелке меньше, чем на столе.
const NA_TARELKE: f32 = 0.55;
/// Корзина кота: туда он убирает пирожок, который долго ждал.
pub const KORZINA_X: f32 = 1200.0;
pub const KORZINA_Y: f32 = 398.0;
/// За сколько шагов до готовности пирожок начинает румяниться. Дольше нельзя:
/// ребёнок уже видит румяный пирожок, а по правилам он ещё сырой.
const RUMYANETS: f32 = 18.0;

/// Место пирожка номер `i` на тарелке, где их всего `vsego`.
pub fn mesto_na_tarelke(i: u32, vsego: u32) -> (f32, f32) {
    let shag = (820.0 / vsego.max(1) as f32).min(165.0);
    let nachalo = 960.0 - shag * vsego.saturating_sub(1) as f32 / 2.0;
    (nachalo + shag * i as f32, TARELKA_Y - 22.0)
}

pub fn narisovat(h: &mut dyn Holst, v: &Vid, vremya: f32) {
    // Пекарня: стена, печь, стол.
    h.pryamougolnik(0.0, 0.0, 1920.0, 1080.0, STENA);
    for i in 0..8 {
        h.pryamougolnik(240.0 * i as f32 - 4.0, 0.0, 8.0, STOL_Y, PLITKA);
    }
    h.pryamougolnik(0.0, 210.0, 1920.0, 8.0, PLITKA);
    pech(h, 720.0, 300.0, vremya);

    let proshlo = |ostalos: u32| v.faza_vsego.saturating_sub(ostalos) as f32;
    let dolya = |ostalos: u32| proshlo(ostalos) / v.faza_vsego.max(1) as f32;

    // Кот смотрит на румяный пирожок и качает головой, если нажали на сырой.
    let kuda = match v.faza {
        Faza::Gotov { mesto, .. } => Some(MESTO_X[usize::from(mesto)] as f32),
        _ => None,
    };
    let kachka = v.kachaetsya.iter().copied().max().unwrap_or(0) as f32;
    kot(
        h,
        KORZINA_X,
        290.0,
        kuda,
        10.0 * (kachka * 0.6).sin() * kachka / KACHANIE as f32,
    );
    // Стол закрывает кота по пояс, корзина стоит на краю стола.
    h.pryamougolnik(0.0, STOL_Y, 1920.0, 1080.0 - STOL_Y, STOL);
    h.pryamougolnik(0.0, STOL_Y, 1920.0, 14.0, STOL_KRAY);
    korzina(h, KORZINA_X, KORZINA_Y);

    tarelka(h, v.tsel);
    for i in 0..v.sobrano {
        let (x, y) = mesto_na_tarelke(i, v.tsel);
        pirozhok(
            &mut Chast {
                h,
                x,
                y,
                k: NA_TARELKE,
            },
            1.0,
            1.0,
        );
    }

    // Пирожки на столе.
    for m in 0..MEST {
        let (x, y) = (MESTO_X[usize::from(m)] as f32, MESTO_Y as f32);
        h.oval(x, y + 62.0, 165.0, 62.0, STOL_KRAY.s_prozrachnostyu(0.55));
        h.oval(x, y + 50.0, 165.0, 62.0, DOSKA);
        if !v.na_stole(m) {
            continue;
        }
        let mut rumyanets = 0.0;
        let mut razmer = 1.0;
        match v.faza {
            Faza::Pechyotsya { mesto, ostalos } => {
                if mesto == m {
                    // Румянец начинается чуть раньше готовности, чтобы цвет не прыгал.
                    rumyanets = 0.4 * (1.0 - ostalos as f32 / RUMYANETS).max(0.0);
                }
                if v.posledniy.is_some_and(|i| i.mesto == m) {
                    // Новый пирожок ложится на пустое место.
                    razmer = plavno(proshlo(ostalos) / 18.0);
                }
            }
            Faza::Gotov { mesto, ostalos, sam } if mesto == m => {
                let d = plavno(proshlo(ostalos) / 14.0);
                rumyanets = 0.4 + 0.6 * d;
                siyanie(h, x, y, d, vremya, sam);
            }
            _ => {}
        }
        let k = v.kachaetsya[usize::from(m)] as f32;
        let sdvig = 22.0 * (k * 0.7).sin() * k / KACHANIE as f32;
        let gotov = rumyanets > 0.5;
        let prygaet = if gotov {
            10.0 * (vremya * 4.0).sin().abs()
        } else {
            0.0
        };
        pirozhok(
            &mut Chast {
                h,
                x: x + sdvig,
                y: y - prygaet,
                k: razmer,
            },
            rumyanets,
            1.0,
        );
        if gotov {
            par(h, x, y - 105.0, vremya);
        }
    }

    // Пирожок в пути, поверх всего.
    match v.faza {
        Faza::NaTarelku { mesto, ostalos } => {
            let d = plavno(dolya(ostalos));
            let (kx, ky) = mesto_na_tarelke(v.sobrano, v.tsel);
            let (x, y) = duga(mesto, kx, ky, d, 150.0);
            let k = 1.0 + (NA_TARELKE - 1.0) * d;
            pirozhok(&mut Chast { h, x, y, k }, 1.0, 1.0);
        }
        Faza::Ubiraet { mesto, ostalos } => {
            let d = plavno(dolya(ostalos));
            let (x, y) = duga(mesto, KORZINA_X, KORZINA_Y - 20.0, d, 90.0);
            // У самой корзины пирожок скрывается в ней.
            let vidimost = ((1.0 - d) * 5.0).min(1.0);
            pirozhok(
                &mut Chast {
                    h,
                    x,
                    y,
                    k: 1.0 - 0.6 * d,
                },
                1.0,
                vidimost,
            );
        }
        _ => {}
    }
}

/// Путь от места на столе к точке (`kx`, `ky`) с подъёмом посередине.
fn duga(mesto: u8, kx: f32, ky: f32, d: f32, podyom: f32) -> (f32, f32) {
    let (x0, y0) = (MESTO_X[usize::from(mesto)] as f32, MESTO_Y as f32);
    (
        x0 + (kx - x0) * d,
        y0 + (ky - y0) * d - podyom * 4.0 * d * (1.0 - d),
    )
}

/// Пирожок серединой в точке (0, 0). `rumyanets`: 0 сырой, 1 румяный.
pub fn pirozhok(h: &mut dyn Holst, rumyanets: f32, vidimost: f32) {
    let testo = SYROE.smes(RUMYANOE, rumyanets);
    let ten = testo.smes(TYOMNYY, 0.22);
    let svet = testo.smes(BELYY, 0.35);
    h.oval(0.0, 12.0, 138.0, 86.0, ten.s_prozrachnostyu(vidimost));
    h.oval(0.0, 0.0, 134.0, 82.0, testo.s_prozrachnostyu(vidimost));
    h.oval(-34.0, -30.0, 62.0, 24.0, svet.s_prozrachnostyu(0.7 * vidimost));
    // Защипы по шву.
    for i in 0..5 {
        let x = -80.0 + 40.0 * i as f32;
        let y = -4.0 - 10.0 * (1.0 - (x / 80.0).powi(2));
        h.liniya(
            x - 9.0,
            y - 16.0,
            x + 9.0,
            y + 16.0,
            7.0,
            ten.s_prozrachnostyu(vidimost),
        );
    }
}

/// Тёплый свет вокруг румяного пирожка: дышит медленно, не мигает.
fn siyanie(h: &mut dyn Holst, x: f32, y: f32, d: f32, vremya: f32, sam: bool) {
    let puls = 0.5 + 0.5 * (vremya * 2.5).sin();
    let sila = if sam { 0.55 } else { 0.38 };
    h.krug(x, y, 165.0 + 12.0 * puls, ZOLOTOY.s_prozrachnostyu(sila * d));
    h.krug(x, y, 140.0, BELYY.s_prozrachnostyu(0.35 * d));
}

/// Три струйки пара поднимаются и тают.
fn par(h: &mut dyn Holst, x: f32, y: f32, vremya: f32) {
    for i in 0..6 {
        let t = (vremya * 0.7 + i as f32 / 6.0).fract();
        let dx = -44.0 + 44.0 * (i % 3) as f32 + 12.0 * (t * 6.0 + i as f32).sin();
        let vidno = 0.75 * (1.0 - t) * (t * 6.0).min(1.0);
        h.krug(
            x + dx,
            y - 85.0 * t,
            12.0 + 12.0 * t,
            BELYY.s_prozrachnostyu(vidno),
        );
    }
}

fn tarelka(h: &mut dyn Holst, vsego: u32) {
    h.oval(
        960.0,
        TARELKA_Y + 14.0,
        500.0,
        92.0,
        STOL_KRAY.s_prozrachnostyu(0.55),
    );
    h.oval(960.0, TARELKA_Y, 500.0, 92.0, TARELKA_KRAY);
    h.oval(960.0, TARELKA_Y - 3.0, 484.0, 82.0, TARELKA);
    // Пустые места: видно, сколько пирожков ещё нужно.
    for i in 0..vsego {
        let (x, y) = mesto_na_tarelke(i, vsego);
        h.oval(x, y + 4.0, 68.0, 40.0, TARELKA_KRAY.s_prozrachnostyu(0.3));
    }
}

fn pech(h: &mut dyn Holst, x: f32, y: f32, vremya: f32) {
    h.pryamougolnik(x - 130.0, y - 110.0, 260.0, 250.0, PECH);
    h.oval(x, y - 110.0, 130.0, 50.0, PECH);
    let zhar = 0.75 + 0.15 * (vremya * 1.7).sin();
    h.pryamougolnik(x - 88.0, y - 60.0, 176.0, 110.0, TYOMNYY);
    h.pryamougolnik(x - 78.0, y - 50.0, 156.0, 90.0, OGON.s_prozrachnostyu(zhar));
    h.pryamougolnik(x - 88.0, y + 66.0, 176.0, 14.0, TYOMNYY);
}

fn korzina(h: &mut dyn Holst, x: f32, y: f32) {
    h.oval(x, y, 96.0, 26.0, KORZINA);
    h.pryamougolnik(x - 88.0, y, 176.0, 46.0, KORZINA);
    h.oval(x, y - 2.0, 80.0, 17.0, KORZINA.smes(TYOMNYY, 0.6));
}

/// Кот-пекарь за столом. `kuda`: на что он смотрит; `povorot`: сдвиг головы.
fn kot(h: &mut dyn Holst, x: f32, y: f32, kuda: Option<f32>, povorot: f32) {
    h.oval(x, y + 120.0, 92.0, 80.0, KOT);
    let gx = x + povorot;
    for storona in [-1.0f32, 1.0] {
        h.treugolnik(
            (gx + storona * 72.0, y - 95.0),
            (gx + storona * 70.0, y - 20.0),
            (gx + storona * 20.0, y - 58.0),
            KOT,
        );
    }
    h.oval(gx, y, 82.0, 70.0, KOT);
    for dx in [-22.0f32, 0.0, 22.0] {
        h.liniya(gx + dx, y - 62.0, gx + dx * 0.8, y - 36.0, 8.0, KOT_POLOSA);
    }
    // Глаза: зрачки косят на румяный пирожок.
    let vzglyad = kuda.map_or(0.0, |k| ((k - x) / 60.0).clamp(-8.0, 8.0));
    let vniz = if kuda.is_some() { 6.0 } else { 0.0 };
    for storona in [-1.0f32, 1.0] {
        h.oval(gx + storona * 30.0, y - 6.0, 17.0, 20.0, BELYY);
        h.krug(gx + storona * 30.0 + vzglyad, y - 6.0 + vniz, 10.0, TYOMNYY);
        for dy in [16.0f32, 28.0] {
            h.liniya(
                gx + storona * 34.0,
                y + 22.0,
                gx + storona * 96.0,
                y + dy,
                3.0,
                TYOMNYY.s_prozrachnostyu(0.6),
            );
        }
    }
    h.treugolnik(
        (gx - 10.0, y + 14.0),
        (gx + 10.0, y + 14.0),
        (gx, y + 26.0),
        Tsvet::rgb(225, 110, 110),
    );
}
