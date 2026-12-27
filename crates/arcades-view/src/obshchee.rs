//! Общие части сцен: подсказка, счёт, похвала, кнопка «назад», герой.

use crate::holst::{Holst, Kartinka, Kukla, Tsvet};
use crate::resursy::kukla_dvizheniya;
use contract::Shape;

/// Кнопка «назад» пробного запуска: круг в левом верхнем углу безопасной области.
pub const NAZAD_X: f32 = 340.0;
pub const NAZAD_Y: f32 = 80.0;
pub const NAZAD_R: f32 = 80.0;

/// Плавный ход от 0 до 1: мягко трогается и мягко останавливается.
pub fn plavno(dolya: f32) -> f32 {
    let t = dolya.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Плавное «дыхание» от 0 до 1, один раз в секунду с небольшим.
pub fn dyhanie(vremya: f32) -> f32 {
    0.5 + 0.5 * (vremya * 5.0).sin()
}

/// Высота, с которой прямоугольная цель это уже дорожка, а не предмет.
const DOROZHKA: i32 = 400;

/// Подсказка: сияние вокруг цели и рука, которая на неё нажимает. Сама цель
/// остаётся открытой: по её виду ребёнок и узнаёт, что нажимать.
pub fn podskazka(h: &mut dyn Holst, tsel: &Shape, vremya: f32) {
    let d = dyhanie(vremya);
    match *tsel {
        Shape::Rect { h: vysota, .. } if vysota >= DOROZHKA => {
            let (x, y) = konchik_paltsa(tsel, 0.0);
            h.kartinka(
                &Kartinka::nova("obshchee/svet.png", x, y, 380.0 + 60.0 * d)
                    .k(1.0, 0.8)
                    .vidimost(0.6 + 0.3 * d),
            );
        }
        _ => {
            let (x, y, w, vysota) = tsel.bounds();
            // На картинке белое кольцо радиусом 176 из 420.
            let shirina = (w.max(vysota) as f32 / 2.0 + 8.0 + 14.0 * d) * 420.0 / 176.0;
            let (cx, cy) = (x as f32 + w as f32 / 2.0, y as f32 + vysota as f32 / 2.0);
            h.kartinka(&Kartinka::nova("obshchee/koltso.png", cx, cy, shirina).vidimost(0.65 + 0.35 * d));
        }
    }
    ruka_podskazki(h, tsel, vremya);
}

/// Куда показывает палец. `otvedena`: насколько рука отведена от цели.
fn konchik_paltsa(tsel: &Shape, otvedena: f32) -> (f32, f32) {
    match *tsel {
        // Высокая дорожка: палец стучит у самого пола и не закрывает орех.
        Shape::Rect { x, y, w, h } if h >= DOROZHKA => {
            ((x + w / 2) as f32, y as f32 + h as f32 * 0.86 - 45.0 * otvedena)
        }
        Shape::Rect { x, y, w, .. } => ((x + w / 2) as f32, y as f32 + 24.0 - 45.0 * otvedena),
        // Наверху кнопка «назад» и счёт, поэтому к высокой цели рука тянется снизу.
        Shape::Circle { cx, cy, r } if cy < 540 => (cx as f32, (cy + r) as f32 - 24.0 + 45.0 * otvedena),
        Shape::Circle { cx, cy, r } => (cx as f32, (cy - r) as f32 + 24.0 - 45.0 * otvedena),
    }
}

/// Рука подсказки: кончик пальца касается края цели и отходит.
pub fn ruka_podskazki(h: &mut dyn Holst, tsel: &Shape, vremya: f32) {
    let snizu = matches!(*tsel, Shape::Circle { cy, .. } if cy < 540);
    let (x, y) = konchik_paltsa(tsel, dyhanie(vremya));
    h.kartinka(
        &Kartinka::nova("obshchee/ruka.png", x, y, 150.0)
            .opora(0.57, 0.97)
            .k(1.0, if snizu { -1.0 } else { 1.0 }),
    );
}

/// С такой скоростью рука подсказки ведёт палец, точек в секунду.
const RUKA_VEDYOT: f32 = 420.0;

/// Рука подсказки ведёт палец по дороге из нескольких точек: появилась, прошла, растаяла
/// и начинает снова.
pub fn ruka_po_doroge(h: &mut dyn Holst, doroga: &[(i32, i32)], vremya: f32) {
    let tochki: Vec<(f32, f32)> = doroga.iter().map(|&(x, y)| (x as f32, y as f32)).collect();
    let dlina = |i: usize| (tochki[i + 1].0 - tochki[i].0).hypot(tochki[i + 1].1 - tochki[i].1);
    let vsego: f32 = (0..tochki.len().saturating_sub(1)).map(dlina).sum();
    if vsego < 1.0 {
        return;
    }
    const PERED: f32 = 0.35;
    const POSLE: f32 = 0.5;
    let idyot = (vsego / RUKA_VEDYOT).max(0.8);
    let t = vremya.rem_euclid(PERED + idyot + POSLE);
    let mut ostalos = plavno((t - PERED) / idyot) * vsego;
    let mut i = 0;
    while i + 2 < tochki.len() && ostalos > dlina(i) {
        ostalos -= dlina(i);
        i += 1;
    }
    let dolya = (ostalos / dlina(i).max(1.0)).min(1.0);
    let x = tochki[i].0 + (tochki[i + 1].0 - tochki[i].0) * dolya;
    let y = tochki[i].1 + (tochki[i + 1].1 - tochki[i].1) * dolya;
    let vidno = (t / PERED)
        .min((PERED + idyot + POSLE - t) / POSLE)
        .clamp(0.0, 1.0);
    h.kartinka(&Kartinka::nova("obshchee/svet.png", x, y, 210.0).vidimost(0.8 * vidno));
    // Пока рука ведёт, палец прижат; до и после он чуть приподнят.
    let prizhat = ((t / PERED).min((PERED + idyot + POSLE - t) / POSLE)).clamp(0.0, 1.0);
    let y = y - 26.0 * (1.0 - prizhat);
    // К нижнему краю рука тянется сверху, к верхнему снизу: так она вся видна.
    let snizu = y < 400.0;
    h.kartinka(
        &Kartinka::nova("obshchee/ruka.png", x, y, 150.0)
            .opora(0.57, 0.97)
            .k(1.0, if snizu { -1.0 } else { 1.0 })
            .vidimost(vidno),
    );
}

/// Середина счёта по высоте.
pub const SCHYOT_Y: f32 = 88.0;

/// Где стоит значок счёта номер `i` из `vsego`: в ряд по верху, по середине.
pub fn mesto_schyota(i: u32, vsego: u32) -> (f32, f32) {
    let shag = (960.0 / vsego.max(1) as f32).min(112.0);
    let nachalo = 960.0 - shag * (vsego.saturating_sub(1)) as f32 / 2.0;
    (nachalo + shag * i as f32, SCHYOT_Y)
}

/// Табличка счёта и значки на ней: полученные цветные, остальные тенью.
/// `kod`: картинка значка по его номеру, `tsvet`: оттенок полученных,
/// `popalo`: сколько секунд назад появился последний значок, он выскакивает.
pub fn schyot<'a>(
    h: &mut dyn Holst,
    est: u32,
    vsego: u32,
    shirina: f32,
    tsvet: Tsvet,
    popalo: f32,
    kod: impl Fn(u32) -> &'a str,
) {
    let (x0, y) = mesto_schyota(0, vsego);
    let (x1, _) = mesto_schyota(vsego.saturating_sub(1), vsego);
    // Картинка таблички 220 на 120: края по 60 точек остаются круглыми.
    let kray = 60.0 / 220.0;
    let (levo, pravo) = (x0 - 72.0, x1 + 72.0);
    let doska = Kartinka::nova("obshchee/schyot.png", levo, y, 220.0);
    h.kartinka(&doska.opora(0.0, 0.5).kusok([0.0, 0.0, kray, 1.0]));
    let seredina = (pravo - levo - 120.0).max(0.0);
    h.kartinka(
        &Kartinka {
            x: levo + 60.0,
            ..doska
        }
        .opora(0.0, 0.5)
        .kusok([kray, 0.0, 1.0 - 2.0 * kray, 1.0])
        .k(seredina / 100.0, 1.0),
    );
    h.kartinka(
        &Kartinka { x: pravo, ..doska }
            .opora(1.0, 0.5)
            .kusok([1.0 - kray, 0.0, kray, 1.0]),
    );
    for i in 0..vsego {
        let (x, y) = mesto_schyota(i, vsego);
        let znachok = Kartinka::nova(kod(i), x, y, shirina);
        if i < est {
            let k = if i + 1 == est { vyskok(popalo / 0.45) } else { 1.0 };
            h.kartinka(&znachok.k(k, k).tsvet(tsvet));
        } else {
            h.kartinka(&znachok.tsvet(Tsvet::rgb(120, 80, 40).s_prozrachnostyu(0.28)));
        }
    }
}

