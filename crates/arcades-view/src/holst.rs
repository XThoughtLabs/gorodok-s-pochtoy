//! Холст 1920×1080: простые фигуры в точках холста.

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

    /// Смесь с другим цветом: 0 это этот цвет, 1 это другой.
    pub fn smes(self, drugoy: Tsvet, dolya: f32) -> Self {
        let d = dolya.clamp(0.0, 1.0);
        let kanal = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * d).round() as u8;
        Tsvet {
            r: kanal(self.r, drugoy.r),
            g: kanal(self.g, drugoy.g),
            b: kanal(self.b, drugoy.b),
            a: self.a + (drugoy.a - self.a) * d,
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

/// Часть холста: точка (0, 0) рисунка ложится в (`x`, `y`), размеры умножаются
/// на `k`. Так один и тот же рисунок идёт и в сцену, и на плитку меню.
pub struct Chast<'a> {
    pub h: &'a mut dyn Holst,
    pub x: f32,
    pub y: f32,
    pub k: f32,
}

impl Holst for Chast<'_> {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, tsvet: Tsvet) {
        let k = self.k;
        self.h
            .pryamougolnik(self.x + x * k, self.y + y * k, w * k, h * k, tsvet);
    }
    fn krug(&mut self, cx: f32, cy: f32, r: f32, tsvet: Tsvet) {
        let k = self.k;
        self.h.krug(self.x + cx * k, self.y + cy * k, r * k, tsvet);
    }
    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, tsvet: Tsvet) {
        let k = self.k;
        self.h
            .oval(self.x + cx * k, self.y + cy * k, rx * k, ry * k, tsvet);
    }
    fn liniya(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, tolshchina: f32, tsvet: Tsvet) {
        let (x, y, k) = (self.x, self.y, self.k);
        self.h.liniya(
            x + x1 * k,
            y + y1 * k,
            x + x2 * k,
            y + y2 * k,
            tolshchina * k,
            tsvet,
        );
    }
    fn treugolnik(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), tsvet: Tsvet) {
        let (x, y, k) = (self.x, self.y, self.k);
        let p = |t: (f32, f32)| (x + t.0 * k, y + t.1 * k);
        self.h.treugolnik(p(a), p(b), p(c), tsvet);
    }
}
