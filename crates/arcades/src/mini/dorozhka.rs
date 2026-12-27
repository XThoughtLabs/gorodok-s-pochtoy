//! «Дорожка»: улитка ползёт домой, шарик катится по трубе, палец соединяет звёзды.
//!
//! Дорога это узлы через каждые сорок точек. Кто по ней идёт, тянется за пальцем: каждый
//! ход он выбирает среди ближних узлов тот, что ближе к пальцу. Палец может срезать угол
//! и уходить от дороги, а в тупике просто поворачивает обратно.

use super::{polyana, Hod, Pravila, Stol, EV_VEDYOT, POLYANA};
use contract::{Action, Target, TargetId};
use std::collections::VecDeque;

/// Дорога одного кона.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Karta {
    /// Точки от начала до конца.
    pub doroga: &'static [(i32, i32)],
    /// Тупики: от какой точки дороги и куда.
    pub tupiki: &'static [(usize, &'static [(i32, i32)])],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chisla {
    pub karty: [Karta; 3],
    /// Дорога плавно изгибается, а не ломается углами.
    pub gladko: bool,
}

/// Расстояние между узлами.
pub const SHAG: i32 = 40;
/// Дальше этого палец уже не ведёт.
const PALETS_R: i32 = 210;
/// На сколько узлов вперёд видно.
const VPERYOD: u32 = 5;
/// Ход раз в столько шагов времени.
const TAKT: u32 = 2;
const ZVUK_KAZHDYE: u32 = 30;
/// Сколько узлов показывает рука.
const RUKA: usize = 9;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uzel {
    pub x: i32,
    pub y: i32,
    pub sosedi: Vec<usize>,
    /// Сколько ходов отсюда до конца.
    pub do_kontsa: u32,
    /// Точка из карты: на ней стоит звезда или стык трубы.
    pub tochka: bool,
    /// Лежит на дороге, а не в тупике.
    pub doroga: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dorozhka {
    chisla: Chisla,
    pub uzly: Vec<Uzel>,
    /// Узел, где он сейчас, и узел, где конец.
    pub gde: usize,
    pub konets: usize,
    /// Самое близкое к концу место, до которого он дошёл.
    pub dalshe_vsego: u32,
    pub palets: Option<(i32, i32)>,
    v_tupike: bool,
    takt: u32,
    do_zvuka: u32,
    treti: u32,
}

/// Точка кривой через `p1` и `p2`, `t` от 0 до `n`.
fn izgib(p: [(i32, i32); 4], t: i32, n: i32) -> (i32, i32) {
    let (t, n) = (i64::from(t), i64::from(n));
    let os = |a: i32, b: i32, c: i32, d: i32| {
        let (a, b, c, d) = (i64::from(a), i64::from(b), i64::from(c), i64::from(d));
        let chislitel = 2 * b * n * n * n
            + (c - a) * t * n * n
            + (2 * a - 5 * b + 4 * c - d) * t * t * n
            + (3 * b - a - 3 * c + d) * t * t * t;
        (chislitel / (2 * n * n * n)) as i32
    };
    (
        os(p[0].0, p[1].0, p[2].0, p[3].0),
        os(p[0].1, p[1].1, p[2].1, p[3].1),
    )
}

fn dlina((ax, ay): (i32, i32), (bx, by): (i32, i32)) -> i32 {
    let (dx, dy) = (i64::from(ax - bx), i64::from(ay - by));
    let kv = dx * dx + dy * dy;
    // Целый корень подбором: дороги короткие.
    let mut r = 0i64;
    while (r + 1) * (r + 1) <= kv {
        r += 1;
    }
    r as i32
}

impl Dorozhka {
    pub fn new(c: &Chisla) -> Self {
        let mut d = Dorozhka {
            chisla: *c,
            uzly: Vec::new(),
            gde: 0,
            konets: 0,
            dalshe_vsego: 0,
            palets: None,
            v_tupike: false,
            takt: 0,
            do_zvuka: 0,
            treti: 0,
        };
        d.prolozhit(0);
        d
    }

    pub fn gladko(&self) -> bool {
        self.chisla.gladko
    }

    /// Добавляет цепочку узлов по точкам. Первая точка уже есть: это узел `ot`.
    /// Возвращает узлы точек.
    fn tsepochka(&mut self, tochki: &[(i32, i32)], ot: usize, doroga: bool) -> Vec<usize> {
        let mut uzly_tochek = vec![ot];
        let mut proshlyy = ot;
        for i in 1..tochki.len() {
            let (a, b) = (tochki[i - 1], tochki[i]);
            let n = (dlina(a, b) / SHAG).max(1);
            let vokrug = [
                tochki[i.saturating_sub(2)],
                a,
                b,
                tochki[(i + 1).min(tochki.len() - 1)],
            ];
            for t in 1..=n {
                let (x, y) = if self.chisla.gladko {
                    izgib(vokrug, t, n)
                } else {
                    (a.0 + (b.0 - a.0) * t / n, a.1 + (b.1 - a.1) * t / n)
                };
                let nomer = self.uzly.len();
                self.uzly.push(Uzel {
                    x,
                    y,
                    sosedi: vec![proshlyy],
                    do_kontsa: 0,
                    tochka: t == n,
                    doroga,
                });
                self.uzly[proshlyy].sosedi.push(nomer);
                proshlyy = nomer;
            }
            uzly_tochek.push(proshlyy);
        }
        uzly_tochek
    }

    fn prolozhit(&mut self, kon: usize) {
        let karta = self.chisla.karty[kon.min(2)];
        let (x, y) = karta.doroga[0];
        self.uzly = vec![Uzel {
            x,
            y,
            sosedi: Vec::new(),
            do_kontsa: 0,
            tochka: true,
            doroga: true,
        }];
        let glavnaya = self.tsepochka(karta.doroga, 0, true);
        for (ot, tochki) in karta.tupiki {
            let nachalo = karta.doroga[*ot];
            let vse: Vec<_> = std::iter::once(nachalo).chain(tochki.iter().copied()).collect();
            self.tsepochka(&vse, glavnaya[*ot], false);
        }
        self.gde = 0;
        self.konets = glavnaya.last().copied().unwrap_or(0);
        for (i, n) in self.dalnosti(self.konets, u32::MAX) {
            self.uzly[i].do_kontsa = n;
        }
        self.dalshe_vsego = self.uzly[0].do_kontsa;
    }

    /// Узлы не дальше `predel` ходов от `ot` и сколько до них ходов.
    fn dalnosti(&self, ot: usize, predel: u32) -> Vec<(usize, u32)> {
        let mut vse = vec![(ot, 0)];
        let mut ochered = VecDeque::from([(ot, usize::MAX, 0)]);
        // Дорога это дерево, поэтому достаточно не возвращаться туда, откуда пришли.
        while let Some((i, otkuda, n)) = ochered.pop_front() {
            if n >= predel {
                continue;
            }
            for &s in self.uzly[i].sosedi.iter().filter(|&&s| s != otkuda) {
                vse.push((s, n + 1));
                ochered.push_back((s, i, n + 1));
            }
        }
        vse
    }

    fn do_paltsa(&self, i: usize, (x, y): (i32, i32)) -> i32 {
        let u = &self.uzly[i];
        (u.x - x) * (u.x - x) + (u.y - y) * (u.y - y)
    }

    /// Соседний узел по дороге к `kuda`.
    fn hod_k(&self, kuda: usize) -> usize {
        let dalnost = self.dalnosti(kuda, VPERYOD + 1);
        let do_tseli = |i: usize| dalnost.iter().find(|(j, _)| *j == i).map_or(u32::MAX, |d| d.1);
        let sosedi = self.uzly[self.gde].sosedi.iter().copied();
        sosedi.min_by_key(|&i| do_tseli(i)).unwrap_or(self.gde)
    }

    /// Доля пройденной дороги, в сотых.
    pub fn proydeno(&self) -> u32 {
        let vsego = self.uzly[0].do_kontsa.max(1);
        100 - 100 * self.dalshe_vsego / vsego
    }
}

impl Pravila for Dorozhka {
    fn razdat(&mut self, s: &mut Stol) {
        self.prolozhit(usize::from(s.hod.kon));
        self.palets = None;
        self.v_tupike = false;
        self.treti = 0;
    }

    fn deystvie(&mut self, _: Action, _: &mut Stol) {}

    fn palets(&mut self, gde: Option<(i32, i32)>, s: &mut Stol) {
        self.palets = gde;
        let Some(tut) = gde else { return };
        self.takt += 1;
        if !self.takt.is_multiple_of(TAKT) || self.do_paltsa(self.gde, tut) > PALETS_R * PALETS_R {
            return;
        }
        let vidno = self.dalnosti(self.gde, VPERYOD);
        let luchshiy = vidno
            .into_iter()
            .min_by_key(|&(i, n)| (self.do_paltsa(i, tut), n));
        let Some((kuda, _)) = luchshiy.filter(|&(i, _)| i != self.gde) else {
            return;
        };
        self.gde = self.hod_k(kuda);
        if self.do_zvuka == 0 {
            self.do_zvuka = ZVUK_KAZHDYE;
            s.sobytie(EV_VEDYOT);
        }
        let uzel = &self.uzly[self.gde];
        let (do_kontsa, tupik) = (uzel.do_kontsa, !uzel.doroga && uzel.sosedi.len() == 1);
        if uzel.doroga {
            self.v_tupike = false;
            self.dalshe_vsego = self.dalshe_vsego.min(do_kontsa);
        }
        if self.gde == self.konets {
            s.verno();
            s.kon_proyden();
        } else if tupik && !self.v_tupike {
            self.v_tupike = true;
            s.mimo();
        } else if self.proydeno() / 33 > self.treti {
            self.treti = self.proydeno() / 33;
            s.verno();
        }
    }

    fn shag(&mut self, _: &mut Stol) {
        self.do_zvuka = self.do_zvuka.saturating_sub(1);
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        vec![polyana()]
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        Some(POLYANA)
    }

    /// Рука ведёт по дороге к концу; из тупика сначала назад.
    fn ruka(&self) -> Vec<(i32, i32)> {
        let mut i = self.gde;
        let mut put = Vec::new();
        for _ in 0..RUKA {
            put.push((self.uzly[i].x, self.uzly[i].y));
            let sosedi = self.uzly[i].sosedi.iter().copied();
            match sosedi.min_by_key(|&s| self.uzly[s].do_kontsa) {
                Some(s) if self.uzly[s].do_kontsa < self.uzly[i].do_kontsa => i = s,
                _ => break,
            }
        }
        put
    }
}
