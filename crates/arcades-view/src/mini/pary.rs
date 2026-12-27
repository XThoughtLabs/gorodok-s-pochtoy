//! «Найди пару»: карточки с бабочками, пирожные под крышками, огоньки за дверцами.

use super::{polka, svet, veshch, Kadr};
use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, plavno, vyskok};
use arcades::mini::pary::{Kartochka, Pary, KARTOCHKA, POVOROT};

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Pary) {
    let n = p.kartochki.len();
    if k.kod == "kot-pirozhnye" {
        // Полки, на которых стоят блюда.
        for stroka in 0..2 {
            let (levo, y) = super::v_tochkah(Pary::mesto(stroka * n / 2, n));
            let (pravo, _) = super::v_tochkah(Pary::mesto((stroka + 1) * n / 2 - 1, n));
            polka(h, levo - 175.0, pravo + 175.0, y + 112.0);
        }
    }
    for (i, karta) in p.kartochki.iter().enumerate() {
        let (x, y) = super::v_tochkah(Pary::mesto(i, n));
        let otkryta = plavno(karta.povorot as f32 / POVOROT as f32);
        let rada = karta.naydena.then_some(karta.rada as f32 / 60.0);
        let r = k.poyavlenie(i);
        match k.kod {
            "enot-babochki" => babochka(h, karta, (x, y), r, otkryta, rada),
            "kot-pirozhnye" => pirozhnoe(h, karta, (x, y), r, otkryta, rada),
            _ => ogonyok(h, k, karta, (x, y), r, otkryta, rada),
        }
        if let Some(t) = rada {
            obshchee::bryzgi(h, x, y, 200.0, t / 0.8);
        }
    }
}

/// Подпрыгивание найденной пары: затухает за две секунды.
fn pryzhok(rada: Option<f32>) -> f32 {
    rada.map_or(0.0, |t| 24.0 * (t * 8.0).sin().abs() * (1.0 - t / 2.0).max(0.0))
}

/// Бабочка с раскрытыми крыльями и боком; у последней бока нет.
const BABOCHKI: [(&str, &str); 4] = [
    ("veshchi/babochka-1.png", "veshchi/babochka-bok-1.png"),
    ("veshchi/babochka-2.png", "veshchi/babochka-bok-2.png"),
    ("veshchi/babochka-3.png", "veshchi/babochka-bok-3.png"),
    ("veshchi/babochka.png", "veshchi/babochka.png"),
];

fn babochka(
    h: &mut dyn Holst,
    karta: &Kartochka,
    (x, y): (f32, f32),
    r: f32,
    otkryta: f32,
    rada: Option<f32>,
) {
    let vysota = KARTOCHKA as f32 * 1.04;
    // Карточка переворачивается вокруг стоячей оси.
    let litsom = otkryta > 0.5;
    let shirina = (2.0 * otkryta - 1.0).abs().max(0.04);
    obshchee::ten(h, x, y + 122.0, 210.0 * r, 0.7);
    let kod = if litsom {
        "veshchi/kartochka.png"
    } else {
        "veshchi/rubashka.png"
    };
    h.kartinka(&veshch(kod, x, y, vysota).k(shirina * r, r));
    if !litsom {
        return;
    }
    let (kryliya, bokom) = BABOCHKI[usize::from(karta.vid) % 4];
    let kartinka = |kod, x, y, storona: f32| veshch(kod, x, y, storona).k(shirina * r, r);
    match rada {
        // Нашли пару: бабочка машет крыльями и порхает над карточкой.
        Some(t) => {
            let vzmah = (t * 11.0 + x * 0.01).sin();
            let (dx, dy) = (10.0 * (t * 2.3 + x).sin(), 12.0 * (t * 3.1 + x).cos());
            let sidit = plavno(t * 3.0);
            let kod = if vzmah < -0.55 { bokom } else { kryliya };
            let shire = if kod == kryliya {
                0.62 + 0.38 * vzmah.abs()
            } else {
                1.0
            };
            let mut b = kartinka(kod, x + dx * sidit, y + dy * sidit, 168.0);
            b.k.0 *= shire;
            h.kartinka(&b);
        }
        None => h.kartinka(&kartinka(kryliya, x, y, 164.0)),
    }
}

