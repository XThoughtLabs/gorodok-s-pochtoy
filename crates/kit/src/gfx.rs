//! Рисование в точках холста 1920×1080.
//!
//! Сцена называет точки холста, а перевод в точки экрана делается здесь, по тому же
//! `Viewport`, что и для ввода. Так картинка и цели не расходятся.

use crate::assets::{load_bytes, load_texture, parent_dir};
use crate::canvas::Viewport;
use crate::puppet::{Affine, Placement, Pose, Puppet, PuppetData, Quad};
use contract::{CANVAS_H, CANVAS_W};
use macroquad::color::Color;
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::shapes::{draw_circle_lines, draw_rectangle};
use macroquad::text::{draw_text_ex, load_ttf_font_from_bytes, measure_text, TextParams};
use macroquad::texture::{draw_texture_ex, DrawTextureParams, FilterMode, Texture2D};
use macroquad::window::{screen_height, screen_width};

pub use macroquad::color::colors;
pub use macroquad::text::Font;

/// Загружает шрифт из файла TTF.
pub async fn load_font(rel: &str) -> Result<Font, String> {
    load_ttf_font_from_bytes(&load_bytes(rel).await?).map_err(|e| format!("{rel}: {e:?}"))
}

/// Кукла вместе с её картинками.
pub struct PuppetSprite {
    pub puppet: Puppet,
    /// Текстура каждой части, по номеру части.
    textures: Vec<Texture2D>,
}

impl PuppetSprite {
    /// Загружает `kukla.json` и картинки частей из той же папки.
    pub async fn load(rel_json: &str) -> Result<PuppetSprite, String> {
        let mut loading = PuppetLoading::start(rel_json).await?;
        while !loading.next().await? {}
        Ok(loading.finish())
    }

    /// Картинка головы с этим лицом: портрет героя на конверте и на марке.
    pub fn face(&self, face: &str) -> Option<&Texture2D> {
        let parts = &self.puppet.data().parts;
        let i = parts.iter().position(|p| p.face.as_deref() == Some(face))?;
        self.textures.get(i)
    }
}

/// Кукла, которая загружается по одной картинке: между ними сцена успевает показать кадр.
pub struct PuppetLoading {
    dir: String,
    sprite: PuppetSprite,
}

impl PuppetLoading {
    /// Читает `kukla.json`. Картинок ещё нет.
    pub async fn start(rel_json: &str) -> Result<PuppetLoading, String> {
        let bytes = load_bytes(rel_json).await?;
        let data: PuppetData =
            serde_json::from_slice(&bytes).map_err(|e| format!("{rel_json}: {e}"))?;
        let textures = Vec::with_capacity(data.parts.len());
        let puppet = Puppet::new(data).map_err(|e| format!("{rel_json}: {e}"))?;
        Ok(PuppetLoading {
            dir: parent_dir(rel_json).to_string(),
            sprite: PuppetSprite { puppet, textures },
        })
    }

    /// Загружает следующую картинку. Возвращает, все ли готовы. После ошибки можно
    /// позвать ещё раз: загрузка продолжится с той же картинки.
    pub async fn next(&mut self) -> Result<bool, String> {
        let PuppetSprite { puppet, textures } = &mut self.sprite;
        let parts = &puppet.data().parts;
        if let Some(p) = parts.get(textures.len()) {
            textures.push(load_texture(&format!("{}/{}", self.dir, p.file)).await?);
        }
        Ok(textures.len() == parts.len())
    }

    /// Готовая кукла. Звать, когда [`PuppetLoading::next`] ответил `true`.
    pub fn finish(self) -> PuppetSprite {
        self.sprite
    }
}

/// Вся картинка целиком для [`Painter::quad`].
pub const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

fn vertices(
    view: &Viewport,
    corners: [[f32; 2]; 4],
    [left, top, right, bottom]: [f32; 4],
    colors: [Color; 4],
) -> [Vertex; 4] {
    let uv = [(left, top), (right, top), (right, bottom), (left, bottom)];
    std::array::from_fn(|i| {
        let (sx, sy) = view.to_screen(corners[i][0], corners[i][1]);
        Vertex::new(sx, sy, 0.0, uv[i].0, uv[i].1, colors[i])
    })
}

