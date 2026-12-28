//! Круги мини-игр на площади: фонарик или звёздочка над домом и праздник, когда круг пройден.

use super::*;
use crate::motion::PARTY;
use gorodok_core::circles::Mark;
use gorodok_core::game::Scene;

/// Где висит знак: середина его низа на холсте.
fn mark_place(r: Resident) -> (f32, f32) {
    match r {
        Resident::Enot => (440.0, 172.0),
        Resident::Belka => (960.0, 172.0),
        Resident::Yozh => (1452.0, 172.0),
        Resident::Kot => (440.0, 884.0),
        Resident::Drakonchik => (960.0, 884.0),
        Resident::Lenivets => (1480.0, 884.0),
    }
}

const LANTERN: f32 = 88.0;
const STAR: f32 = 80.0;
const GLOW: Color = Color::new(1.0, 0.82, 0.42, 0.75);

impl Pen<'_> {
    /// Знаки над домами: где ждёт новая мини-игра, где она будет завтра, где уже сыграли.
    pub(super) fn marks(&mut self) {
        if self.m.game.scene() != Scene::Square {
            return;
        }
        let party = self.m.reactions.age(Actor::Party, self.m.now);
        // На закате знаки светят так же ярко, как днём.
        let shade = self.painter.set_shade(WHITE);
        for r in Resident::ALL {
            let (x, base) = mark_place(r);
            // Новые фонарики загораются на празднике по очереди.
            let size = party.map_or(1.0, |a| pop(a / 0.5 - 0.4 * r.index() as f32));
            let own = self.m.now + 0.7 * r.index() as f32;
            let props = &self.art.props;
            let (t, w) = match self.m.game.life().mark(r) {
                Mark::Lantern => {
                    let warm = 1.0 + 0.08 * (own * 2.2).sin();
                    let r = 120.0 * warm * size;
                    self.painter.spot(x, base - 52.0, r, r, GLOW);
                    (&props.lantern, LANTERN)
                }
                Mark::Tomorrow => (&props.dark_lantern, LANTERN * 0.74),
                Mark::Star => (&props.star, STAR),
            };
            let w = w * size;
            let h = height(t, w);
            // Качается вокруг кольца, за которое висит.
            let (top, sway) = (base - h, (own * 1.3).sin() * 4.0);
            self.painter
                .image_rotated(t, x - w / 2.0, top, w, h, sway, (x, top), WHITE);
        }
        self.painter.set_shade(shade);
    }

    /// Праздник: над домами по очереди разлетаются звёзды, сверху сыплется конфетти. Ничего
    /// не мигает.
    pub(super) fn party(&self) {
        const COLORS: [Color; 5] = [
            Color::new(0.93, 0.36, 0.32, 1.0),
            Color::new(0.98, 0.75, 0.22, 1.0),
            Color::new(0.38, 0.70, 0.36, 1.0),
            Color::new(0.33, 0.60, 0.88, 1.0),
            Color::new(0.80, 0.48, 0.82, 1.0),
        ];
        const PAPERS: usize = 90;
        const FALL: f32 = 3.4;
        const BURST: f32 = 1.8;
        let Some(age) = self.m.reactions.age(Actor::Party, self.m.now) else {
            return;
        };
        for i in 0..PAPERS {
            let part = |k: f32| (i as f32 * k).fract();
            let late = part(0.618) * (PARTY - FALL);
            let t = (age - late) / FALL;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let sway = (age * 2.4 + i as f32).sin() * 26.0;
            let (x, y) = (60.0 + 1800.0 * part(0.7549) + sway, -30.0 + 1150.0 * t);
            // Бумажка кружится: то шире, то уже.
            let turn = 0.35 + 0.65 * (age * 4.0 + i as f32 * 1.7).sin().abs();
            let r = 9.0 + 5.0 * part(0.33);
            let color = COLORS[i % COLORS.len()];
            self.painter
                .round_rect(x, y, 2.0 * r * turn, 1.4 * r, 3.0, color);
        }
        for r in Resident::ALL {
            let t = (age - 0.4 * r.index() as f32) / BURST;
            if (0.0..1.0).contains(&t) {
                let (x, base) = mark_place(r);
                self.stars(x, base - 50.0, t, 8);
            }
        }
    }
}
