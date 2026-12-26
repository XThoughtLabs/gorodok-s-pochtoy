//! Нажатия мышью и пальцами в том порядке и в тех точках, где они случились.
//!
//! Готовое «где сейчас мышь» для пальцев не годится: движение второго пальца
//! в том же кадре подменяет точку нажатия первого. Поэтому берём точку из
//! самого события.

use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::miniquad::{window::dpi_scale, EventHandler, MouseButton, TouchPhase};

/// Мышь считается ещё одним пальцем.
const MYSH: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nazhatie {
    /// Палец коснулся экрана в точке окна.
    Nachalo { palets: u64, x: f32, y: f32 },
    /// Палец поднят или касание отменено.
    Konets { palets: u64 },
}

pub struct Nazhatiya {
    podpiska: usize,
    kadr: Vec<Nazhatie>,
}

impl Nazhatiya {
    pub fn novye() -> Self {
        // Касание не должно приходить ещё и как нажатие мыши.
        macroquad::input::simulate_mouse_with_touch(false);
        Nazhatiya {
            podpiska: register_input_subscriber(),
            kadr: Vec::new(),
        }
    }

    /// Всё, что случилось с прошлого кадра.
    pub fn za_kadr(&mut self) -> Vec<Nazhatie> {
        let podpiska = self.podpiska;
        repeat_all_miniquad_input(self, podpiska);
        std::mem::take(&mut self.kadr)
    }
}

impl EventHandler for Nazhatiya {
    fn update(&mut self) {}
    fn draw(&mut self) {}

    fn mouse_button_down_event(&mut self, knopka: MouseButton, x: f32, y: f32) {
        if knopka == MouseButton::Left {
            let d = dpi_scale();
            self.kadr.push(Nazhatie::Nachalo {
                palets: MYSH,
                x: x / d,
                y: y / d,
            });
        }
    }

    fn mouse_button_up_event(&mut self, knopka: MouseButton, _x: f32, _y: f32) {
        if knopka == MouseButton::Left {
            self.kadr.push(Nazhatie::Konets { palets: MYSH });
        }
    }

    fn touch_event(&mut self, faza: TouchPhase, palets: u64, x: f32, y: f32) {
        let d = dpi_scale();
        match faza {
            TouchPhase::Started => self.kadr.push(Nazhatie::Nachalo {
                palets,
                x: x / d,
                y: y / d,
            }),
            TouchPhase::Ended | TouchPhase::Cancelled => self.kadr.push(Nazhatie::Konets { palets }),
            TouchPhase::Moved => {}
        }
    }
}
