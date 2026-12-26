//! Общие части сцен: подсказка, счёт, похвала, кнопка «назад».

use crate::holst::{Holst, Tsvet};
use contract::Shape;

pub const BELYY: Tsvet = Tsvet::rgb(255, 255, 255);
pub const ZOLOTOY: Tsvet = Tsvet::rgb(255, 205, 60);
pub const TYOMNYY: Tsvet = Tsvet::rgb(70, 50, 40);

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

/// Подсказка: рамка вокруг цели, которая мягко дышит, и стрелка к ней. Сама
/// цель остаётся открытой: по её цвету ребёнок и узнаёт, что нажимать.
pub fn podskazka(h: &mut dyn Holst, tsel: &Shape, vremya: f32) {
    let d = dyhanie(vremya);
    match *tsel {
        Shape::Rect { x, y, w, h: vys } => {
            let svet = BELYY.s_prozrachnostyu(0.25 + 0.2 * d);
            let (x, y, w, vys) = (x as f32, y as f32, w as f32, vys as f32);
            h.pryamougolnik(x, y, w, vys, svet.s_prozrachnostyu(0.10 + 0.10 * d));
            let t = 12.0;
            h.pryamougolnik(x, y, w, t, svet);
            h.pryamougolnik(x, y + vys - t, w, t, svet);
            h.pryamougolnik(x, y, t, vys, svet);
            h.pryamougolnik(x + w - t, y, t, vys, svet);
        }
        Shape::Circle { cx, cy, r } => {
            let (cx, cy, r) = (cx as f32, cy as f32, r as f32 + 8.0 + 14.0 * d);
            const CHASTEY: u32 = 48;
            let tochka = |i: u32| {
                let ugol = i as f32 * std::f32::consts::TAU / CHASTEY as f32;
                (cx + r * ugol.cos(), cy + r * ugol.sin())
            };
            for i in 0..CHASTEY {
                let (a, b) = (tochka(i), tochka(i + 1));
                h.liniya(a.0, a.1, b.0, b.1, 12.0, BELYY);
            }
        }
    }
    strelka_podskazki(h, tsel, vremya);
}

/// Где стрелка подсказки: над целью, а у высокой цели под ней.
pub fn strelka_podskazki(h: &mut dyn Holst, tsel: &Shape, vremya: f32) {
    let d = dyhanie(vremya);
    match *tsel {
        Shape::Rect { x, y, w, .. } => {
            strelka(h, x as f32 + w as f32 / 2.0, y as f32 + 60.0 + 30.0 * d, false);
        }
        Shape::Circle { cx, cy, r } => {
            let (cx, cy, r) = (cx as f32, cy as f32, r as f32);
            // Наверху кнопка «назад» и счёт, поэтому у высокой цели стрелка снизу.
            if cy < 540.0 {
                strelka(h, cx, cy + r + 125.0 - 30.0 * d, true);
            } else {
                strelka(h, cx, cy - r - 125.0 + 30.0 * d, false);
            }
        }
    }
}

/// Стрелка вниз или вверх. `y`: середина. Тёмная обводка, чтобы была видна и
/// на облаке, и на светлой стене.
fn strelka(h: &mut dyn Holst, x: f32, y: f32, vverh: bool) {
    let z = if vverh { -1.0 } else { 1.0 };
    let mut sloy = |kray: f32, tsvet: Tsvet| {
        let (y0, y1) = (y - z * (55.0 + kray), y + z * 5.0);
        h.pryamougolnik(
            x - 22.0 - kray,
            y0.min(y1),
            44.0 + 2.0 * kray,
            (y1 - y0).abs(),
            tsvet,
        );
        let (osnovanie, konchik) = (y + z * (5.0 - kray), y + z * (65.0 + kray * 1.5));
        let shirina = 60.0 + 2.2 * kray;
        h.treugolnik(
            (x - shirina, osnovanie),
            (x + shirina, osnovanie),
            (x, konchik),
            tsvet,
        );
    };
    sloy(9.0, TYOMNYY);
    sloy(0.0, ZOLOTOY);
}

/// Где стоит значок счёта номер `i` из `vsego`: в ряд по верху, по середине.
pub fn mesto_schyota(i: u32, vsego: u32) -> (f32, f32) {
    let shag = (1000.0 / vsego.max(1) as f32).min(130.0);
    let nachalo = 960.0 - shag * (vsego.saturating_sub(1)) as f32 / 2.0;
    (nachalo + shag * i as f32, 120.0)
}

/// Кнопка «назад».
pub fn knopka_nazad(h: &mut dyn Holst) {
    h.krug(NAZAD_X, NAZAD_Y, NAZAD_R, BELYY.s_prozrachnostyu(0.85));
    h.treugolnik(
        (NAZAD_X - 45.0, NAZAD_Y),
        (NAZAD_X + 5.0, NAZAD_Y - 45.0),
        (NAZAD_X + 5.0, NAZAD_Y + 45.0),
        TYOMNYY,
    );
    h.pryamougolnik(NAZAD_X, NAZAD_Y - 16.0, 45.0, 32.0, TYOMNYY);
}

/// Игра стоит: окно было не активным. Картинка светлеет, посередине большой
/// треугольник «дальше», продолжает любое касание.
pub fn pauza(h: &mut dyn Holst) {
    h.pryamougolnik(0.0, 0.0, 1920.0, 1080.0, BELYY.s_prozrachnostyu(0.45));
    h.krug(960.0, 540.0, 150.0, BELYY);
    h.treugolnik((905.0, 450.0), (905.0, 630.0), (1055.0, 540.0), TYOMNYY);
}

/// Пятиконечная звезда из треугольников.
pub fn zvezda(h: &mut dyn Holst, cx: f32, cy: f32, r: f32, tsvet: Tsvet) {
    let tochka = |i: u32, rad: f32| {
        let ugol = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        (cx + rad * ugol.cos(), cy + rad * ugol.sin())
    };
    for i in 0..5 {
        let luch = tochka(i * 2, r);
        let sleva = tochka((i * 2 + 9) % 10, r * 0.45);
        let sprava = tochka(i * 2 + 1, r * 0.45);
        h.treugolnik(luch, sleva, sprava, tsvet);
        h.treugolnik((cx, cy), sleva, sprava, tsvet);
    }
}

/// Похвала в конце: звёзды поднимаются и покачиваются. `proshlo`: секунд с конца игры.
pub fn pohvala(h: &mut dyn Holst, proshlo: f32) {
    let poyavlenie = (proshlo / 0.6).clamp(0.0, 1.0);
    h.pryamougolnik(
        0.0,
        0.0,
        1920.0,
        1080.0,
        BELYY.s_prozrachnostyu(0.25 * poyavlenie),
    );
    for i in 0..3u32 {
        let x = 660.0 + 300.0 * i as f32;
        let kachanie = 20.0 * (proshlo * 2.0 + i as f32).sin();
        let y = 540.0 + 200.0 * (1.0 - poyavlenie) + kachanie;
        let r = if i == 1 { 170.0 } else { 130.0 };
        zvezda(h, x, y, r * poyavlenie.max(0.05), ZOLOTOY);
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
