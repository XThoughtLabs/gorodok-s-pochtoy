//! «Повтори»: дятел стучит по пням, кастрюли звенят, ракеты взлетают.

use super::{liniya, mezhdu, stoit, svet, Kadr};
use crate::holst::{Holst, Tsvet, BELYY};
use crate::obshchee::{self, dyhanie, plavno};
use arcades::mini::povtori::{Povtori, ZVUCHIT};
use std::f32::consts::{PI, TAU};

/// Столько секунд предмет звучит.
const ZVUK: f32 = ZVUCHIT as f32 / 60.0;

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Povtori) {
    match k.kod {
        "belka-dyatel" => dyatel(h, k, p),
        "kot-orkestr" => orkestr(h, k, p),
        _ => salyut(h, k, p),
    }
    skolko(h, k, p);
}

/// Низ предмета номер `i`.
fn mesto(p: &Povtori, i: usize) -> (f32, f32) {
    let (x, y) = super::v_tochkah(p.mesto(i));
    (x, y + 165.0)
}

/// Не тот предмет качается: «нет».
fn ne_tot(p: &Povtori, i: usize) -> f32 {
    p.ne_tot
        .filter(|n| usize::from(n.0) == i)
        .map_or(0.0, |n| super::net(n.1, ZVUCHIT))
}

/// Сколько надо повторить: кружки над предметами, повторённые становятся звёздами.
fn skolko(h: &mut dyn Holst, k: &Kadr, p: &Povtori) {
    let n = p.zadanie.len();
    let y = 268.0;
    let x = |i: usize| 815.0 + 92.0 * (i as f32 - (n as f32 - 1.0) / 2.0);
    // Пока игра показывает, загорается то, что уже прозвучало.
    let pokazano = p.pokaz.map(|(i, _)| i);
    for i in 0..n {
        let t = (x(i), y);
        super::kruzhok(h, t, 66.0, Tsvet::rgb(70, 48, 30).s_prozrachnostyu(0.45));
        if i < p.povtoreno {
            let nov = if i + 1 == p.povtoreno {
                obshchee::vyskok(k.zvuchalo[k.posledniy] / 0.3)
            } else {
                1.0
            };
            let z = super::veshch("obshchee/zvezda.png", t.0, t.1, 76.0);
            h.kartinka(&crate::holst::Kartinka { shirina: 76.0, ..z }.k(nov, nov));
        } else if pokazano.is_some_and(|s| i < s) {
            super::kruzhok(h, t, 46.0, Tsvet::rgb(255, 232, 150));
        }
    }
}

const PNI: [(&str, f32); 3] = [
    ("veshchi/pen-1.png", 330.0),
    ("veshchi/pen-2.png", 290.0),
    ("veshchi/pen-3.png", 246.0),
];

/// Дятел сидит на пне, который звучал последним, и стучит по нему клювом.
fn dyatel(h: &mut dyn Holst, k: &Kadr, p: &Povtori) {
    for (i, (kod, vysota)) in PNI.iter().enumerate() {
        let (x, y) = mesto(p, i);
        let r = k.poyavlenie(i);
        obshchee::ten(h, x, y - 6.0, 260.0, 1.0);
        let t = k.zvuchalo[i];
        let drozhit = if t < ZVUK { 0.02 * (t * 70.0).sin() } else { 0.0 };
        h.kartinka(
            &stoit(kod, x, y, *vysota)
                .k(r, r * (1.0 - drozhit))
                .ugol(ne_tot(p, i)),
        );
        // Круги от стука.
        if t < 0.6 {
            let d = t / 0.6;
            let krug = crate::holst::Kartinka::nova("obshchee/koltso.png", x, y - vysota, 200.0 + 260.0 * d);
            h.kartinka(&krug.k(1.0, 0.42).vidimost(1.0 - d));
        }
    }
    let i = k.posledniy.min(PNI.len() - 1);
    let (x, y) = mesto(p, i);
    let y = y - PNI[i].1 + 22.0;
    let t = k.zvuchalo[i];
    if k.radost().is_some() {
        let skok = 30.0 * (k.vremya * 9.0).sin().abs();
        h.kartinka(&stoit("veshchi/dyatel-rad.png", x, y - skok, 190.0));
    } else if t < ZVUK {
        // Три удара за один звук: голова идёт вниз.
        let udar = (t / ZVUK * 3.0 * PI).sin().abs();
        h.kartinka(&stoit("veshchi/dyatel-stuchit.png", x - 40.0, y, 160.0).ugol(0.75 * udar));
    } else {
        let dyshit = 1.0 + 0.015 * (k.vremya * 3.0).sin();
        h.kartinka(&stoit("veshchi/dyatel.png", x - 10.0, y, 180.0).k(1.0, dyshit));
    }
}

const UTVAR: [(&str, f32); 4] = [
    ("veshchi/kastryulya.png", 176.0),
    ("veshchi/skovoroda.png", 300.0),
    ("veshchi/kastryulka.png", 168.0),
    ("veshchi/tarelki.png", 112.0),
];

