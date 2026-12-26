//! Рисование в точках холста 1920×1080.
//!
//! Сцена называет точки холста, а перевод в точки экрана делается здесь, по тому же
//! `Viewport`, что и для ввода. Так картинка и цели не расходятся.

use crate::assets::{load_bytes, load_texture, parent_dir};
use crate::canvas::Viewport;
use crate::puppet::{Placement, Puppet, PuppetData, Quad};
use contract::{CANVAS_H, CANVAS_W};
use macroquad::color::Color;
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::shapes::draw_rectangle;
use macroquad::text::{draw_text_ex, TextParams};
use macroquad::texture::{draw_texture_ex, DrawTextureParams, Texture2D};
use macroquad::window::{screen_height, screen_width};

pub use macroquad::color::colors;

/// Кукла вместе с её картинками.
pub struct PuppetSprite {
    pub puppet: Puppet,
    /// Текстура каждой части, по номеру части.
    textures: Vec<Texture2D>,
}

impl PuppetSprite {
    /// Загружает `kukla.json` и картинки частей из той же папки.
    pub async fn load(rel_json: &str) -> Result<PuppetSprite, String> {
        let bytes = load_bytes(rel_json).await?;
        let data: PuppetData =
            serde_json::from_slice(&bytes).map_err(|e| format!("{rel_json}: {e}"))?;
        let dir = parent_dir(rel_json);
        let mut textures = Vec::with_capacity(data.parts.len());
        for p in &data.parts {
            textures.push(load_texture(&format!("{dir}/{}", p.file)).await?);
        }
        let puppet = Puppet::new(data).map_err(|e| format!("{rel_json}: {e}"))?;
        Ok(PuppetSprite { puppet, textures })
    }
}

/// Художник одного кадра.
pub struct Painter {
    view: Viewport,
    quads: Vec<Quad>,
    mesh: Mesh,
}

impl Painter {
    pub fn new() -> Painter {
        Painter {
            view: Viewport::fit(screen_width(), screen_height()),
            quads: Vec::new(),
            mesh: Mesh {
                vertices: Vec::with_capacity(4),
                indices: vec![0, 1, 2, 0, 2, 3],
                texture: None,
            },
        }
    }

    /// Начинает кадр: пересчитывает место холста по текущему размеру экрана.
    /// Возвращает `true`, если размер экрана изменился с прошлого кадра.
    pub fn begin(&mut self) -> bool {
        let new = Viewport::fit(screen_width(), screen_height());
        let changed = new != self.view;
        self.view = new;
        changed
    }

    pub fn view(&self) -> &Viewport {
        &self.view
    }

    /// Картинка в прямоугольнике холста.
    pub fn image(&self, texture: &Texture2D, x: f32, y: f32, w: f32, h: f32, tint: Color) {
        self.image_flipped(texture, x, y, w, h, false, tint);
    }

    /// Картинка в прямоугольнике холста, по желанию зеркально по горизонтали.
    #[allow(clippy::too_many_arguments)]
    pub fn image_flipped(
        &self,
        texture: &Texture2D,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        flip: bool,
        tint: Color,
    ) {
        let (sx, sy) = self.view.to_screen(x, y);
        let s = self.view.scale;
        let params = DrawTextureParams {
            dest_size: Some(macroquad::math::vec2(w * s, h * s)),
            flip_x: flip,
            ..Default::default()
        };
        draw_texture_ex(texture, sx, sy, tint, params);
    }

    /// Закрашенный прямоугольник холста.
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let (sx, sy) = self.view.to_screen(x, y);
        let s = self.view.scale;
        draw_rectangle(sx, sy, w * s, h * s, color);
    }

    /// Кукла в заданной позе анимации.
    pub fn puppet(
        &mut self,
        sprite: &PuppetSprite,
        anim: &str,
        time: f32,
        place: &Placement,
        tint: Color,
    ) {
        self.quads.clear();
        sprite.puppet.quads(anim, time, place, &mut self.quads);
        const UV: [(f32, f32); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        for q in &self.quads {
            self.mesh.vertices.clear();
            for (corner, (u, v)) in q.corners.iter().zip(UV) {
                let (sx, sy) = self.view.to_screen(corner[0], corner[1]);
                self.mesh
                    .vertices
                    .push(Vertex::new(sx, sy, 0.0, u, v, tint));
            }
            self.mesh.texture = Some(sprite.textures[q.part].clone());
            draw_mesh(&self.mesh);
        }
        self.mesh.texture = None;
    }

    /// Закрывает всё, что вне холста, чёрными полями. Вызывать после сцены.
    pub fn bars(&self) {
        let (sw, sh) = (self.view.screen_w, self.view.screen_h);
        let (left, top) = self.view.to_screen(0.0, 0.0);
        let (right, bottom) = self.view.to_screen(CANVAS_W as f32, CANVAS_H as f32);
        let black = colors::BLACK;
        if top > 0.0 {
            draw_rectangle(0.0, 0.0, sw, top, black);
        }
        if bottom < sh {
            draw_rectangle(0.0, bottom, sw, sh - bottom, black);
        }
        if left > 0.0 {
            draw_rectangle(0.0, 0.0, left, sh, black);
        }
        if right < sw {
            draw_rectangle(right, 0.0, sw - right, sh, black);
        }
    }

    /// Служебная надпись латиницей в точках холста. Для отладочной полосы.
    pub fn debug_text(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let (sx, sy) = self.view.to_screen(x, y);
        let px = (size * self.view.scale).round().max(8.0) as u16;
        draw_text_ex(
            text,
            sx,
            sy,
            TextParams {
                font_size: px,
                color,
                ..Default::default()
            },
        );
    }
}

impl Default for Painter {
    fn default() -> Self {
        Self::new()
    }
}
