//! «Собери картинку»: четыре, шесть и восемь кусочков. На доске бледный рисунок, внизу
//! лоток с кусочками. Кусочек можно отнести пальцем, а можно нажать на него и на место.

use super::{tsel, Hod, Pravila, Stol, EV_OTKAT, EV_VZYAL};
use contract::{Action, Target, TargetId, Trigger};

/// Доска: левый верхний угол и размер.
pub const DOSKA: (i32, i32, i32, i32) = (415, 170, 800, 600);
/// Столбцов и строк в каждом коне.
const NAREZKA: [(usize, usize); 3] = [(2, 2), (3, 2), (4, 2)];
/// Места в лотке и во сколько сотых от настоящего размера лежат кусочки.
pub const LOTOK_X: [i32; 3] = [460, 815, 1170];
pub const LOTOK_Y: i32 = 925;
pub const V_LOTKE: i32 = 78;
/// На столько цель места уже самого места с каждой стороны.
const POLE: i32 = 20;
/// Дальше стольких точек палец уже несёт, а не нажимает.
const NESYOT_OT: i32 = 24;
/// Столько шагов кусочек возвращается из чужого места.
pub const VOZVRAT: u32 = 24;

const ID_LOTOK: u32 = 1;
const ID_MESTO: u32 = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kartinka {
    pub stolbtsov: usize,
    pub strok: usize,
    /// Какие места уже заняты и сколько шагов назад.
    pub na_meste: Vec<Option<u32>>,
    /// Кусочки в лотке и те, что ещё ждут.
    pub lotok: [Option<u8>; 3],
    ochered: Vec<u8>,
    /// Место в лотке, кусочек с которого выбран.
    pub vybran: Option<usize>,
    /// Где палец взял кусочек и где он сейчас.
    vzyat: Option<(i32, i32)>,
    pub nesut: Option<(i32, i32)>,
    palets: bool,
    /// Кусочек возвращается: из какого места лотка, откуда, сколько шагов.
    pub vozvrat: Option<(usize, (i32, i32), u32)>,
}

impl Kartinka {
    pub fn new() -> Self {
        Self::default()
    }

    /// Размер кусочка на доске.
    pub fn razmer(&self) -> (i32, i32) {
        (
            DOSKA.2 / self.stolbtsov.max(1) as i32,
            DOSKA.3 / self.strok.max(1) as i32,
        )
    }

    /// Середина места на доске.
    pub fn mesto(&self, i: usize) -> (i32, i32) {
        let (w, h) = self.razmer();
        let n = self.stolbtsov.max(1);
        (
            DOSKA.0 + w * (i % n) as i32 + w / 2,
            DOSKA.1 + h * (i / n) as i32 + h / 2,
        )
    }

    fn mesto_pod(&self, (x, y): (i32, i32)) -> Option<usize> {
        let (w, h) = self.razmer();
        (0..self.na_meste.len()).find(|&i| {
            let (mx, my) = self.mesto(i);
            (x - mx).abs() <= w / 2 && (y - my).abs() <= h / 2
        })
    }

    fn popolnit(&mut self) {
        for m in &mut self.lotok {
            if m.is_none() {
                *m = self.ochered.pop();
            }
        }
    }

    fn vybrat(&mut self, i: usize, s: &mut Stol) {
        if self.vybran != Some(i) {
            s.sobytie(EV_VZYAL);
        }
        self.vybran = Some(i);
    }

    /// Ставит выбранный кусочек на место `mesto`. `otkuda`: где его отпустили.
    fn postavit(&mut self, mesto: usize, otkuda: (i32, i32), s: &mut Stol) {
        let Some(v) = self.vybran else { return };
        let Some(kusok) = self.lotok[v] else { return };
        if self.na_meste.get(mesto).copied().flatten().is_some() {
            self.vozvrat = Some((v, otkuda, 0));
            return;
        }
        if usize::from(kusok) != mesto {
            self.vozvrat = Some((v, otkuda, 0));
            s.mimo();
            return;
        }
        self.na_meste[mesto] = Some(0);
        self.lotok[v] = None;
        self.vybran = None;
        self.popolnit();
        s.verno();
        if self.na_meste.iter().all(Option::is_some) {
            s.kon_proyden();
        }
    }
}

