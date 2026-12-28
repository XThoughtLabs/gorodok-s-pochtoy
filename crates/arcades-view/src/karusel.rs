//! Сцена «Заведи карусель»: ёж в мастерской, рядом карусель с заводным ключом.

use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, dyhanie, Geroy};
use arcades::karusel::{Faza, Vid, KLYUCH_X, KLYUCH_Y, KRUG};
use std::f32::consts::{PI, TAU};

/// Ось карусели на холсте и верх её картинки.
const OS_X: f32 = 1130.0;
const VERH_Y: f32 = 165.0;
const KARUSEL: f32 = 884.0;
/// Круг, по которому едут лошадки: середина ниже верха картинки и полуоси.
const PLOSHCHADKA_Y: f32 = 569.0;
const RX: f32 = 250.0;
const RY: f32 = 62.0;
/// Нижний край крыши, по нему бегут огоньки.
const KRAY_Y: f32 = 292.0;
const KRAY_RX: f32 = 338.0;
const KRAY_RY: f32 = 42.0;
const OGONKOV: u8 = 14;

/// Ёж стоит боком и держит ключ обеими лапами, стержень ключа входит в
/// середину шестерёнки.
const YOZH: (f32, f32) = (599.0, 1050.0);
const YOZH_K: f32 = 0.98;
/// Ось ключа от ступней ежа, в точках холста.
pub const OS_KLYUCHA: (f32, f32) = (162.5 * YOZH_K, -219.0 * YOZH_K);
const SHESTERENKA: f32 = 372.0;
/// За сколько секунд ёж поворачивает ключ и перехватывает его.
const POVOROT: f32 = 0.55;
/// В движении «крутит ключ» работа идёт между этими секундами, остальное покой.
const RABOTA: (f32, f32) = (0.4, 2.2);
/// Ёж держит ключ и ждёт; крутит; отпустил, и ключ виден без него.
const DERZHIT: &str = "derzhit-klyuch";
const KRUTIT: &str = "krutit-klyuch";
const KLYUCH_ODIN: &str = "krutit-klyuch-odin";

/// Лошадки одной породы, но разной масти.
const MASTI: [Tsvet; 4] = [
    Tsvet::rgb(255, 255, 255),
    Tsvet::rgb(255, 208, 160),
    Tsvet::rgb(190, 212, 255),
    Tsvet::rgb(255, 190, 204),
];

/// То, что сцена помнит сама для плавности. На игру не влияет.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stsena {
    yozh: Geroy,
    /// Сколько поворотов ключа ёж уже показал; дробная часть это поворот в работе.
    klyuch: f32,
    /// Сколько карусель прокатилась после конца игры, в кругах, и с какой скоростью.
    dokat: f32,
    skorost: f32,
    sobrano: u32,
    /// Сколько секунд назад закончен последний круг.
    krug_nazad: f32,
    /// Сколько секунд назад повернули ключ.
    povorot_nazad: f32,
    povorotov: u32,
}

impl Default for Stsena {
    fn default() -> Self {
        Stsena {
            yozh: Geroy::novyy("yozh").v_dvizhenii(DERZHIT, 0.0),
            klyuch: 0.0,
            dokat: 0.0,
            skorost: 0.0,
            sobrano: 0,
            krug_nazad: 60.0,
            povorot_nazad: 60.0,
            povorotov: 0,
        }
    }
}

impl Stsena {
    pub fn obnovit(&mut self, v: &Vid, dt: f32) {
        let dt = dt.max(0.0);
        if v.povorotov < self.povorotov {
            // Началась новая игра.
            *self = Self::default();
        }
        self.krug_nazad += dt;
        self.povorot_nazad += dt;
        if v.sobrano != self.sobrano {
            self.sobrano = v.sobrano;
            self.krug_nazad = 0.0;
        }
        if v.povorotov != self.povorotov {
            self.povorotov = v.povorotov;
            self.povorot_nazad = 0.0;
        }
        // Ёж догоняет нажатия: при частых ударах крутит быстрее.
        let ostalos = v.povorotov as f32 - self.klyuch;
        self.klyuch += (ostalos * dt * 4.0).max(dt / POVOROT).min(ostalos.max(0.0));
        let polnaya = v.skorost as f32 / KRUG as f32 * 60.0;
        if v.faza == Faza::Konets {
            // Игра пройдена, а карусель ещё катится и плавно останавливается.
            self.dokat += self.skorost * dt;
            self.skorost = (self.skorost - 0.03 * dt).max(0.0);
        } else {
            self.dokat = 0.0;
            self.skorost = polnaya;
        }
        let povorot = self.klyuch.fract();
        if povorot > 0.0 {
            let (s, po) = RABOTA;
            self.yozh = self.yozh.v_dvizhenii(KRUTIT, s + (po - s) * povorot);
        } else if v.faza == Faza::Konets {
            self.yozh.delaet(Geroy::RAD, dt);
        } else {
            self.yozh.delaet(DERZHIT, dt);
        }
    }

