//! «Протри»: туман на окне теплицы, налёт на меди, тучи на небе.

use super::{svet, veshch, Kadr};
use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, plavno};
use arcades::mini::protri::{Oblast, Protri, STOLBTSOV, STROK};

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Protri) {
    match k.kod {
        "enot-teplitsa" => steklo(h, k, p),
        "yozh-blesk" => med(h, k, p),
        _ => tuchi(h, k, p),
    }
}

/// Прямоугольник кона в точках холста.
fn mesto(o: &Oblast) -> (f32, f32, f32, f32) {
    (o.x as f32, o.y as f32, o.w as f32, o.h as f32)
}

/// Мутный слой: в каждом узле сетки своя непрозрачность. `kletka` рисует клетку, ей дают
/// левый верхний угол клетки и её размер в долях поля.
fn setka<'a>(
    h: &mut dyn Holst,
    p: &Protri,
    tsvet: Tsvet,
    kletka: impl Fn(f32, f32, f32, f32) -> Kartinka<'a>,
) {
    let (dw, dh) = (1.0 / STOLBTSOV as f32, 1.0 / STROK as f32);
    let uzel = |s: usize, r: usize| f32::from(p.mut_[r * (STOLBTSOV + 1) + s]) / 255.0;
    for r in 0..STROK {
        for s in 0..STOLBTSOV {
            let ugly = [uzel(s, r), uzel(s + 1, r), uzel(s + 1, r + 1), uzel(s, r + 1)];
            if ugly.iter().all(|&m| m == 0.0) {
                continue;
            }
            let tsveta = ugly.map(|m| tsvet.s_prozrachnostyu(tsvet.a * m));
            h.kartinka_po_uglam(&kletka(s as f32 * dw, r as f32 * dh, dw, dh), &tsveta);
        }
    }
}

/// Чем трут: у пальца, а без пальца лежит на своём месте.
fn instrument(h: &mut dyn Holst, k: &Kadr, p: &Protri, kod: &str, lezhit: (f32, f32), storona: f32) {
    let (x, y, ugol) = match p.palets {
        Some((x, y)) => (x as f32, y as f32, 0.12 * (k.vremya * 16.0).sin()),
        None => (lezhit.0, lezhit.1, -0.1),
    };
    if p.palets.is_none() {
        obshchee::ten(h, x, y + storona * 0.36, storona * 0.95, 0.8);
    }
    h.kartinka(&veshch(kod, x, y, storona).ugol(ugol));
}

/// Звёздочки блестят по очереди там, где уже чисто.
fn blestki(h: &mut dyn Holst, (x, y, w, vys): (f32, f32, f32, f32), sila: f32, vremya: f32) {
    for i in 0..5u8 {
        let f = f32::from(i);
        let vspyshka = (vremya * 2.2 + f * 1.3).sin().max(0.0) * sila;
        let (u, v) = (0.2 + 0.6 * (f * 0.37 % 1.0), 0.18 + 0.6 * (f * 0.61 % 1.0));
        h.kartinka(
            &Kartinka::nova("obshchee/zvezda.png", x + w * u, y + vys * v, 74.0)
                .k(vspyshka, vspyshka)
                .ugol(vremya + f)
                .vidimost(vspyshka),
        );
    }
}

/// Теплица: створки, до которых очередь не дошла, затянуты целиком.
fn steklo(h: &mut dyn Holst, k: &Kadr, p: &Protri) {
    let tuman = Tsvet::rgb(222, 236, 242).s_prozrachnostyu(0.94);
    // Ровная середина белого кружка: одна пятая его ширины.
    let ploshka = |x: f32, y: f32, w: f32, vys: f32| {
        Kartinka::nova("veshchi/tochka.png", x, y, w * 5.0)
            .opora(0.0, 0.0)
            .kusok([0.4, 0.4, 0.2, 0.2])
            .k(1.0, vys / w)
    };
    for o in &p.oblasti()[(k.kon() + 1).min(3)..] {
        let (x, y, w, vys) = mesto(o);
        h.kartinka(&ploshka(x, y, w, vys).tsvet(tuman));
    }
    let (x, y, w, vys) = mesto(&p.oblast);
    setka(h, p, tuman, |u, v, dw, dh| {
        ploshka(x + w * u, y + vys * v, w * dw, vys * dh)
    });
    if let Some(t) = k.radost() {
        blestki(h, (x, y, w, vys), plavno(t * 3.0), k.vremya);
    }
    if let Some((px, py)) = p.palets {
        // Пена вокруг губки.
        for i in 0..5u8 {
            let f = f32::from(i);
            let zhizn = (k.vremya * 1.1 + f * 0.23) % 1.0;
            h.kartinka(
                &veshch(
                    "veshchi/puzyr.png",
                    px as f32 + 110.0 * (f * 2.4).cos(),
                    py as f32 + 50.0 * (f * 2.4).sin() - 60.0 * zhizn,
                    26.0 + 9.0 * f,
                )
                .vidimost(1.0 - zhizn),
            );
        }
    }
    instrument(h, k, p, "veshchi/gubka.png", (420.0, 838.0), 210.0);
}