/// Появление с перехлёстом: от 0 чуть дальше 1 и обратно к 1.
pub fn vyskok(dolya: f32) -> f32 {
    let t = dolya.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}

/// Кнопка «назад».
pub fn knopka_nazad(h: &mut dyn Holst) {
    // На картинке круг шириной 200 из 220 и тень под ним.
    h.kartinka(&Kartinka::nova(
        "obshchee/knopka-nazad.png",
        NAZAD_X,
        NAZAD_Y + 4.0,
        NAZAD_R * 2.0 * 1.09,
    ));
}

/// Игра стоит: окно было не активным. Картинка темнеет, посередине кнопка
/// «играть», продолжает любое касание.
pub fn pauza(h: &mut dyn Holst) {
    zatemnit(h, 0.4);
    h.kartinka(&Kartinka::nova("obshchee/knopka-igrat.png", 960.0, 545.0, 330.0));
}

/// Тёплая темнота поверх всего холста.
pub fn zatemnit(h: &mut dyn Holst, sila: f32) {
    h.pryamougolnik(
        0.0,
        0.0,
        1920.0,
        1080.0,
        Tsvet::rgb(60, 34, 14).s_prozrachnostyu(sila),
    );
}

/// Тень на полу под предметом. `sila`: насколько он близко к полу, от 0 до 1.
pub fn ten(h: &mut dyn Holst, x: f32, y: f32, shirina: f32, sila: f32) {
    h.kartinka(&Kartinka::nova("obshchee/ten.png", x, y, shirina).vidimost(sila));
}

