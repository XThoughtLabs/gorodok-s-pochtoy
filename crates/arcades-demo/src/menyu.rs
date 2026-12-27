//! Меню пробы: плитки аркад и три ступени.

use arcades_view::holst::{Chast, Holst, Kartinka};
use arcades_view::obshchee::dyhanie;
use arcades_view::plitka::{self, PLITKA_H, PLITKA_W};
use arcades_view::resursy::ARKADY;
use contract::{Shape, Target, TargetId, Trigger};

/// Номера целей: аркады по списку с нуля, ступени с `STUPEN`.
const STUPEN: u32 = 10;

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
    for (i, arkada) in ARKADY.iter().enumerate() {
        // Плитки стоят в три столбца.
        let (x, y) = plitka(i);
        let mut chast = Chast {
            h: &mut *h,
            x: (x + PLITKA_W / 2) as f32,
            y: (y + PLITKA_H / 2) as f32,
            k: 1.0,
        };
        // Плитки оживают по-разному, а не хором.
        plitka::narisovat(&mut chast, arkada.kod, vremya + i as f32 * 0.9);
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