fn orkestr(h: &mut dyn Holst, k: &Kadr, p: &Povtori) {
    for (i, (kod, vysota)) in UTVAR.iter().enumerate() {
        let (x, y) = mesto(p, i);
        let r = k.poyavlenie(i);
        let t = k.zvuchalo[i];
        let zvuchit = t < ZVUK;
        let skok = if zvuchit {
            34.0 * (t / ZVUK * PI).sin()
        } else {
            0.0
        };
        obshchee::ten(h, x, y - 4.0, 250.0, 0.9);
        if zvuchit {
            svet(
                h,
                x,
                y - vysota * 0.5,
                460.0,
                Tsvet::rgb(255, 236, 150).s_prozrachnostyu(1.0 - t / ZVUK),
            );
        }
        // У кастрюльки подпрыгивает крышка.
        let (kod, vysota) = if i == 2 && zvuchit {
            ("veshchi/kastryulka-prygaet.png", 236.0)
        } else {
            (*kod, *vysota)
        };
        let ugol = ne_tot(p, i) + if zvuchit { 0.05 * (t * 40.0).sin() } else { 0.0 };
        h.kartinka(&stoit(kod, x, y - skok, vysota).k(r, r).ugol(ugol));
        if zvuchit {
            // Ложка ударяет сверху.
            let udar = (t / 0.16).min(1.0);
            let ugol = -0.4 - 0.8 * plavno(udar) + 0.6 * plavno((t - 0.16) / 0.3);
            h.kartinka(
                &super::veshch("veshchi/lozhka.png", x + 215.0, y - skok - vysota - 66.0, 210.0)
                    .opora(0.1, 0.95)
                    .k(-1.0, 1.0)
                    .ugol(ugol),
            );
            notki(h, x, y - vysota - 40.0, t / ZVUK);
        }
    }
}

/// Звёздочки звука поднимаются дугой.
fn notki(h: &mut dyn Holst, x: f32, y: f32, d: f32) {
    for i in 0..3u8 {
        let f = f32::from(i) - 1.0;
        h.kartinka(
            &crate::holst::Kartinka::nova(
                "obshchee/zvezda.png",
                x + f * (60.0 + 70.0 * d),
                y - 90.0 * d + 20.0 * f.abs(),
                48.0,
            )
            .ugol(f + 2.0 * d)
            .vidimost(1.0 - d),
        );
    }
}

/// Ракета и цвет её огней.
const RAKETY: [(&str, Tsvet); 3] = [
    ("veshchi/raketa.png", Tsvet::rgb(255, 104, 84)),
    ("veshchi/raketa-2.png", Tsvet::rgb(110, 176, 255)),
    ("veshchi/raketa-3.png", Tsvet::rgb(130, 236, 110)),
];
/// Сколько секунд гаснет огонь в небе и сколько до него летит искра.
const GASNET: f32 = 1.5;
const VZLET: f32 = 0.22;

fn salyut(h: &mut dyn Holst, k: &Kadr, p: &Povtori) {
    let vysota = 330.0;
    for (i, (_, tsvet)) in RAKETY.iter().enumerate() {
        let (x, y) = mesto(p, i);
        let t = k.zvuchalo[i];
        let nebo = (x, 420.0);
        if t < VZLET {
            let konchik = mezhdu((x, y - vysota), nebo, t / VZLET);
            liniya(h, (x, y - vysota), konchik, 16.0, tsvet.s_prozrachnostyu(0.9));
            svet(h, konchik.0, konchik.1, 160.0, BELYY);
        } else if t < GASNET {
            ogni(h, nebo, (t - VZLET) / (GASNET - VZLET), *tsvet);
        }
    }
    // Когда кон пройден, салют идёт сам.
    if let Some(t) = k.radost() {
        for i in 0..5usize {
            let d = (t - 0.3 * i as f32) / 1.1;
            if (0.0..1.0).contains(&d) {
                let x = [420.0, 1180.0, 760.0, 1000.0, 560.0][i];
                let y = [330.0, 300.0, 390.0, 470.0, 450.0][i];
                ogni(h, (x, y), d, RAKETY[i % 3].1);
            }
        }
    }
    for (i, (kod, tsvet)) in RAKETY.iter().enumerate() {
        let (x, y) = mesto(p, i);
        let r = k.poyavlenie(i);
        let t = k.zvuchalo[i];
        obshchee::ten(h, x, y - 2.0, 170.0, 1.0);
        if t < ZVUK {
            svet(
                h,
                x,
                y - vysota * 0.5,
                520.0,
                tsvet.s_prozrachnostyu(1.0 - t / ZVUK),
            );
        }
        let drozhit = if t < ZVUK {
            5.0 * (t * 80.0).sin() * (1.0 - t / ZVUK)
        } else {
            0.0
        };
        let gotova = if p.pokaz.is_none() && k.radost().is_none() {
            5.0 * dyhanie(k.vremya * 0.8 + i as f32)
        } else {
            0.0
        };
        h.kartinka(
            &stoit(kod, x + drozhit, y - gotova, vysota)
                .k(r, r)
                .ugol(ne_tot(p, i)),
        );
    }
}

/// Огни салюта: два кольца искр разлетаются и гаснут.
fn ogni(h: &mut dyn Holst, (x, y): (f32, f32), d: f32, tsvet: Tsvet) {
    let raz = 1.0 - (1.0 - d) * (1.0 - d);
    let vidno = (1.6 * (1.0 - d)).min(1.0);
    svet(h, x, y, 560.0 * raz, tsvet.s_prozrachnostyu(0.55 * vidno));
    for (skolko, dalshe, poperechnik) in [(14u8, 210.0, 26.0), (9, 120.0, 20.0)] {
        for i in 0..skolko {
            let ugol = f32::from(i) / f32::from(skolko) * TAU + dalshe;
            let r = dalshe * raz;
            // Искры под конец опускаются.
            let t = (x + r * ugol.cos(), y + r * ugol.sin() + 60.0 * d * d);
            let ot = (
                x + r * 0.72 * ugol.cos(),
                y + r * 0.72 * ugol.sin() + 40.0 * d * d,
            );
            liniya(h, ot, t, poperechnik * 0.35, tsvet.s_prozrachnostyu(0.6 * vidno));
            super::kruzhok(h, t, poperechnik, tsvet.smes(BELYY, 0.35).s_prozrachnostyu(vidno));
        }
    }
}
