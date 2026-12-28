//! «Что дальше»: нитка с повтором, внизу из чего выбирать.

use super::{liniya, poletom, svet, tuda_i_obratno, veshch, Kadr};
use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, dyhanie, plavno};
use arcades::mini::uzor::{Uzor, LETIT, TUDA_I_OBRATNO, VYBOR_RAZMER};

#[derive(Clone, Copy, PartialEq)]
enum Chto {
    Yagody,
    Lampochki,
    Nebo,
}

const YAGODY: [&str; 3] = [
    "veshchi/yagoda-krasnaya.png",
    "veshchi/yagoda-sinyaya.png",
    "veshchi/yagoda-zolotaya.png",
];
const NEBO: [&str; 3] = ["veshchi/zvezda.png", "veshchi/luna.png", "veshchi/oblachko.png"];
/// Жёлтая, синяя, красная.
const LAMPOCHKI: [Tsvet; 3] = [
    Tsvet::rgb(255, 214, 50),
    Tsvet::rgb(80, 150, 255),
    Tsvet::rgb(255, 90, 80),
];

/// Бусина или лампочка вида `vid` серединой в точке. `svetit`: ярче обычного.
fn busina(h: &mut dyn Holst, chto: Chto, vid: u8, (x, y): (f32, f32), storona: f32, vidno: f32, svetit: f32) {
    let i = usize::from(vid) % 3;
    match chto {
        Chto::Yagody => h.kartinka(&veshch(YAGODY[i], x, y, storona * 0.94).vidimost(vidno)),
        Chto::Nebo => {
            svet(
                h,
                x,
                y,
                storona * 1.9,
                Tsvet::rgb(255, 240, 170).s_prozrachnostyu(0.35 * vidno + 0.4 * svetit),
            );
            h.kartinka(&veshch(NEBO[i], x, y, storona).vidimost(vidno));
        }
        Chto::Lampochki => {
            let tsvet = LAMPOCHKI[i];
            // Стекло внизу картинки, сверху патрон: окрашено только стекло.
            let k = Kartinka::nova("veshchi/lampochka.png", x, y - storona * 0.2, storona * 0.78);
            svet(
                h,
                x,
                y + storona * 0.12,
                storona * (1.7 + 0.5 * svetit),
                tsvet.s_prozrachnostyu(vidno * (0.75 + 0.25 * svetit)),
            );
            let patron = 0.42;
            h.kartinka(&polovina(k, 0.0, patron).vidimost(vidno));
            h.kartinka(&polovina(k, patron, 1.0 - patron).tsvet(tsvet.s_prozrachnostyu(vidno)));
        }
    }
}

