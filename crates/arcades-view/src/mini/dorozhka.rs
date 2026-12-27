//! «Веди»: улитка по дорожке домой, шарик по трубе, линия от звезды к звезде.

use super::{kruzhok, liniya, svet, veshch, Kadr};
use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, dyhanie, plavno, vyskok};
use arcades::mini::dorozhka::{Dorozhka, Uzel};

pub(super) fn narisovat(h: &mut dyn Holst, k: &Kadr, p: &Dorozhka) {
    match k.kod {
        "enot-ulitka" => ulitka(h, k, p),
        "yozh-truby" => truby(h, k, p),
        _ => zvyozdy(h, k, p),
    }
}

fn tochka(u: &Uzel) -> (f32, f32) {
    (u.x as f32, u.y as f32)
}

/// Все отрезки дороги: каждый один раз.
fn otrezki(p: &Dorozhka) -> impl Iterator<Item = (&Uzel, &Uzel)> {
    let ot_uzla = |(i, u): (usize, &'_ Uzel)| -> Vec<(usize, usize)> {
        u.sosedi.iter().filter(|&&s| s > i).map(|&s| (i, s)).collect()
    };
    p.uzly
        .iter()
        .enumerate()
        .flat_map(ot_uzla)
        .map(|(a, b)| (&p.uzly[a], &p.uzly[b]))
}

/// Полоса по всей дороге с круглыми поворотами.
fn polosa(h: &mut dyn Holst, p: &Dorozhka, shirina: f32, tsvet: Tsvet, sdvig: (f32, f32)) {
    let t = |u: &Uzel| (u.x as f32 + sdvig.0, u.y as f32 + sdvig.1);
    for u in &p.uzly {
        // На прямой хватает линий, кружок нужен на повороте и на конце.
        if u.tochka || p.gladko() {
            kruzhok(h, t(u), shirina, tsvet);
        }
    }
    for (a, b) in otrezki(p) {
        liniya(h, t(a), t(b), shirina, tsvet);
    }
}

fn proyden(p: &Dorozhka, u: &Uzel) -> bool {
    u.doroga && u.do_kontsa >= p.dalshe_vsego
}

/// Куда смотрит тот, кого ведут: вправо или влево.
fn vpravo(p: &Dorozhka) -> bool {
    let tut = &p.uzly[p.gde];
    let vperyod = tut
        .sosedi
        .iter()
        .map(|&s| &p.uzly[s])
        .filter(|u| u.do_kontsa < tut.do_kontsa);
    // Смотрим на несколько точек вперёд, чтобы на изгибе не вертеться.
    let mut dalshe = vperyod.min_by_key(|u| u.do_kontsa);
    for _ in 0..3 {
        let Some(d) = dalshe else { break };
        let sleduyushchiy = d
            .sosedi
            .iter()
            .map(|&s| &p.uzly[s])
            .find(|u| u.do_kontsa < d.do_kontsa);
        if sleduyushchiy.is_none() {
            break;
        }
        dalshe = sleduyushchiy;
    }
    dalshe.is_none_or(|d| d.x >= tut.x)
}

/// Цветы и грибы стоят на лужайке там, где нет дорожки.
const NA_LUZHAYKE: [(f32, f32); 12] = [
    (520.0, 460.0),
    (1180.0, 330.0),
    (830.0, 860.0),
    (300.0, 520.0),
    (1130.0, 640.0),
    (560.0, 830.0),
    (1000.0, 1010.0),
    (820.0, 460.0),
    (330.0, 720.0),
    (1400.0, 360.0),
    (640.0, 1010.0),
    (1080.0, 900.0),
];

