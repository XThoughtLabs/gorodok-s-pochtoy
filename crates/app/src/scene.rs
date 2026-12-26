//! Техническая сцена пробной сборки: площадь, семь героев и тележка.
//!
//! Здесь только правила сцены, без рисования и звука. Сцена получает итог жеста и
//! шаги времени, а отдаёт список того, что должно прозвучать.
//!
//! Что проверяет сцена: касание попадает в ту цель, которую видно; герой отвечает
//! звуком и движением; тележка едет в точку касания; счёт касаний и место тележки
//! переживают перезапуск.

use crate::save::Snapshot;
use contract::{Shape, Target, TargetId, Trigger, SAFE_H, SAFE_W, SAFE_X, STEPS_PER_SECOND};
use kit::gesture::Outcome;

/// Герои в порядке их мест на площади: коды из списка файлов игры.
pub const HEROES: [&str; 7] = [
    "golub",
    "enot",
    "belka",
    "yozh",
    "kot",
    "drakonchik",
    "lenivets",
];

/// Места героев: точка между ступнями на холсте.
pub const SPOTS: [(f32, f32); 7] = [
    (450.0, 420.0),
    (790.0, 420.0),
    (1130.0, 420.0),
    (1470.0, 420.0),
    (620.0, 700.0),
    (960.0, 700.0),
    (1300.0, 700.0),
];

/// Высота героя на холсте.
pub const HERO_HEIGHT: f32 = 230.0;
/// Размер цели героя.
const TARGET_W: i32 = 200;
const TARGET_H: i32 = 240;
/// Номер фоновой цели: вся безопасная область, стоит последней.
pub const BACKGROUND: TargetId = TargetId(100);

/// Ширина тележки на холсте и поля, в которых она ездит.
pub const CART_WIDTH: f32 = 260.0;
const CART_MIN_X: f32 = SAFE_X as f32 + 140.0;
const CART_MAX_X: f32 = (SAFE_X + SAFE_W) as f32 - 140.0;
const CART_MIN_Y: f32 = 200.0;
const CART_MAX_Y: f32 = SAFE_H as f32 - 30.0;
/// Скорость тележки в точках холста за шаг (540 в секунду).
const CART_SPEED: f32 = 540.0 / STEPS_PER_SECOND as f32;
const CART_START: (f32, f32) = (960.0, 960.0);

pub const ANIM_IDLE: &str = "dyshit-morgaet";
pub const ANIM_HAPPY: &str = "raduetsya";
/// Сколько шагов герой радуется: один круг анимации в полторы секунды.
const HAPPY_STEPS: u32 = STEPS_PER_SECOND * 3 / 2;

/// Что сцена просит сделать снаружи.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Отклик на касание цели.
    TapSound,
    /// Герой с этим номером радуется.
    HeroSound(usize),
    CartStarted,
    CartStopped,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hero {
    /// Сколько шагов осталось радоваться; ноль означает спокойную анимацию.
    pub happy_left: u32,
    /// Сколько шагов идёт текущая анимация.
    pub anim_steps: u32,
}

pub struct Scene {
    pub heroes: [Hero; 7],
    pub cart: (f32, f32),
    pub cart_goal: Option<(f32, f32)>,
    /// Тележка смотрит влево.
    pub cart_flip: bool,
    /// Сколько действий принято за всё время.
    pub taps: u32,
    /// Цель, на которой сейчас лежит палец.
    pub pressed: Option<TargetId>,
    /// Есть несохранённые изменения.
    pub dirty: bool,
    targets: Vec<Target>,
}

fn hero_target(i: usize) -> Target {
    let (x, feet) = SPOTS[i];
    Target {
        id: TargetId(i as u32 + 1),
        shape: Shape::Rect {
            x: x as i32 - TARGET_W / 2,
            y: feet as i32 - TARGET_H,
            w: TARGET_W,
            h: TARGET_H,
        },
        trigger: Trigger::OnRelease,
    }
}

impl Scene {
    pub fn new(saved: &Snapshot) -> Scene {
        // Герои начинают спокойную анимацию с разных мест, чтобы не моргать разом.
        let heroes = std::array::from_fn(|i| Hero {
            happy_left: 0,
            anim_steps: i as u32 * 37,
        });
        let mut targets: Vec<Target> = (0..HEROES.len()).map(hero_target).collect();
        targets.push(Target {
            id: BACKGROUND,
            shape: Shape::Rect {
                x: SAFE_X,
                y: 0,
                w: SAFE_W,
                h: SAFE_H,
            },
            trigger: Trigger::OnRelease,
        });
        Scene {
            heroes,
            cart: clamp_cart(saved.cart_x, saved.cart_y),
            cart_goal: None,
            cart_flip: false,
            taps: saved.taps,
            pressed: None,
            dirty: false,
            targets,
        }
    }

    /// Активные цели по приоритету: герои, затем фон.
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    pub fn snapshot(&self) -> Snapshot {
        // Сохраняется место, куда тележка едет: после перезапуска она уже там.
        let (x, y) = self.cart_goal.unwrap_or(self.cart);
        Snapshot {
            version: crate::save::VERSION,
            taps: self.taps,
            cart_x: x,
            cart_y: y,
        }
    }

