//! Меню пробы: сначала жители и три ступени, потом шесть игр одного жителя.

use arcades_view::holst::{Chast, Holst, Kartinka};
use arcades_view::obshchee::{self, dyhanie};
use arcades_view::plitka::{self, PLITKA_H, PLITKA_W};
use contract::{Shape, Target, TargetId, Trigger};
use gorodok_core::arcade::Play;
use gorodok_core::circles::GAMES;
use gorodok_core::content::Resident;

/// Номера целей: плитки с нуля, ступени со `STUPEN`.
const STUPEN: u32 = 10;
const NAZAD: u32 = 20;

const STUPEN_Y: i32 = 925;
const STUPEN_R: i32 = 90;
/// Кнопка «назад» стоит в нижнем ряду: наверху плитки.
const NAZAD_X: i32 = 340;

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
    Zhitel(Resident),
    Igra(Play),
    Stupen(u8),
    Nazad,
}

/// Игра на плитке. Пока жителя не выбрали, на плитках первые игры всех шести.
fn igra(dom: Option<Resident>, i: usize) -> Option<Play> {
    match dom {
        Some(r) => (i < GAMES as usize).then(|| Play::new(r, i as u8 + 1)),
        None => Resident::ALL.get(i).map(|r| Play::first(*r)),
    }
}

pub fn vybor(dom: Option<Resident>, id: TargetId) -> Option<Vybor> {
    match id.0 {
        i if (STUPEN..STUPEN + 3).contains(&i) => Some(Vybor::Stupen((i - STUPEN + 1) as u8)),
        NAZAD => Some(Vybor::Nazad),
        i => igra(dom, i as usize).map(|p| match dom {
            Some(_) => Vybor::Igra(p),
            None => Vybor::Zhitel(p.who),
        }),
    }
}

pub fn tseli(dom: Option<Resident>) -> Vec<Target> {
    let krug = |cx, r| Shape::Circle { cx, cy: STUPEN_Y, r };
    let mut tseli: Vec<(u32, Shape)> = (0..6)
        .map(|i| {
            let (x, y) = plitka(i);
            let (w, h) = (PLITKA_W, PLITKA_H);
            (i as u32, Shape::Rect { x, y, w, h })
        })
        .collect();
    tseli.extend((0..3).map(|i| (STUPEN + i, krug(stupen_x(i), STUPEN_R))));
    if dom.is_some() {
        tseli.push((NAZAD, krug(NAZAD_X, obshchee::NAZAD_R as i32)));
    }
    let tsel = |(id, shape)| Target {
        id: TargetId(id),
        shape,
        trigger: Trigger::OnTouch,
    };
    tseli.into_iter().map(tsel).collect()
}

pub fn narisovat(h: &mut dyn Holst, dom: Option<Resident>, stupen: u8, vremya: f32) {
    h.kartinka(&Kartinka::fon("shar/fon.jpg"));
    for i in 0..6 {
        let Some(p) = igra(dom, i) else { continue };
        // Плитки стоят в три столбца.
        let (x, y) = plitka(i);
        let mut chast = Chast {
            h: &mut *h,
            x: (x + PLITKA_W / 2) as f32,
            y: (y + PLITKA_H / 2) as f32,
            k: 1.0,
        };
        // Плитки оживают по-разному, а не хором.
        plitka::narisovat(&mut chast, p.folder(), vremya + i as f32 * 0.9);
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
    if dom.is_some() {
        obshchee::knopka_nazad(&mut Chast {
            h,
            x: NAZAD_X as f32 - obshchee::NAZAD_X,
            y: STUPEN_Y as f32 - obshchee::NAZAD_Y,
            k: 1.0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tseli_menyu_po_pravilu_d2_i_u_kazhdoy_est_smysl() {
        for dom in [None, Some(Resident::Kot)] {
            let tseli = tseli(dom);
            assert_eq!(contract::check_targets(&tseli), Ok(()));
            let vybrano: Vec<Vybor> = tseli.iter().filter_map(|t| vybor(dom, t.id)).collect();
            assert_eq!(vybrano.len(), tseli.len());
            assert_eq!(vybrano[6..9], [1, 2, 3].map(Vybor::Stupen));
            assert_eq!(vybor(dom, TargetId(9)), None);
        }
        let v_dome = Some(Resident::Kot);
        assert_eq!(vybor(None, TargetId(3)), Some(Vybor::Zhitel(Resident::Kot)));
        let shestaya = Vybor::Igra(Play::new(Resident::Kot, 6));
        assert_eq!(vybor(v_dome, TargetId(5)), Some(shestaya));
        assert_eq!(vybor(v_dome, TargetId(NAZAD)), Some(Vybor::Nazad));
    }
}
