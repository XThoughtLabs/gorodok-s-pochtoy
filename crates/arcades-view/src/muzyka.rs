//! Громкость трёх петель музыки аркады: основа и два слоя.
//!
//! Все три петли запускаются вместе и играют всё время; слой слышен или нет
//! только за счёт громкости. Переход занимает полсекунды.

use arcades::muzyka::{OSNOVA, POCHTI, POLUCHAETSYA};

pub const PEREHOD: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sloi {
    /// Громкость сейчас: основа, «получается», «почти готово».
    pub gromkost: [f32; 3],
    pub tsel: [f32; 3],
}

impl Default for Sloi {
    fn default() -> Self {
        Sloi {
            gromkost: [1.0, 0.0, 0.0],
            tsel: [1.0, 0.0, 0.0],
        }
    }
}

impl Sloi {
    /// Уровень из события `muzyka`.
    pub fn uroven(&mut self, n: u32) {
        self.tsel = match n {
            OSNOVA => [1.0, 0.0, 0.0],
            POLUCHAETSYA => [1.0, 1.0, 0.0],
            POCHTI => [1.0, 1.0, 1.0],
            _ => self.tsel,
        };
    }

    /// Двигает громкость к цели. Возвращает `true`, если что-то изменилось.
    pub fn kadr(&mut self, dt: f32) -> bool {
        let shag = dt.max(0.0) / PEREHOD;
        let mut izmenilos = false;
        for (g, t) in self.gromkost.iter_mut().zip(self.tsel) {
            let novaya = if *g < t {
                (*g + shag).min(t)
            } else {
                (*g - shag).max(t)
            };
            izmenilos |= novaya != *g;
            *g = novaya;
        }
        izmenilos
    }
}
