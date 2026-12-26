//! Холст 1920×1080 и его место на экране (раздел 8 архитектуры).
//!
//! Вписывается не весь холст, а безопасная область 1440×1080: масштаб равен меньшему
//! из чисел «ширина экрана / 1440» и «высота экрана / 1080». Центр холста стоит в
//! центре экрана.

use contract::{CANVAS_H, CANVAS_W, SAFE_H, SAFE_W};

/// Как холст лежит на экране.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Точек экрана в одной точке холста.
    pub scale: f32,
    /// Размер экрана (рабочей области) в точках экрана.
    pub screen_w: f32,
    pub screen_h: f32,
}

impl Viewport {
    /// Вписывает безопасную область в экран. Экран нулевого размера даёт масштаб 1,
    /// чтобы дальше не делить на ноль.
    pub fn fit(screen_w: f32, screen_h: f32) -> Self {
        let scale = if screen_w > 0.0 && screen_h > 0.0 {
            (screen_w / SAFE_W as f32).min(screen_h / SAFE_H as f32)
        } else {
            1.0
        };
        Viewport {
            scale,
            screen_w,
            screen_h,
        }
    }

    /// Точка экрана в точку холста.
    pub fn to_canvas(&self, sx: f32, sy: f32) -> (f32, f32) {
        (
            CANVAS_W as f32 / 2.0 + (sx - self.screen_w / 2.0) / self.scale,
            CANVAS_H as f32 / 2.0 + (sy - self.screen_h / 2.0) / self.scale,
        )
    }

    /// Точка холста в точку экрана.
    pub fn to_screen(&self, cx: f32, cy: f32) -> (f32, f32) {
        (
            self.screen_w / 2.0 + (cx - CANVAS_W as f32 / 2.0) * self.scale,
            self.screen_h / 2.0 + (cy - CANVAS_H as f32 / 2.0) * self.scale,
        )
    }

    /// Видимая часть холста: (левый край, верхний край, ширина, высота) в точках холста.
    pub fn visible(&self) -> (f32, f32, f32, f32) {
        let w = (self.screen_w / self.scale).min(CANVAS_W as f32);
        let h = (self.screen_h / self.scale).min(CANVAS_H as f32);
        (
            (CANVAS_W as f32 - w) / 2.0,
            (CANVAS_H as f32 - h) / 2.0,
            w,
            h,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn full_hd_shows_whole_canvas_at_scale_one() {
        let v = Viewport::fit(1920.0, 1080.0);
        assert!(close(v.scale, 1.0));
        assert_eq!(v.visible(), (0.0, 0.0, 1920.0, 1080.0));
        assert_eq!(v.to_canvas(0.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn owner_tablet_1920x1200_scales_by_height() {
        // Планшет AGS3-W09: масштаб 1,111, видна полоса шириной 1728 точек холста.
        let v = Viewport::fit(1920.0, 1200.0);
        assert!(close(v.scale, 1200.0 / 1080.0));
        let (x, y, w, h) = v.visible();
        assert!(close(w, 1728.0) && close(h, 1080.0) && close(x, 96.0) && close(y, 0.0));
        // Цель 160 точек холста это 177,8 точки экрана.
        assert!(close(160.0 * v.scale, 177.78));
    }

    #[test]
    fn tablet_4x3_shows_exactly_safe_area() {
        let v = Viewport::fit(1440.0, 1080.0);
        let (x, _, w, h) = v.visible();
        assert!(close(x, 240.0) && close(w, 1440.0) && close(h, 1080.0));
    }

    #[test]
    fn narrower_than_4x3_gets_bars_top_and_bottom() {
        let v = Viewport::fit(1000.0, 1000.0);
        assert!(close(v.scale, 1000.0 / 1440.0));
        // Верх холста ниже верха экрана: сверху полоса.
        let (_, top) = v.to_screen(0.0, 0.0);
        assert!(top > 0.0);
    }

    #[test]
    fn screen_and_canvas_round_trip() {
        let v = Viewport::fit(2340.0, 1080.0);
        let (cx, cy) = v.to_canvas(1234.0, 567.0);
        let (sx, sy) = v.to_screen(cx, cy);
        assert!(close(sx, 1234.0) && close(sy, 567.0));
    }

    #[test]
    fn centre_of_screen_is_centre_of_canvas() {
        let v = Viewport::fit(1280.0, 720.0);
        assert_eq!(v.to_canvas(640.0, 360.0), (960.0, 540.0));
    }

    #[test]
    fn zero_screen_does_not_divide_by_zero() {
        let v = Viewport::fit(0.0, 0.0);
        assert_eq!(v.scale, 1.0);
        assert!(v.to_canvas(0.0, 0.0).0.is_finite());
    }
}
