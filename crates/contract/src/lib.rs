//! Общий договор игр «Городка с почтой».
//!
//! Здесь нет зависимостей и нет движка. Игра (задание или мини-аркада) это чистые
//! правила: на вход приходят готовые действия и шаги времени, на выход идут события
//! и список целей. Картинки, звук, часы, файлы и сохранение игре недоступны.
//!
//! Правила договора записаны в `docs/pravila.md`. Менять этот крейт может только
//! задание основной игры, отдельным запросом на слияние, с новым номером версии.

#![forbid(unsafe_code)]

pub mod rng;

/// Номер версии договора. Растёт при любом изменении типов этого крейта.
pub const CONTRACT_VERSION: u32 = 1;

/// Ширина и высота холста в точках холста.
pub const CANVAS_W: i32 = 1920;
pub const CANVAS_H: i32 = 1080;
/// Безопасная область по центру холста: всё, на что можно нажать, лежит в ней.
pub const SAFE_W: i32 = 1440;
pub const SAFE_H: i32 = 1080;
/// Левая граница безопасной области.
pub const SAFE_X: i32 = (CANVAS_W - SAFE_W) / 2;
/// Наименьший размер цели и наименьший зазор между целями (правило Д2).
pub const MIN_TARGET: i32 = 160;
pub const MIN_GAP: i32 = 40;
/// Шагов времени в секунде активного времени.
pub const STEPS_PER_SECOND: u32 = 60;

/// Источник случайных чисел. Игра получает его от ядра и своих не заводит.
pub trait Rng {
    /// Следующее целое, равномерно по всем 32 битам.
    fn next_u32(&mut self) -> u32;

    /// Целое от 0 до `n - 1`. При `n == 0` возвращает 0.
    fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        // Отбрасываем хвост, чтобы не было перекоса.
        let zone = u32::MAX - (u32::MAX % n);
        loop {
            let v = self.next_u32();
            if v < zone {
                return v % n;
            }
        }
    }
}

/// Номер цели внутри одной игры. Что он значит, решает сама игра.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TargetId(pub u32);

/// Форма цели в точках холста.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Прямоугольник: левый верхний угол, ширина, высота.
    Rect { x: i32, y: i32, w: i32, h: i32 },
    /// Круг: центр и радиус.
    Circle { cx: i32, cy: i32, r: i32 },
}

impl Shape {
    /// Описанный прямоугольник: (x, y, ширина, высота).
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        match *self {
            Shape::Rect { x, y, w, h } => (x, y, w, h),
            Shape::Circle { cx, cy, r } => (cx - r, cy - r, 2 * r, 2 * r),
        }
    }

    /// Лежит ли точка внутри формы, расширенной на `margin` точек.
    pub fn contains(&self, px: f32, py: f32, margin: f32) -> bool {
        match *self {
            Shape::Rect { x, y, w, h } => {
                px >= x as f32 - margin
                    && px <= (x + w) as f32 + margin
                    && py >= y as f32 - margin
                    && py <= (y + h) as f32 + margin
            }
            Shape::Circle { cx, cy, r } => {
                let dx = px - cx as f32;
                let dy = py - cy as f32;
                let rr = r as f32 + margin;
                dx * dx + dy * dy <= rr * rr
            }
        }
    }
}

/// Когда цель срабатывает.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// При подъёме пальца над целью (правило всей игры, раздел 9 архитектуры).
    OnRelease,
    /// Сразу при касании. Разрешено только в мини-аркадах.
    OnTouch,
}

/// Цель: место на экране, на которое можно нажать.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub id: TargetId,
    pub shape: Shape,
    pub trigger: Trigger,
}

/// Готовое действие ребёнка. Жест распознаёт набор для сцен, а не игра.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Выбрана цель.
    Target(TargetId),
    /// Предмет перенесён с одной цели на другую (то же, что два нажатия подряд).
    Transfer { from: TargetId, to: TargetId },
}

/// Событие игры. В реплики, звуки и движения его переводит ядро по таблице.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// Код события, например `"oreh-poyman"`. Общие коды лежат в [`codes`].
    pub code: &'static str,
    /// Число при событии: счёт, номер колонки. Ноль, если числа нет.
    pub value: i32,
}

impl Event {
    pub const fn new(code: &'static str) -> Self {
        Event { code, value: 0 }
    }
    pub const fn with(code: &'static str, value: i32) -> Self {
        Event { code, value }
    }
}

/// Коды событий, общие для всех игр.
pub mod codes {
    /// Верное действие.
    pub const CORRECT: &str = "verno";
    /// Мягкая неудача: ничего не отнимается.
    pub const SOFT_MISS: &str = "myagkaya-neudacha";
    /// Раунд пройден.
    pub const ROUND_DONE: &str = "raund-proyden";
    /// Игра пройдена.
    pub const FINISHED: &str = "konets";
}

