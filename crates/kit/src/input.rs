//! Сбор сырого ввода из движка: мышь, касания, сворачивание окна.
//!
//! Касания и мышь идут раздельно: подмена касаний мышью выключена, иначе одно
//! касание пришло бы дважды. Точки отдаются в тех же единицах, что и размер экрана.

use crate::gesture::{is_mouse, PointerId, RawInput, MOUSE};
use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::miniquad::{self, EventHandler, MouseButton, TouchPhase};
use std::collections::HashMap;

/// Все кнопки мыши равны, но у каждой свой номер указателя: подъём правой кнопки
/// не завершает жест левой, а вторая кнопка во время жеста не учитывается.
fn mouse_pointer(button: MouseButton) -> u64 {
    match button {
        MouseButton::Left => MOUSE,
        MouseButton::Right => MOUSE - 1,
        MouseButton::Middle => MOUSE - 2,
        MouseButton::Unknown => MOUSE - 3,
    }
}

/// Источник сырого ввода. Создаётся один раз после открытия окна.
pub struct Input {
    subscriber: usize,
    collector: Collector,
}

#[derive(Default)]
struct Collector {
    events: Vec<RawInput>,
    dpi: f32,
    /// Где сейчас мышь и каждый палец на экране.
    mouse: (f32, f32),
    /// Нажатая кнопка мыши.
    button: Option<PointerId>,
    fingers: HashMap<PointerId, (f32, f32)>,
}

impl EventHandler for Collector {
    fn update(&mut self) {}
    fn draw(&mut self) {}

    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        self.mouse = (x / self.dpi, y / self.dpi);
    }

    fn mouse_button_down_event(&mut self, button: MouseButton, x: f32, y: f32) {
        self.mouse = (x / self.dpi, y / self.dpi);
        self.button = Some(mouse_pointer(button));
        self.events.push(RawInput::Down {
            pointer: mouse_pointer(button),
            x: x / self.dpi,
            y: y / self.dpi,
        });
    }

    fn mouse_button_up_event(&mut self, button: MouseButton, x: f32, y: f32) {
        self.button = None;
        self.events.push(RawInput::Up {
            pointer: mouse_pointer(button),
            x: x / self.dpi,
            y: y / self.dpi,
        });
    }

    fn touch_event(&mut self, phase: TouchPhase, id: u64, x: f32, y: f32) {
        let (x, y) = (x / self.dpi, y / self.dpi);
        match phase {
            TouchPhase::Started | TouchPhase::Moved => self.fingers.insert(id, (x, y)),
            TouchPhase::Ended | TouchPhase::Cancelled => self.fingers.remove(&id),
        };
        match phase {
            TouchPhase::Started => self.events.push(RawInput::Down { pointer: id, x, y }),
            TouchPhase::Ended => self.events.push(RawInput::Up { pointer: id, x, y }),
            TouchPhase::Cancelled => self.events.push(RawInput::Cancel { pointer: id }),
            TouchPhase::Moved => {}
        }
    }

    fn window_minimized_event(&mut self) {
        // Подъём пальца в свёрнутую игру может не прийти. Кто и правда ещё лежит, отметится
        // первым же движением.
        self.fingers.clear();
        self.button = None;
        self.events.push(RawInput::Paused);
    }

    fn window_restored_event(&mut self) {
        self.events.push(RawInput::Resumed);
    }
}

impl Input {
    pub fn new() -> Input {
        macroquad::input::simulate_mouse_with_touch(false);
        Input {
            subscriber: register_input_subscriber(),
            collector: Collector::default(),
        }
    }

    /// События, пришедшие с прошлого вызова, по порядку. Вызывать каждый кадр.
    pub fn poll(&mut self) -> Vec<RawInput> {
        let dpi = miniquad::window::dpi_scale();
        self.collector.dpi = if dpi > 0.0 { dpi } else { 1.0 };
        repeat_all_miniquad_input(&mut self.collector, self.subscriber);
        std::mem::take(&mut self.collector.events)
    }

    /// Где сейчас палец или мышь: точка экрана. Нужна, чтобы взятый предмет ехал за рукой.
    pub fn position(&self, pointer: PointerId) -> Option<(f32, f32)> {
        if is_mouse(pointer) {
            Some(self.collector.mouse)
        } else {
            self.collector.fingers.get(&pointer).copied()
        }
    }

    /// Все, кто сейчас прижат к экрану, и где: точки экрана.
    pub fn held(&self) -> Vec<(PointerId, (f32, f32))> {
        let c = &self.collector;
        let fingers = c.fingers.iter().map(|(&p, &at)| (p, at));
        fingers.chain(c.button.map(|p| (p, c.mouse))).collect()
    }
}

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finger_lost_while_minimized_is_not_held_afterwards() {
        let mut c = Collector {
            dpi: 1.0,
            ..Collector::default()
        };
        c.touch_event(TouchPhase::Started, 7, 10.0, 20.0);
        c.mouse_button_down_event(MouseButton::Left, 1.0, 1.0);
        c.window_minimized_event();
        assert!(c.fingers.is_empty() && c.button.is_none());
        c.touch_event(TouchPhase::Moved, 7, 11.0, 20.0);
        assert_eq!(c.fingers.get(&7), Some(&(11.0, 20.0)));
    }
}
