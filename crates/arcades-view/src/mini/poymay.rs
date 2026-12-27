//! «Поймай»: листья падают, мыльные пузыри поднимаются, светлячки кружат.

use super::{poletom, svet, veshch, Kadr};
use crate::holst::{Holst, Tsvet, BELYY};
use crate::obshchee;
use arcades::mini::poymay::{Letun, Poymay, Sudba, LETIT_K_HOZYAINU, NIZ, UHODIT};

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Poymay) {
    let (popalo, est) = (k.uspeh, p.poymano);
    match k.kod {
        "belka-listochki" => {
            listya(h, k, p);
            obshchee::schyot(h, est, p.nado, 78.0, BELYY, popalo, |i| LISTYA[i as usize % 3].0);
        }
        "kot-puzyri" => {
            puzyri(h, k, p);
            obshchee::schyot(h, est, p.nado, 78.0, BELYY, popalo, |i| POSUDA[i as usize % 3]);
        }
        _ => {
            svetlyachki(h, k, p);
            obshchee::schyot(h, est, p.nado, 86.0, BELYY, popalo, |_| SVETLYACHOK[0]);
        }
    }
}

/// Доля пути пойманного и доля исчезновения упущенного.
fn dolya(ostalos: u32, vsego: u32) -> f32 {
    1.0 - ostalos as f32 / vsego as f32
}

/// Лист с лица и он же, когда перевернулся.
const LISTYA: [(&str, &str); 3] = [
    ("veshchi/list-1.png", "veshchi/list-iznanka-1.png"),
    ("veshchi/list-2.png", "veshchi/list-iznanka-2.png"),
    ("veshchi/list-3.png", "veshchi/list-bok-3.png"),
];

/// Лист летит и переворачивается: видно то лицо, то изнанку.
fn list(l: &Letun, vremya: f32, storona: f32, kruzhit: f32) -> crate::holst::Kartinka<'static> {
    let faza = vremya * 2.1 + l.nomer as f32 * 1.7;
    let povorot = faza.cos();
    let (litso, iznanka) = LISTYA[usize::from(l.vid) % 3];
    let kod = if povorot >= 0.0 { litso } else { iznanka };
    // Совсем тонким лист не бывает: по нему надо попасть глазами.
    let shirina = povorot.signum() * (0.45 + 0.55 * povorot.abs());
    veshch(kod, 0.0, 0.0, storona)
        .k(1.0 + (shirina - 1.0) * kruzhit, 1.0)
        .ugol((0.5 * (faza * 0.7).sin() + 0.2) * kruzhit)
}

fn listya(h: &mut dyn Holst, k: &Kadr, p: &Poymay) {
    // Корзина у ног белки: пойманные листья торчат из неё.
    let (kx, ky) = (k.geroy.0 - 215.0, k.geroy.1 - 118.0);
    obshchee::ten(h, kx, ky + 122.0, 260.0, 1.0);
    h.kartinka(&veshch("veshchi/korzina.png", kx, ky, 250.0));
    for i in 0..p.poymano.min(9) {
        let f = i as f32;
        let (dx, dy) = (-62.0 + 124.0 * (f * 0.382 % 1.0), -14.0 * (f / 3.0).floor());
        h.kartinka(
            &veshch(LISTYA[i as usize % 3].0, kx + dx, ky - 12.0 + dy, 104.0)
                .ugol(-0.7 + 1.4 * (f * 0.618 % 1.0)),
        );
    }
    h.kartinka(&veshch("veshchi/korzina-pered.png", kx, ky, 250.0));
    for l in &p.letuny {
        let (x, y) = (l.x as f32, l.y as f32);
        let mut r = list(l, k.vremya, 205.0, 1.0);
        (r.x, r.y) = (x, y);
        match l.sudba {
            Sudba::Letit => {
                obshchee::ten(
                    h,
                    x,
                    NIZ as f32 + 60.0,
                    150.0,
                    (y / NIZ as f32).clamp(0.0, 1.0) * 0.6,
                );
                h.kartinka(&r);
            }
            Sudba::Poyman(n) => {
                let d = dolya(n, LETIT_K_HOZYAINU);
                obshchee::bryzgi(h, x, y, 170.0, d);
                (r.x, r.y) = poletom((x, y), (kx, ky - 10.0), d, 120.0);
                r.shirina *= 1.0 - 0.45 * d;
                h.kartinka(&r);
            }
            // Упущенный лист лёг на траву и тает.
            Sudba::Uletel(n) => {
                r.y = y + 40.0 * dolya(n, UHODIT).min(0.4);
                h.kartinka(&r.vidimost(n as f32 / UHODIT as f32));
            }
        }
    }
}

/// Что моется в пузырях.
const POSUDA: [&str; 3] = ["veshchi/chashka.png", "veshchi/miska.png", "veshchi/tarelka.png"];