/// Состояние игры для ядра.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Игра идёт.
    Running,
    /// Игра пройдена. Число подсказок после промахов влияет на ступень сложности.
    Finished { hints_after_misses: u32 },
}

/// Правила одной игры.
///
/// Порядок вызовов в одном кадре: сначала `act` для действия ребёнка, затем нужное
/// число `step`. На паузе ни то, ни другое не вызывается. Игра ничего не сохраняет:
/// после перезапуска она начинается с `start`.
pub trait Game {
    /// Что нужно показу: позиции, счёт, фаза.
    type View;

    /// Начать игру со ступенью сложности `difficulty` и числами настройки `tuning`
    /// (текст файла из `assets`, который читает оболочка).
    fn start(&mut self, difficulty: u8, tuning: &str, rng: &mut dyn Rng) -> Vec<Event>;

    /// Принять действие ребёнка.
    fn act(&mut self, action: Action, rng: &mut dyn Rng) -> Vec<Event>;

    /// Один шаг в 1/60 секунды активного времени.
    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event>;

    /// Активные цели. Вычисляются из состояния и могут меняться каждый шаг.
    fn targets(&self) -> Vec<Target>;

    /// Какую цель показать подсказкой. Сам отсчёт бездействия ведёт ядро.
    fn hint(&self) -> Option<TargetId>;

    /// Состояние для показа.
    fn view(&self) -> &Self::View;

    /// Идёт игра или пройдена.
    fn status(&self) -> Status;
}

/// Ошибка проверки набора целей.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TargetRuleError {
    /// Цель меньше 160 точек по ширине или высоте.
    TooSmall(TargetId),
    /// Цель выходит за безопасную область.
    OutsideSafeArea(TargetId),
    /// Зазор между двумя целями меньше 40 точек.
    TooClose(TargetId, TargetId),
}

/// Поляна: поле, по которому водят пальцем. В неё не входит край экрана: там планшет держат,
/// и лежащий палец перебил бы того, кто рисует. На планшете до поляны от края около
/// сантиметра. Шире края не сделать: слева почти оттуда начинается стекло теплицы.
pub const MEADOW: Shape = Shape::Rect {
    x: 180,
    y: 0,
    w: CANVAS_W - 360,
    h: CANVAS_H,
};

/// Проверяет набор одновременно активных целей по правилу Д2: каждая не меньше
/// 160 точек, зазоры не меньше 40, всё внутри безопасной области.
///
/// Последней может стоять поляна [`MEADOW`]: начинать можно почти с любого места, а
/// остальные цели лежат поверх неё.
pub fn check_targets(targets: &[Target]) -> Result<(), TargetRuleError> {
    let targets = match targets {
        [rest @ .., last] if last.shape == MEADOW => rest,
        all => all,
    };
    for t in targets {
        let (x, y, w, h) = t.shape.bounds();
        if w < MIN_TARGET || h < MIN_TARGET {
            return Err(TargetRuleError::TooSmall(t.id));
        }
        if x < SAFE_X || y < 0 || x + w > SAFE_X + SAFE_W || y + h > SAFE_H {
            return Err(TargetRuleError::OutsideSafeArea(t.id));
        }
    }
    for (i, a) in targets.iter().enumerate() {
        for b in &targets[i + 1..] {
            if gap(&a.shape, &b.shape) < MIN_GAP as f32 {
                return Err(TargetRuleError::TooClose(a.id, b.id));
            }
        }
    }
    Ok(())
}