fn ulitka(h: &mut dyn Holst, k: &Kadr, p: &Dorozhka) {
    let daleko = |(x, y): (f32, f32)| {
        let ryadom = |u: &Uzel| (u.x as f32 - x).hypot(u.y as f32 - y) < 145.0;
        !p.uzly.iter().any(ryadom)
    };
    for (i, &(x, y)) in NA_LUZHAYKE.iter().enumerate().filter(|(_, m)| daleko(**m)) {
        let kod = if i % 3 == 2 {
            "veshchi/grib.png"
        } else {
            "veshchi/romashka.png"
        };
        obshchee::ten(h, x, y + 38.0, 100.0, 0.5);
        h.kartinka(&veshch(kod, x, y, 84.0 + 12.0 * (i % 2) as f32).ugol(0.06 * (k.vremya + i as f32).sin()));
    }
    // Песчаная дорожка с тёмным краем, пройденное блестит.
    polosa(h, p, 142.0, Tsvet::rgb(150, 112, 62), (0.0, 4.0));
    polosa(h, p, 124.0, Tsvet::rgb(238, 208, 150), (0.0, 0.0));
    let sled = Tsvet::rgb(255, 250, 226).s_prozrachnostyu(0.85);
    for (a, b) in otrezki(p).filter(|(a, b)| proyden(p, a) && proyden(p, b)) {
        liniya(h, tochka(a), tochka(b), 46.0, sled);
        kruzhok(h, tochka(b), 46.0, sled);
    }
    let radost = k.radost();
    let (dx, dy) = tochka(&p.uzly[p.konets]);
    let rad = radost.map_or(0.0, |t| 0.08 * (t * 9.0).sin().abs() * (1.0 - t / 2.0).max(0.0));
    let blizko = 1.0 - (p.uzly[p.gde].do_kontsa as f32 / 12.0).min(1.0);
    svet(
        h,
        dx,
        dy - 40.0,
        380.0 + 40.0 * dyhanie(k.vremya * 0.6),
        Tsvet::rgb(255, 244, 170).s_prozrachnostyu(0.6 + 0.4 * blizko),
    );
    obshchee::ten(h, dx, dy + 46.0, 220.0, 0.9);
    let domik = Kartinka::nova("veshchi/domik-ulitki.png", dx, dy + 56.0, 200.0).opora(0.5, 1.0);
    h.kartinka(&domik.k(1.0 + rad, 1.0 - rad));
    let (x, y) = tochka(&p.uzly[p.gde]);
    // Ползёт толчками, пока её ведут.
    let polzyot = if p.palets.is_some() {
        0.05 * (k.vremya * 9.0).sin()
    } else {
        0.0
    };
    let storona = if vpravo(p) { 1.0 } else { -1.0 };
    let r = k.poyavlenie(1);
    // Дома улитка подпрыгивает у двери.
    let skok = radost.map_or(0.0, |t| 26.0 * (t * 7.0).sin().abs() * (1.0 - t / 2.0).max(0.0));
    let x = x - radost.map_or(0.0, |t| 90.0 * plavno(t * 2.0));
    obshchee::ten(h, x, y + 34.0, 170.0, 0.8);
    h.kartinka(
        &veshch("veshchi/ulitka.png", x, y + 40.0 - skok, 168.0)
            .opora(0.5, 1.0)
            .k(storona * r * (1.0 + polzyot), r * (1.0 - polzyot)),
    );
}

fn truby(h: &mut dyn Holst, k: &Kadr, p: &Dorozhka) {
    // Медная труба с прорезью: видно, где катится шарик.
    polosa(
        h,
        p,
        122.0,
        Tsvet::rgb(74, 40, 22).s_prozrachnostyu(0.35),
        (8.0, 14.0),
    );
    polosa(h, p, 116.0, Tsvet::rgb(92, 48, 26), (0.0, 0.0));
    polosa(h, p, 104.0, Tsvet::rgb(196, 112, 66), (0.0, 0.0));
    polosa(h, p, 90.0, Tsvet::rgb(236, 160, 108), (-3.0, -4.0));
    polosa(h, p, 78.0, Tsvet::rgb(196, 112, 66), (0.0, 0.0));
    polosa(h, p, 66.0, Tsvet::rgb(62, 34, 22), (0.0, 0.0));
    let sled = Tsvet::rgb(255, 214, 140).s_prozrachnostyu(0.5);
    for (a, b) in otrezki(p).filter(|(a, b)| proyden(p, a) && proyden(p, b)) {
        liniya(h, tochka(a), tochka(b), 26.0, sled);
    }
    let radost = k.radost();
    let (kx, ky) = tochka(&p.uzly[p.konets]);
    let zvenit = radost.is_some_and(|t| t < 1.6);
    svet(
        h,
        kx,
        ky,
        360.0 + 40.0 * dyhanie(k.vremya * 0.6),
        Tsvet::rgb(255, 240, 160).s_prozrachnostyu(0.7),
    );
    let kolokolchik = if zvenit {
        "veshchi/kolokolchik-zvenit.png"
    } else {
        "veshchi/kolokolchik.png"
    };
    let kachaet = if zvenit {
        0.3 * (k.vremya * 14.0).sin()
    } else {
        0.0
    };
    h.kartinka(
        &veshch(kolokolchik, kx, ky - 70.0, 190.0)
            .opora(0.5, 0.1)
            .ugol(kachaet),
    );
    // Шарик катится: поворот по пройденному пути.
    let (x, y) = tochka(&p.uzly[p.gde]);
    let put = p.uzly[0].do_kontsa.abs_diff(p.uzly[p.gde].do_kontsa) as f32;
    let r = k.poyavlenie(1);
    let nachalo = tochka(&p.uzly[0]);
    let storona = if vpravo(p) { 1.0 } else { -1.0 };
    if radost.is_none() || !zvenit {
        h.kartinka(
            &veshch("veshchi/sharik.png", x, y, 84.0)
                .k(r, r)
                .ugol(storona * put * 0.95),
        );
    } else {
        h.kartinka(&veshch("veshchi/sharik.png", x, y + 96.0, 84.0));
    }
    // Воронка в начале: шарик выкатывается из-под неё.
    h.kartinka(&Kartinka::nova("veshchi/voronka.png", nachalo.0, nachalo.1 - 24.0, 150.0).opora(0.5, 1.0));
}

