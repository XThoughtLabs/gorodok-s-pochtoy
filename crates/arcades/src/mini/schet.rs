//! «Сосчитай»: положи столько же, сколько на картинке. От двух до пяти, счёт вслух.
//!
//! Лишнее можно вернуть. Готово говорит сам ребёнок: большой зелёной кнопкой.

use super::{tsel, v_ryad, Hod, Pravila, Stol, EV_OTKAT, EV_SCHET, POLE_X};
use contract::{Action, Shape, Target, TargetId, Trigger};

pub const KONOV: u8 = 4;
/// Всего предметов: столько же, сколько звуков счёта.
pub const PREDMETOV: usize = 5;
const NADO: [u8; 4] = [2, 3, 4, 5];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Предмет остаётся на своём месте и только включается, как фонарик.
    pub na_meste: bool,
}

/// Предметы лежат в ряд.
const SHAG: i32 = 215;
const RAZMER: i32 = 172;
pub const RYAD_Y: i32 = 950;
/// Высота, на которой висят фонарики.
pub const VISYAT_Y: i32 = 620;
/// Корзинка или торт: середина и размер.
pub const KUDA: (i32, i32) = (POLE_X + 60, 620);
pub const KUDA_RAZMER: (i32, i32) = (520, 400);
pub const GOTOVO_R: i32 = 110;

const ID_PREDMET: u32 = 1;
const ID_KUDA: u32 = 20;
const ID_GOTOVO: u32 = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schet {
    pub na_meste: bool,
    pub nado: u8,
    /// Какие предметы уже положены, по порядку.
    pub polozheny: Vec<u8>,
    /// Сколько шагов назад положен или возвращён последний.
    pub proshlo: u32,
    /// Сколько шагов назад нажали «готово», когда было ещё не столько.
    pub ne_stolko: Option<u32>,
}

impl Schet {
    pub fn new(c: &Chisla) -> Self {
        Schet {
            na_meste: c.na_meste,
            nado: NADO[0],
            polozheny: Vec::new(),
            proshlo: 0,
            ne_stolko: None,
        }
    }

    /// Где предмет лежит, пока не положен.
    pub fn mesto(&self, i: usize) -> (i32, i32) {
        let y = if self.na_meste { VISYAT_Y } else { RYAD_Y };
        (v_ryad(i, PREDMETOV, SHAG), y)
    }

    /// Середина карточки с образцом.
    pub fn obrazets(&self) -> (i32, i32) {
        if self.na_meste {
            (POLE_X, 330)
        } else {
            (400, 470)
        }
    }

    /// Середина кнопки «готово».
    pub fn gotovo(&self) -> (i32, i32) {
        if self.na_meste {
            (POLE_X, 900)
        } else {
            (1390, 470)
        }
    }

    fn vernut(&mut self, i: usize, s: &mut Stol) {
        self.polozheny.remove(i);
        self.proshlo = 0;
        s.sobytie(EV_OTKAT);
    }
}

impl Pravila for Schet {
    fn razdat(&mut self, s: &mut Stol) {
        self.nado = s.hod.v_kone(&NADO);
        self.polozheny.clear();
        self.ne_stolko = None;
    }

    fn deystvie(&mut self, a: Action, s: &mut Stol) {
        let Action::Target(TargetId(id)) = a else { return };
        self.ne_stolko = None;
        if id == ID_GOTOVO {
            if self.polozheny.len() == usize::from(self.nado) {
                s.verno();
                s.kon_proyden();
            } else if !self.polozheny.is_empty() {
                self.ne_stolko = Some(0);
                s.mimo();
            }
        } else if id == ID_KUDA {
            if !self.na_meste && !self.polozheny.is_empty() {
                self.vernut(self.polozheny.len() - 1, s);
            }
        } else if (ID_PREDMET..=PREDMETOV as u32).contains(&id) {
            let i = (id - ID_PREDMET) as u8;
            match self.polozheny.iter().position(|&p| p == i) {
                Some(n) if self.na_meste => self.vernut(n, s),
                Some(_) => {}
                None => {
                    self.polozheny.push(i);
                    self.proshlo = 0;
                    s.sobytie_s(EV_SCHET, self.polozheny.len() as i32);
                }
            }
        }
    }

    fn shag(&mut self, _: &mut Stol) {
        self.proshlo = self.proshlo.saturating_add(1);
        if let Some(n) = &mut self.ne_stolko {
            *n += 1;
        }
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        let svoboden = |i: &usize| self.na_meste || !self.polozheny.contains(&(*i as u8));
        let mut vse: Vec<Target> = (0..PREDMETOV)
            .filter(svoboden)
            .map(|i| {
                let id = ID_PREDMET + i as u32;
                tsel(id, self.mesto(i), (RAZMER, RAZMER), Trigger::OnTouch)
            })
            .collect();
        if self.polozheny.is_empty() {
            return vse;
        }
        if !self.na_meste {
            vse.push(tsel(ID_KUDA, KUDA, KUDA_RAZMER, Trigger::OnRelease));
        }
        let (cx, cy) = self.gotovo();
        vse.push(Target {
            id: TargetId(ID_GOTOVO),
            shape: Shape::Circle { cx, cy, r: GOTOVO_R },
            trigger: Trigger::OnRelease,
        });
        vse
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        let est = self.polozheny.len();
        let nado = usize::from(self.nado);
        Some(TargetId(if est == nado {
            ID_GOTOVO
        } else if est < nado {
            let i = (0..PREDMETOV).find(|&i| !self.polozheny.contains(&(i as u8)))?;
            ID_PREDMET + i as u32
        } else if self.na_meste {
            ID_PREDMET + u32::from(*self.polozheny.last()?)
        } else {
            ID_KUDA
        }))
    }
}
