//! Работа с точками картинок: уменьшение, рамка, вырезание, подгонка фона.

use image::{Rgba, RgbaImage};
use std::collections::VecDeque;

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

/// Возвращает краю фигуры его цвет, если там остался пурпурный отсвет фона.
///
/// Отсвет ищется только в полосе шириной `depth` у прозрачности и только там, где точка
/// заметно пурпурнее ближайшей точки в глубине фигуры: щёки, нос и лиловые перья целы.
/// Оттенок берётся из глубины, яркость и прозрачность остаются свои, поэтому тёмный
/// контур не пропадает. Исходный файл не меняется.
pub fn clean_edge(img: &RgbaImage, depth: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let at = |x: u32, y: u32| (y * w + x) as usize;
    let around = |x: u32, y: u32| {
        [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .map(move |(dx, dy)| (x as i64 + dx, y as i64 + dy))
            .filter(move |&(x, y)| x >= 0 && y >= 0 && x < w as i64 && y < h as i64)
            .map(|(x, y)| (x as u32, y as u32))
    };
    // Сколько шагов от точки до прозрачности; за краем картинки тоже прозрачно.
    let mut from_edge = vec![u32::MAX; at(0, h)];
    let mut queue = VecDeque::new();
    for (x, y, p) in img.enumerate_pixels() {
        let border = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
        if p.0[3] < 8 || border {
            from_edge[at(x, y)] = u32::from(p.0[3] >= 8);
            queue.push_back((x, y));
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        let next = from_edge[at(x, y)] + 1;
        for (nx, ny) in around(x, y) {
            if from_edge[at(nx, ny)] > next {
                from_edge[at(nx, ny)] = next;
                queue.push_back((nx, ny));
            }
        }
    }
    // Каждой точке полосы ближайшая точка из глубины.
    let mut inner: Vec<Option<(u32, u32)>> = vec![None; from_edge.len()];
    for (x, y, p) in img.enumerate_pixels() {
        if from_edge[at(x, y)] > depth && p.0[3] >= 250 {
            inner[at(x, y)] = Some((x, y));
            queue.push_back((x, y));
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        for (nx, ny) in around(x, y) {
            if inner[at(nx, ny)].is_none() && img.get_pixel(nx, ny).0[3] >= 8 {
                inner[at(nx, ny)] = inner[at(x, y)];
                queue.push_back((nx, ny));
            }
        }
    }
    let rgb = |p: &Rgba<u8>| [p.0[0] as f32, p.0[1] as f32, p.0[2] as f32];
    let light = |c: [f32; 3]| (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]).max(1.0);
    let purple = |c: [f32; 3]| c[0].min(c[2]) - c[1];
    let mut out = img.clone();
    for (x, y, p) in out.enumerate_pixels_mut() {
        let own = rgb(p);
        let extra = purple(own);
        // Пурпурный или, на рыжей шерсти, розоватый: синего почти столько же, сколько
        // зелёного, а красного заметно больше. Белые усы сюда не попадают.
        let suspect = extra > 3.0 || (own[0] - own[1] > 25.0 && own[2] > own[1] - 12.0);
        if p.0[3] < 8 || from_edge[at(x, y)] > depth || !suspect {
            continue;
        }
        let clean = match inner[at(x, y)].map(|(x, y)| rgb(img.get_pixel(x, y))) {
            Some(deep) if extra / light(own) - purple(deep) / light(deep) < 0.1 => continue,
            // Отсвет добавил красного и синего: своя яркость считается без него.
            Some(deep) => {
                let k = (light(own) - 0.41 * extra.max(0.0)).max(1.0) / light(deep);
                // Сильно осветлённый тёмный цвет стал бы ярко-красным.
                deep.map(|v| v * k.min(1.4))
            }
            // Тонкая прядь, глубины нет: лишнее просто вычитается.
            None => [own[0] - extra.max(0.0), own[1], own[2] - extra.max(0.0)],
        };
        for (to, v) in p.0.iter_mut().zip(clean) {
            *to = v.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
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

/// Оставляет только то, что внутри многоугольника; край сглаживается.
pub fn keep_polygon(img: &RgbaImage, points: &[(f32, f32)]) -> RgbaImage {
    const SUB: u32 = 4;
    let inside = |x: f32, y: f32| {
        let mut hit = false;
        for (i, &(x1, y1)) in points.iter().enumerate() {
            let (x2, y2) = points[(i + 1) % points.len()];
            if (y1 > y) != (y2 > y) && x < x1 + (y - y1) / (y2 - y1) * (x2 - x1) {
                hit = !hit;
            }
        }
        hit
    };
    let mut out = img.clone();
    for (x, y, p) in out.enumerate_pixels_mut() {
        if p.0[3] == 0 {
            continue;
        }
        let mut n = 0;
        for dy in 0..SUB {
            for dx in 0..SUB {
                let at = |v: u32, d: u32| v as f32 + (d as f32 + 0.5) / SUB as f32;
                n += inside(at(x, dx), at(y, dy)) as u32;
            }
        }
        p.0[3] = (p.0[3] as u32 * n / (SUB * SUB)) as u8;
    }
    out
}

/// Кривая для фона площади: высота на холсте игры и высота того же места на картинке,
/// обе от 1080.
const KNOTS: [(f32, f32); 4] = [(0.0, 0.0), (325.0, 230.0), (790.0, 830.0), (1080.0, 1080.0)];

/// Подгоняет фон площади под расстановку домов.
///
/// На картинке кольцо дороги занимает по высоте от 230 до 830 точек холста, а дома
/// верхнего и нижнего ряда стоят ближе. Поэтому середина сжимается по высоте, а трава
/// сверху и снизу растягивается; переходы плавные. Ширина не меняется.
pub fn fit_square(img: &RgbaImage) -> RgbaImage {
    let (w, h) = (1536u32, 864u32);
    let mut out = RgbaImage::new(w, h);
    let (sw, sh) = (img.width() as f32, img.height() as f32);
    for y in 0..h {
        let v = monotone(&KNOTS, (y as f32 + 0.5) * 1080.0 / h as f32) * sh / 1080.0 - 0.5;
        for x in 0..w {
            let u = (x as f32 + 0.5) * sw / w as f32 - 0.5;
            out.put_pixel(x, y, sample(img, u, v));
        }
    }
    out
}

/// Плавная возрастающая кривая через точки (кубические отрезки Эрмита).
fn monotone(knots: &[(f32, f32)], x: f32) -> f32 {
    let slope = |i: usize| (knots[i + 1].1 - knots[i].1) / (knots[i + 1].0 - knots[i].0);
    let last = knots.len() - 2;
    let tangent = |i: usize| match i {
        0 => slope(0),
        i if i > last => slope(last),
        // Среднее гармоническое не даёт кривой пойти вспять.
        i => 2.0 / (1.0 / slope(i - 1) + 1.0 / slope(i)),
    };
    let i = (0..=last).rfind(|&i| x >= knots[i].0).unwrap_or(0);
    let step = knots[i + 1].0 - knots[i].0;
    let t = ((x - knots[i].0) / step).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    knots[i].1 * (2.0 * t3 - 3.0 * t2 + 1.0)
        + knots[i + 1].1 * (3.0 * t2 - 2.0 * t3)
        + step * (tangent(i) * (t3 - 2.0 * t2 + t) + tangent(i + 1) * (t3 - t2))
}

/// Цвет непрозрачной картинки между точками.
fn sample(img: &RgbaImage, x: f32, y: f32) -> Rgba<u8> {
    let clamp = |v: f32, n: u32| (v.max(0.0) as u32).min(n - 1);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |dx: f32, dy: f32| {
        img.get_pixel(clamp(x0 + dx, img.width()), clamp(y0 + dy, img.height()))
            .0
    };
    let (a, b, c, d) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0));
    let mut out = [0u8; 4];
    for (i, o) in out.iter_mut().enumerate() {
        let top = a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx;
        let low = c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx;
        *o = (top * (1.0 - fy) + low * fy).round() as u8;
    }
    Rgba(out)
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

    #[test]
    fn polygon_keeps_inside_and_drops_outside() {
        let img = RgbaImage::from_pixel(20, 20, Rgba([9, 9, 9, 200]));
        let cut = keep_polygon(&img, &[(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)]);
        assert_eq!(cut.get_pixel(10, 10).0[3], 200);
        assert_eq!(cut.get_pixel(2, 10).0[3], 0);
        assert_eq!(cut.get_pixel(17, 17).0[3], 0);
    }

    #[test]
    fn purple_edge_takes_the_colour_from_inside_and_the_rest_stays() {
        let fur = Rgba([180, 90, 40, 255]);
        let cheek = Rgba([230, 150, 170, 255]);
        let mut img = RgbaImage::new(40, 40);
        for (x, y, p) in img.enumerate_pixels_mut() {
            if (5..35).contains(&x) && (5..35).contains(&y) {
                let edge = x < 7;
                *p = if edge { Rgba([190, 70, 120, 200]) } else { fur };
            }
        }
        // Розовая щека в глубине и тёмный контур у нижнего края.
        img.put_pixel(20, 20, cheek);
        img.put_pixel(20, 34, Rgba([60, 25, 15, 255]));
        let out = clean_edge(&img, 4);
        let p = out.get_pixel(5, 20).0;
        assert!(p[2] < p[1] && p[1] < p[0], "{p:?}");
        assert_eq!(p[3], 200);
        assert_eq!(*out.get_pixel(20, 20), cheek);
        let outline = out.get_pixel(20, 34).0;
        assert!(
            outline[0] < 75 && outline[1] < 45 && outline[2] < 25,
            "{outline:?}"
        );
        assert_eq!(*out.get_pixel(33, 20), fur);
        assert_eq!(out.get_pixel(0, 0).0[3], 0);
    }

    #[test]
    fn square_curve_passes_through_knots_and_never_turns_back() {
        for (x, y) in KNOTS {
            assert!((monotone(&KNOTS, x) - y).abs() < 0.01, "{x}");
        }
        let mut before = -1.0;
        for x in 0..=1080 {
            let y = monotone(&KNOTS, x as f32);
            assert!(y > before, "{x}");
            before = y;
        }
    }
}
