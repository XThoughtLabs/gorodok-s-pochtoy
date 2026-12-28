//! Значок шестерёнки, пример и настройки взрослого.

use crate::art::Town;
use crate::parent::{gear_at, Button, Parent, CHANNELS};
use crate::update::Offered;
use gorodok_core::circles::GAMES;
use gorodok_core::day::{Channel, Settings, LOUDEST};
use kit::gfx::{colors, Painter};
use macroquad::color::Color;

const PANEL: Color = Color::new(0.97, 0.93, 0.84, 1.0);
const BORDER: Color = Color::new(0.56, 0.38, 0.24, 1.0);
const INK: Color = Color::new(0.28, 0.19, 0.13, 1.0);
const QUIET: Color = Color::new(0.50, 0.41, 0.33, 1.0);
const PLAIN: Color = Color::new(0.88, 0.80, 0.66, 1.0);
const CHOSEN: Color = Color::new(0.36, 0.64, 0.34, 1.0);
const DANGER: Color = Color::new(0.86, 0.58, 0.46, 1.0);
const PALE: Color = Color::new(0.91, 0.87, 0.78, 1.0);

fn name(c: Channel) -> &'static str {
    match c {
        Channel::Voice => "Голоса",
        Channel::Music => "Музыка",
        Channel::Effects => "Звуки",
    }
}

fn yes(on: bool) -> &'static str {
    if on {
        "да"
    } else {
        "нет"
    }
}

/// Что сказать взрослому об обновлениях.
pub struct News {
    pub status: String,
    pub auto: bool,
    pub offered: Offered,
}

/// Значок в углу: бледный, чтобы не звал ребёнка. Пока его держат, вокруг растёт кольцо.
/// Точка на нём (`fresh`): новая версия игры ждёт взрослого.
pub fn gear(painter: &mut Painter, art: &Town, parent: &Parent, fresh: bool) {
    let (x, y) = gear_at(painter.view().visible());
    let part = match parent.held() {
        Some((Button::Gear, part)) => part,
        _ => 0.0,
    };
    let t = &art.props.gear;
    let tint = Color::new(1.0, 1.0, 1.0, 0.5 + 0.5 * part);
    let w = 58.0;
    painter.disc(x, y, 36.0, Color::new(1.0, 0.97, 0.88, 0.35 + 0.4 * part));
    painter.image_rotated(
        t,
        x - w / 2.0,
        y - w / 2.0,
        w,
        w,
        part * 180.0,
        (x, y),
        tint,
    );
    if fresh {
        painter.disc(x + 22.0, y - 22.0, 11.0, Color::new(1.0, 0.97, 0.88, 0.9));
        painter.disc(x + 22.0, y - 22.0, 8.0, CHOSEN);
    }
    progress(painter, x, y, 45.0, part);
}

/// Кольцо из точек: какая доля нужного времени прошла.
fn progress(painter: &Painter, x: f32, y: f32, r: f32, part: f32) {
    const DOTS: usize = 24;
    for i in 0..(DOTS as f32 * part).round() as usize {
        let angle = i as f32 / DOTS as f32 * std::f32::consts::TAU;
        painter.disc(x + r * angle.sin(), y - r * angle.cos(), 5.0, CHOSEN);
    }
}

fn button(
    painter: &mut Painter,
    art: &Town,
    parent: &Parent,
    b: Button,
    text: &str,
    size: f32,
    color: Color,
) {
    let (x, y, w, h) = parent.area(b);
    let held = parent.held().filter(|(h, _)| *h == b);
    let down = if held.is_some() { 4.0 } else { 0.0 };
    painter.round_rect(x, y + 6.0, w, h, 22.0, Color::new(0.45, 0.32, 0.2, 1.0));
    painter.round_rect(x, y + down, w, h, 22.0, color);
    if let Some((_, part)) = held.filter(|(_, part)| *part > 0.0) {
        // Кнопка сброса наполняется, пока её держат.
        let w = (w * part).max(44.0);
        painter.round_rect(x, y + down, w, h, 22.0, Color::new(0.80, 0.36, 0.27, 1.0));
    }
    let ink = if color == PALE { QUIET } else { INK };
    let ink = if color == CHOSEN { colors::WHITE } else { ink };
    let (cx, base) = (x + w / 2.0, y + down + h / 2.0 + size * 0.35);
    painter.text(&art.font, text, cx, base, size, ink, 0.5);
}