/// Часть картинки по высоте: от `ot` и `dolya` вниз, на том же месте, где она в целой.
fn polovina(k: Kartinka<'static>, ot: f32, dolya: f32) -> Kartinka<'static> {
    let (w, h) = super::razmer(k.kod);
    let vysota = k.shirina * h / w;
    Kartinka {
        y: k.y + vysota * (ot - 0.5),
        ..k
    }
    .opora(0.5, 0.0)
    .kusok([0.0, ot, 1.0, dolya])
}

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Uzor) {
    let chto = match k.kod {
        "belka-busy" => Chto::Yagody,
        "yozh-girlyanda" => Chto::Lampochki,
        _ => Chto::Nebo,
    };
    let n = p.nitka.len();
    let radost = k.radost();
    let mesto = |i: usize| {
        let (x, y) = super::v_tochkah(Uzor::mesto(i, n));
        // Готовая нитка качается волной.
        let volna = radost.map_or(0.0, |t| {
            14.0 * (t * 6.0 - i as f32 * 0.7).sin() * (1.0 - t / 2.0).max(0.0)
        });
        (x, y + volna)
    };
    nitka(h, chto, &(0..n).map(mesto).collect::<Vec<_>>());
    let na_nitke = 138.0;
    for i in 0..n {
        let (x, y) = mesto(i);
        let r = k.poyavlenie(i);
        if i < p.gotovo {
            let svetit = match radost {
                // Лампочки мигают по очереди.
                Some(t) => (t * 9.0 - i as f32).sin().max(0.0),
                None => 0.0,
            };
            // Только что повешенная чуть подпрыгивает.
            let nova = if i + 1 == p.gotovo {
                0.16 * (1.0 - plavno(k.uspeh / 0.35))
            } else {
                0.0
            };
            busina(
                h,
                chto,
                p.nitka[i],
                (x, y),
                na_nitke * r * (1.0 + nova),
                1.0,
                svetit,
            );
        } else {
            // Пустое место: следующее дышит, остальные ждут.
            let ochered = i == p.gotovo && p.polyot.is_none();
            let d = if ochered { dyhanie(k.vremya) } else { 0.0 };
            let krug = Kartinka::nova("obshchee/krug.png", x, y, (108.0 + 18.0 * d) * r);
            h.kartinka(&krug.vidimost(if ochered { 0.95 } else { 0.55 }));
        }
    }
    let doma = |i: usize| super::v_tochkah(p.mesto_vybora(i));
    for (i, &vid) in p.vybor.iter().enumerate() {
        let (x, y) = doma(i);
        let r = k.poyavlenie(i + 2);
        obshchee::ten(h, x, y + 118.0, 230.0 * r.min(1.0), 0.7);
        h.kartinka(&Kartinka::nova("obshchee/krug.png", x, y + 4.0, VYBOR_RAZMER as f32 * 1.09).k(r, r));
        // Улетевшая бусина из кружка не пропадает: их там много.
        busina(h, chto, vid, (x, y), 158.0 * r, 1.0, 0.0);
    }
    if let Some(polyot) = p.polyot {
        let kuda = mesto(p.gotovo.min(n.saturating_sub(1)));
        let ottuda = doma(polyot.otkuda);
        let vid = p.vybor[polyot.otkuda];
        let d = if polyot.verno {
            polyot.proshlo as f32 / LETIT as f32
        } else {
            0.86 * tuda_i_obratno(polyot.proshlo, TUDA_I_OBRATNO)
        };
        let t = poletom(ottuda, kuda, d, 70.0);
        busina(h, chto, vid, t, 158.0 + (na_nitke - 158.0) * plavno(d), 1.0, 0.0);
    }
    if k.uspeh < 0.8 && p.gotovo > 0 {
        let (x, y) = mesto(p.gotovo - 1);
        obshchee::bryzgi(h, x, y, 150.0, k.uspeh / 0.8);
    }
}

/// Нитка через все места, её концы уходят вверх к стенам.
fn nitka(h: &mut dyn Holst, chto: Chto, mesta: &[(f32, f32)]) {
    let (tsvet, tolshchina, vyshe) = match chto {
        Chto::Yagody => (Tsvet::rgb(150, 96, 48), 9.0, 0.0),
        Chto::Lampochki => (Tsvet::rgb(64, 58, 54), 11.0, 66.0),
        Chto::Nebo => (Tsvet::rgb(236, 220, 170), 8.0, 0.0),
    };
    let (Some(&perv), Some(&posl)) = (mesta.first(), mesta.last()) else {
        return;
    };
    let mut tochki = vec![(perv.0 - 118.0, perv.1 - 116.0)];
    tochki.extend(mesta);
    tochki.push((posl.0 + 118.0, posl.1 - 116.0));
    for para in tochki.windows(2) {
        // Между бусинами нитка чуть провисает.
        let (a, b) = ((para[0].0, para[0].1 - vyshe), (para[1].0, para[1].1 - vyshe));
        let provis = 12.0;
        let mut proshlaya = a;
        for i in 1..=6 {
            let d = i as f32 / 6.0;
            let (x, y) = super::mezhdu(a, b, d);
            let t = (x, y + provis * 4.0 * d * (1.0 - d));
            liniya(h, proshlaya, t, tolshchina, tsvet);
            proshlaya = t;
        }
    }
    for (x, y) in [tochki[0], tochki[tochki.len() - 1]] {
        h.kartinka(&Kartinka::nova("obshchee/zvezda.png", x, y - vyshe, 58.0).tsvet(BELYY));
    }
}