const PIROZHNYE: [&str; 4] = [
    "veshchi/ekler.png",
    "veshchi/keks.png",
    "veshchi/plyushka.png",
    "veshchi/korzinochka.png",
];

fn pirozhnoe(
    h: &mut dyn Holst,
    karta: &Kartochka,
    (x, y): (f32, f32),
    r: f32,
    otkryta: f32,
    rada: Option<f32>,
) {
    let niz = y + 104.0;
    // Тарелка лежит, поэтому она узкой полоской.
    h.kartinka(&veshch("veshchi/tarelka.png", x, niz - 16.0, 236.0).k(r, 0.3 * r));
    if otkryta > 0.0 {
        let kod = PIROZHNYE[usize::from(karta.vid) % 4];
        let (w, vys) = super::razmer(kod);
        let storona = 158.0;
        let pol = storona * vys / w.max(vys) / 2.0;
        h.kartinka(&veshch(kod, x, niz - 18.0 - pol - pryzhok(rada), storona).k(r, r));
    }
    // Крышка поднимается и тает: под ней всё видно.
    if otkryta < 1.0 {
        h.kartinka(
            &veshch("veshchi/kryshka.png", x, y + 18.0 - 150.0 * otkryta, 238.0)
                .k(r, r)
                .ugol(-0.35 * otkryta)
                .vidimost(1.0 - otkryta * otkryta),
        );
    }
}

/// Красный, синий, зелёный и сиреневый.
const OGNI: [Tsvet; 4] = [
    Tsvet::rgb(255, 110, 60),
    Tsvet::rgb(90, 170, 255),
    Tsvet::rgb(120, 230, 90),
    Tsvet::rgb(225, 130, 255),
];

fn ogonyok(
    h: &mut dyn Holst,
    k: &Kadr,
    karta: &Kartochka,
    (x, y): (f32, f32),
    r: f32,
    otkryta: f32,
    rada: Option<f32>,
) {
    let storona = KARTOCHKA as f32 * 0.98;
    obshchee::ten(h, x, y + 126.0, 230.0 * r, 0.6);
    if otkryta < 0.5 {
        // Дверца начинает отходить: сужается к петлям слева.
        let k_shiriny = 1.0 - 0.5 * otkryta;
        h.kartinka(&veshch("veshchi/dvertsa.png", x, y, storona).k(k_shiriny * r, r));
        return;
    }
    // У открытой картинки створка слева, отверстие правее середины.
    let (w, vys) = super::razmer("veshchi/dvertsa-otkryta.png");
    let shirina = storona * w / vys;
    let sdvig = shirina * 0.085;
    h.kartinka(&Kartinka::nova("veshchi/dvertsa-otkryta.png", x - sdvig, y, shirina).k(r, r));
    let tsvet = OGNI[usize::from(karta.vid) % 4];
    let gorit = vyskok((otkryta - 0.5) * 2.0);
    let faza = k.vremya * 9.0 + x * 0.05 + y * 0.03;
    let (kx, ky) = (1.0 + 0.06 * faza.sin(), 1.0 + 0.09 * (faza * 1.3).cos());
    let rad = 1.0 + rada.map_or(0.0, |t| 0.22 * (t * 8.0).sin().abs() * (1.0 - t / 2.0).max(0.0));
    svet(
        h,
        x + 4.0,
        y + 6.0,
        270.0 * gorit * rad,
        tsvet.s_prozrachnostyu(0.9),
    );
    let plamya = Kartinka::nova("veshchi/ogonyok-belyy.png", x + 4.0, y + 62.0, 104.0).opora(0.5, 1.0);
    h.kartinka(&plamya.k(kx * gorit * rad, ky * gorit * rad).tsvet(tsvet));
    let yadro = BELYY.smes(tsvet, 0.25);
    h.kartinka(
        &plamya
            .k(kx * gorit * rad * 0.5, ky * gorit * rad * 0.5)
            .tsvet(yadro.s_prozrachnostyu(0.9)),
    );
}