/// Художник одного кадра.
pub struct Painter {
    view: Viewport,
    quads: Vec<Quad>,
    mesh: Mesh,
    /// Мягкое круглое пятно: дым, тени, брызги.
    spot: Texture2D,
    /// Ровный круг с гладким краем: сглаживания у движка нет.
    disc: Texture2D,
    /// На этот цвет умножается всё, что рисуется: закат, ночь.
    shade: Color,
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
            spot: round_texture(64, |far| 1.0 - far * far * (3.0 - 2.0 * far)),
            disc: round_texture(128, |far| ((1.0 - far) * 40.0).min(1.0)),
            shade: colors::WHITE,
        }
    }

    /// Начинает кадр: пересчитывает место холста по текущему размеру экрана.
    /// Возвращает `true`, если размер экрана изменился с прошлого кадра.
    pub fn begin(&mut self) -> bool {
        let new = Viewport::fit(screen_width(), screen_height());
        let changed = new != self.view;
        self.view = new;
        self.shade = colors::WHITE;
        changed
    }

    /// Всё, что рисуется дальше в этом кадре, окрашено в `shade`. Возвращает прежний цвет.
    pub fn set_shade(&mut self, shade: Color) -> Color {
        std::mem::replace(&mut self.shade, shade)
    }

    fn shaded(&self, c: Color) -> Color {
        let s = self.shade;
        Color::new(c.r * s.r, c.g * s.g, c.b * s.b, c.a * s.a)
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
        draw_texture_ex(texture, sx, sy, self.shaded(tint), params);
    }

    /// Закрашенный прямоугольник холста.
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let (sx, sy) = self.view.to_screen(x, y);
        let s = self.view.scale;
        draw_rectangle(sx, sy, w * s, h * s, self.shaded(color));
    }

    /// Рисует картинку, повёрнутую вокруг точки холста `pivot`. Угол в градусах,
    /// положительный поворачивает по часовой стрелке.
    #[allow(clippy::too_many_arguments)]
    pub fn image_rotated(
        &self,
        texture: &Texture2D,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        degrees: f32,
        pivot: (f32, f32),
        tint: Color,
    ) {
        let (sx, sy) = self.view.to_screen(x, y);
        let (px, py) = self.view.to_screen(pivot.0, pivot.1);
        let s = self.view.scale;
        let params = DrawTextureParams {
            dest_size: Some(macroquad::math::vec2(w * s, h * s)),
            rotation: degrees.to_radians(),
            pivot: Some(macroquad::math::vec2(px, py)),
            ..Default::default()
        };
        draw_texture_ex(texture, sx, sy, self.shaded(tint), params);
    }

    /// Мягкое пятно с центром (x, y) и полуразмерами `rx`, `ry`: клуб дыма, тень.
    pub fn spot(&self, x: f32, y: f32, rx: f32, ry: f32, color: Color) {
        self.image(&self.spot, x - rx, y - ry, 2.0 * rx, 2.0 * ry, color);
    }

    /// Кольцо: место, куда нажали.
    pub fn ring(&self, x: f32, y: f32, r: f32, thickness: f32, color: Color) {
        let (sx, sy) = self.view.to_screen(x, y);
        let s = self.view.scale;
        draw_circle_lines(sx, sy, r * s, thickness * s, self.shaded(color));
    }

    /// Закрашенный круг.
    pub fn disc(&self, x: f32, y: f32, r: f32, color: Color) {
        self.image(&self.disc, x - r, y - r, 2.0 * r, 2.0 * r, color);
    }

    /// Прямоугольник холста с круглыми углами. Цвет непрозрачный: части лежат внахлёст.
    pub fn round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
        let r = r.min(w / 2.0).min(h / 2.0);
        self.rect(x + r, y, w - 2.0 * r, h, color);
        self.rect(x, y + r, w, h - 2.0 * r, color);
        for (cx, cy) in [
            (x + r, y + r),
            (x + w - r, y + r),
            (x + r, y + h - r),
            (x + w - r, y + h - r),
        ] {
            self.disc(cx, cy, r, color);
        }
    }

    /// Строка текста в точках холста: `y` это низ букв, `align` говорит, какая доля строки
    /// лежит левее `x` (0 от левого края, 0,5 по середине, 1 до правого).
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &self,
        font: &Font,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        align: f32,
    ) {
        let (sx, sy) = self.view.to_screen(x, y);
        let px = (size * self.view.scale).round().max(6.0) as u16;
        let wide = measure_text(text, Some(font), px, 1.0).width;
        draw_text_ex(
            text,
            sx - wide * align,
            sy,
            TextParams {
                font: Some(font),
                font_size: px,
                color: self.shaded(color),
                ..Default::default()
            },
        );
    }

    /// Закрашивает весь экран: занавес между сценами.
    pub fn cover(&self, color: Color) {
        draw_rectangle(0.0, 0.0, self.view.screen_w, self.view.screen_h, color);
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
        let mut quads = std::mem::take(&mut self.quads);
        quads.clear();
        sprite.puppet.quads(anim, time, place, &mut quads);
        self.puppet_parts(sprite, quads, tint);
    }

    /// Кукла в готовой позе. `place` переводит точки холста куклы в точки холста игры.
    pub fn posed(&mut self, sprite: &PuppetSprite, pose: &Pose, place: &Affine, tint: Color) {
        let mut quads = std::mem::take(&mut self.quads);
        quads.clear();
        sprite.puppet.quads_posed(pose, place, &mut quads);
        self.puppet_parts(sprite, quads, tint);
    }

    fn puppet_parts(&mut self, sprite: &PuppetSprite, quads: Vec<Quad>, tint: Color) {
        for q in &quads {
            self.quad(Some(&sprite.textures[q.part]), q.corners, WHOLE, [tint; 4]);
        }
        // Память списка остаётся для следующей куклы.
        self.quads = quads;
    }

    /// Четырёхугольник по четырём точкам холста: картинка или, без неё, заливка. Углы идут
    /// по часовой стрелке от левого верхнего. `part` это видимая часть картинки: левый,
    /// верхний, правый и нижний край в долях, вся картинка это [`WHOLE`]. Цвет задан в
    /// каждом углу и плавно меняется между ними.
    pub fn quad(
        &mut self,
        texture: Option<&Texture2D>,
        corners: [[f32; 2]; 4],
        part: [f32; 4],
        colors: [Color; 4],
    ) {
        let colors = colors.map(|c| self.shaded(c));
        self.mesh.vertices.clear();
        self.mesh
            .vertices
            .extend(vertices(&self.view, corners, part, colors));
        self.mesh.texture = texture.cloned();
        draw_mesh(&self.mesh);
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

/// Белый круг. `cover` говорит, насколько он плотный на таком удалении от середины, в
/// долях радиуса.
fn round_texture(n: u16, cover: impl Fn(f32) -> f32) -> Texture2D {
    let half = n as f32 / 2.0;
    let mut bytes = Vec::with_capacity(n as usize * n as usize * 4);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let far = (dx.hypot(dy) / half).min(1.0);
            bytes.extend([255, 255, 255, (cover(far) * 255.0) as u8]);
        }
    }
    let texture = Texture2D::from_rgba8(n, n, &bytes);
    texture.set_filter(FilterMode::Linear);
    texture
}

