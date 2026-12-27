//! «Пары»: две одинаковые карточки, крышки или дверцы. В начале кона все открыты,
//! чтобы было что запоминать.

use super::{tsel, v_ryad, Hod, Pravila, Stol, EV_OTKAT, EV_VZYAL};
use contract::{Action, Target, TargetId, Trigger};

/// Сколько разных картинок нужно игре.
pub const VIDOV: u8 = 4;
const PAR: [u8; 3] = [2, 3, 4];
/// Размер карточки, шаг между серединами, строки.
pub const KARTOCHKA: i32 = 240;
const SHAG: i32 = 290;
const STROKI: [i32; 2] = [420, 745];
/// Столько шагов карточка поворачивается.
pub const POVOROT: u32 = 16;
/// Столько в начале видно всё; столько видно две разные.
const POKAZ: u32 = 170;
const RAZNYE: u32 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kartochka {
    pub vid: u8,
    pub otkryta: bool,
    pub naydena: bool,
    /// Насколько она повёрнута лицом: от нуля до [`POVOROT`].
    pub povorot: u32,
    /// Шаги с тех пор, как нашлась пара.
    pub rada: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pary {
    pub kartochki: Vec<Kartochka>,
    /// Открытая карточка, к которой ищут пару.
    pub pervaya: Option<usize>,
    /// Карточки видны ещё столько шагов, потом закроются.
    pub vidno: u32,
}

impl Pary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mesto(i: usize, n: usize) -> (i32, i32) {
        let v_stroke = n / 2;
        (
            v_ryad(i % v_stroke.max(1), v_stroke, SHAG),
            STROKI[(i / v_stroke.max(1)).min(1)],
        )
    }

    /// Пара к открытой карточке.
    pub fn para(&self) -> Option<usize> {
        let p = self.pervaya?;
        let vid = self.kartochki[p].vid;
        (0..self.kartochki.len()).find(|&i| i != p && self.kartochki[i].vid == vid)
    }
}

impl Pravila for Pary {
    fn razdat(&mut self, s: &mut Stol) {
        let mut vidy: Vec<u8> = (0..VIDOV).collect();
        s.peremeshat(&mut vidy);
        vidy.truncate(usize::from(s.hod.v_kone(&PAR)));
        let mut vse: Vec<u8> = vidy.iter().chain(&vidy).copied().collect();
        s.peremeshat(&mut vse);
        let novaya = |vid| Kartochka {
            vid,
            otkryta: true,
            naydena: false,
            povorot: 0,
            rada: 0,
        };
        self.kartochki = vse.into_iter().map(novaya).collect();
        self.pervaya = None;
        self.vidno = POKAZ;
    }

    fn deystvie(&mut self, a: Action, s: &mut Stol) {
        let Action::Target(TargetId(id)) = a else { return };
        let i = (id as usize).wrapping_sub(1);
        if self.vidno > 0 {
            return;
        }
        let Some(k) = self.kartochki.get_mut(i).filter(|k| !k.otkryta) else {
            return;
        };
        k.otkryta = true;
        let vid = k.vid;
        s.sobytie(EV_VZYAL);
        let Some(p) = self.pervaya else {
            self.pervaya = Some(i);
            return;
        };
        if self.kartochki[p].vid != vid {
            self.vidno = RAZNYE;
            return;
        }
        self.pervaya = None;
        for j in [p, i] {
            self.kartochki[j].naydena = true;
        }
        s.verno();
        if self.kartochki.iter().all(|k| k.naydena) {
            s.kon_proyden();
        }
    }

    fn shag(&mut self, s: &mut Stol) {
        for k in &mut self.kartochki {
            k.povorot = match k.otkryta {
                true => (k.povorot + 1).min(POVOROT),
                false => k.povorot.saturating_sub(1),
            };
            k.rada += u32::from(k.naydena);
        }
        if self.vidno == 0 {
            return;
        }
        self.vidno -= 1;
        if self.vidno == 0 {
            for k in self.kartochki.iter_mut().filter(|k| !k.naydena) {
                k.otkryta = false;
            }
            s.sobytie(EV_OTKAT);
            // Если пара не сошлась, это ошибка; показ в начале кона нет.
            if self.pervaya.take().is_some() {
                s.oshibka();
            }
        }
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        if self.vidno > 0 {
            return Vec::new();
        }
        let n = self.kartochki.len();
        let vse = self.kartochki.iter().enumerate();
        vse.filter(|(_, k)| !k.otkryta)
            .map(|(i, _)| {
                let razmer = (KARTOCHKA, KARTOCHKA);
                tsel(i as u32 + 1, Self::mesto(i, n), razmer, Trigger::OnTouch)
            })
            .collect()
    }

    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        if self.vidno > 0 {
            return None;
        }
        let zakrytaya = || self.kartochki.iter().position(|k| !k.otkryta);
        let i = self.para().or_else(zakrytaya)?;
        Some(TargetId(i as u32 + 1))
    }
}
