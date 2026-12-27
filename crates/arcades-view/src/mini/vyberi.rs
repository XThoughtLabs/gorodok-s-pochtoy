//! «Найди»: наверху образец или его тень, внизу карточки.

use super::{net, svet, veshch, Kadr};
use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, plavno, vyskok};
use arcades::mini::vyberi::{Vyberi, KACHAETSYA, KARTOCHKA};

const ZVERI: &[&str] = &[
    "veshchi/babochka-1.png",
    "veshchi/ptitsa.png",
    "veshchi/lyagushka.png",
    "veshchi/pchela.png",
    "veshchi/gusenitsa.png",
    "veshchi/korovka.png",
];
const NAHODKI: &[&str] = &[
    "orehopad/oreh-4.png",
    "orehopad/oreh-3.png",
    "orehopad/oreh-1.png",
    "orehopad/oreh-2.png",
    "veshchi/grib.png",
    "veshchi/list-1.png",
    "veshchi/yagoda-krasnaya.png",
];
const LETAYUT: &[&str] = &[
    "veshchi/samolyot.png",
    "shar/shar.png",
    "veshchi/raketa.png",
    "veshchi/sova.png",
    "veshchi/zmey.png",
];

fn vidy(kod: &str) -> &'static [&'static str] {
    match kod {
        "enot-teni" => ZVERI,
        "belka-shishka" => NAHODKI,
        _ => LETAYUT,
    }
}

/// Где висит образец и какой он величины.
const OBRAZETS: (f32, f32) = (815.0, 420.0);
const RAMKA: f32 = 470.0;
const TEN: Tsvet = Tsvet::rgb(34, 36, 58);

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Vyberi) {
    let vse = vidy(k.kod);
    let kartinka = |vid: u8| vse[usize::from(vid) % vse.len()];
    let v_teni = k.kod != "belka-shishka";
    let (x, y) = OBRAZETS;
    // Угадали: тень становится цветной и подпрыгивает.
    let ugadano = p.ugadano.map(|(_, n)| n as f32 / 60.0);
    let otkryto = ugadano.map_or(0.0, |t| plavno(t * 3.0));
    svet(h, x, y, 860.0, BELYY.s_prozrachnostyu(0.55));
    h.kartinka(&Kartinka::nova("veshchi/ramka.png", x, y, RAMKA));
    let r = k.poyavlenie(0);
    let pryzhok = ugadano.map_or(0.0, |t| 22.0 * (t * 9.0).sin().abs() * (1.0 - t / 2.0).max(0.0));
    let obrazets = veshch(kartinka(p.obrazets), x, y - pryzhok, 262.0).k(r, r);
    if v_teni && otkryto < 1.0 {
        h.kartinka(&obrazets.tsvet(TEN));
    }
    if !v_teni || otkryto > 0.0 {
        h.kartinka(&obrazets.vidimost(if v_teni { otkryto } else { 1.0 }));
    }
    let n = p.kartochki.len();
    for (i, karta) in p.kartochki.iter().enumerate() {
        let (cx, cy) = super::v_tochkah(Vyberi::mesto(i, n));
        let eta = p.ugadano.filter(|u| u.0 == i).map(|u| u.1 as f32 / 60.0);
        let podnyata = eta.map_or(0.0, |t| plavno(t * 4.0));
        // Лишние карточки уходят, когда ответ найден.
        let vidno = match (eta, ugadano) {
            (None, Some(t)) => 1.0 - 0.75 * plavno(t * 3.0),
            _ if karta.pogasla => 0.55,
            _ => 1.0,
        };
        let r = k.poyavlenie(i + 1) * (1.0 + 0.08 * podnyata);
        let ugol = net(karta.kachaetsya, KACHAETSYA);
        let y = cy - 14.0 * podnyata;
        if let Some(t) = eta {
            svet(
                h,
                cx,
                y,
                560.0,
                Tsvet::rgb(255, 240, 160).s_prozrachnostyu(podnyata),
            );
            obshchee::bryzgi(h, cx, y, 230.0, t / 0.8);
        }
        obshchee::ten(h, cx, cy + 128.0, 270.0 * vyskok(r.min(1.0)), 0.7 * vidno);
        let seraya = if karta.pogasla {
            Tsvet::rgb(205, 205, 205)
        } else {
            BELYY
        };
        let storona = KARTOCHKA as f32;
        h.kartinka(
            &kvadratnaya(cx, y, storona)
                .k(r, r * KVADRAT)
                .ugol(ugol)
                .tsvet(seraya.s_prozrachnostyu(vidno)),
        );
        h.kartinka(
            &veshch(kartinka(karta.vid), cx, y, 172.0)
                .k(r, r)
                .ugol(ugol)
                .tsvet(seraya.s_prozrachnostyu(vidno)),
        );
    }
}

/// Карточка нарисована высокой, здесь она квадратная: сжата по высоте.
const KVADRAT: f32 = 262.0 / 329.0;

fn kvadratnaya(x: f32, y: f32, storona: f32) -> Kartinka<'static> {
    Kartinka::nova("veshchi/kartochka.png", x, y, storona)
}