    /// Принимает итог жеста. `point` это точка холста, где поднят палец.
    pub fn on_gesture(&mut self, outcome: Outcome, point: (f32, f32), out: &mut Vec<Effect>) {
        match outcome {
            Outcome::None => {}
            Outcome::Feedback(id) => {
                self.pressed = Some(id);
                if id != BACKGROUND {
                    out.push(Effect::TapSound);
                }
            }
            Outcome::Cancelled(_) | Outcome::Dropped { .. } => self.pressed = None,
            Outcome::Fired(id) => {
                self.pressed = None;
                self.taps = self.taps.saturating_add(1);
                self.dirty = true;
                if id == BACKGROUND {
                    let goal = clamp_cart(point.0, point.1);
                    if self.cart_goal.is_none() {
                        out.push(Effect::CartStarted);
                    }
                    if (goal.0 - self.cart.0).abs() > 1.0 {
                        self.cart_flip = goal.0 < self.cart.0;
                    }
                    self.cart_goal = Some(goal);
                } else if let Some(i) = (id.0 as usize).checked_sub(1).filter(|i| *i < HEROES.len())
                {
                    self.heroes[i] = Hero {
                        happy_left: HAPPY_STEPS,
                        anim_steps: 0,
                    };
                    out.push(Effect::HeroSound(i));
                }
            }
        }
    }

    /// Один шаг активного времени.
    pub fn step(&mut self, out: &mut Vec<Effect>) {
        for h in &mut self.heroes {
            h.anim_steps = h.anim_steps.wrapping_add(1);
            if h.happy_left > 0 {
                h.happy_left -= 1;
                if h.happy_left == 0 {
                    h.anim_steps = 0;
                }
            }
        }
        if let Some((gx, gy)) = self.cart_goal {
            let (dx, dy) = (gx - self.cart.0, gy - self.cart.1);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= CART_SPEED {
                self.cart = (gx, gy);
                self.cart_goal = None;
                out.push(Effect::CartStopped);
            } else {
                self.cart.0 += dx / dist * CART_SPEED;
                self.cart.1 += dy / dist * CART_SPEED;
            }
        }
    }

    /// Имя анимации героя и её время в секундах.
    pub fn hero_anim(&self, i: usize) -> (&'static str, f32) {
        let h = &self.heroes[i];
        let name = if h.happy_left > 0 {
            ANIM_HAPPY
        } else {
            ANIM_IDLE
        };
        (name, h.anim_steps as f32 / STEPS_PER_SECOND as f32)
    }

    /// Нажат ли сейчас герой с этим номером.
    pub fn hero_pressed(&self, i: usize) -> bool {
        self.pressed == Some(TargetId(i as u32 + 1))
    }
}

