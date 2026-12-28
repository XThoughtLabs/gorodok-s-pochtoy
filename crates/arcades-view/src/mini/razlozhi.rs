//! «Разложи»: предмет в середине, внизу коробки, миски или корзины с картинкой.

use super::{poletom, svet, tuda_i_obratno, veshch, Kadr};
use crate::holst::{Holst, Kartinka, BELYY};
use crate::obshchee::{self, plavno};
use arcades::mini::razlozhi::{Razlozhi, LETIT, PREDMET, TUDA_I_OBRATNO};

/// Предмет с лица, он же боком для полёта и вид коробки.
struct Nabor {
    predmety: [&'static str; 3],
    bokom: [&'static str; 3],
    /// Коробка целиком и её передняя стенка: вещи лежат между ними.
    korobka: [&'static str; 2],
    /// Ширина коробки, верх передней стенки и середина ярлыка по высоте от середины цели.
    shirina: f32,
    kray: f32,
    yarlyk: f32,
}

const GAYKI: Nabor = Nabor {
    predmety: ["veshchi/gayka.png", "veshchi/bolt.png", "veshchi/pruzhina.png"],
    bokom: [
        "veshchi/gayka-bok.png",
        "veshchi/bolt-shlyapka.png",
        "veshchi/pruzhina.png",
    ],
    korobka: ["veshchi/yashchik.png", "veshchi/yashchik-pered.png"],
    shirina: 350.0,
    kray: -18.0,
    yarlyk: 45.0,
};
const FRUKTY: Nabor = Nabor {
    predmety: ["veshchi/yabloko.png", "veshchi/grusha.png", "veshchi/apelsin.png"],
    bokom: [
        "veshchi/yabloko-bok.png",
        "veshchi/grusha-bok.png",
        "veshchi/apelsin.png",
    ],
    korobka: ["veshchi/miska.png", "veshchi/miska-pered.png"],
    shirina: 340.0,
    kray: 4.0,
    yarlyk: 46.0,
};
const IGRUSHKI: Nabor = Nabor {
    predmety: ["veshchi/mishka.png", "veshchi/myach.png", "veshchi/kubik.png"],
    bokom: [
        "veshchi/mishka-szadi.png",
        "veshchi/myach-bok.png",
        "veshchi/kubik-ugol.png",
    ],
    korobka: [
        "veshchi/korzina-igrushek.png",
        "veshchi/korzina-igrushek-pered.png",
    ],
    shirina: 350.0,
    kray: -38.0,
    yarlyk: 40.0,
};

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Razlozhi) {
    let nabor = match k.kod {
        "yozh-gayki" => &GAYKI,
        "kot-frukty" => &FRUKTY,
        _ => &IGRUSHKI,
    };
    let radost = k.radost();
    for (i, &vid) in p.korobki.iter().enumerate() {
        let vid = usize::from(vid) % 3;
        let (x, y) = super::v_tochkah(p.mesto(i));
        let r = k.poyavlenie(i);
        // Ребёнок нажал на предмет: коробки подпрыгивают, «положи сюда».
        let zovyot = p.sprosil.map_or(0.0, |n| {
            let t = n as f32 / 60.0 - 0.12 * i as f32;
            18.0 * (t * 9.0).sin().max(0.0) * (1.0 - t / 1.4).clamp(0.0, 1.0)
        });
        let rad = radost.map_or(0.0, |t| 14.0 * (t * 8.0 + i as f32).sin().abs());
        let y = y - zovyot - rad;
        obshchee::ten(h, x, y + 132.0 + zovyot + rad, 360.0, 0.9);
        let korobka = |kod| Kartinka::nova(kod, x, y + 10.0, nabor.shirina).k(r, r);
        h.kartinka(&korobka(nabor.korobka[0]));
        // Уложенное выглядывает из-за передней стенки. Третье лежит дальше, за двумя первыми.
        let est = usize::from(p.vnutri.get(i).copied().unwrap_or(0));
        for (j, dx, dy) in [(2, 0.0, -30.0), (0, -66.0, 0.0), (1, 66.0, 0.0)] {
            if j < est {
                h.kartinka(
                    &veshch(nabor.predmety[vid], x + dx, y + nabor.kray - 40.0 + dy, 132.0)
                        .ugol(0.25 * (dx / 66.0)),
                );
            }
        }
        h.kartinka(&korobka(nabor.korobka[1]));
        // Ярлык: у миски его нет на самой картинке, поэтому кружок рисуем всем.
        h.kartinka(&Kartinka::nova("obshchee/krug.png", x, y + nabor.yarlyk, 142.0).k(r, r));
        h.kartinka(&veshch(nabor.predmety[vid], x, y + nabor.yarlyk - 3.0, 92.0).k(r, r));
    }
    let Some(vid) = p.predmet().map(|v| usize::from(v) % 3) else {
        return;
    };
    let doma = super::v_tochkah(PREDMET);
    if let Some(polyot) = p.polyot {
        let (x, y) = super::v_tochkah(p.mesto(polyot.korobka));
        let ottuda = super::v_tochkah(polyot.otkuda);
        let v_korobku = (x, y + nabor.kray - 44.0);
        let (mesto, d) = if polyot.verno {
            let d = polyot.proshlo as f32 / LETIT as f32;
            (poletom(ottuda, v_korobku, d, 90.0), d)
        } else {
            // Не туда: коснулся края и вернулся домой.
            let d = tuda_i_obratno(polyot.proshlo, TUDA_I_OBRATNO);
            let nazad = polyot.proshlo * 2 > TUDA_I_OBRATNO;
            (
                poletom(if nazad { doma } else { ottuda }, v_korobku, d, 90.0),
                0.0,
            )
        };
        // В полёте предмет поворачивается другим боком.
        let kod = if polyot.verno && (0.3..0.7).contains(&d) {
            nabor.bokom[vid]
        } else {
            nabor.predmety[vid]
        };
        h.kartinka(&veshch(kod, mesto.0, mesto.1, 210.0 - 80.0 * plavno(d)).ugol(0.6 * d));
        return;
    }
    // Следующий предмет выскакивает, когда прежний уложен.
    let r = obshchee::vyskok(k.uspeh.min(k.poyavilos) / 0.4);
    if let Some((x, y)) = p.nesut {
        obshchee::ten(h, x as f32, y as f32 + 130.0, 190.0, 0.5);
        h.kartinka(&veshch(nabor.predmety[vid], x as f32, y as f32, 232.0));
        return;
    }
    let (x, y) = doma;
    svet(h, x, y, 520.0, BELYY.s_prozrachnostyu(0.8));
    let kachaet = 6.0 * (k.vremya * 2.0).sin();
    let vzdrognul = p.sprosil.map_or(0.0, |n| super::net(40u32.saturating_sub(n), 40));
    obshchee::ten(h, x, y + 132.0, 200.0 * r, 0.6);
    h.kartinka(
        &veshch(nabor.predmety[vid], x, y + kachaet, 216.0)
            .k(r, r)
            .ugol(vzdrognul),
    );
}