/// Зазор между двумя формами в точках холста. Для пересекающихся форм меньше нуля
/// или ноль.
pub fn gap(a: &Shape, b: &Shape) -> f32 {
    match (*a, *b) {
        (
            Shape::Circle { cx, cy, r },
            Shape::Circle {
                cx: ox,
                cy: oy,
                r: or,
            },
        ) => {
            let dx = (cx - ox) as f32;
            let dy = (cy - oy) as f32;
            (dx * dx + dy * dy).sqrt() - (r + or) as f32
        }
        (Shape::Circle { cx, cy, r }, rect @ Shape::Rect { .. })
        | (rect @ Shape::Rect { .. }, Shape::Circle { cx, cy, r }) => {
            let (x, y, w, h) = rect.bounds();
            let nx = (cx.clamp(x, x + w) - cx) as f32;
            let ny = (cy.clamp(y, y + h) - cy) as f32;
            (nx * nx + ny * ny).sqrt() - r as f32
        }
        _ => {
            let (ax, ay, aw, ah) = a.bounds();
            let (bx, by, bw, bh) = b.bounds();
            let dx = (bx - (ax + aw)).max(ax - (bx + bw));
            let dy = (by - (ay + ah)).max(ay - (by + bh));
            if dx <= 0 && dy <= 0 {
                dx.max(dy) as f32
            } else {
                let dx = dx.max(0) as f32;
                let dy = dy.max(0) as f32;
                (dx * dx + dy * dy).sqrt()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(id: u32, x: i32, y: i32, w: i32, h: i32) -> Target {
        Target {
            id: TargetId(id),
            shape: Shape::Rect { x, y, w, h },
            trigger: Trigger::OnRelease,
        }
    }

    #[test]
    fn target_of_160_inside_safe_area_passes() {
        assert_eq!(check_targets(&[rect(1, 240, 0, 160, 160)]), Ok(()));
    }

    #[test]
    fn target_smaller_than_160_is_refused() {
        assert_eq!(
            check_targets(&[rect(1, 300, 300, 159, 160)]),
            Err(TargetRuleError::TooSmall(TargetId(1)))
        );
        assert_eq!(
            check_targets(&[rect(1, 300, 300, 160, 159)]),
            Err(TargetRuleError::TooSmall(TargetId(1)))
        );
    }

    #[test]
    fn target_outside_safe_area_is_refused() {
        // Левая граница безопасной области 240.
        assert_eq!(
            check_targets(&[rect(1, 239, 0, 160, 160)]),
            Err(TargetRuleError::OutsideSafeArea(TargetId(1)))
        );
        assert_eq!(
            check_targets(&[rect(1, 1521, 0, 160, 160)]),
            Err(TargetRuleError::OutsideSafeArea(TargetId(1)))
        );
        assert_eq!(check_targets(&[rect(1, 1520, 0, 160, 160)]), Ok(()));
        assert_eq!(
            check_targets(&[rect(1, 300, 921, 160, 160)]),
            Err(TargetRuleError::OutsideSafeArea(TargetId(1)))
        );
    }

    #[test]
    fn meadow_may_lie_under_the_others_but_not_over_them() {
        let button = rect(1, 300, 300, 160, 160);
        let ground = Target {
            shape: MEADOW,
            ..button
        };
        assert_eq!(check_targets(&[button, ground]), Ok(()));
        assert!(check_targets(&[ground, button]).is_err());
    }

    #[test]
    fn gap_of_40_passes_and_39_is_refused() {
        let a = rect(1, 300, 300, 160, 160);
        assert_eq!(check_targets(&[a, rect(2, 500, 300, 160, 160)]), Ok(()));
        assert_eq!(
            check_targets(&[a, rect(2, 499, 300, 160, 160)]),
            Err(TargetRuleError::TooClose(TargetId(1), TargetId(2)))
        );
    }

    #[test]
    fn gap_between_circle_and_rect() {
        let c = Shape::Circle {
            cx: 100,
            cy: 100,
            r: 80,
        };
        let r = Shape::Rect {
            x: 220,
            y: 20,
            w: 160,
            h: 160,
        };
        assert_eq!(gap(&c, &r), 40.0);
        assert_eq!(gap(&r, &c), 40.0);
    }

    #[test]
    fn gap_between_circles() {
        let a = Shape::Circle {
            cx: 0,
            cy: 0,
            r: 80,
        };
        let b = Shape::Circle {
            cx: 200,
            cy: 0,
            r: 80,
        };
        assert_eq!(gap(&a, &b), 40.0);
    }

    #[test]
    fn overlapping_rects_have_non_positive_gap() {
        let a = Shape::Rect {
            x: 0,
            y: 0,
            w: 100,
            h: 100,
        };
        let b = Shape::Rect {
            x: 50,
            y: 50,
            w: 100,
            h: 100,
        };
        assert!(gap(&a, &b) <= 0.0);
    }

    #[test]
    fn shape_contains_with_margin() {
        let r = Shape::Rect {
            x: 100,
            y: 100,
            w: 160,
            h: 160,
        };
        assert!(r.contains(100.0, 100.0, 0.0));
        assert!(!r.contains(99.0, 100.0, 0.0));
        assert!(r.contains(70.0, 100.0, 30.0));
        assert!(!r.contains(69.0, 100.0, 30.0));
        let c = Shape::Circle {
            cx: 0,
            cy: 0,
            r: 80,
        };
        assert!(c.contains(80.0, 0.0, 0.0));
        assert!(!c.contains(81.0, 0.0, 0.0));
        assert!(c.contains(110.0, 0.0, 30.0));
    }

    #[test]
    fn below_stays_in_range_and_handles_zero() {
        let mut r = rng::Xorshift32::new(7);
        assert_eq!(r.below(0), 0);
        for _ in 0..1000 {
            assert!(r.below(3) < 3);
        }
    }
}
