//! «Протри»: стекло мутное, посуда тусклая, небо в тучах. Где прошёл палец, там чисто.
//!
//! Муть записана в узлах сетки, поэтому рисуется плавно. Кон пройден, когда стёрто почти
//! всё: остаток тает сам, уголки искать не надо.

use super::{polyana, Hod, Pravila, Stol, EV_VEDYOT, POLYANA};
use contract::{Action, Target, TargetId};

/// Клеток сетки по ширине и по высоте; узлов на один больше.
pub const STOLBTSOV: usize = 24;
pub const STROK: usize = 14;
const UZLOV: usize = (STOLBTSOV + 1) * (STROK + 1);
/// На сколько точек вокруг пальца становится чисто.
const RADIUS: i32 = 125;
/// Сколько мути снимает один проход посередине пальца.
const SILA: i32 = 90;
/// Кон пройден, когда мути осталось меньше стольких сотых.
const OSTATOK: u32 = 15;
/// Между звуками тряпки столько шагов.
const ZVUK_KAZHDYE: u32 = 26;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oblast {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Считается только овал внутри: углы пустые.
    pub oval: bool,
}

/// Где муть в каждом коне.
pub type Chisla = [Oblast; 3];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Protri {
    chisla: Chisla,
    pub oblast: Oblast,
    /// Сколько мути в каждом узле, строка за строкой сверху.
    pub mut_: Vec<u8>,
    /// Сколько её было в начале.
    vsego: u32,
    pub palets: Option<(i32, i32)>,
    /// Сколько третей уже стёрто.
    treti: u32,
    do_zvuka: u32,
    chisto: bool,
}

impl Protri {
    pub fn new(c: &Chisla) -> Self {
        Protri {
            chisla: *c,
            oblast: c[0],
            mut_: vec![0; UZLOV],
            vsego: 1,
            palets: None,
            treti: 0,
            do_zvuka: 0,
            chisto: false,
        }
    }

    /// Все три поля игры по порядку конов.
    pub fn oblasti(&self) -> &Chisla {
        &self.chisla
    }

    /// Точка холста, где стоит узел.
    pub fn uzel(&self, i: usize) -> (i32, i32) {
        let (s, r) = ((i % (STOLBTSOV + 1)) as i32, (i / (STOLBTSOV + 1)) as i32);
        let o = &self.oblast;
        (o.x + o.w * s / STOLBTSOV as i32, o.y + o.h * r / STROK as i32)
    }

    fn schitaetsya(&self, i: usize) -> bool {
        let o = &self.oblast;
        if !o.oval {
            return true;
        }
        let (x, y) = self.uzel(i);
        let (dx, dy) = (
            i64::from(2 * (x - o.x) - o.w) * 1000 / i64::from(o.w),
            i64::from(2 * (y - o.y) - o.h) * 1000 / i64::from(o.h),
        );
        dx * dx + dy * dy <= 900_000
    }

    fn ostalos(&self) -> u32 {
        let vse = self.mut_.iter().enumerate();
        vse.filter(|(i, _)| self.schitaetsya(*i))
            .map(|(_, &m)| u32::from(m))
            .sum()
    }

    /// Какая доля уже чистая, в сотых.
    pub fn chistoty(&self) -> u32 {
        100 - 100 * self.ostalos() / self.vsego.max(1)
    }

    /// Один мазок. `true`, если что-то стёрлось.
    fn mazok(&mut self, (px, py): (i32, i32)) -> bool {
        let mut sterlos = false;
        for i in 0..UZLOV {
            let (x, y) = self.uzel(i);
            let rr = (x - px) * (x - px) + (y - py) * (y - py);
            if self.mut_[i] > 0 && rr < RADIUS * RADIUS {
                let snyat = SILA * (RADIUS * RADIUS - rr) / (RADIUS * RADIUS);
                self.mut_[i] = self.mut_[i].saturating_sub(snyat as u8);
                sterlos |= snyat > 0;
            }
        }
        sterlos
    }
}

impl Pravila for Protri {
    fn razdat(&mut self, s: &mut Stol) {
        self.oblast = s.hod.v_kone(&self.chisla);
        self.mut_ = vec![255; UZLOV];
        self.vsego = self.ostalos();
        self.palets = None;
        self.treti = 0;
        self.chisto = false;
    }

    fn deystvie(&mut self, _: Action, _: &mut Stol) {}

    fn palets(&mut self, gde: Option<(i32, i32)>, s: &mut Stol) {
        let bylo = std::mem::replace(&mut self.palets, gde);
        let Some((x, y)) = gde else { return };
        // Быстрый палец за шаг проходит далеко: мажем по всей его дороге.
        let (x0, y0) = bylo.unwrap_or((x, y));
        let dolgo = (x - x0).abs().max((y - y0).abs());
        let mazkov = dolgo / 40 + 1;
        let mut sterlos = false;
        for n in 1..=mazkov {
            let tochka = (x0 + (x - x0) * n / mazkov, y0 + (y - y0) * n / mazkov);
            sterlos |= self.mazok(tochka);
        }
        if !sterlos {
            return;
        }
        if self.do_zvuka == 0 {
            self.do_zvuka = ZVUK_KAZHDYE;
            s.sobytie(EV_VEDYOT);
        }
        let chistoty = self.chistoty();
        if chistoty >= 100 - OSTATOK {
            self.chisto = true;
            s.verno();
            s.kon_proyden();
        } else if chistoty / 30 > self.treti {
            self.treti = chistoty / 30;
            s.verno();
        }
    }

    fn shag(&mut self, _: &mut Stol) {
        self.do_zvuka = self.do_zvuka.saturating_sub(1);
        if self.chisto {
            for m in &mut self.mut_ {
                *m = m.saturating_sub(8);
            }
        }
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        vec![polyana()]
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        Some(POLYANA)
    }

    /// Рука трёт там, где мути больше всего: по самой мутной строке.
    fn ruka(&self) -> Vec<(i32, i32)> {
        let stroka = |r: usize| r * (STOLBTSOV + 1)..(r + 1) * (STOLBTSOV + 1);
        let gryaznye = |r: usize| stroka(r).filter(|&i| self.schitaetsya(i) && self.mut_[i] > 128);
        let Some(r) = (0..=STROK).max_by_key(|&r| gryaznye(r).count()) else {
            return Vec::new();
        };
        let (levo, pravo) = (gryaznye(r).min(), gryaznye(r).max());
        match (levo, pravo) {
            (Some(a), Some(b)) => vec![self.uzel(a), self.uzel(b), self.uzel(a)],
            _ => Vec::new(),
        }
    }
}
