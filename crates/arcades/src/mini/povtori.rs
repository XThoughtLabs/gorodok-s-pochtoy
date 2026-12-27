//! «Повтори»: дятел стучит, кастрюли поют, ракеты взлетают. Сначала смотри, потом повтори.

use super::{tsel, v_ryad, Hod, Pravila, Stol, EV_NOTA, EV_SMOTRI};
use contract::{Action, Target, TargetId, Trigger};

pub const KONOV: u8 = 5;
/// Сколько звуков повторить в каждом коне.
const DLINA: [usize; 5] = [2, 2, 3, 3, 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Сколько предметов: три или четыре.
    pub predmetov: u8,
}

/// Столько шагов звучит предмет и столько тишины до следующего.
pub const ZVUCHIT: u32 = 36;
const TISHINA: u32 = 14;
/// Перед показом и перед повторным показом.
const PERED: u32 = 40;
const PERED_SNOVA: u32 = 110;
/// Перед самым первым показом хозяин говорит, что делать.
const PERED_PERVYM: u32 = 170;
pub const PREDMETY_Y: i32 = 760;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Povtori {
    pub predmetov: u8,
    pub zadanie: Vec<u8>,
    /// Идёт показ: который звук следующий и сколько шагов до него.
    pub pokaz: Option<(usize, u32)>,
    /// Сколько звуков ребёнок уже повторил.
    pub povtoreno: usize,
    /// Какой предмет звучит и сколько шагов ещё.
    pub zvuchit: Option<(u8, u32)>,
    /// Ребёнок нажал не тот: который и сколько шагов ещё качается.
    pub ne_tot: Option<(u8, u32)>,
}

impl Povtori {
    pub fn new(c: &Chisla) -> Self {
        Povtori {
            predmetov: c.predmetov,
            zadanie: Vec::new(),
            pokaz: None,
            povtoreno: 0,
            zvuchit: None,
            ne_tot: None,
        }
    }

    pub fn mesto(&self, i: usize) -> (i32, i32) {
        let shag = if self.predmetov > 3 { 300 } else { 390 };
        (v_ryad(i, usize::from(self.predmetov), shag), PREDMETY_Y)
    }

    fn razmer(&self) -> (i32, i32) {
        (if self.predmetov > 3 { 250 } else { 320 }, 330)
    }

    fn zazvuchat(&mut self, i: u8, s: &mut Stol) {
        self.zvuchit = Some((i, ZVUCHIT));
        s.sobytie_s(EV_NOTA, i32::from(i) + 1);
    }
}

impl Pravila for Povtori {
    fn razdat(&mut self, s: &mut Stol) {
        let dlina = s.hod.v_kone(&DLINA);
        let mut zadanie: Vec<u8> = Vec::new();
        while zadanie.len() < dlina {
            // Два одинаковых подряд легко принять за один, поэтому их не бывает.
            let i = s.sluchay(self.predmetov);
            if zadanie.last() != Some(&i) {
                zadanie.push(i);
            }
        }
        self.zadanie = zadanie;
        self.povtoreno = 0;
        self.zvuchit = None;
        self.ne_tot = None;
        self.pokaz = Some((0, if s.hod.kon == 0 { PERED_PERVYM } else { PERED }));
    }

    fn deystvie(&mut self, a: Action, s: &mut Stol) {
        let Action::Target(TargetId(id)) = a else { return };
        let i = id.wrapping_sub(1);
        if self.pokaz.is_some() || i >= u32::from(self.predmetov) {
            return;
        }
        let i = i as u8;
        if self.zadanie.get(self.povtoreno) != Some(&i) {
            self.ne_tot = Some((i, ZVUCHIT));
            self.povtoreno = 0;
            self.pokaz = Some((0, PERED_SNOVA));
            s.mimo();
            return;
        }
        self.zazvuchat(i, s);
        self.povtoreno += 1;
        if self.povtoreno == self.zadanie.len() {
            s.verno();
            s.kon_proyden();
        }
    }

    fn shag(&mut self, s: &mut Stol) {
        for z in [&mut self.zvuchit, &mut self.ne_tot] {
            if let Some((_, n)) = z {
                *n -= 1;
                if *n == 0 {
                    *z = None;
                }
            }
        }
        if !s.hod.idyot() {
            return;
        }
        let Some((i, n)) = self.pokaz else { return };
        if n > 1 {
            self.pokaz = Some((i, n - 1));
            return;
        }
        if i == 0 {
            s.sobytie(EV_SMOTRI);
        }
        if i >= self.zadanie.len() {
            self.pokaz = None;
            return;
        }
        self.zazvuchat(self.zadanie[i], s);
        self.pokaz = Some((i + 1, ZVUCHIT + TISHINA));
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        if self.pokaz.is_some() {
            return Vec::new();
        }
        (0..usize::from(self.predmetov))
            .map(|i| {
                let id = i as u32 + 1;
                tsel(id, self.mesto(i), self.razmer(), Trigger::OnTouch)
            })
            .collect()
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        if self.pokaz.is_some() {
            return None;
        }
        let i = *self.zadanie.get(self.povtoreno)?;
        Some(TargetId(u32::from(i) + 1))
    }
}
