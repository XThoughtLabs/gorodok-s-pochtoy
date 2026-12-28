//! «Узор»: бусы, гирлянда. Через одну: красная, синяя, красная. Какая дальше?

use super::{tsel, v_ryad, Hod, Pravila, Stol, EV_NOTA, POLE_X};
use contract::{Action, Target, TargetId, Trigger};

/// Сколько разных бусин в игре.
pub const VIDOV: u8 = 3;
const DLINA: [usize; 3] = [6, 7, 7];
/// Сколько бусин не хватает в конце нитки.
const PROPUSKOV: [usize; 3] = [2, 3, 4];
/// Между сколькими выбирать.
const NA_VYBOR: [usize; 3] = [2, 3, 3];
/// Нитка: шаг между бусинами, высота концов и насколько провисает середина.
pub const SHAG: i32 = 162;
const NITKA_Y: i32 = 360;
const PROVIS: i32 = 80;
/// Бусины на выбор.
pub const VYBOR_Y: i32 = 830;
const VYBOR_SHAG: i32 = 310;
pub const VYBOR_RAZMER: i32 = 230;
/// Столько шагов бусина летит на нитку, столько до нитки и обратно.
pub const LETIT: u32 = 24;
pub const TUDA_I_OBRATNO: u32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Polyot {
    pub otkuda: usize,
    pub verno: bool,
    pub proshlo: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uzor {
    /// Вся нитка, какой она должна стать.
    pub nitka: Vec<u8>,
    /// Сколько бусин уже на ней.
    pub gotovo: usize,
    pub vybor: Vec<u8>,
    pub polyot: Option<Polyot>,
}

impl Uzor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mesto(i: usize, n: usize) -> (i32, i32) {
        let x = v_ryad(i, n, SHAG);
        let pol = SHAG * (n as i32 - 1) / 2;
        let d = x - POLE_X;
        let provis = if pol == 0 {
            0
        } else {
            PROVIS - PROVIS * d * d / (pol * pol)
        };
        (x, NITKA_Y + provis)
    }

    pub fn mesto_vybora(&self, i: usize) -> (i32, i32) {
        (v_ryad(i, self.vybor.len(), VYBOR_SHAG), VYBOR_Y)
    }

    fn nuzhna(&self) -> Option<usize> {
        let vid = *self.nitka.get(self.gotovo)?;
        self.vybor.iter().position(|&v| v == vid)
    }
}

impl Pravila for Uzor {
    fn razdat(&mut self, s: &mut Stol) {
        let (a, b) = if s.hod.kon == 0 {
            // О первом узоре хозяин говорит вслух, поэтому он всегда один и тот же.
            (0, 1)
        } else {
            let a = s.sluchay(VIDOV);
            (a, (a + 1 + s.sluchay(VIDOV - 1)) % VIDOV)
        };
        let dlina = s.hod.v_kone(&DLINA);
        let mut vybor: Vec<u8> = (0..VIDOV).filter(|&v| v != a && v != b).collect();
        vybor.truncate(s.hod.v_kone(&NA_VYBOR) - 2);
        vybor.extend([a, b]);
        s.peremeshat(&mut vybor);
        *self = Uzor {
            nitka: (0..dlina).map(|i| if i % 2 == 0 { a } else { b }).collect(),
            gotovo: dlina - s.hod.v_kone(&PROPUSKOV),
            vybor,
            polyot: None,
        };
    }

    fn deystvie(&mut self, a: Action, s: &mut Stol) {
        let Action::Target(TargetId(id)) = a else { return };
        let i = (id as usize).wrapping_sub(1);
        if self.polyot.is_some() || i >= self.vybor.len() {
            return;
        }
        let verno = self.nuzhna() == Some(i);
        self.polyot = Some(Polyot {
            otkuda: i,
            verno,
            proshlo: 0,
        });
        if verno {
            s.sobytie_s(EV_NOTA, i32::from(self.vybor[i]) + 1);
            s.verno();
        } else {
            s.mimo();
        }
    }

    fn shag(&mut self, s: &mut Stol) {
        let Some(p) = &mut self.polyot else { return };
        p.proshlo += 1;
        if p.proshlo < if p.verno { LETIT } else { TUDA_I_OBRATNO } {
            return;
        }
        if p.verno {
            self.gotovo += 1;
            if self.gotovo == self.nitka.len() {
                s.kon_proyden();
            }
        }
        self.polyot = None;
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        if self.polyot.is_some() || self.gotovo >= self.nitka.len() {
            return Vec::new();
        }
        (0..self.vybor.len())
            .map(|i| {
                let razmer = (VYBOR_RAZMER, VYBOR_RAZMER);
                tsel(i as u32 + 1, self.mesto_vybora(i), razmer, Trigger::OnTouch)
            })
            .collect()
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        self.nuzhna()
            .filter(|_| self.polyot.is_none())
            .map(|i| TargetId(i as u32 + 1))
    }
}
