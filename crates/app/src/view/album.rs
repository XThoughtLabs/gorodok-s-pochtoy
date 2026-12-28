//! Альбом почтальона: у каждого жителя своя марка и столько маленьких, сколько писем ему
//! принесли; справа внизу подарки городку.

use super::{height, pressed_scale, Moment, Pen, SHADOW, WHITE};
use crate::art::Town;
use crate::motion::{hop, pop};
use gorodok_core::content::Resident;
use gorodok_core::day::MAX_GIFTS;
use gorodok_core::game::Actor;
use gorodok_core::town;
use kit::gfx::Painter;
use macroquad::color::Color;

const TABLE: Color = Color::new(0.36, 0.23, 0.15, 1.0);
const COVER: Color = Color::new(0.47, 0.30, 0.19, 1.0);
const PAGE: Color = Color::new(0.98, 0.94, 0.83, 1.0);
const PAGE_EDGE: Color = Color::new(0.88, 0.80, 0.64, 1.0);
const INK: Color = Color::new(0.36, 0.24, 0.16, 1.0);
/// Пустое место: марки ещё нет.
const EMPTY: Color = Color::new(0.90, 0.84, 0.70, 1.0);
/// Больше маленьких марок в ряды не помещается, дальше считает число.
const SMALL: usize = 10;

pub fn album(painter: &mut Painter, art: &Town, m: &Moment) {
    painter.cover(TABLE);
    painter.round_rect(196.0, 158.0, 1528.0, 910.0, 34.0, COVER);
    for (x, w) in [(214.0, 742.0), (964.0, 742.0)] {
        painter.round_rect(x, 176.0, w, 874.0, 20.0, PAGE_EDGE);
        painter.round_rect(x + 6.0, 176.0, w - 12.0, 866.0, 18.0, PAGE);
    }
    // Сгиб между страницами.
    painter.spot(
        960.0,
        610.0,
        46.0,
        470.0,
        Color::new(0.35, 0.22, 0.12, 0.35),
    );

    let mut pen = Pen {
        painter,
        art,
        m,
        dusk: None,
    };
    for r in Resident::ALL {
        match r {
            Resident::Lenivets => pen.gifts_page(),
            _ => pen.stamp_place(r),
        }
    }
    let (x, y, r) = gorodok_core::arcade::BACK_AT;
    let w = 2.18 * r as f32 * pressed_scale(m, town::ALBUM_BACK);
    let (x, y) = (x as f32, y as f32 + 4.0);
    pen.painter
        .image(&art.back, x - w / 2.0, y - w / 2.0, w, w, WHITE);
    pen.hand();
}

impl Pen<'_> {
    /// Подпрыгивает то, на что нажали.
    fn jump(&self, r: Resident) -> f32 {
        let id = town::album_place(r).id;
        let age = self.m.reactions.age(Actor::Thing(id), self.m.now);
        age.map_or(0.0, |a| hop(a / 0.8) * 26.0)
    }

    fn stamp_place(&mut self, r: Resident) {
        let place = town::album_place(r);
        let (x, y, _, h) = place.shape.bounds();
        let (x, y, h) = (x as f32, y as f32, h as f32);
        let count = self.m.game.life().keep.stamps[r.index()];
        let (cx, cy) = (x + 118.0, y + h / 2.0);
        let t = &self.art.props.stamp;
        if count == 0 {
            // Место для марки: светлый прямоугольник и тень того, кто здесь поселится.
            let (w, h) = (190.0, 230.0);
            self.painter
                .round_rect(cx - w / 2.0, cy - h / 2.0, w, h, 14.0, EMPTY);
            self.silhouette(r, cx, cy, 140.0);
            return;
        }
        let w = 200.0 * pressed_scale(self.m, place.id);
        let up = self.jump(r);
        let tall = height(t, w);
        self.painter
            .spot(cx, cy + tall * 0.5, w * 0.5, 13.0, SHADOW);
        self.painter
            .image(t, cx - w / 2.0, cy - tall / 2.0 - up, w, tall, WHITE);
        self.portrait(r, cx, cy - up, tall * 0.62, 0.0);

        let small = 66.0;
        for i in 0..(count as usize).min(SMALL) {
            let (sx, sy) = (
                x + 288.0 + 78.0 * (i % 5) as f32,
                y + 72.0 + 100.0 * (i / 5) as f32,
            );
            let tall = height(t, small);
            self.painter
                .image(t, sx - small / 2.0, sy - tall / 2.0, small, tall, WHITE);
            self.portrait(r, sx, sy, tall * 0.62, 0.0);
        }
        if count as usize > SMALL {
            let text = count.to_string();
            self.painter
                .text(&self.art.font, &text, x + 655.0, y + 32.0, 44.0, INK, 1.0);
        }
    }

    /// Тёмный очерк головы: марки этого жителя ещё нет.
    fn silhouette(&self, who: Resident, x: f32, y: f32, tall: f32) {
        let sprite = &self.art.residents[who.index()];
        if let Some(t) = sprite.face(crate::art::anim::CALM_FACE) {
            let w = tall * t.width() / t.height();
            let tint = Color::new(0.25, 0.17, 0.10, 0.28);
            self.painter
                .image(t, x - w / 2.0, y - tall / 2.0, w, tall, tint);
        }
    }

    /// Подарки городку: полученные стоят, остальные только намечены.
    fn gifts_page(&mut self) {
        let place = town::album_place(Resident::Lenivets);
        let (x, y, _, _) = place.shape.bounds();
        let (x, y) = (x as f32, y as f32);
        let gifts = self.m.game.life().keep.gifts;
        let got: usize = gifts.iter().map(|g| *g as usize).sum();
        let up = self.jump(Resident::Lenivets);
        let t = &self.art.props.gift;
        let w = 104.0 * pressed_scale(self.m, place.id);
        for i in 0..(Resident::ALL.len() - 1) * MAX_GIFTS as usize {
            let (gx, gy) = (
                x + 74.0 + 134.0 * (i % 5) as f32,
                y + 112.0 + 126.0 * (i / 5) as f32,
            );
            let here = i < got;
            let tint = if here {
                WHITE
            } else {
                Color::new(0.45, 0.33, 0.20, 0.20)
            };
            // Подарки подпрыгивают волной.
            let up = if here {
                up * pop(1.0 - 0.08 * i as f32)
            } else {
                0.0
            };
            let tall = height(t, w);
            self.painter
                .image(t, gx - w / 2.0, gy - tall - up + 8.0, w, tall, tint);
        }
    }
}