impl Default for Painter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_puts_corners_on_the_screen_and_keeps_part_and_colours() {
        // Планшет 1920×1200: масштаб 10/9, видны точки холста от 96 до 1824.
        let view = Viewport::fit(1920.0, 1200.0);
        let corners = [[96.0, 0.0], [1824.0, 0.0], [1824.0, 1080.0], [96.0, 1080.0]];
        let colors = [
            colors::WHITE,
            colors::RED,
            Color::new(0.0, 0.0, 0.0, 0.0),
            colors::BLACK,
        ];
        let v = vertices(&view, corners, [0.0, 0.25, 0.5, 1.0], colors);
        let at = v.map(|v| (v.position.x.round(), v.position.y.round()));
        assert_eq!(
            at,
            [(0.0, 0.0), (1920.0, 0.0), (1920.0, 1200.0), (0.0, 1200.0)]
        );
        let uv = v.map(|v| (v.uv.x, v.uv.y));
        assert_eq!(uv, [(0.0, 0.25), (0.5, 0.25), (0.5, 1.0), (0.0, 1.0)]);
        assert_eq!(v[0].color, [255; 4]);
        assert_eq!(v[2].color, [0; 4]);
    }

    #[test]
    fn whole_picture_goes_from_edge_to_edge() {
        let view = Viewport::fit(1920.0, 1080.0);
        let v = vertices(&view, [[0.0; 2]; 4], WHOLE, [colors::WHITE; 4]);
        let uv = v.map(|v| (v.uv.x, v.uv.y));
        assert_eq!(uv, [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
    }
}