/// Маленькие звёздочки разлетаются из точки. `dolya`: от 0 до 1.
pub fn bryzgi(h: &mut dyn Holst, x: f32, y: f32, razmah: f32, dolya: f32) {
    if !(0.0..1.0).contains(&dolya) {
        return;
    }
    for i in 0..8u8 {
        let ugol = f32::from(i) * std::f32::consts::TAU / 8.0 + 0.3;
        let r = razmah * (1.0 - (1.0 - dolya) * (1.0 - dolya)) * if i % 2 == 0 { 1.0 } else { 0.7 };
        let razmer = 46.0 * (1.0 - dolya * 0.6);
        h.kartinka(
            &Kartinka::nova(
                "obshchee/zvezda.png",
                x + r * ugol.cos(),
                y + r * ugol.sin(),
                razmer,
            )
            .ugol(dolya * 3.0 + f32::from(i))
            .vidimost((1.0 - dolya) * 1.6),
        );
    }
}

/// Похвала в конце: три звезды выскакивают по очереди и покачиваются, за ними
/// лучи, сверху падают звёздочки. `proshlo`: секунд с конца игры.
pub fn pohvala(h: &mut dyn Holst, proshlo: f32) {
    let poyavlenie = (proshlo / 0.5).clamp(0.0, 1.0);
    zatemnit(h, 0.3 * poyavlenie);
    h.kartinka(
        &Kartinka::nova("obshchee/luchi.png", 960.0, 430.0, 1500.0)
            .ugol(proshlo * 0.25)
            .vidimost(poyavlenie),
    );
    for i in 0..18u16 {
        let f = f32::from(i);
        // Каждая падает со своей скоростью и начинает сверху снова.
        let y = (proshlo * (150.0 + 13.0 * (f * 5.0 % 7.0)) + f * 173.0) % 1240.0 - 80.0;
        let x = 60.0 + f * 106.0 + 30.0 * (proshlo * 1.3 + f).sin();
        let cvet = [
            Tsvet::rgb(255, 255, 255),
            Tsvet::rgb(255, 170, 170),
            Tsvet::rgb(170, 215, 255),
            Tsvet::rgb(180, 240, 170),
        ][usize::from(i) % 4];
        h.kartinka(
            &Kartinka::nova("obshchee/zvezda.png", x, y, 44.0)
                .ugol(proshlo * 1.5 + f)
                .tsvet(cvet.s_prozrachnostyu(0.9 * poyavlenie)),
        );
    }
    for (i, (x, y, razmer)) in [
        (690.0, 480.0, 250.0),
        (960.0, 400.0, 340.0),
        (1230.0, 480.0, 250.0f32),
    ]
    .into_iter()
    .enumerate()
    {
        let f = i as f32;
        let k = vyskok((proshlo - 0.15 - 0.22 * f) / 0.5);
        if proshlo > 0.15 + 0.22 * f {
            h.kartinka(
                &Kartinka::nova(
                    "obshchee/zvezda.png",
                    x,
                    y + 12.0 * (proshlo * 2.0 + f).sin(),
                    razmer,
                )
                .k(k, k)
                .ugol((f - 1.0) * 0.2 + 0.06 * (proshlo * 1.7 + f).sin()),
            );
        }
    }
}