/// Мастерская: та же вещь, нарисованная ещё раз тёмным поверх себя, это налёт.
fn med(h: &mut dyn Holst, k: &Kadr, p: &Protri) {
    let kod = [
        "veshchi/chaynik.png",
        "veshchi/kolokolchik.png",
        "veshchi/truba-muz.png",
    ][k.kon().min(2)];
    let (x, y, w, vys) = mesto(&p.oblast);
    let (cx, cy) = (x + w / 2.0, y + vys / 2.0);
    obshchee::ten(h, cx, y + vys - 6.0, w * 1.05, 1.0);
    let chistoty = p.chistoty() as f32 / 100.0;
    svet(
        h,
        cx,
        cy,
        w.max(vys) * 1.7,
        BELYY.s_prozrachnostyu(0.55 * chistoty),
    );
    let celaya = Kartinka::nova(kod, x, y, w);
    let (kw, kh) = super::razmer(kod);
    let kv = vys / (w * kh / kw);
    h.kartinka(&celaya.opora(0.0, 0.0).k(1.0, kv));
    setka(
        h,
        p,
        Tsvet::rgb(74, 62, 52).s_prozrachnostyu(0.93),
        |u, v, dw, dh| {
            Kartinka {
                x: x + w * u,
                y: y + vys * v,
                ..celaya
            }
            .opora(0.0, 0.0)
            .k(1.0, kv)
            .kusok([u, v, dw, dh])
        },
    );
    blestki(
        h,
        (x, y, w, vys),
        k.radost().map_or(0.0, |t| plavno(t * 3.0)),
        k.vremya,
    );
    instrument(h, k, p, "veshchi/tryapka.png", (360.0, 930.0), 230.0);
}

/// Небо: тучи тают и расползаются, за ними солнце, радуга и воздушный змей.
fn tuchi(h: &mut dyn Holst, k: &Kadr, p: &Protri) {
    let (x, y, w, vys) = mesto(&p.oblast);
    let (cx, cy) = (x + w / 2.0, y + vys / 2.0);
    let chistoty = p.chistoty() as f32 / 100.0;
    svet(
        h,
        cx,
        cy,
        1250.0,
        Tsvet::rgb(255, 246, 190).s_prozrachnostyu(0.35 + 0.65 * chistoty),
    );
    let rad = k.radost().map_or(0.0, |t| plavno(t * 2.0));
    match k.kon() {
        0 => h.kartinka(&veshch("veshchi/solntse.png", cx, cy, 500.0 + 40.0 * rad).ugol(k.vremya * 0.15)),
        1 => h.kartinka(&veshch("veshchi/raduga.png", cx, cy + 20.0, 780.0 + 40.0 * rad)),
        _ => h.kartinka(
            &veshch("veshchi/zmey.png", cx, cy, 560.0 + 40.0 * rad).ugol(0.12 * (k.vremya * 1.6).sin()),
        ),
    }
    // Туча на каждые три узла сетки, ряды со сдвигом.
    for (n, r) in (0..=STROK).step_by(3).enumerate() {
        for s in (n % 2..=STOLBTSOV).step_by(3) {
            let i = r * (STOLBTSOV + 1) + s;
            let m = f32::from(p.mut_[i]) / 255.0;
            if m == 0.0 {
                continue;
            }
            let (ux, uy) = p.uzel(i);
            let storona = if (ux as f32) < cx { -1.0 } else { 1.0 };
            let dyshit = 7.0 * (k.vremya * 1.3 + i as f32).sin();
            let kod = if (s + n).is_multiple_of(4) {
                "veshchi/oblachko.png"
            } else {
                "veshchi/tucha.png"
            };
            h.kartinka(
                &veshch(
                    kod,
                    ux as f32 + storona * 130.0 * (1.0 - m),
                    uy as f32 + dyshit,
                    330.0,
                )
                .k(1.0 + 0.3 * (1.0 - m), 1.0)
                .vidimost(plavno(m)),
            );
        }
    }
    if let Some((px, py)) = p.palets {
        svet(h, px as f32, py as f32, 260.0, BELYY.s_prozrachnostyu(0.6));
    }
}