    pub fn narisovat(&self, h: &mut dyn Holst, v: &Vid, vremya: f32) {
        h.kartinka(&Kartinka::fon("karusel/fon.jpg"));
        obshchee::schyot(h, v.sobrano, v.krugov, 92.0, BELYY, self.krug_nazad, |_| {
            "karusel/loshadka-bok.png"
        });
        let krugov = v.put as f32 / KRUG as f32 + self.dokat;
        karusel(h, OS_X, VERH_Y, krugov, v.uroven_skorosti() as f32 / 5.0);
        // Круг проехали: над крышей разлетаются звёздочки.
        obshchee::bryzgi(h, OS_X, VERH_Y + 60.0, 300.0, self.krug_nazad / 0.9);

        // Шестерёнка манит: чуть дышит, а от нажатия вздрагивает.
        let (x, y) = (KLYUCH_X as f32, KLYUCH_Y as f32);
        let t = self.povorot_nazad;
        let k = 1.0 + 0.02 * dyhanie(vremya * 0.7) - 0.05 * (1.0 - t / 0.2).clamp(0.0, 1.0);
        obshchee::ten(h, x, y + 174.0, 380.0, 1.0);
        h.kartinka(
            &Kartinka::nova("karusel/shesterenka.png", x, y, SHESTERENKA)
                .k(k, k)
                .ugol(-krugov * TAU * 1.5),
        );
        obshchee::ten(h, YOZH.0, YOZH.1 - 6.0, 340.0, 1.0);
        self.yozh.narisovat(h, YOZH.0, YOZH.1, YOZH_K, false);
        if !matches!(self.yozh.dvizhenie(), DERZHIT | KRUTIT) {
            // Ёж радуется и отпустил ключ: ключ остался в шестерёнке.
            self.yozh
                .v_dvizhenii(KLYUCH_ODIN, 0.0)
                .narisovat(h, YOZH.0, YOZH.1, YOZH_K, false);
        }
        obshchee::bryzgi(h, YOZH.0 + OS_KLYUCHA.0, YOZH.1 + OS_KLYUCHA.1, 210.0, t / 0.6);
    }
}

/// Карусель с лошадками: ось в `os_x`, верх картинки в `verh_y`. `krugov`:
/// сколько она проехала, `ogni`: насколько ярко горят огоньки, от 0 до 1.
pub fn karusel(h: &mut dyn Holst, os_x: f32, verh_y: f32, krugov: f32, ogni: f32) {
    let sloy = |kod| Kartinka::nova(kod, os_x, verh_y, KARUSEL).opora(0.5, 0.0);
    obshchee::ten(h, os_x, verh_y + 800.0, 1000.0, 1.0);
    h.kartinka(&sloy("karusel/niz.png"));
    // Угол 0 это ближний край круга, четверть это правый.
    let mut loshadki: Vec<(f32, usize)> = (0..MASTI.len())
        .map(|i| ((krugov + i as f32 / MASTI.len() as f32).fract() * TAU, i))
        .collect();
    // Дальних рисуем раньше ближних, между ними колонна.
    loshadki.sort_by(|a, b| a.0.cos().total_cmp(&b.0.cos()));
    let dalnih = loshadki.iter().filter(|l| l.0.cos() < 0.0).count();
    for (n, &(ugol, i)) in loshadki.iter().enumerate() {
        if n == dalnih {
            h.kartinka(&sloy("karusel/kolonna.png"));
        }
        loshadka(h, os_x, verh_y + PLOSHCHADKA_Y, ugol, i, krugov);
    }
    if dalnih == loshadki.len() {
        h.kartinka(&sloy("karusel/kolonna.png"));
    }
    h.kartinka(&sloy("karusel/krysha.png"));
    for i in 0..OGONKOV {
        let ugol = (krugov + f32::from(i) / f32::from(OGONKOV)).fract() * TAU;
        if ugol.cos() > 0.0 {
            let (x, y) = (
                os_x + KRAY_RX * ugol.sin(),
                verh_y + KRAY_Y + KRAY_RY * ugol.cos(),
            );
            h.kartinka(&Kartinka::nova("obshchee/svet.png", x, y, 84.0).vidimost(0.35 + 0.65 * ogni));
        }
    }
}

/// Лошадка на своём шесте. Она едет по кругу и поворачивается: спереди её
/// видно слева, сбоку вблизи и вдали, со спины справа.
fn loshadka(h: &mut dyn Holst, os_x: f32, seredina_y: f32, ugol: f32, nomer: usize, krugov: f32) {
    let (s, c) = ugol.sin_cos();
    let (x, y) = (os_x + RX * s, seredina_y + RY * c);
    // Дальние меньше и темнее.
    let k = 0.92 + 0.1 * c;
    let m = MASTI[nomer];
    let tsvet = m.smes(Tsvet::rgb(150, 110, 90), 0.16 * (1.0 - c));
    h.kartinka(
        &Kartinka::nova("karusel/shest.png", x, y, 42.0)
            .opora(0.5, 0.97)
            .k(k, k),
    );
    // Лошадки скачут вверх и вниз, соседние в разные стороны.
    let skachok = 15.0 * (krugov * TAU * 3.0 + nomer as f32 * PI).sin();
    let (kod, shirina, opora_x, k_x) = if c.abs() >= 0.5 {
        ("karusel/loshadka-bok.png", 209.0, 0.52, c)
    } else {
        // У перехода между видами ширина почти одинакова, поэтому скачка не видно.
        let shire = 1.0 + 0.35 * c.abs();
        if s < 0.0 {
            ("karusel/loshadka-pered.png", 86.0, 0.5, shire)
        } else {
            ("karusel/loshadka-szadi.png", 79.0, 0.5, shire)
        }
    };
    h.kartinka(
        &Kartinka::nova(kod, x, y - (40.0 + skachok) * k, shirina)
            .opora(opora_x, 1.0)
            .k(k_x * k, k)
            .tsvet(tsvet),
    );
}
