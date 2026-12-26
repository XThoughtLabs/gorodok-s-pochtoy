//! Меню пробы: плитки аркад и три ступени.

use arcades_view::holst::{Chast, Holst, Tsvet};
use arcades_view::obshchee::{zvezda, BELYY, TYOMNYY, ZOLOTOY};
use arcades_view::resursy::ARKADY;
use arcades_view::{pirozhki, sad};
use contract::{Shape, Target, TargetId, Trigger};

/// Номера целей: аркады по списку с нуля, ступени с `STUPEN`.
const STUPEN: u32 = 10;

/// Плитки стоят в два столбца.
const PLITKA_W: i32 = 600;
const PLITKA_H: i32 = 340;
const STUPEN_Y: i32 = 930;
const STUPEN_R: i32 = 85;

fn plitka(i: usize) -> (i32, i32) {
    let (stolbets, ryad) = ((i % 2) as i32, (i / 2) as i32);
    (320 + stolbets * (PLITKA_W + 80), 60 + ryad * (PLITKA_H + 50))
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
    h.pryamougolnik(0.0, 0.0, 1920.0, 1080.0, Tsvet::rgb(250, 240, 215));
    for (i, a) in ARKADY.iter().enumerate() {
        let (x, y) = plitka(i);
        let (x, y, w, vys) = (x as f32, y as f32, PLITKA_W as f32, PLITKA_H as f32);
        let fon = match a.kod {
            "shar" => Tsvet::rgb(150, 205, 245),
            "pirozhki" => Tsvet::rgb(196, 146, 98),
            "sad" => Tsvet::rgb(170, 218, 135),
            _ => Tsvet::rgb(244, 222, 184),
        };
        h.pryamougolnik(x, y, w, vys, fon);
        let mut chast = Chast {
            h: &mut *h,
            x: x + w / 2.0,
            y: y + vys / 2.0,
            k: 1.0,
        };
        znachok(&mut chast, a.kod, vremya);
    }
    // Ступени: один, два и три кружка; выбранная обведена.
    for i in 0..3u8 {
        let (x, y, r) = (stupen_x(u32::from(i)) as f32, STUPEN_Y as f32, STUPEN_R as f32);
        if i + 1 == stupen {
            h.krug(x, y, r + 18.0, ZOLOTOY);
        }
        h.krug(x, y, r, BELYY);
        for k in 0..=i {
            let dx = (f32::from(k) - f32::from(i) / 2.0) * 44.0;
            h.krug(x + dx, y, 17.0, TYOMNYY);
        }
    }
}

/// Рисунок аркады на плитке, середина в точке (0, 0).
fn znachok(h: &mut Chast, kod: &str, vremya: f32) {
    let kachaetsya = 12.0 * (vremya * 2.0).sin();
    match kod {
        "orehopad" => {
            // Орех над корзинкой.
            h.oval(0.0, -70.0 + kachaetsya, 48.0, 58.0, Tsvet::rgb(160, 100, 50));
            h.oval(0.0, -108.0 + kachaetsya, 52.0, 27.0, Tsvet::rgb(95, 65, 40));
            h.oval(0.0, 65.0, 130.0, 28.0, Tsvet::rgb(150, 95, 50));
            h.pryamougolnik(-113.0, 65.0, 226.0, 62.0, Tsvet::rgb(150, 95, 50));
            h.oval(0.0, 65.0, 110.0, 18.0, Tsvet::rgb(95, 60, 35));
        }
        "shar" => {
            // Шар и искорка.
            h.pryamougolnik(-60.0, 82.0 + kachaetsya, 60.0, 38.0, Tsvet::rgb(150, 100, 60));
            h.oval(-30.0, -28.0 + kachaetsya, 90.0, 102.0, Tsvet::rgb(235, 90, 80));
            h.oval(-30.0, -28.0 + kachaetsya, 42.0, 102.0, Tsvet::rgb(250, 190, 90));
            zvezda(h, 150.0, -80.0, 48.0, ZOLOTOY);
        }
        "pirozhki" => {
            // Сырой пирожок и румяный.
            for (x, rumyanets, dy) in [(-135.0, 0.0, 0.0), (135.0, 1.0, kachaetsya)] {
                let mut chast = Chast {
                    h: &mut *h,
                    x,
                    y: dy,
                    k: 0.85,
                };
                pirozhki::pirozhok(&mut chast, rumyanets, 1.0);
            }
        }
        "sad" => {
            // Поникший куст и цветущий.
            for (x, vyalost, tsvetenie) in [(-130.0, 1.0, 0.0), (130.0, 0.0, 1.0)] {
                let mut chast = Chast {
                    h: &mut *h,
                    x,
                    y: 0.0,
                    k: 1.0,
                };
                let naklon = if vyalost > 0.0 { 0.0 } else { kachaetsya * 0.5 };
                sad::kust(&mut chast, vyalost, tsvetenie, naklon, sad::TSVETY[0]);
            }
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
