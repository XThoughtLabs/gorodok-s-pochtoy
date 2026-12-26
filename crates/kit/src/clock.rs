//! Шаги активного времени по 1/60 секунды (раздел 6 архитектуры).
//!
//! Оболочка отдаёт сюда длительность кадра, а получает число шагов. За кадр выдаётся
//! не больше шести шагов: время сверх этого отбрасывается, игра замедляется, а не
//! догоняет.

use contract::STEPS_PER_SECOND;

/// Наибольшее число шагов за один кадр.
pub const MAX_STEPS_PER_FRAME: u32 = 6;

const HALF_STEP: f64 = 0.5 / STEPS_PER_SECOND as f64;

impl Default for StepClock {
    fn default() -> Self {
        Self::new()
    }
}

/// Счётчик шагов.
#[derive(Clone, Debug)]
pub struct StepClock {
    /// Накопленное время в секундах, меньше одного шага.
    acc: f64,
    /// Номер следующего шага.
    next_step: u64,
}

impl StepClock {
    /// Отсчёт начинается с середины шага. Иначе при 60 кадрах в секунду малейшая
    /// неровность часов давала бы то ноль, то два шага за кадр, и движение дрожало бы.
    pub fn new() -> Self {
        StepClock {
            acc: HALF_STEP,
            next_step: 0,
        }
    }

    /// Номер шага, который будет выдан следующим. Действие кадра получает этот номер.
    pub fn next_step(&self) -> u64 {
        self.next_step
    }

    /// Принимает длительность кадра и возвращает число шагов для этого кадра.
    /// Отрицательная и нечисловая длительность считается нулём.
    pub fn advance(&mut self, frame_seconds: f64) -> u32 {
        let step = 1.0 / STEPS_PER_SECOND as f64;
        if frame_seconds.is_finite() && frame_seconds > 0.0 {
            self.acc += frame_seconds;
        }
        // Небольшой допуск, чтобы 1/60 при 60 кадрах не терял шаг на округлении.
        let mut steps = ((self.acc + 1e-9) / step).floor() as u64;
        if steps > MAX_STEPS_PER_FRAME as u64 {
            steps = MAX_STEPS_PER_FRAME as u64;
            self.acc = HALF_STEP;
        } else {
            self.acc = (self.acc - steps as f64 * step).max(0.0);
        }
        self.next_step += steps;
        steps as u32
    }

    /// Сбрасывает накопленное время. Вызывается при возврате из паузы.
    pub fn resume(&mut self) {
        self.acc = HALF_STEP;
    }

    /// Доля между двумя шагами, от 0 до 1, для плавного рисования.
    pub fn alpha(&self) -> f32 {
        (self.acc * STEPS_PER_SECOND as f64).clamp(0.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_frames_per_second_give_one_step_each() {
        let mut c = StepClock::new();
        for _ in 0..600 {
            assert_eq!(c.advance(1.0 / 60.0), 1);
        }
        assert_eq!(c.next_step(), 600);
    }

    #[test]
    fn uneven_sixty_hertz_frames_still_give_one_step_each() {
        // Кадры то на 0,1 мс короче, то длиннее: ни один не должен дать 0 или 2 шага.
        let mut c = StepClock::new();
        for i in 0..36_000 {
            let jitter = if i % 2 == 0 { 0.0001 } else { -0.0001 };
            assert_eq!(c.advance(1.0 / 60.0 + jitter), 1, "кадр {i}");
        }
    }

    #[test]
    fn thirty_frames_per_second_give_two_steps_each() {
        let mut c = StepClock::new();
        for _ in 0..30 {
            assert_eq!(c.advance(1.0 / 30.0), 2);
        }
        assert_eq!(c.next_step(), 60);
    }

    #[test]
    fn long_frame_is_capped_at_six_steps_and_rest_is_dropped() {
        let mut c = StepClock::new();
        assert_eq!(c.advance(2.0), 6);
        // Отброшенное время не догоняется следующим кадром.
        assert_eq!(c.advance(1.0 / 60.0), 1);
        assert_eq!(c.next_step(), 7);
    }

    #[test]
    fn short_frames_accumulate() {
        let mut c = StepClock::new();
        let total: u32 = (0..240).map(|_| c.advance(1.0 / 240.0)).sum();
        assert_eq!(total, 60);
    }

    #[test]
    fn bad_durations_are_ignored() {
        let mut c = StepClock::new();
        assert_eq!(c.advance(-1.0), 0);
        assert_eq!(c.advance(f64::NAN), 0);
        assert_eq!(c.advance(f64::INFINITY), 0);
        assert_eq!(c.next_step(), 0);
    }

    #[test]
    fn resume_returns_to_half_step() {
        let mut c = StepClock::new();
        c.advance(0.4 / 60.0);
        c.resume();
        assert!((c.alpha() - 0.5).abs() < 1e-6);
        assert_eq!(c.advance(0.4 / 60.0), 0);
        assert_eq!(c.advance(0.2 / 60.0), 1);
    }
}
