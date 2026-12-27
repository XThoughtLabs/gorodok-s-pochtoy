//! «Сколько на картинке»: урожай в корзину, ягоды на торт, зажжённые фонарики.

use super::{liniya, poletom, polka, svet, veshch, Kadr};
use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, dyhanie, plavno};
use arcades::mini::schet::{Schet, GOTOVO_R, KUDA, PREDMETOV};

/// Шагов, за которые предмет долетает до корзины или торта.
const LETIT: f32 = 22.0;
/// Столько шагов образец качается, если нажали «готово» рано или поздно.
const NE_STOLKO: u32 = 40;

const UROZHAY: [&str; 4] = [
    "veshchi/pomidor.png",
    "veshchi/morkov.png",
    "veshchi/ogurets.png",
    "veshchi/yabloko.png",
];

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Schet) {
    let predmet = match k.kod {
        "enot-urozhay" => UROZHAY[k.kon().min(3)],
        "kot-tort" => "veshchi/klubnika.png",
        _ => "veshchi/fonar-gorit.png",
    };
    if p.na_meste {
        fonariki(h, k, p);
    } else {
        v_korzinu(h, k, p, predmet);
    }
    obrazets(h, k, p, predmet);
    galochka(h, k, p);
}

/// Куда ложатся предметы: сдвиг от середины корзины или торта и поворот.
const V_KORZINE: [(f32, f32, f32); PREDMETOV] = [
    (-88.0, -30.0, -0.3),
    (84.0, -28.0, 0.35),
    (0.0, -38.0, 0.05),
    (-46.0, -88.0, -0.15),
    (48.0, -88.0, 0.2),
];
const NA_TORTE: [(f32, f32, f32); PREDMETOV] = [
    (-92.0, -150.0, -0.1),
    (92.0, -150.0, 0.1),
    (0.0, -128.0, 0.0),
    (-46.0, -186.0, -0.06),
    (46.0, -186.0, 0.06),
];

fn v_korzinu(h: &mut dyn Holst, k: &Kadr, p: &Schet, predmet: &str) {
    let tort = k.kod == "kot-tort";
    let (x, y) = super::v_tochkah(KUDA);
    let mesta = if tort { &NA_TORTE } else { &V_KORZINE };
    let rad = k
        .radost()
        .map_or(0.0, |t| 16.0 * (t * 8.0).sin().abs() * (1.0 - t / 2.0).max(0.0));
    let y = y - rad;
    let r = k.poyavlenie(0);
    obshchee::ten(h, x, y + 206.0 + rad, 470.0, 1.0);
    if tort {
        h.kartinka(&veshch("veshchi/tort.png", x, y + 10.0, 480.0).k(r, r));
        // Ягоды ждут на доске.
        let (levo, pravo) = (p.mesto(0), p.mesto(PREDMETOV - 1));
        polka(
            h,
            levo.0 as f32 - 120.0,
            pravo.0 as f32 + 120.0,
            levo.1 as f32 + 92.0,
        );
    } else {
        h.kartinka(&veshch("veshchi/korzina.png", x, y, 400.0).k(r * 1.08, r));
    }
    let storona = if tort { 104.0 } else { 150.0 };
    // Лежащее дальше рисуется раньше.
    let mut poryadok: Vec<usize> = (0..p.polozheny.len()).collect();
    poryadok.sort_by(|&a, &b| mesta[a % PREDMETOV].1.total_cmp(&mesta[b % PREDMETOV].1));
    let mut letit = None;
    for i in poryadok {
        let (dx, dy, ugol) = mesta[i % PREDMETOV];
        let mesto = (x + dx, y + dy);
        let posledniy = i + 1 == p.polozheny.len();
        if posledniy && (p.proshlo as f32) < LETIT {
            letit = Some((
                super::v_tochkah(p.mesto(usize::from(p.polozheny[i]))),
                mesto,
                ugol,
            ));
            continue;
        }
        h.kartinka(&veshch(predmet, mesto.0, mesto.1, storona).ugol(ugol));
    }
    if !tort {
        h.kartinka(&veshch("veshchi/korzina-pered.png", x, y, 400.0).k(r * 1.08, r));
    }
    for i in 0..PREDMETOV {
        if p.polozheny.contains(&(i as u8)) {
            continue;
        }
        let (px, py) = super::v_tochkah(p.mesto(i));
        let r = k.poyavlenie(i + 1);
        obshchee::ten(h, px, py + 80.0, 150.0 * r.min(1.0), 0.8);
        let kachaet = 0.04 * (k.vremya * 1.8 + i as f32).sin();
        h.kartinka(&veshch(predmet, px, py, 158.0).k(r, r).ugol(kachaet));
    }
    if let Some((ottuda, tuda, ugol)) = letit {
        let d = p.proshlo as f32 / LETIT;
        let (px, py) = poletom(ottuda, tuda, d, 130.0);
        let razmer = 158.0 + (storona - 158.0) * plavno(d);
        h.kartinka(&veshch(predmet, px, py, razmer).ugol(ugol * d));
    }
}