/// Что нарисовалось звёздами: картинка, её середина, размер и поворот. Меньше нуля
/// размер у той, что смотрит в другую сторону.
const SOZVEZDIYA: [(&str, f32, f32, f32, f32); 3] = [
    ("veshchi/domik.png", 810.0, 600.0, 620.0, 0.0),
    ("veshchi/kovshik.png", 905.0, 745.0, -760.0, 0.12),
    ("veshchi/mishka.png", 795.0, 650.0, 720.0, 0.0),
];

fn zvyozdy(h: &mut dyn Holst, k: &Kadr, p: &Dorozhka) {
    let radost = k.radost();
    if let Some(t) = radost {
        // Созвездие оживает: сквозь линии проступает картинка.
        let (kod, x, y, storona, ugol) = SOZVEZDIYA[k.kon().min(2)];
        let vidno = 0.85 * plavno(t * 1.6);
        svet(
            h,
            x,
            y,
            storona.abs() * 1.8,
            Tsvet::rgb(214, 228, 255).s_prozrachnostyu(0.9 * vidno),
        );
        h.kartinka(
            &veshch(kod, x, y, storona.abs())
                .k(storona.signum(), 1.0)
                .ugol(ugol)
                .vidimost(vidno),
        );
    }
    // Ещё не пройденное: редкие точки. Пройденное: яркая линия.
    for (i, u) in p.uzly.iter().enumerate() {
        if !proyden(p, u) && !i.is_multiple_of(2) {
            kruzhok(
                h,
                tochka(u),
                13.0,
                Tsvet::rgb(200, 214, 255).s_prozrachnostyu(0.75),
            );
        }
    }
    for (a, b) in otrezki(p).filter(|(a, b)| proyden(p, a) && proyden(p, b)) {
        liniya(
            h,
            tochka(a),
            tochka(b),
            34.0,
            Tsvet::rgb(255, 226, 130).s_prozrachnostyu(0.3),
        );
        liniya(h, tochka(a), tochka(b), 13.0, Tsvet::rgb(255, 240, 180));
    }
    // Следующая звезда зовёт.
    let sleduyushchaya = p
        .uzly
        .iter()
        .filter(|u| u.tochka && u.doroga && u.do_kontsa < p.dalshe_vsego)
        .max_by_key(|u| u.do_kontsa)
        .map(|u| u.do_kontsa);
    let mut n = 0;
    for u in p.uzly.iter().filter(|u| u.tochka) {
        let (x, y) = tochka(u);
        let gorit = proyden(p, u);
        let zovyot = sleduyushchaya == Some(u.do_kontsa) && radost.is_none();
        let d = if zovyot { dyhanie(k.vremya) } else { 0.0 };
        let r = k.poyavlenie(n) * (1.0 + 0.2 * d);
        n += 1;
        let sila = if gorit { 1.0 } else { 0.45 + 0.4 * d };
        svet(
            h,
            x,
            y,
            250.0 * r,
            Tsvet::rgb(255, 236, 150).s_prozrachnostyu(sila),
        );
        let t = if gorit { BELYY } else { Tsvet::rgb(206, 214, 240) };
        let storona = if gorit { 104.0 } else { 88.0 };
        let kachaet = 0.12 * (k.vremya * 1.4 + n as f32).sin();
        h.kartinka(
            &veshch("veshchi/zvezda.png", x, y, storona)
                .k(r, r)
                .ugol(kachaet)
                .tsvet(t),
        );
    }
    // Огонёк под пальцем.
    if radost.is_none() {
        let (x, y) = tochka(&p.uzly[p.gde]);
        let r = vyskok(k.poyavilos / 0.5);
        svet(h, x, y, 210.0 * r, BELYY);
        kruzhok(h, (x, y), 40.0 * r, BELYY);
    }
}
