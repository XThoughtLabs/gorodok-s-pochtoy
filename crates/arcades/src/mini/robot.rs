//! Робот играет в мини-игру вместо ребёнка: делает то, что показывает рука, и иногда
//! ошибается. Им проходят игры тесты, снимки и пробный запуск.

use super::Mini;
use contract::{Game, Rng, TargetId};

/// Столько шагов робот думает перед новым ходом.
const DUMAET: u32 = 34;
/// Столько точек палец проходит за шаг и столько шагов стоит в конце дороги.
const HOD: i32 = 14;
const STOIT: usize = 8;

#[derive(Clone, Debug)]
pub struct Robot {
    /// Дорога пальца и сколько её пройдено.
    doroga: Vec<(i32, i32)>,
    proydeno: usize,
    zhdyot: u32,
    oshibaetsya: bool,
}

/// Что робот делает на этом шаге.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zhest {
    pub palets: Option<(i32, i32)>,
    pub nazhal: Option<TargetId>,
}

impl Robot {
    pub fn novyy(oshibaetsya: bool) -> Self {
        Robot {
            doroga: Vec::new(),
            proydeno: 0,
            zhdyot: DUMAET,
            oshibaetsya,
        }
    }

    /// Ход робота перед очередным шагом игры.
    pub fn hod(&mut self, igra: &Mini, rng: &mut dyn Rng) -> Zhest {
        if let Some(&palets) = self.doroga.get(self.proydeno) {
            self.proydeno += 1;
            return Zhest {
                palets: Some(palets),
                nazhal: None,
            };
        }
        self.doroga.clear();
        self.zhdyot = self.zhdyot.saturating_sub(1);
        if self.zhdyot > 0 {
            return Zhest::default();
        }
        self.zhdyot = DUMAET;
        let ruka = igra.ruka();
        if ruka.len() > 1 {
            self.proydeno = 0;
            for otrezok in ruka.windows(2) {
                let ((x0, y0), (x1, y1)) = (otrezok[0], otrezok[1]);
                let n = ((x1 - x0).abs().max((y1 - y0).abs()) / HOD).max(1);
                let tochka = |i| (x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n);
                self.doroga.extend((0..=n).map(tochka));
            }
            // Перед тем как отпустить, палец немного стоит на месте.
            self.doroga.extend(ruka.last().iter().flat_map(|&&k| [k; STOIT]));
            return Zhest::default();
        }
        let tseli = igra.targets();
        let nazhal = if self.oshibaetsya && !igra.hod.pomoshch() && !tseli.is_empty() {
            // Одно нажатие из четырёх наугад.
            let i = rng.below(tseli.len() as u32 * 4) as usize;
            tseli.get(i).map(|t| t.id).or(igra.hint())
        } else {
            igra.hint()
        };
        Zhest { palets: None, nazhal }
    }
}
