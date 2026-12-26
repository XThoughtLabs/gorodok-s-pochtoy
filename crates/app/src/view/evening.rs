//! Вечер и ночь на площади: закат, свет в окошках, луна и звёзды.

use super::{height, Moment, Pen, WHITE};
use crate::motion::ease;
use gorodok_core::content::Resident;
use gorodok_core::day::Phase;
use gorodok_core::game::{Actor, Scene};
use kit::gfx::{Painter, WHOLE};
use macroquad::color::Color;
use macroquad::texture::Texture2D;

/// Чем окрашено всё на закате и ночью.
const SUNSET: Color = Color::new(1.0, 0.80, 0.68, 1.0);
pub const NIGHT: Color = Color::new(0.33, 0.39, 0.66, 1.0);
/// Свет в окошке и его ореол.
const LIGHT: Color = Color::new(1.0, 0.80, 0.36, 1.0);
/// Луна на площади: середина и ширина.
const MOON: (f32, f32, f32) = (1220.0, 150.0, 150.0);

/// Как темно на площади и где горит свет.
#[derive(Clone, Copy)]
pub struct Dusk {
    pub shade: Color,
    /// Свет в каждом доме, от 0 до 1.
    light: [f32; 6],
    /// Насколько взошла луна.
    moon: f32,
    /// Все уже дома, на площади только голубь и Ленивец.
    pub bedtime: bool,
}

impl Dusk {
    /// `None`: на площади день.
    pub fn of(m: &Moment) -> Option<Dusk> {
        if m.game.life().day.phase != Phase::Evening && m.game.scene() != Scene::Evening {
            return None;
        }
        let age = |a: Actor| m.reactions.age(a, m.now);
        if m.game.scene() != Scene::Evening {
            let part = age(Actor::Sunset).map_or(1.0, |a| ease(a / 3.0));
            return Some(Dusk {
                shade: mix(WHITE, SUNSET, part),
                light: [part; 6],
                moon: 0.0,
                bedtime: false,
            });
        }
        let lit = m.game.lit();
        // Свет гаснет не вдруг, и вместе с ним темнеет небо.
        let light = Resident::ALL.map(|r| match age(Actor::Window(r)) {
            _ if lit.contains(&r) => 1.0,
            Some(a) => 1.0 - ease(a / 0.7),
            None => 0.0,
        });
        let dark = 1.0 - light.iter().sum::<f32>() / 6.0;
        Some(Dusk {
            shade: mix(SUNSET, NIGHT, dark),
            light,
            moon: match age(Actor::Moon) {
                _ if !lit.is_empty() => 0.0,
                Some(a) => ease(a / 2.6),
                None => 1.0,
            },
            bedtime: true,
        })
    }
}

fn mix(a: Color, b: Color, part: f32) -> Color {
    let m = |a: f32, b: f32| a + (b - a) * part;
    Color::new(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), m(a.a, b.a))
}

fn see_through(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// Окошки дома: левый, верхний, правый и нижний край в долях картинки.
fn windows(r: Resident) -> &'static [[f32; 4]] {
    match r {
        Resident::Enot => &[
            [0.195, 0.545, 0.268, 0.65],
            [0.338, 0.59, 0.392, 0.685],
            [0.478, 0.595, 0.548, 0.70],
            [0.70, 0.55, 0.79, 0.67],
        ],
        Resident::Belka => &[[0.683, 0.60, 0.732, 0.68]],
        Resident::Yozh => &[[0.216, 0.614, 0.303, 0.74], [0.715, 0.61, 0.805, 0.715]],
        Resident::Kot => &[[0.155, 0.535, 0.44, 0.80], [0.685, 0.53, 0.767, 0.695]],
        Resident::Drakonchik => &[[0.472, 0.605, 0.536, 0.757], [0.817, 0.58, 0.877, 0.715]],
        Resident::Lenivets => &[[0.617, 0.41, 0.738, 0.51]],
    }
}