/// Пять фонарей на верёвке: зажигаются там, где висят.
fn fonariki(h: &mut dyn Holst, k: &Kadr, p: &Schet) {
    let mesto = |i: usize| super::v_tochkah(p.mesto(i));
    let verevka = Tsvet::rgb(214, 178, 120);
    let y = mesto(0).1 - 142.0;
    let (levo, pravo) = (mesto(0).0 - 150.0, mesto(PREDMETOV - 1).0 + 150.0);
    let mut proshlaya = (levo, y - 34.0);
    for i in 1..=24 {
        let d = i as f32 / 24.0;
        let t = (levo + (pravo - levo) * d, y - 34.0 * (2.0 * d - 1.0).powi(2));
        liniya(h, proshlaya, t, 9.0, verevka);
        proshlaya = t;
    }
    for i in 0..PREDMETOV {
        let (x, cy) = mesto(i);
        let r = k.poyavlenie(i);
        let gorit = p.polozheny.contains(&(i as u8));
        let nov = gorit && p.polozheny.last() == Some(&(i as u8));
        let zazhigaetsya = if nov { plavno(p.proshlo as f32 / 14.0) } else { 1.0 };
        let ugol = 0.035 * (k.vremya * 1.5 + i as f32 * 0.9).sin();
        let fonar = |kod: &'static str| {
            veshch(kod, x, cy - 142.0, 268.0)
                .opora(0.5, 0.02)
                .k(r, r)
                .ugol(ugol)
        };
        if gorit {
            let mercaet = 0.85 + 0.15 * (k.vremya * 5.0 + i as f32 * 2.0).sin();
            svet(
                h,
                x,
                cy + 6.0,
                420.0,
                Tsvet::rgb(255, 214, 120).s_prozrachnostyu(0.75 * zazhigaetsya * mercaet),
            );
        }
        h.kartinka(&fonar("veshchi/fonar.png"));
        if gorit {
            h.kartinka(&fonar("veshchi/fonar-gorit.png").vidimost(zazhigaetsya));
        }
    }
}

/// Места предметов на карточке, как точки на игральной кости: доли её ширины и высоты.
fn tochki(skolko: u8) -> &'static [(f32, f32)] {
    match skolko {
        0 | 1 => &[(0.0, 0.0)],
        2 => &[(-0.2, -0.16), (0.2, 0.16)],
        3 => &[(0.0, -0.22), (-0.22, 0.14), (0.22, 0.14)],
        4 => &[(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)],
        _ => &[
            (-0.24, -0.25),
            (0.24, -0.25),
            (0.0, 0.0),
            (-0.24, 0.25),
            (0.24, 0.25),
        ],
    }
}

fn obrazets(h: &mut dyn Holst, k: &Kadr, p: &Schet, predmet: &str) {
    let (x, y) = super::v_tochkah(p.obrazets());
    let (w, vys): (f32, f32) = if p.na_meste {
        (330.0, 230.0)
    } else {
        (270.0, 340.0)
    };
    let r = k.poyavlenie(1);
    let ugol = super::net(
        NE_STOLKO.saturating_sub(p.ne_stolko.unwrap_or(NE_STOLKO)),
        NE_STOLKO,
    );
    svet(h, x, y, w.max(vys) * 1.8, BELYY.s_prozrachnostyu(0.6));
    // Карточка нарисована высокой; у фонариков она лежит на боку.
    let (kw, kh) = super::razmer("veshchi/kartochka.png");
    let karta = Kartinka::nova("veshchi/kartochka.png", x, y, w);
    h.kartinka(&karta.k(r, r * vys / (w * kh / kw)).ugol(ugol));
    let storona = if p.na_meste { 92.0 } else { 98.0 };
    let est = p.polozheny.len();
    for (i, (u, v)) in tochki(p.nado).iter().enumerate() {
        let (dx, dy) = (u * w * r, v * vys * r);
        let (s, c) = ugol.sin_cos();
        let (px, py) = (x + dx * c - dy * s, y + dx * s + dy * c);
        // Помощь: ещё не положенные на картинке подпрыгивают по одному.
        let zhdyot = k.m.hod.pomoshch() && i >= est;
        let pryg = if zhdyot {
            0.16 * dyhanie(k.vremya - 0.2 * i as f32)
        } else {
            0.0
        };
        h.kartinka(&veshch(predmet, px, py, storona).k(r + pryg, r + pryg).ugol(ugol));
    }
}

/// Зелёная кнопка «готово»: оживает, когда что-то положено.
fn galochka(h: &mut dyn Holst, k: &Kadr, p: &Schet) {
    let (x, y) = super::v_tochkah(p.gotovo());
    let mozhno = !p.polozheny.is_empty() && k.radost().is_none();
    let r = k.poyavlenie(2)
        * if mozhno {
            1.0 + 0.04 * dyhanie(k.vremya * 0.7)
        } else {
            0.92
        };
    let shirina = 2.0 * GOTOVO_R as f32;
    obshchee::ten(h, x, y + 106.0, shirina, 0.7);
    let t = if mozhno {
        BELYY
    } else {
        Tsvet::rgb(190, 190, 180).s_prozrachnostyu(0.7)
    };
    h.kartinka(
        &Kartinka::nova("veshchi/galochka.png", x, y, shirina)
            .k(r, r)
            .tsvet(t),
    );
}
