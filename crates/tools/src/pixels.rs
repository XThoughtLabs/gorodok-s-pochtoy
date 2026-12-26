//! Работа с точками картинок: уменьшение, рамка, удаление пурпурного фона.

use image::{Rgba, RgbaImage};

/// Уменьшает картинку, которая лежит на большом холсте в точке (x, y), в `k` раз.
///
/// Сетка уменьшения привязана к холсту, а не к картинке, поэтому части куклы после
/// уменьшения сходятся так же, как до него. Цвет усредняется с учётом прозрачности,
/// вокруг остаётся прозрачная кайма в одну точку, чтобы края были гладкими при
/// повороте. Возвращает картинку и её левый верхний угол на уменьшенном холсте.
pub fn shrink(img: &RgbaImage, x: u32, y: u32, k: u32) -> (RgbaImage, i32, i32) {
    let (ox, oy) = (x / k, y / k);
    let w = (x + img.width()).div_ceil(k) - ox;
    let h = (y + img.height()).div_ceil(k) - oy;
    let mut out = RgbaImage::new(w + 2, h + 2);
    for cy in 0..h {
        for cx in 0..w {
            let mut sum = [0u32; 4];
            for dy in 0..k {
                for dx in 0..k {
                    // Точка большого холста и та же точка внутри картинки.
                    let (gx, gy) = ((ox + cx) * k + dx, (oy + cy) * k + dy);
                    if gx < x || gy < y || gx - x >= img.width() || gy - y >= img.height() {
                        continue;
                    }
                    let p = img.get_pixel(gx - x, gy - y).0;
                    let a = p[3] as u32;
                    sum[0] += p[0] as u32 * a;
                    sum[1] += p[1] as u32 * a;
                    sum[2] += p[2] as u32 * a;
                    sum[3] += a;
                }
            }
            if sum[3] > 0 {
                let alpha = (sum[3] + k * k / 2) / (k * k);
                let c = |v: u32| ((v + sum[3] / 2) / sum[3]).min(255) as u8;
                out.put_pixel(
                    cx + 1,
                    cy + 1,
                    Rgba([c(sum[0]), c(sum[1]), c(sum[2]), alpha.min(255) as u8]),
                );
            }
        }
    }
    bleed(&mut out, 2);
    (out, ox as i32 - 1, oy as i32 - 1)
}

/// Красит прозрачные точки у края фигуры в цвет соседей, не меняя прозрачность.
/// Без этого сглаживание при рисовании подмешивает к краю чёрный цвет.
fn bleed(img: &mut RgbaImage, passes: u32) {
    let (w, h) = img.dimensions();
    let mut known: Vec<bool> = img.pixels().map(|p| p.0[3] > 0).collect();
    for _ in 0..passes {
        let before = img.clone();
        let was = known.clone();
        for y in 0..h {
            for x in 0..w {
                if was[(y * w + x) as usize] {
                    continue;
                }
                let mut sum = [0u32; 3];
                let mut n = 0;
                for (dx, dy) in [
                    (-1i32, 0i32),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (1, -1),
                    (-1, 1),
                    (1, 1),
                ] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0
                        || ny < 0
                        || nx >= w as i32
                        || ny >= h as i32
                        || !was[(ny as u32 * w + nx as u32) as usize]
                    {
                        continue;
                    }
                    let p = before.get_pixel(nx as u32, ny as u32).0;
                    sum[0] += p[0] as u32;
                    sum[1] += p[1] as u32;
                    sum[2] += p[2] as u32;
                    n += 1;
                }
                let avg = |v: u32| v.checked_div(n).map(|q| q as u8);
                if let (Some(r), Some(g), Some(b)) = (avg(sum[0]), avg(sum[1]), avg(sum[2])) {
                    img.put_pixel(x, y, Rgba([r, g, b, 0]));
                    known[(y * w + x) as usize] = true;
                }
            }
        }
    }
}

/// Рамка непрозрачных точек: x, y, ширина, высота. Пустая картинка даёт `None`.
pub fn opaque_box(img: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 0 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    (x0 < x1).then(|| (x0, y0, x1 - x0, y1 - y0))
}