/// Герой на сцене: помнит, какое движение идёт и сколько уже.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geroy {
    imya: &'static str,
    dvizhenie: &'static str,
    vremya: f32,
}

impl Geroy {
    /// Спокойно стоит, дышит и моргает.
    pub const STOIT: &'static str = "dyshit-morgaet";
    pub const RAD: &'static str = "raduetsya";
    pub const MASHET: &'static str = "mashet";
    pub const GOVORIT: &'static str = "govorit";
    pub const IDYOT: &'static str = "idyot";

    pub fn novyy(imya: &'static str) -> Self {
        Geroy {
            imya,
            dvizhenie: Self::STOIT,
            vremya: 0.0,
        }
    }

    /// Герой в этом движении, и оно идёт уже `vremya` секунд.
    pub fn v_dvizhenii(self, dvizhenie: &'static str, vremya: f32) -> Self {
        Geroy {
            dvizhenie,
            vremya,
            ..self
        }
    }

    pub fn dvizhenie(&self) -> &'static str {
        self.dvizhenie
    }

    pub fn vremya(&self) -> f32 {
        self.vremya
    }

    /// Новое движение начинается с начала, прежнее продолжается.
    pub fn delaet(&mut self, dvizhenie: &'static str, dt: f32) {
        if self.dvizhenie == dvizhenie {
            self.vremya += dt.max(0.0);
        } else {
            self.dvizhenie = dvizhenie;
            self.vremya = 0.0;
        }
    }

    pub fn narisovat(&self, h: &mut dyn Holst, x: f32, y: f32, k: f32, zerkalno: bool) {
        self.narisovat_vidno(h, x, y, k, zerkalno, 1.0);
    }

    /// То же, но герой может быть полупрозрачным.
    pub fn narisovat_vidno(&self, h: &mut dyn Holst, x: f32, y: f32, k: f32, zerkalno: bool, vidimost: f32) {
        h.kukla(&Kukla {
            geroy: kukla_dvizheniya(self.imya, self.dvizhenie),
            dvizhenie: self.dvizhenie,
            vremya: self.vremya,
            x,
            y,
            k,
            zerkalno,
            vidimost: vidimost.clamp(0.0, 1.0),
        });
    }
}

/// Тишина перед подсказкой: 8 секунд без касаний.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tishina {
    sekund: f32,
}

impl Tishina {
    pub const DO_PODSKAZKI: f32 = 8.0;

    pub fn kadr(&mut self, dt: f32) {
        self.sekund += dt;
    }

    pub fn kasanie(&mut self) {
        self.sekund = 0.0;
    }

    pub fn pora_podskazat(&self) -> bool {
        self.sekund >= Self::DO_PODSKAZKI
    }
}