fn panel(painter: &mut Painter, x: f32, y: f32, w: f32, h: f32) {
    painter.cover(Color::new(0.10, 0.07, 0.05, 0.6));
    painter.round_rect(x - 8.0, y - 8.0, w + 16.0, h + 16.0, 44.0, BORDER);
    painter.round_rect(x, y, w, h, 38.0, PANEL);
}

/// Пример или настройки поверх остановленной игры. `about` это строка внизу настроек.
pub fn parent(
    painter: &mut Painter,
    art: &Town,
    p: &Parent,
    now: &Settings,
    news: Option<News>,
    about: &str,
) {
    let font = &art.font;
    let rows = p.rows();
    if let Some(q) = p.puzzle() {
        panel(painter, 500.0, 270.0, 920.0, 530.0);
        painter.text(font, "Для взрослых", 960.0, 350.0, 44.0, QUIET, 0.5);
        let text = format!("{} + {} = ?", q.a, q.b);
        painter.text(font, &text, 960.0, 490.0, 110.0, INK, 0.5);
        for (i, n) in q.answers.iter().enumerate() {
            let b = Button::Answer(i as u8);
            button(painter, art, p, b, &n.to_string(), 84.0, PLAIN);
        }
        return;
    }
    panel(painter, 330.0, 40.0, 1260.0, 1000.0);
    painter.text(
        font,
        "Настройки для взрослых",
        960.0,
        rows.title,
        52.0,
        INK,
        0.5,
    );
    let line = |painter: &mut Painter, text: &str, top: f32| {
        let base = top + rows.height / 2.0 + 15.0;
        painter.text(font, text, 400.0, base, 42.0, INK, 0.0);
    };
    line(painter, "Писем в день", rows.letters);
    for n in 1..=3 {
        let color = if now.letters == n { CHOSEN } else { PLAIN };
        button(
            painter,
            art,
            p,
            Button::Letters(n),
            &n.to_string(),
            54.0,
            color,
        );
    }
    for c in CHANNELS {
        let top = rows.channel(c);
        line(painter, name(c), top);
        let volume = now.volume(c);
        let color = |live: bool| if live { PLAIN } else { PALE };
        button(
            painter,
            art,
            p,
            Button::Less(c),
            "−",
            64.0,
            color(volume > 0),
        );
        button(
            painter,
            art,
            p,
            Button::More(c),
            "+",
            64.0,
            color(volume < LOUDEST),
        );
        for i in 0..LOUDEST {
            // Столбики растут слева направо.
            let part = i as f32 / (LOUDEST - 1) as f32;
            let h = (rows.height - 14.0) * (0.385 + 0.615 * part);
            let color = if i < volume { CHOSEN } else { PLAIN };
            let x = 1016.0 + 72.0 * i as f32;
            painter.round_rect(x, top + rows.height - 6.0 - h, 52.0, h, 10.0, color);
        }
    }
    let wake = if p.asleep { PLAIN } else { PALE };
    let (circle, live) = match p.next_circle {
        Some(n) => (format!("Открыть круг {n} из {GAMES}"), DANGER),
        None => ("Открыты все круги".to_string(), PALE),
    };
    let all_games = format!("Открыть все игры: {}", yes(p.all_games));
    for (b, text, color) in [
        (Button::Wake, "Разбудить городок", wake),
        (Button::Quit, "Выйти из игры", PLAIN),
        (Button::NextCircle, &circle, live),
        (Button::AllGames, &all_games, PLAIN),
        (Button::ResetDay, "Начать день заново", DANGER),
        (Button::ResetGame, "Стереть всю игру", DANGER),
        (Button::Close, "Вернуться в игру", CHOSEN),
    ] {
        button(painter, art, p, b, text, 40.0, color);
    }
    let hint = "Красные кнопки держат пять секунд. Марки сотрёт только «Стереть всю игру».";
    painter.text(font, hint, 960.0, rows.hint, 26.0, QUIET, 0.5);
    if let Some(n) = news {
        painter.text(font, &n.status, 960.0, rows.status, 34.0, INK, 0.5);
        let auto = format!("Проверять обновления: {}", yes(n.auto));
        button(painter, art, p, Button::Auto, &auto, 36.0, PLAIN);
        let (text, color) = match n.offered {
            Offered::Check => ("Проверить сейчас", PLAIN),
            Offered::Install => ("Обновить", CHOSEN),
            Offered::Wait => ("Подождите", PALE),
        };
        button(painter, art, p, Button::Renew, text, 36.0, color);
    }
    painter.text(font, about, 960.0, 1024.0, 22.0, QUIET, 0.5);
}