impl Pravila for Kartinka {
    fn razdat(&mut self, s: &mut Stol) {
        let (stolbtsov, strok) = s.hod.v_kone(&NAREZKA);
        let mut ochered: Vec<u8> = (0..(stolbtsov * strok) as u8).collect();
        s.peremeshat(&mut ochered);
        *self = Kartinka {
            stolbtsov,
            strok,
            na_meste: vec![None; stolbtsov * strok],
            ochered,
            ..Self::default()
        };
        self.popolnit();
    }

    fn deystvie(&mut self, a: Action, s: &mut Stol) {
        let Action::Target(TargetId(id)) = a else { return };
        if id >= ID_MESTO {
            let i = (id - ID_MESTO) as usize;
            if i < self.na_meste.len() {
                self.postavit(i, self.mesto(i), s);
            }
            return;
        }
        let i = (id as usize).wrapping_sub(1);
        if self.lotok.get(i).copied().flatten().is_some() {
            self.vybrat(i, s);
        }
    }

    fn palets(&mut self, gde: Option<(i32, i32)>, s: &mut Stol) {
        let byl = std::mem::replace(&mut self.palets, gde.is_some());
        let leg = gde.is_some() && !byl;
        let Some((x, y)) = gde else {
            self.vzyat = None;
            let Some(tut) = self.nesut.take() else { return };
            match (self.mesto_pod(tut), self.vybran) {
                (Some(m), _) => self.postavit(m, tut, s),
                (None, Some(v)) => {
                    self.vozvrat = Some((v, tut, 0));
                    s.sobytie(EV_OTKAT);
                }
                (None, None) => {}
            }
            return;
        };
        if leg {
            let (w, h) = self.razmer();
            let nazhat = (0..self.lotok.len()).find(|&i| {
                self.lotok[i].is_some()
                    && (x - LOTOK_X[i]).abs() <= (w * V_LOTKE / 200).max(80)
                    && (y - LOTOK_Y).abs() <= h * V_LOTKE / 200
            });
            if let Some(i) = nazhat {
                self.vybrat(i, s);
                self.vozvrat = None;
                self.vzyat = Some((x, y));
            }
        }
        if let Some((x0, y0)) = self.vzyat {
            if self.nesut.is_some() || (x - x0).abs().max((y - y0).abs()) > NESYOT_OT {
                self.nesut = Some((x, y));
            }
        }
    }

    fn shag(&mut self, _: &mut Stol) {
        for n in self.na_meste.iter_mut().flatten() {
            *n = n.saturating_add(1);
        }
        if let Some((_, _, n)) = &mut self.vozvrat {
            *n += 1;
            if *n >= VOZVRAT {
                self.vozvrat = None;
            }
        }
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        let (w, h) = self.razmer();
        let v_lotke = ((w * V_LOTKE / 100).max(160), h * V_LOTKE / 100);
        let mut vse: Vec<Target> = (0..self.lotok.len())
            .filter(|&i| self.lotok[i].is_some())
            .map(|i| {
                let id = ID_LOTOK + i as u32;
                tsel(id, (LOTOK_X[i], LOTOK_Y), v_lotke, Trigger::OnRelease)
            })
            .collect();
        if self.vybran.is_some() {
            let pustye = (0..self.na_meste.len()).filter(|&i| self.na_meste[i].is_none());
            vse.extend(pustye.map(|i| {
                let razmer = (w - 2 * POLE, h - 2 * POLE);
                tsel(ID_MESTO + i as u32, self.mesto(i), razmer, Trigger::OnRelease)
            }));
        }
        vse
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        match self.vybran.and_then(|v| self.lotok[v]) {
            Some(kusok) => Some(TargetId(ID_MESTO + u32::from(kusok))),
            None => {
                let i = self.lotok.iter().position(Option::is_some)?;
                Some(TargetId(ID_LOTOK + i as u32))
            }
        }
    }

    /// Рука несёт кусочек на его место.
    fn ruka(&self) -> Vec<(i32, i32)> {
        let i = self
            .vybran
            .or_else(|| self.lotok.iter().position(Option::is_some));
        let kusok = i.and_then(|i| Some((i, self.lotok[i]?)));
        kusok
            .map(|(i, k)| vec![(LOTOK_X[i], LOTOK_Y), self.mesto(usize::from(k))])
            .unwrap_or_default()
    }
}
