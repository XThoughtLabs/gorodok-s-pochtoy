//! «Найди»: чья это тень, где такая же шишка. Наверху образец, внизу карточки.
//!
//! Неверная карточка качается и гаснет, поэтому верная рано или поздно остаётся одна.

use super::{tsel, v_ryad, Hod, Pravila, Stol, RADOST};
use contract::{Action, Target, TargetId, Trigger};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Сколько разных картинок в игре.
    pub vidov: u8,
}

const KARTOCHEK: [usize; 3] = [3, 3, 4];
/// Вопросов в каждом коне.
pub const VOPROSOV: u8 = 2;
/// Сторона карточки и расстояние между серединами.
pub const KARTOCHKA: i32 = 250;
const SHAG: i32 = 300;
pub const KARTOCHKI_Y: i32 = 820;
/// Столько шагов качается неверная карточка.
pub const KACHAETSYA: u32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kartochka {
    pub vid: u8,
    /// Её уже пробовали, она не та.
    pub pogasla: bool,
    pub kachaetsya: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vyberi {
    vidov: u8,
    pub obrazets: u8,
    pub kartochki: Vec<Kartochka>,
    /// Верная карточка нажата и летит к образцу: которая и сколько шагов.
    pub ugadano: Option<(usize, u32)>,
    pub vopros: u8,
    /// О ком ещё не спрашивали.
    ostalis: Vec<u8>,
}

impl Vyberi {
    pub fn new(c: &Chisla) -> Self {
        Vyberi {
            vidov: c.vidov,
            obrazets: 0,
            kartochki: Vec::new(),
            ugadano: None,
            vopros: 0,
            ostalis: Vec::new(),
        }
    }

    pub fn mesto(i: usize, n: usize) -> (i32, i32) {
        (v_ryad(i, n, SHAG), KARTOCHKI_Y)
    }

    fn sprosit(&mut self, s: &mut Stol) {
        if self.ostalis.is_empty() {
            self.ostalis = (0..self.vidov).filter(|&v| v != self.obrazets).collect();
            s.peremeshat(&mut self.ostalis);
        }
        self.obrazets = self.ostalis.pop().unwrap_or(0);
        let mut drugie: Vec<u8> = (0..self.vidov).filter(|&v| v != self.obrazets).collect();
        s.peremeshat(&mut drugie);
        drugie.truncate(s.hod.v_kone(&KARTOCHEK) - 1);
        drugie.push(self.obrazets);
        s.peremeshat(&mut drugie);
        let novaya = |vid| Kartochka {
            vid,
            pogasla: false,
            kachaetsya: 0,
        };
        self.kartochki = drugie.into_iter().map(novaya).collect();
        self.ugadano = None;
    }
}

impl Pravila for Vyberi {
    fn razdat(&mut self, s: &mut Stol) {
        self.vopros = 0;
        self.sprosit(s);
    }

    fn deystvie(&mut self, a: Action, s: &mut Stol) {
        let Action::Target(TargetId(id)) = a else { return };
        let i = (id as usize).wrapping_sub(1);
        if self.ugadano.is_some() {
            return;
        }
        let Some(k) = self.kartochki.get_mut(i).filter(|k| !k.pogasla) else {
            return;
        };
        if k.vid != self.obrazets {
            k.pogasla = true;
            k.kachaetsya = KACHAETSYA;
            s.mimo();
            return;
        }
        self.ugadano = Some((i, 0));
        s.verno();
        if self.vopros + 1 >= VOPROSOV {
            s.kon_proyden();
        }
    }

    fn shag(&mut self, s: &mut Stol) {
        for k in &mut self.kartochki {
            k.kachaetsya = k.kachaetsya.saturating_sub(1);
        }
        if let Some((_, n)) = &mut self.ugadano {
            *n += 1;
            if *n >= RADOST && s.hod.idyot() {
                self.vopros += 1;
                self.sprosit(s);
            }
        }
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        if self.ugadano.is_some() {
            return Vec::new();
        }
        let n = self.kartochki.len();
        let vse = self.kartochki.iter().enumerate();
        vse.filter(|(_, k)| !k.pogasla)
            .map(|(i, _)| {
                let razmer = (KARTOCHKA, KARTOCHKA);
                tsel(i as u32 + 1, Self::mesto(i, n), razmer, Trigger::OnTouch)
            })
            .collect()
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        if self.ugadano.is_some() {
            return None;
        }
        let i = self.kartochki.iter().position(|k| k.vid == self.obrazets)?;
        Some(TargetId(i as u32 + 1))
    }
}
