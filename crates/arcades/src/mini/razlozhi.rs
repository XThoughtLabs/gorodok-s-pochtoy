//! «Разложи»: гайки по коробкам, фрукты по мискам, игрушки по корзинам.
//!
//! Предмет один, он лежит посередине. Можно нажать на коробку, а можно отнести предмет
//! пальцем. Из чужой коробки он возвращается.

use super::{tsel, v_ryad, Hod, Pravila, Stol, EV_VZYAL, POLE_X};
use contract::{Action, Target, TargetId, Trigger};

pub const VIDOV: u8 = 3;
const KOROBOK: [u8; 3] = [2, 3, 3];
const PREDMETOV: [usize; 3] = [4, 5, 6];
/// Где лежит предмет и размер его цели.
pub const PREDMET: (i32, i32) = (POLE_X, 420);
const PREDMET_R: i32 = 240;
/// Коробки: размер, строка и расстояние между серединами.
pub const KOROBKA: (i32, i32) = (330, 280);
pub const KOROBKI_Y: i32 = 850;
/// За сколько точек от края коробки её ещё можно отпустить.
const ZAPAS: i32 = 60;
/// Столько шагов летит в свою коробку, столько до чужой и обратно.
pub const LETIT: u32 = 26;
pub const TUDA_I_OBRATNO: u32 = 52;

const ID_PREDMET: u32 = 1;
const ID_KOROBKA: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Polyot {
    pub korobka: usize,
    pub verno: bool,
    /// Откуда предмет полетел: его могли принести пальцем.
    pub otkuda: (i32, i32),
    pub proshlo: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Razlozhi {
    /// Чья какая коробка, слева направо.
    pub korobki: Vec<u8>,
    /// Что где уже лежит.
    pub vnutri: Vec<u8>,
    /// Предметы кона по порядку и сколько из них разложено.
    pub predmety: Vec<u8>,
    pub razlozheno: usize,
    pub polyot: Option<Polyot>,
    /// Предмет взят пальцем: где он сейчас.
    pub nesut: Option<(i32, i32)>,
    palets: bool,
    /// Сколько шагов назад нажали на сам предмет.
    pub sprosil: Option<u32>,
}

impl Razlozhi {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mesto(&self, i: usize) -> (i32, i32) {
        let n = self.korobki.len();
        let shag = if n > 2 { 400 } else { 480 };
        (v_ryad(i, n, shag), KOROBKI_Y)
    }

    /// Что сейчас лежит посередине.
    pub fn predmet(&self) -> Option<u8> {
        self.predmety.get(self.razlozheno).copied()
    }

    fn polozhit(&mut self, korobka: usize, otkuda: (i32, i32), s: &mut Stol) {
        let Some(vid) = self.predmet().filter(|_| self.polyot.is_none()) else {
            return;
        };
        if korobka >= self.korobki.len() {
            return;
        }
        let verno = self.korobki[korobka] == vid;
        self.sprosil = None;
        self.polyot = Some(Polyot {
            korobka,
            verno,
            otkuda,
            proshlo: 0,
        });
        if verno {
            s.verno();
        } else {
            s.mimo();
        }
    }
}

impl Pravila for Razlozhi {
    fn razdat(&mut self, s: &mut Stol) {
        let mut vidy: Vec<u8> = (0..VIDOV).collect();
        s.peremeshat(&mut vidy);
        vidy.truncate(usize::from(s.hod.v_kone(&KOROBOK)));
        let skolko = s.hod.v_kone(&PREDMETOV);
        // Каждой коробке хоть что-то достанется.
        let mut predmety: Vec<u8> = (0..skolko).map(|i| vidy[i % vidy.len()]).collect();
        s.peremeshat(&mut predmety);
        *self = Razlozhi {
            vnutri: vec![0; vidy.len()],
            korobki: vidy,
            predmety,
            ..Self::default()
        };
    }

    fn deystvie(&mut self, a: Action, s: &mut Stol) {
        // Перенос считается по пальцу: у коробки запас шире, чем у цели.
        let Action::Target(TargetId(id)) = a else { return };
        if self.polyot.is_some() {
            return;
        }
        if id == ID_PREDMET {
            self.sprosil = Some(0);
        } else if id >= ID_KOROBKA {
            self.polozhit((id - ID_KOROBKA) as usize, PREDMET, s);
        }
    }

    fn palets(&mut self, gde: Option<(i32, i32)>, s: &mut Stol) {
        let byl = std::mem::replace(&mut self.palets, gde.is_some());
        let leg = gde.is_some() && !byl;
        match gde {
            Some((x, y)) if self.nesut.is_some() => self.nesut = Some((x, y)),
            Some((x, y)) if leg && self.polyot.is_none() && self.predmet().is_some() => {
                let ryadom = (x - PREDMET.0).abs() <= PREDMET_R / 2 && (y - PREDMET.1).abs() <= PREDMET_R / 2;
                if ryadom {
                    self.nesut = Some((x, y));
                    s.sobytie(EV_VZYAL);
                }
            }
            Some(_) => {}
            None => {
                let Some((x, y)) = self.nesut.take() else { return };
                let popal = |i: &usize| {
                    let (kx, ky) = self.mesto(*i);
                    (x - kx).abs() <= KOROBKA.0 / 2 + ZAPAS / 2 && (y - ky).abs() <= KOROBKA.1 / 2 + ZAPAS
                };
                let nayden = (0..self.korobki.len()).find(popal);
                if let Some(i) = nayden {
                    self.polozhit(i, (x, y), s);
                }
            }
        }
    }

    fn shag(&mut self, s: &mut Stol) {
        if let Some(n) = &mut self.sprosil {
            *n += 1;
        }
        let Some(p) = &mut self.polyot else { return };
        p.proshlo += 1;
        if p.proshlo < if p.verno { LETIT } else { TUDA_I_OBRATNO } {
            return;
        }
        if p.verno {
            self.vnutri[p.korobka] += 1;
            self.razlozheno += 1;
            if self.razlozheno == self.predmety.len() {
                s.kon_proyden();
            }
        }
        self.polyot = None;
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        if self.polyot.is_some() || self.predmet().is_none() {
            return Vec::new();
        }
        let mut vse = vec![tsel(
            ID_PREDMET,
            PREDMET,
            (PREDMET_R, PREDMET_R),
            Trigger::OnRelease,
        )];
        vse.extend(
            (0..self.korobki.len())
                .map(|i| tsel(ID_KOROBKA + i as u32, self.mesto(i), KOROBKA, Trigger::OnRelease)),
        );
        vse
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        let vid = self.predmet().filter(|_| self.polyot.is_none())?;
        let i = self.korobki.iter().position(|&k| k == vid)?;
        Some(TargetId(ID_KOROBKA + i as u32))
    }

    /// Рука ведёт предмет в его коробку.
    fn ruka(&self) -> Vec<(i32, i32)> {
        let Some(vid) = self.predmet().filter(|_| self.polyot.is_none()) else {
            return Vec::new();
        };
        let kuda = self.korobki.iter().position(|&k| k == vid);
        kuda.map(|i| vec![PREDMET, self.mesto(i)]).unwrap_or_default()
    }
}