/// Убирает ровный пурпурный фон и пурпурный отсвет на краях. Тот же расчёт, что в
/// инструменте нарезки героев, без чистки мелкого сора.
pub fn remove_magenta(img: &RgbaImage) -> RgbaImage {
    const BG: [f32; 3] = [254.0, 1.0, 252.0];
    let mut out = RgbaImage::new(img.width(), img.height());
    for (x, y, p) in img.enumerate_pixels() {
        let rgb = [p.0[0] as f32, p.0[1] as f32, p.0[2] as f32];
        let m = rgb[0].min(rgb[2]) - rgb[1];
        let alpha = ((200.0 - m) / 110.0).clamp(0.0, 1.0);
        if alpha <= 0.0 {
            continue;
        }
        // Цвет фигуры без подмешанного фона.
        let al = alpha.max(0.05);
        let mut c = [0.0f32; 3];
        for i in 0..3 {
            c[i] = ((rgb[i] - (1.0 - al) * BG[i]) / al).clamp(0.0, 255.0);
        }
        // Остаток пурпурного отсвета.
        let spill = (c[0].min(c[2]) - c[1] - 20.0).max(0.0);
        out.put_pixel(
            x,
            y,
            Rgba([
                (c[0] - spill).max(0.0) as u8,
                c[1] as u8,
                (c[2] - spill).max(0.0) as u8,
                (alpha * 255.0) as u8,
            ]),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrink_keeps_place_on_canvas_grid() {
        // Картинка 8×8 в точке (6, 9) большого холста, уменьшение в 4 раза: занимает
        // клетки x 1..=3, y 2..=4 уменьшенного холста; с каймой угол (0, 1), размер 5×5.
        let img = RgbaImage::from_pixel(8, 8, Rgba([200, 100, 50, 255]));
        let (small, ox, oy) = shrink(&img, 6, 9, 4);
        assert_eq!((ox, oy), (0, 1));
        assert_eq!(small.dimensions(), (5, 5));
        // Клетка, целиком покрытая картинкой, непрозрачна и сохраняет цвет.
        assert_eq!(small.get_pixel(2, 2).0, [200, 100, 50, 255]);
        // Клетка на краю покрыта частично: цвет тот же, прозрачность по доле покрытия.
        let edge = small.get_pixel(1, 2).0;
        assert_eq!(&edge[..3], &[200, 100, 50]);
        assert_eq!(edge[3], 128, "покрыта половина клетки по ширине");
        // Кайма прозрачна, но покрашена в цвет соседей.
        assert_eq!(small.get_pixel(0, 2).0, [200, 100, 50, 0]);
    }

    #[test]
    fn shrink_ignores_colour_of_transparent_pixels() {
        let mut img = RgbaImage::from_pixel(4, 4, Rgba([255, 0, 255, 0]));
        img.put_pixel(0, 0, Rgba([10, 20, 30, 255]));
        let (small, _, _) = shrink(&img, 0, 0, 4);
        let p = small.get_pixel(1, 1).0;
        assert_eq!(&p[..3], &[10, 20, 30]);
        assert_eq!(p[3], 16);
    }

    #[test]
    fn opaque_box_finds_figure() {
        let mut img = RgbaImage::new(10, 10);
        assert_eq!(opaque_box(&img), None);
        img.put_pixel(3, 4, Rgba([1, 1, 1, 255]));
        img.put_pixel(6, 8, Rgba([1, 1, 1, 9]));
        assert_eq!(opaque_box(&img), Some((3, 4, 4, 5)));
    }

    #[test]
    fn magenta_becomes_transparent_and_wood_stays() {
        let mut img = RgbaImage::from_pixel(2, 1, Rgba([255, 1, 255, 255]));
        img.put_pixel(1, 0, Rgba([150, 100, 60, 255]));
        let out = remove_magenta(&img);
        assert_eq!(out.get_pixel(0, 0).0[3], 0);
        assert_eq!(out.get_pixel(1, 0).0, [150, 100, 60, 255]);
    }
}
