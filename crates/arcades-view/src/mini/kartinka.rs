//! «Собери картинку»: рамка с бледным рисунком, внизу три кусочка.

use super::{mezhdu, svet, v_tochkah, Kadr};
use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, plavno, vyskok};
use arcades::mini::kartinka::{Kartinka as Pravila, DOSKA, LOTOK_X, LOTOK_Y, VOZVRAT, V_LOTKE};

fn risunok(kod: &str) -> &'static str {
    match kod {
        "belka-kartinka" => "veshchi/kartinka-belki.jpg",
        "yozh-chasy" => "veshchi/kartinka-chasov.jpg",
        _ => "veshchi/kartinka-sna.jpg",
    }
}

/// Поле рамки и толщина её планок на экране.
const PLANKA: f32 = 44.0;
/// Доля картинки рамки, занятая планкой.
const PLANKA_V_KARTINKE: f32 = 0.17;
const KREM: Tsvet = Tsvet::rgb(255, 247, 228);

/// Рамка из девяти частей: углы целые, планки растянуты.
fn ramka(h: &mut dyn Holst, (x, y, w, vys): (f32, f32, f32, f32)) {
    let p = PLANKA_V_KARTINKE;
    // По ширине и высоте: где часть стоит, её размер на экране и в картинке.
    let doli = |ot: f32, dlina: f32| {
        [
            (ot - PLANKA, PLANKA, 0.0, p),
            (ot, dlina, p, 1.0 - 2.0 * p),
            (ot + dlina, PLANKA, 1.0 - p, p),
        ]
    };
    let (kw, kh) = super::razmer("veshchi/ramka.png");
    for (iy, (cy, ch, v, dv)) in doli(y, vys).into_iter().enumerate() {
        for (ix, (cx, cw, u, du)) in doli(x, w).into_iter().enumerate() {
            if (ix, iy) == (1, 1) {
                continue;
            }
            // Картинка квадратная с небольшим: выправляем высоту части.
            let shirina = cw / du;
            h.kartinka(
                &Kartinka::nova("veshchi/ramka.png", cx, cy, shirina)
                    .opora(0.0, 0.0)
                    .kusok([u, v, du, dv])
                    .k(1.0, ch / (shirina * kh / kw * dv)),
            );
        }
    }
}

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Pravila) {
    let kod = risunok(k.kod);
    let (dx, dy, dw, dh) = (DOSKA.0 as f32, DOSKA.1 as f32, DOSKA.2 as f32, DOSKA.3 as f32);
    obshchee::ten(h, dx + dw / 2.0, dy + dh + 56.0, dw * 1.16, 0.8);
    h.pryamougolnik(dx - 4.0, dy - 4.0, dw + 8.0, dh + 8.0, KREM);
    let tselaya = Kartinka::nova(kod, dx + dw / 2.0, dy + dh / 2.0, dw);
    h.kartinka(&tselaya.vidimost(0.3));
    let (w, vys) = v_tochkah(p.razmer());
    let n = p.stolbtsov.max(1);
    // Кусочек номер `i` картинки во всю величину; видна только его часть.
    let kusok = |i: usize| {
        let (du, dv) = (1.0 / n as f32, 1.0 / p.strok.max(1) as f32);
        let (u, v) = ((i % n) as f32 * du, (i / n) as f32 * dv);
        Kartinka::nova(kod, 0.0, 0.0, dw).kusok([u, v, du, dv])
    };
    for (i, stoit) in p.na_meste.iter().enumerate() {
        let (x, y) = v_tochkah(p.mesto(i));
        if let Some(shagov) = stoit {
            let r = 1.0 + 0.07 * (1.0 - plavno(*shagov as f32 / 14.0));
            h.kartinka(&Kartinka { x, y, ..kusok(i) }.k(r, r));
        }
    }
    let radost = k.radost();
    // Швы между местами видны, пока картинка не собрана.
    let shvy =
        Tsvet::rgb(120, 84, 48).s_prozrachnostyu(0.55 * (1.0 - radost.map_or(0.0, |t| plavno(t * 2.0))));
    for s in 1..n {
        h.pryamougolnik(dx + w * s as f32 - 2.0, dy, 4.0, dh, shvy);
    }
    for s in 1..p.strok {
        h.pryamougolnik(dx, dy + vys * s as f32 - 2.0, dw, 4.0, shvy);
    }
    ramka(h, (dx, dy, dw, dh));
    for (i, stoit) in p.na_meste.iter().enumerate() {
        if let Some(shagov) = stoit.filter(|s| *s < 48) {
            let (x, y) = v_tochkah(p.mesto(i));
            obshchee::bryzgi(h, x, y, 190.0, shagov as f32 / 48.0);
        }
    }
    let v_lotke = V_LOTKE as f32 / 100.0;
    let mut poverh = None;
    for (i, est) in p.lotok.iter().enumerate() {
        let Some(nomer) = est else { continue };
        let doma = (LOTOK_X[i] as f32, LOTOK_Y as f32);
        let vybran = p.vybran == Some(i);
        // Новый кусочек выскакивает на место уложенного.
        let r = if vybran {
            1.0
        } else {
            vyskok((k.uspeh.min(k.poyavilos) - 0.05 * i as f32) / 0.35)
        };
        let (mut mesto, mut razmer) = (doma, v_lotke * r);
        if vybran {
            mesto.1 -= 12.0 + 6.0 * (k.vremya * 5.0).sin();
        }
        if let Some((_, ottuda, shagov)) = p.vozvrat.filter(|v| v.0 == i) {
            let d = plavno(shagov as f32 / VOZVRAT as f32);
            mesto = mezhdu(v_tochkah(ottuda), doma, d);
            razmer = 1.0 + (v_lotke - 1.0) * d;
        }
        if let Some(palets) = p.nesut.filter(|_| vybran) {
            poverh = Some((usize::from(*nomer), v_tochkah(palets), 1.0, true));
            continue;
        }
        if p.vozvrat.is_some_and(|v| v.0 == i) {
            poverh = Some((usize::from(*nomer), mesto, razmer, vybran));
            continue;
        }
        kusochek(h, kusok(usize::from(*nomer)), mesto, (w, vys), razmer, vybran);
    }
    // Тот, что в руке или летит назад, поверх всех.
    if let Some((nomer, mesto, razmer, vybran)) = poverh {
        kusochek(h, kusok(nomer), mesto, (w, vys), razmer, vybran);
    }
    if let Some(t) = radost {
        svet(
            h,
            dx + dw / 2.0,
            dy + dh / 2.0,
            1500.0,
            BELYY.s_prozrachnostyu(0.35 * (t * 3.0).sin().max(0.0) * (1.0 - t / 2.0).max(0.0)),
        );
    }
}

/// Кусочек с белой каймой, как вырезанный из бумаги.
fn kusochek(
    h: &mut dyn Holst,
    k: Kartinka,
    (x, y): (f32, f32),
    (w, vys): (f32, f32),
    razmer: f32,
    vybran: bool,
) {
    if razmer <= 0.02 {
        return;
    }
    let (w, vys) = (w * razmer, vys * razmer);
    if vybran {
        svet(h, x, y, w.max(vys) * 2.0, Tsvet::rgb(255, 236, 130));
    }
    obshchee::ten(h, x, y + vys / 2.0 + 10.0, w * 1.1, 0.8);
    let kayma = 7.0;
    let tsvet = if vybran {
        Tsvet::rgb(255, 214, 70)
    } else {
        Tsvet::rgb(255, 252, 244)
    };
    h.pryamougolnik(
        x - w / 2.0 - kayma,
        y - vys / 2.0 - kayma,
        w + 2.0 * kayma,
        vys + 2.0 * kayma,
        tsvet,
    );
    h.kartinka(&Kartinka { x, y, ..k }.k(razmer, razmer));
}
