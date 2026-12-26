//! Меню пробы: плитки аркад и три ступени.

use arcades_view::holst::{Chast, Holst, Kartinka, Kukla};
use arcades_view::obshchee::{self, dyhanie, Geroy};
use arcades_view::resursy::{ARKADY, GEROI};
use arcades_view::{karusel, orehopad, pirozhki, podushki, sad, shar};
use contract::{Shape, Target, TargetId, Trigger};

/// Номера целей: аркады по списку с нуля, ступени с `STUPEN`.
const STUPEN: u32 = 10;

/// Плитки стоят в три столбца. Рамка закрывает края картинки внутри.
const PLITKA_W: i32 = 440;
const PLITKA_H: i32 = 340;
const RAMKA: f32 = 12.0;
const STUPEN_Y: i32 = 925;
const STUPEN_R: i32 = 90;

fn plitka(i: usize) -> (i32, i32) {
    let (stolbets, ryad) = ((i % 3) as i32, (i / 3) as i32);
    (240 + stolbets * (PLITKA_W + 60), 40 + ryad * (PLITKA_H + 44))
}

fn stupen_x(i: u32) -> i32 {
    660 + 300 * i as i32
}

/// Что выбрали в меню.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vybor {
    /// Номер аркады в списке.
    Arkada(usize),
    Stupen(u8),
}

pub fn vybor(id: TargetId) -> Option<Vybor> {
    match id.0 {
        i if (i as usize) < ARKADY.len() => Some(Vybor::Arkada(i as usize)),
        i if (STUPEN..STUPEN + 3).contains(&i) => Some(Vybor::Stupen((i - STUPEN + 1) as u8)),
        _ => None,
    }
}

pub fn tseli() -> Vec<Target> {
    let plitki = (0..ARKADY.len()).map(|i| {
        let (x, y) = plitka(i);
        let shape = Shape::Rect {
            x,
            y,
            w: PLITKA_W,
            h: PLITKA_H,
        };
        (i as u32, shape)
    });
    let stupeni = (0..3).map(|i| {
        let shape = Shape::Circle {
            cx: stupen_x(i),
            cy: STUPEN_Y,
            r: STUPEN_R,
        };
        (STUPEN + i, shape)
    });
    plitki
        .chain(stupeni)
        .map(|(id, shape)| Target {
            id: TargetId(id),
            shape,
            trigger: Trigger::OnTouch,
        })
        .collect()
}

pub fn narisovat(h: &mut dyn Holst, stupen: u8, vremya: f32) {
    h.kartinka(&Kartinka::fon("shar/fon.jpg"));
    for (i, a) in ARKADY.iter().enumerate() {
        let (x, y) = plitka(i);
        let mut chast = Chast {
            h: &mut *h,
            x: (x + PLITKA_W / 2) as f32,
            y: (y + PLITKA_H / 2) as f32,
            k: 1.0,
        };
        // Плитки оживают по-разному, а не хором.
        znachok(&mut chast, i, a.kod, vremya + i as f32 * 0.9);
        chast.kartinka(&Kartinka::nova("obshchee/ramka.png", 0.0, 0.0, PLITKA_W as f32));
    }
    // Ступени: одна, две и три звезды; вокруг выбранной сияет кольцо.
    for i in 0..3u8 {
        let (x, y, r) = (stupen_x(u32::from(i)) as f32, STUPEN_Y as f32, STUPEN_R as f32);
        if i + 1 == stupen {
            let shirina = (r + 14.0 + 6.0 * dyhanie(vremya * 0.6)) * 420.0 / 176.0;
            h.kartinka(&Kartinka::nova("obshchee/koltso.png", x, y, shirina));
        }
        h.kartinka(&Kartinka::nova("obshchee/krug.png", x, y + 4.0, r * 2.0 * 1.09));
        for k in 0..=i {
            let dx = (f32::from(k) - f32::from(i) / 2.0) * 46.0;
            let dy = if i == 2 && k == 1 {
                -24.0
            } else {
                6.0 * f32::from(i)
            };
            h.kartinka(&Kartinka::nova("obshchee/zvezda.png", x + dx, y + dy, 56.0));
        }
    }
}

/// Рисунок аркады на плитке, середина в точке (0, 0): её комната, хозяин и
/// главный предмет.
fn znachok(h: &mut Chast, nomer: usize, kod: &str, vremya: f32) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tseli_menyu_po_pravilu_d2_i_u_kazhdoy_est_smysl() {
        let tseli = tseli();
        assert_eq!(contract::check_targets(&tseli), Ok(()));
        assert_eq!(tseli.len(), ARKADY.len() + 3);
        let vybrano: Vec<Vybor> = tseli.iter().filter_map(|t| vybor(t.id)).collect();
        assert_eq!(vybrano.len(), tseli.len());
        assert_eq!(vybrano[0], Vybor::Arkada(0));
        assert_eq!(vybrano[ARKADY.len()..], [1, 2, 3].map(Vybor::Stupen));
        assert_eq!(vybor(TargetId(9)), None);
    }
}