fn puzyri(h: &mut dyn Holst, k: &Kadr, p: &Poymay) {
    // Чистая посуда стоит стопкой у кота, перевёрнутая чашка сверху.
    let (sx, sy) = (k.geroy.0 - 230.0, k.geroy.1 - 60.0);
    obshchee::ten(h, sx, sy + 44.0, 260.0, 1.0);
    let stopka = p.poymano.div_ceil(2).min(4);
    for i in 0..stopka {
        h.kartinka(&veshch("veshchi/tarelki.png", sx, sy - 30.0 * i as f32, 230.0));
    }
    if p.poymano > 1 {
        let y = sy - 30.0 * stopka as f32 - 34.0;
        h.kartinka(&veshch("veshchi/chashka-vverh.png", sx + 8.0, y, 130.0));
    }
    let mut lopnuli = Vec::new();
    for l in &p.letuny {
        let (x, y) = (l.x as f32, l.y as f32);
        let faza = k.vremya * 2.6 + l.nomer as f32;
        let (dx, dy) = (1.0 + 0.04 * faza.sin(), 1.0 - 0.04 * faza.sin());
        let kod = POSUDA[usize::from(l.vid) % 3];
        match l.sudba {
            Sudba::Letit | Sudba::Uletel(_) => {
                let r = obshchee::vyskok(l.vozrast as f32 / 24.0);
                h.kartinka(&veshch(kod, x, y + 4.0, 118.0 * r).ugol(0.18 * (faza * 0.6).sin()));
                h.kartinka(&veshch("veshchi/puzyr.png", x, y, 214.0 * r).k(dx, dy));
            }
            Sudba::Poyman(n) => lopnuli.push((kod, x, y, dolya(n, LETIT_K_HOZYAINU))),
        }
    }
    // Лохань с пеной внизу: пузыри поднимаются из-за неё.
    obshchee::ten(h, 860.0, 1052.0, 640.0, 1.0);
    h.kartinka(&veshch("veshchi/lohan.png", 860.0, 960.0, 430.0).k(1.35, 1.0));
    for (kod, x, y, d) in lopnuli {
        let raz = 1.0 + 2.0 * d;
        h.kartinka(
            &veshch("veshchi/puzyr.png", x, y, 214.0 * raz.min(1.5)).vidimost((1.0 - 4.0 * d).max(0.0)),
        );
        for i in 0..7u8 {
            let ugol = f32::from(i) * 0.9;
            let r = 190.0 * d.sqrt();
            h.kartinka(
                &veshch("veshchi/puzyr.png", x + r * ugol.cos(), y + r * ugol.sin(), 40.0)
                    .vidimost((1.0 - 1.6 * d).max(0.0)),
            );
        }
        let (px, py) = poletom((x, y), (sx, sy - 90.0), d, 90.0);
        h.kartinka(&veshch(kod, px, py, 118.0 + 20.0 * d).ugol(d * std::f32::consts::TAU));
    }
}

const SVETLYACHOK: [&str; 2] = ["veshchi/svetlyachok.png", "veshchi/svetlyachok-2.png"];
const TEPLO: Tsvet = Tsvet::rgb(255, 236, 140);

fn svetlyachki(h: &mut dyn Holst, k: &Kadr, p: &Poymay) {
    // Фонарь у ленивца: чем больше светлячков внутри, тем он ярче.
    let (fx, fy) = (k.geroy.0 - 210.0, k.geroy.1 - 130.0);
    let yarko = (p.poymano as f32 / p.nado.max(1) as f32).min(1.0);
    obshchee::ten(h, fx, fy + 126.0, 190.0, 1.0);
    svet(
        h,
        fx,
        fy,
        260.0 + 420.0 * yarko,
        TEPLO.s_prozrachnostyu(0.25 + 0.65 * yarko),
    );
    h.kartinka(&veshch("veshchi/fonar.png", fx, fy, 270.0));
    h.kartinka(&veshch("veshchi/fonar-gorit.png", fx, fy, 272.0).vidimost(yarko));
    for l in &p.letuny {
        let (mut x, mut y) = (l.x as f32, l.y as f32);
        let mut storona = 200.0 * obshchee::vyskok(l.vozrast as f32 / 40.0);
        if let Sudba::Poyman(n) = l.sudba {
            let d = dolya(n, LETIT_K_HOZYAINU);
            obshchee::bryzgi(h, x, y, 160.0, d);
            (x, y) = poletom((x, y), (fx, fy), d, 60.0);
            storona *= 1.0 - 0.7 * d;
        }
        let migaet = 0.75 + 0.25 * (k.vremya * 2.4 + l.nomer as f32).sin();
        svet(h, x, y, storona * 2.1, TEPLO.s_prozrachnostyu(0.9 * migaet));
        // Крылья машут, а голова смотрит туда, куда светлячок летит.
        let kadr = (k.vremya * 9.0 + l.nomer as f32) as usize % 2;
        let vpravo = (k.vremya * 0.8 + f32::from(l.dorozhka)).sin() >= 0.0;
        let kod = SVETLYACHOK[kadr];
        let (w, _) = super::razmer(kod);
        // Оба кадра одного размера: сравниваем по ширине первого.
        let ravno = w.max(330.0) / 340.0;
        h.kartinka(&veshch(kod, x, y, storona * ravno).k(if vpravo { 1.0 } else { -1.0 }, 1.0));
    }
}