/// Звёздочки и луна. Каждая звезда мерцает в свой черёд.
///
/// `moon` это картинка, её середина и ширина, `up`: насколько она взошла, `low`: ниже этой
/// строки звёзд нет.
pub fn sky(
    painter: &mut Painter,
    moon: Option<(&Texture2D, (f32, f32, f32))>,
    up: f32,
    low: f32,
    now: f32,
) {
    let shade = painter.set_shade(WHITE);
    for i in 0..26 {
        let n = i as f32;
        let (x, y) = (
            (n * 0.618_034).fract() * 1880.0 + 20.0,
            12.0 + (n * 0.381_966 + 0.13).fract() * (low - 12.0),
        );
        let twinkle = 0.55 + 0.45 * (now * (0.9 + 0.13 * (i % 5) as f32) + n * 2.1).sin();
        let r = 3.0 + 2.5 * (i % 3) as f32;
        let color = Color::new(1.0, 0.98, 0.86, up * twinkle);
        painter.spot(x, y, r * 3.0, r * 3.0, see_through(color, color.a * 0.4));
        painter.disc(x, y, r * 0.8, color);
    }
    if let Some((t, (x, y, w))) = moon {
        let y = y + 260.0 * (1.0 - up);
        let h = height(t, w);
        painter.spot(
            x,
            y,
            w * 1.5,
            w * 1.5,
            Color::new(1.0, 0.96, 0.75, 0.42 * up),
        );
        painter.image(t, x - w / 2.0, y - h / 2.0, w, h, see_through(WHITE, up));
    }
    painter.set_shade(shade);
}

impl Pen<'_> {
    /// Окошки дома, нарисованного в прямоугольнике `(x, y, w, h)`.
    pub(super) fn windows(&mut self, r: Resident, (x, y, w, h): (f32, f32, f32, f32)) {
        let Some(dusk) = self.dusk else { return };
        let light = dusk.light[r.index()];
        let shade = self.painter.set_shade(WHITE);
        for &[left, top, right, bottom] in windows(r) {
            let (x0, y0, x1, y1) = (x + left * w, y + top * h, x + right * w, y + bottom * h);
            let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            // Тёмное стекло, поверх него свет.
            let glass = Color::new(0.10, 0.13, 0.30, 0.55 * (1.0 - light));
            self.painter.rect(x0, y0, x1 - x0, y1 - y0, glass);
            if light <= 0.0 {
                continue;
            }
            let (rx, ry) = ((x1 - x0) * 1.3 + 16.0, (y1 - y0) * 1.1 + 16.0);
            self.painter
                .spot(cx, cy, rx, ry, see_through(LIGHT, 0.55 * light));
            let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            let part = [left, top, right, bottom];
            let bright = [see_through(WHITE, light); 4];
            self.painter
                .quad(Some(&self.art.houses[r.index()]), corners, part, bright);
            let warm = [see_through(LIGHT, 0.52 * light); 4];
            self.painter.quad(None, corners, WHOLE, warm);
        }
        self.painter.set_shade(shade);
    }

    /// Свет фонаря, нарисованного в прямоугольнике. Фонари горят всю ночь.
    pub(super) fn lamp_light(&mut self, (x, y, w, h): (f32, f32, f32, f32)) {
        let Some(dusk) = self.dusk else { return };
        let shade = self.painter.set_shade(WHITE);
        // На закате фонари загораются вместе с окошками.
        let on = if dusk.bedtime { 1.0 } else { dusk.light[0] };
        let (x, y) = (x + w / 2.0, y + h * 0.2);
        self.painter
            .spot(x, y, 105.0, 105.0, see_through(LIGHT, 0.42 * on));
        self.painter
            .spot(x, y, 26.0, 32.0, Color::new(1.0, 0.95, 0.72, 0.9 * on));
        self.painter.set_shade(shade);
    }

    pub(super) fn night_sky(&mut self) {
        if let Some(d) = self.dusk.filter(|d| d.moon > 0.0) {
            // Площадь видна сверху: звёзды только у верхнего края, не на крышах.
            let moon = Some((&self.art.moon, MOON));
            sky(self.painter, moon, d.moon, 34.0, self.m.now);
        }
    }
}
