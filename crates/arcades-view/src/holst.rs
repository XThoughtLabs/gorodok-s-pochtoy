//! Холст 1920×1080: простые фигуры в точках холста.

pub const HOLST_W: f32 = 1920.0;
pub const HOLST_H: f32 = 1080.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tsvet {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// Непрозрачность от 0 до 1.
    pub a: f32,
}

impl Tsvet {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Tsvet { r, g, b, a: 1.0 }
    }

    /// Тот же цвет с другой непрозрачностью.
    pub fn s_prozrachnostyu(self, a: f32) -> Self {
        Tsvet {
            a: a.clamp(0.0, 1.0),
            ..self
        }
    }
}

/// То, на чём рисует сцена. Порядок вызовов это порядок слоёв: позже значит выше.
pub trait Holst {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, tsvet: Tsvet);
    fn krug(&mut self, cx: f32, cy: f32, r: f32, tsvet: Tsvet);
    /// Овал с полуосями `rx` и `ry`.
    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, tsvet: Tsvet);
    fn liniya(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, tolshchina: f32, tsvet: Tsvet);
    fn treugolnik(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), tsvet: Tsvet);
}

/// Как холст ложится в окно: безопасная область 1440×1080 видна всегда,
/// поля по бокам видны, если окно шире.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Okno {
    pub masshtab: f32,
    pub sdvig_x: f32,
    pub sdvig_y: f32,
}

impl Okno {
    pub fn novoe(shirina: f32, vysota: f32) -> Self {
        let masshtab = (shirina / 1440.0).min(vysota / HOLST_H).max(0.001);
        Okno {
            masshtab,
            sdvig_x: (shirina - HOLST_W * masshtab) / 2.0,
            sdvig_y: (vysota - HOLST_H * masshtab) / 2.0,
        }
    }

    /// Точка окна в точках холста.
    pub fn v_holst(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (x - self.sdvig_x) / self.masshtab,
            (y - self.sdvig_y) / self.masshtab,
        )
    }

    /// Точка холста в точках окна.
    pub fn v_okno(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.masshtab + self.sdvig_x, y * self.masshtab + self.sdvig_y)
    }
}
