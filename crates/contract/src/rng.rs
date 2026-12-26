//! Простой воспроизводимый генератор для тестов игр. В игре генератор даёт ядро.

use crate::Rng;

/// Xorshift на 32 бита. Одинаковое зерно даёт одинаковый ряд на любой платформе.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Xorshift32 {
    state: u32,
}

impl Xorshift32 {
    /// Зерно 0 заменяется на ненулевое: с нулём генератор выдаёт одни нули.
    pub fn new(seed: u32) -> Self {
        Xorshift32 {
            state: if seed == 0 { 0x9E37_79B9 } else { seed },
        }
    }

    /// Текущее состояние, чтобы ядро могло записать его в снимок.
    pub fn state(&self) -> u32 {
        self.state
    }
}

impl Rng for Xorshift32 {
    fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_gives_same_sequence() {
        let mut a = Xorshift32::new(42);
        let mut b = Xorshift32::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn known_first_values() {
        // Закреплённые значения: изменение алгоритма сломает воспроизводимость тестов аркад.
        let mut r = Xorshift32::new(1);
        assert_eq!(r.next_u32(), 270_369);
        assert_eq!(r.next_u32(), 67_634_689);
    }

    #[test]
    fn zero_seed_is_replaced() {
        let mut r = Xorshift32::new(0);
        assert_ne!(r.next_u32(), 0);
    }
}