fn clamp_cart(x: f32, y: f32) -> (f32, f32) {
    if !(x.is_finite() && y.is_finite()) {
        return CART_START;
    }
    (
        x.clamp(CART_MIN_X, CART_MAX_X),
        y.clamp(CART_MIN_Y, CART_MAX_Y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use kit::canvas::Viewport;
    use kit::gesture::{Gestures, RawInput};

    fn fresh() -> Scene {
        Scene::new(&Snapshot::default())
    }

    #[test]
    fn hero_targets_follow_size_gap_and_safe_area_rules() {
        let s = fresh();
        let heroes = &s.targets()[..7];
        assert_eq!(contract::check_targets(heroes), Ok(()));
        assert_eq!(
            s.targets().last().unwrap().id,
            BACKGROUND,
            "фон стоит последним"
        );
    }

    #[test]
    fn tap_on_hero_makes_it_happy_once_and_counts() {
        let mut s = fresh();
        let mut fx = Vec::new();
        s.on_gesture(Outcome::Feedback(TargetId(3)), (0.0, 0.0), &mut fx);
        assert!(s.hero_pressed(2));
        assert_eq!(fx, [Effect::TapSound]);
        fx.clear();
        s.on_gesture(Outcome::Fired(TargetId(3)), (0.0, 0.0), &mut fx);
        assert_eq!(fx, [Effect::HeroSound(2)]);
        assert_eq!(s.taps, 1);
        assert!(!s.hero_pressed(2) && s.dirty);
        assert_eq!(s.hero_anim(2).0, ANIM_HAPPY);
        assert_eq!(s.hero_anim(1).0, ANIM_IDLE);
        for _ in 0..HAPPY_STEPS {
            s.step(&mut fx);
        }
        assert_eq!(s.hero_anim(2), (ANIM_IDLE, 0.0));
    }

    #[test]
    fn cancelled_gesture_changes_nothing() {
        let mut s = fresh();
        let mut fx = Vec::new();
        s.on_gesture(Outcome::Feedback(TargetId(1)), (0.0, 0.0), &mut fx);
        s.on_gesture(Outcome::Cancelled(TargetId(1)), (0.0, 0.0), &mut fx);
        assert_eq!(s.taps, 0);
        assert!(!s.dirty && s.pressed.is_none());
        s.on_gesture(Outcome::Feedback(TargetId(1)), (0.0, 0.0), &mut fx);
        s.on_gesture(
            Outcome::Dropped {
                from: TargetId(1),
                to: TargetId(2),
            },
            (0.0, 0.0),
            &mut fx,
        );
        assert_eq!(s.taps, 0);
        assert!(s.pressed.is_none());
    }

    #[test]
    fn tap_on_background_sends_cart_there_and_it_arrives() {
        let mut s = fresh();
        let mut fx = Vec::new();
        s.on_gesture(Outcome::Fired(BACKGROUND), (500.0, 900.0), &mut fx);
        assert_eq!(fx, [Effect::CartStarted]);
        assert!(s.cart_flip, "цель слева от тележки");
        fx.clear();
        let mut steps = 0;
        while s.cart_goal.is_some() {
            s.step(&mut fx);
            steps += 1;
            assert!(steps < 1000, "тележка не доехала");
        }
        assert_eq!(s.cart, (500.0, 900.0));
        assert_eq!(fx, [Effect::CartStopped]);
        // 460 точек по горизонтали и 60 по вертикали при 9 точках за шаг.
        assert_eq!(steps, 52);
    }

    #[test]
    fn second_tap_while_moving_redirects_without_second_start() {
        let mut s = fresh();
        let mut fx = Vec::new();
        s.on_gesture(Outcome::Fired(BACKGROUND), (500.0, 900.0), &mut fx);
        s.step(&mut fx);
        s.on_gesture(Outcome::Fired(BACKGROUND), (1400.0, 900.0), &mut fx);
        assert_eq!(fx, [Effect::CartStarted]);
        assert!(!s.cart_flip);
        assert_eq!(s.taps, 2);
    }

    #[test]
    fn cart_goal_is_kept_inside_its_field() {
        let mut s = fresh();
        let mut fx = Vec::new();
        s.on_gesture(Outcome::Fired(BACKGROUND), (240.0, 0.0), &mut fx);
        assert_eq!(s.cart_goal, Some((380.0, 200.0)));
        s.on_gesture(Outcome::Fired(BACKGROUND), (1680.0, 1080.0), &mut fx);
        assert_eq!(s.cart_goal, Some((1540.0, 1050.0)));
    }

    #[test]
    fn snapshot_restores_taps_and_cart_place() {
        let mut s = fresh();
        let mut fx = Vec::new();
        s.on_gesture(Outcome::Fired(BACKGROUND), (700.0, 850.0), &mut fx);
        s.on_gesture(Outcome::Fired(TargetId(1)), (0.0, 0.0), &mut fx);
        let again = Scene::new(&s.snapshot());
        assert_eq!(again.taps, 2);
        assert_eq!(again.cart, (700.0, 850.0));
        assert!(!again.dirty);
    }

    #[test]
    fn broken_saved_cart_place_falls_back_to_start() {
        let s = Scene::new(&Snapshot {
            version: 1,
            taps: 5,
            cart_x: f32::NAN,
            cart_y: 1.0,
        });
        assert_eq!(s.cart, CART_START);
        let s = Scene::new(&Snapshot {
            version: 1,
            taps: 5,
            cart_x: -5000.0,
            cart_y: 9000.0,
        });
        assert_eq!(s.cart, (CART_MIN_X, CART_MAX_Y));
    }

    #[test]
    fn whole_path_from_screen_touch_to_scene() {
        // Планшет 1920×1200: касание героя в точках экрана даёт ровно одно действие.
        let v = Viewport::fit(1920.0, 1200.0);
        let mut s = fresh();
        let mut g = Gestures::new();
        let mut fx = Vec::new();
        let (sx, sy) = v.to_screen(SPOTS[4].0, SPOTS[4].1 - 100.0);
        let o = g.feed(
            RawInput::Down {
                pointer: 7,
                x: sx,
                y: sy,
            },
            &v,
            s.targets(),
            0,
        );
        s.on_gesture(o, (0.0, 0.0), &mut fx);
        let o = g.feed(
            RawInput::Up {
                pointer: 7,
                x: sx,
                y: sy,
            },
            &v,
            s.targets(),
            4,
        );
        s.on_gesture(o, v.to_canvas(sx, sy), &mut fx);
        assert_eq!(fx, [Effect::TapSound, Effect::HeroSound(4)]);
        assert_eq!(s.taps, 1);
        // Касание свободного места ниже героев отправляет тележку.
        let (sx, sy) = v.to_screen(1000.0, 900.0);
        let o = g.feed(
            RawInput::Down {
                pointer: 8,
                x: sx,
                y: sy,
            },
            &v,
            s.targets(),
            30,
        );
        s.on_gesture(o, (0.0, 0.0), &mut fx);
        let o = g.feed(
            RawInput::Up {
                pointer: 8,
                x: sx,
                y: sy,
            },
            &v,
            s.targets(),
            34,
        );
        s.on_gesture(o, v.to_canvas(sx, sy), &mut fx);
        let goal = s.cart_goal.unwrap();
        assert!((goal.0 - 1000.0).abs() < 0.01 && (goal.1 - 900.0).abs() < 0.01);
    }
}
