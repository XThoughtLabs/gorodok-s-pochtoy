//! Плитка игры: картинка, по которой её выбирают в домике и в меню пробы.

use crate::holst::{Chast, Holst, Kartinka, Kukla};
use crate::obshchee::{self, Geroy};
use crate::resursy::{plitka_mini, ARKADY, GEROI};
use crate::{karusel, orehopad, pirozhki, podushki, sad, shar};

/// Размер плитки вместе с рамкой. Рамка закрывает края картинки внутри.
pub const PLITKA_W: i32 = 440;
pub const PLITKA_H: i32 = 340;
const RAMKA: f32 = 12.0;

/// Плитка игры с рамкой, середина в точке (0, 0). `kod`: аркада или мини-игра.
pub fn narisovat(h: &mut Chast, kod: &str, vremya: f32) {
    match ARKADY.iter().position(|a| a.kod == kod) {
        Some(nomer) => arkada(h, nomer, vremya),
        // У мини-игры это готовый снимок: на полке их стоит сразу пять.
        None => {
            let snimok = plitka_mini(kod);
            h.kartinka(&Kartinka::nova(&snimok, 0.0, 0.0, PLITKA_W as f32 - 2.0 * RAMKA));
        }
    }
    h.kartinka(&Kartinka::nova("obshchee/ramka.png", 0.0, 0.0, PLITKA_W as f32));
}

/// Деревянная доска под полкой с играми: рамка по краям целая, растянута только середина.
pub fn doska(h: &mut dyn Holst, levo: f32, verh: f32, w: f32, vys: f32, vidimost: f32) {
    const KARTINKA: &str = "veshchi/doska.png";
    const SHIRINA: f32 = 376.0;
    const VYSOTA: f32 = 238.0;
    /// Рамка с углами в точках картинки и во сколько раз она крупнее на экране.
    const KRAY: f32 = 42.0;
    const KRUPNEE: f32 = 1.15;
    // Начало куска и его размер: на картинке долями и на экране точками.
    let kuski = |vsego: f32, nado: f32| {
        let (kray, na_ekrane) = (KRAY / vsego, KRAY * KRUPNEE);
        [
            (0.0, kray, 0.0, na_ekrane),
            (kray, 1.0 - 2.0 * kray, na_ekrane, nado - 2.0 * na_ekrane),
            (1.0 - kray, kray, nado - na_ekrane, na_ekrane),
        ]
    };
    for (v, dv, y, dy) in kuski(VYSOTA, vys) {
        for (u, du, x, dx) in kuski(SHIRINA, w) {
            h.kartinka(
                &Kartinka::nova(KARTINKA, levo + x, verh + y, SHIRINA)
                    .opora(0.0, 0.0)
                    .kusok([u, v, du, dv])
                    .k(dx / (SHIRINA * du), dy / (VYSOTA * dv))
                    .vidimost(vidimost),
            );
        }
    }
}

/// Комната аркады, хозяин и главный предмет.
fn arkada(h: &mut Chast, nomer: usize, vremya: f32) {
    let kod = ARKADY[nomer].kod;
    let kachaetsya = 10.0 * (vremya * 2.0).sin();
    // Какая часть фона видна: по высоте весь, по ширине от `levo`.
    let levo = match kod {
        "podushki" => 0.26,
        "pirozhki" => 0.2,
        _ => 0.13,
    };
    let (w, vys) = (PLITKA_W as f32 - 2.0 * RAMKA, PLITKA_H as f32 - 2.0 * RAMKA);
    let shirina = vys * 16.0 / 9.0;
    let fon = format!("{kod}/fon.jpg");
    h.kartinka(&Kartinka::nova(&fon, 0.0, 0.0, shirina).kusok([levo, 0.0, w / shirina, 1.0]));
    let geroy = |h: &mut Chast, x: f32, y: f32, k: f32| {
        obshchee::ten(h, x, y, 300.0 * k, 0.9);
        h.kukla(&Kukla {
            geroy: GEROI[nomer],
            dvizhenie: Geroy::STOIT,
            vremya,
            x,
            y,
            k,
            zerkalno: false,
            vidimost: 1.0,
        });
    };
    match kod {
        "orehopad" => {
            geroy(h, -85.0, 148.0, 0.56);
            h.kartinka(&Kartinka::nova(orehopad::KORZINKA, 95.0, 70.0, 165.0));
            h.kartinka(
                &Kartinka::nova(orehopad::OREHI[0], 95.0, -85.0 + kachaetsya, 84.0)
                    .ugol(0.3 * (vremya * 1.6).sin()),
            );
        }
        "shar" => {
            let mut chast = Chast {
                x: h.x + -40.0 * h.k,
                y: h.y + 62.0 * h.k,
                k: h.k * 0.43,
                h: h.h,
            };
            shar::shar_s_drakonchikom(
                &mut chast,
                0.0,
                kachaetsya,
                &Geroy::novyy("drakonchik").v_dvizhenii(shar::DERZHITSYA, vremya),
            );
            h.kartinka(&Kartinka::nova("obshchee/svet.png", 120.0, -60.0, 190.0));
            h.kartinka(&Kartinka::nova("shar/iskra.png", 120.0, -60.0, 100.0).k((vremya * 1.5).cos(), 1.0));
        }
        "pirozhki" => {
            geroy(h, -80.0, 150.0, 0.56);
            h.kartinka(&Kartinka::nova("pirozhki/doska.png", 92.0, 112.0, 190.0));
            pirozhki::pirozhok(h, 92.0, 82.0, 150.0, vremya * 0.25, 1.0, 1.0);
        }
        "sad" => {
            let mut chast = Chast {
                x: h.x + 95.0 * h.k,
                y: h.y + 144.0 * h.k,
                k: h.k * 0.72,
                h: h.h,
            };
            sad::kust(&mut chast, 0.0, 0.0, 0.0, 1.0, kachaetsya * 0.5, 0);
            geroy(h, -95.0, 150.0, 0.54);
        }
        "karusel" => {
            let mut chast = Chast {
                x: h.x + 40.0 * h.k,
                y: h.y - 150.0 * h.k,
                k: h.k * 0.345,
                h: h.h,
            };
            karusel::karusel(&mut chast, 0.0, 0.0, vremya * 0.09, 0.8);
            geroy(h, -130.0, 152.0, 0.42);
        }
        "podushki" => {
            for (x, kod) in [(30.0, podushki::PRODAVLENA), (150.0, podushki::PODUSHKA_KOD)] {
                h.kartinka(&Kartinka::nova(kod, x - 40.0, 104.0, 118.0).k(1.0, 0.7));
            }
            geroy(h, -105.0, 150.0, 0.54);
        }
        _ => {}
    }
}
