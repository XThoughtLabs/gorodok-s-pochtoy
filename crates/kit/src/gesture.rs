//! Распознавание жеста по списку целей (раздел 9 архитектуры).
//!
//! Правила:
//! - первый палец или кнопка мыши, которые легли на активную цель, становятся
//!   владельцем жеста; второй палец не учитывается;
//! - исключение: палец, который лежит на фоне, жест не держит. Новый палец его
//!   отнимает, иначе ладонь на краю планшета отключала бы всю сцену;
//! - касание даёт только отклик, действие даёт подъём пальца над той же целью или в
//!   её запасе 30 точек, если палец не внутри другой цели;
//! - цель, лежащая под исходной (фон под кнопкой), при подъёме пальца не мешает;
//! - цель с признаком «при касании» срабатывает сразу (только мини-аркады). Жеста она не
//!   начинает: лежащая на ней ладонь или второй палец не отключают остальные такие цели;
//! - принятый жест даёт ровно одно действие, отменённый ни одного;
//! - та же цель не принимает новое нажатие 250 мс, цель «при касании» 80 мс.

use crate::canvas::Viewport;
use contract::{Target, TargetId, Trigger, STEPS_PER_SECOND};

/// Запас вокруг исходной цели при подъёме пальца, в точках холста.
pub const RELEASE_MARGIN: f32 = 30.0;
/// Защита от дребезга обычной цели, в шагах (250 мс).
pub const DEBOUNCE_STEPS: u64 = (STEPS_PER_SECOND as u64 * 250) / 1000;
/// Защита от дребезга цели «при касании», в шагах (80 мс, округление вверх).
pub const DEBOUNCE_STEPS_ON_TOUCH: u64 = (STEPS_PER_SECOND as u64 * 80).div_ceil(1000);

/// Номер пальца. Мышь имеет номер [`MOUSE`].
pub type PointerId = u64;
pub const MOUSE: PointerId = u64::MAX;
/// Сколько номеров занимает мышь: у каждой кнопки свой, от [`MOUSE`] вниз.
const MOUSE_BUTTONS: u64 = 4;

/// Один ли это указатель: тот же палец или та же мышь, хотя бы и другой кнопкой.
fn same_hand(a: PointerId, b: PointerId) -> bool {
    a == b || (is_mouse(a) && is_mouse(b))
}

/// Мышь ли это, любой своей кнопкой.
pub fn is_mouse(p: PointerId) -> bool {
    p > MOUSE - MOUSE_BUTTONS
}

/// Сырое событие ввода в точках экрана. Его отдаёт модуль `input`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RawInput {
    Down {
        pointer: PointerId,
        x: f32,
        y: f32,
    },
    Up {
        pointer: PointerId,
        x: f32,
        y: f32,
    },
    /// Система отменила касание.
    Cancel {
        pointer: PointerId,
    },
    /// Приложение свернули или оно потеряло фокус.
    Paused,
    /// Приложение вернули.
    Resumed,
}

/// Что получилось из события ввода.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Ничего: палец мимо целей, чужой палец, дребезг.
    None,
    /// Палец лёг на цель: показать отклик, действия ещё нет.
    Feedback(TargetId),
    /// Действие: цель выбрана.
    Fired(TargetId),
    /// Палец поднят внутри другой цели. В заданиях, где предмет кладут на место, это
    /// перенос; в остальных местах сцена считает это отменой.
    Dropped { from: TargetId, to: TargetId },
    /// Жест отменён: показать, что цель отпущена.
    Cancelled(TargetId),
}

#[derive(Clone, Copy, Debug)]
struct Owner {
    pointer: PointerId,
    /// Исходная цель.
    target: Target,
    /// Точка холста, где палец лёг.
    at: (f32, f32),
}

/// Распознаватель жестов одной сцены.
#[derive(Clone, Debug, Default)]
pub struct Gestures {
    owner: Option<Owner>,
    /// Цель «точка на фоне»: срабатывает, только если палец поднят не дальше запаса
    /// от точки касания. Длинный мазок ладонью по фону действием не считается.
    point_target: Option<TargetId>,
    /// Когда какая цель сработала в последний раз: (цель, номер шага).
    last_fired: Vec<(TargetId, u64)>,
}

impl Gestures {
    pub fn new() -> Self {
        Self::default()
    }

    /// Назначает цель «точка на фоне» (см. поле `point_target`).
    pub fn set_point_target(&mut self, id: Option<TargetId>) {
        self.point_target = id;
    }

    /// Идёт ли сейчас жест.
    pub fn busy(&self) -> bool {
        self.owner.is_some()
    }

    /// Палец, который держит жест.
    pub fn holder(&self) -> Option<PointerId> {
        self.owner.map(|o| o.pointer)
    }

    fn debounced(&self, t: &Target, step: u64) -> bool {
        let wait = match t.trigger {
            Trigger::OnRelease => DEBOUNCE_STEPS,
            Trigger::OnTouch => DEBOUNCE_STEPS_ON_TOUCH,
        };
        self.last_fired
            .iter()
            .any(|&(id, at)| id == t.id && step < at + wait)
    }

    fn mark_fired(&mut self, id: TargetId, step: u64) {
        self.last_fired.retain(|&(i, _)| i != id);
        self.last_fired.push((id, step));
    }

    /// Палец или кнопка мыши опустились в точке холста. Цели перечислены по
    /// приоритету: первая подходящая выигрывает, фоновая цель стоит последней.
    pub fn press(
        &mut self,
        pointer: PointerId,
        x: f32,
        y: f32,
        targets: &[Target],
        step: u64,
    ) -> Outcome {
        // Тот же указатель не может лечь дважды: значит, его подъём потерялся (мышь
        // отпустили за окном). Прежний жест снимается, это нажатие считается новым.
        // Так же уступает место палец, который лежит на фоне, но не ладони мимо всех целей:
        // она легла на край и не должна обрывать того, кто рисует.
        let target = targets.iter().find(|t| t.shape.contains(x, y, 0.0));
        let gives_way = |o: &Owner| target.is_some() && self.point_target == Some(o.target.id);
        let mut busy = false;
        let stale = match self.owner {
            Some(o) if same_hand(o.pointer, pointer) || gives_way(&o) => {
                self.owner = None;
                Outcome::Cancelled(o.target.id)
            }
            Some(_) => {
                busy = true;
                Outcome::None
            }
            None => Outcome::None,
        };
        let Some(&t) = target else {
            return stale;
        };
        // На фоне каждый палец новый: короткие мазки по стеклу идут один за другим.
        if self.point_target != Some(t.id) && self.debounced(&t, step) {
            return stale;
        }
        match t.trigger {
            Trigger::OnTouch => {
                self.mark_fired(t.id, step);
                Outcome::Fired(t.id)
            }
            Trigger::OnRelease if busy => Outcome::None,
            Trigger::OnRelease => {
                self.owner = Some(Owner {
                    pointer,
                    target: t,
                    at: (x, y),
                });
                Outcome::Feedback(t.id)
            }
        }
    }

    /// Фон принимает палец, который уже лежит: он лёг, пока сцена ещё не слушала, или
    /// остался, когда подняли другой. Иначе он ничего не вёл бы, пока его не поднимут.
    pub fn adopt(&mut self, held: &[(PointerId, (f32, f32))], view: &Viewport, targets: &[Target]) {
        for &(pointer, (x, y)) in held {
            if self.owner.is_some() {
                return;
            }
            let at = view.to_canvas(x, y);
            let target = targets.iter().find(|t| t.shape.contains(at.0, at.1, 0.0));
            self.owner = target
                .filter(|t| self.point_target == Some(t.id))
                .map(|&target| Owner {
                    pointer,
                    target,
                    at,
                });
        }
    }

    /// Палец или кнопка мыши поднялись в точке холста.
    pub fn release(
        &mut self,
        pointer: PointerId,
        x: f32,
        y: f32,
        targets: &[Target],
        step: u64,
    ) -> Outcome {
        let Some(owner) = self.owner else {
            return Outcome::None;
        };
        if owner.pointer != pointer {
            return Outcome::None;
        }
        self.owner = None;
        let src = owner.target;
        // Исходная цель могла исчезнуть за время жеста: тогда это отмена.
        if !targets.iter().any(|t| t.id == src.id) {
            return Outcome::Cancelled(src.id);
        }
        // Верхняя цель под пальцем. Цель, которая лежит под исходной (стоит в списке
        // позже и пересекается с ней, как фон под кнопкой), «другой целью» не считается:
        // иначе запас вокруг кнопки на фоне не работал бы.
        let src_index = targets.iter().position(|t| t.id == src.id).unwrap_or(0);
        let other = targets.iter().enumerate().find(|(i, t)| {
            t.id != src.id
                && t.shape.contains(x, y, 0.0)
                && !(*i > src_index && contract::gap(&src.shape, &t.shape) <= 0.0)
        });
        if let Some((_, other)) = other {
            return Outcome::Dropped {
                from: src.id,
                to: other.id,
            };
        }
        let near = if self.point_target == Some(src.id) {
            let (dx, dy) = (x - owner.at.0, y - owner.at.1);
            dx * dx + dy * dy <= RELEASE_MARGIN * RELEASE_MARGIN && src.shape.contains(x, y, 0.0)
        } else {
            src.shape.contains(x, y, RELEASE_MARGIN)
        };
        if near {
            self.mark_fired(src.id, step);
            Outcome::Fired(src.id)
        } else {
            Outcome::Cancelled(src.id)
        }
    }

    /// Принимает сырое событие: переводит точку экрана в точку холста и применяет
    /// правила жеста. Отмена касания владельца и пауза отменяют жест.
    pub fn feed(
        &mut self,
        raw: RawInput,
        view: &Viewport,
        targets: &[Target],
        step: u64,
    ) -> Outcome {
        match raw {
            RawInput::Down { pointer, x, y } => {
                let (cx, cy) = view.to_canvas(x, y);
                self.press(pointer, cx, cy, targets, step)
            }
            RawInput::Up { pointer, x, y } => {
                let (cx, cy) = view.to_canvas(x, y);
                self.release(pointer, cx, cy, targets, step)
            }
            RawInput::Cancel { pointer } => match self.owner {
                Some(o) if o.pointer == pointer => self.cancel(),
                _ => Outcome::None,
            },
            RawInput::Paused => self.cancel(),
            RawInput::Resumed => Outcome::None,
        }
    }

    /// Отмена всего жеста: система отменила касание, пауза, смена сцены, смена масштаба.
    pub fn cancel(&mut self) -> Outcome {
        match self.owner.take() {
            Some(o) => Outcome::Cancelled(o.target.id),
            None => Outcome::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::Shape;

    fn t(id: u32, x: i32, trigger: Trigger) -> Target {
        Target {
            id: TargetId(id),
            shape: Shape::Rect {
                x,
                y: 300,
                w: 160,
                h: 160,
            },
            trigger,
        }
    }
    fn two() -> Vec<Target> {
        vec![t(1, 300, Trigger::OnRelease), t(2, 500, Trigger::OnRelease)]
    }

    #[test]
    fn press_gives_feedback_and_release_fires_once() {
        let mut g = Gestures::new();
        let ts = two();
        assert_eq!(
            g.press(1, 350.0, 350.0, &ts, 0),
            Outcome::Feedback(TargetId(1))
        );
        assert_eq!(
            g.release(1, 350.0, 350.0, &ts, 3),
            Outcome::Fired(TargetId(1))
        );
        assert_eq!(g.release(1, 350.0, 350.0, &ts, 3), Outcome::None);
        assert!(!g.busy());
    }

    #[test]
    fn release_within_30_margin_fires_and_beyond_cancels() {
        let ts = vec![t(1, 300, Trigger::OnRelease)];
        let mut g = Gestures::new();
        g.press(1, 310.0, 310.0, &ts, 0);
        assert_eq!(
            g.release(1, 270.0, 310.0, &ts, 1),
            Outcome::Fired(TargetId(1))
        );
        let mut g = Gestures::new();
        g.press(1, 310.0, 310.0, &ts, 0);
        assert_eq!(
            g.release(1, 269.0, 310.0, &ts, 1),
            Outcome::Cancelled(TargetId(1))
        );
    }

    /// Ладонь лежит на фоне у края планшета, а ребёнок нажимает другой рукой.
    #[test]
    fn finger_resting_on_the_ground_gives_way_to_a_new_one() {
        const GROUND: TargetId = TargetId(99);
        let mut ts = two();
        ts.push(Target {
            id: GROUND,
            shape: Shape::Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080,
            },
            trigger: Trigger::OnRelease,
        });
        let mut g = Gestures::new();
        g.set_point_target(Some(GROUND));
        assert_eq!(g.press(0, 120.0, 600.0, &ts, 0), Outcome::Feedback(GROUND));
        for (i, id) in [(1u64, 1), (2, 2)] {
            let x = 150.0 + 200.0 * i as f32;
            let step = i * 100;
            let down = g.press(i, x, 350.0, &ts, step);
            assert_eq!(down, Outcome::Feedback(TargetId(id)));
            // Третий палец на цели уже не в счёт.
            assert_eq!(g.press(9, 900.0, 900.0, &ts, step), Outcome::None);
            let up = g.release(i, x, 350.0, &ts, step + 5);
            assert_eq!(up, Outcome::Fired(TargetId(id)));
        }
        // Подъём ладони ничего не делает.
        assert_eq!(g.release(0, 120.0, 600.0, &ts, 900), Outcome::None);
        // Короткие мазки один за другим принимаются все.
        for step in [901, 904, 907] {
            let down = g.press(1, 960.0, 900.0, &ts, step);
            assert_eq!(down, Outcome::Feedback(GROUND));
            let up = g.release(1, 970.0, 900.0, &ts, step + 2);
            assert_eq!(up, Outcome::Fired(GROUND));
        }
    }

    /// Палец лёг раньше, чем появились цели: фон его подхватывает, кнопка нет.
    #[test]
    fn ground_picks_up_a_finger_that_is_already_down() {
        const GROUND: TargetId = TargetId(99);
        let mut ts = two();
        ts.push(Target {
            id: GROUND,
            shape: contract::MEADOW,
            trigger: Trigger::OnRelease,
        });
        let view = Viewport::fit(1920.0, 1080.0);
        let (button, edge, glass) = ((350.0, 350.0), (100.0, 900.0), (960.0, 900.0));
        let mut g = Gestures::new();
        g.adopt(&[(1, glass)], &view, &ts);
        assert!(!g.busy(), "фона у сцены нет");
        g.set_point_target(Some(GROUND));
        g.adopt(&[(1, glass)], &view, &[]);
        g.adopt(&[(1, button), (2, edge)], &view, &ts);
        assert!(!g.busy());
        g.adopt(&[(1, button), (3, glass), (4, glass)], &view, &ts);
        assert_eq!(g.holder(), Some(3));
        // Поднялся он, ведёт тот, что остался.
        g.release(3, 200.0, 900.0, &ts, 5);
        g.adopt(&[(4, glass)], &view, &ts);
        assert_eq!(g.holder(), Some(4));
    }

    /// Правую кнопку отпустили за окном: следующее нажатие левой работает.
    #[test]
    fn lost_release_of_one_mouse_button_does_not_block_the_other() {
        let mut g = Gestures::new();
        let ts = two();
        g.press(MOUSE - 1, 350.0, 350.0, &ts, 0);
        assert_eq!(
            g.press(MOUSE, 550.0, 350.0, &ts, 50),
            Outcome::Feedback(TargetId(2))
        );
        assert_eq!(
            g.release(MOUSE, 550.0, 350.0, &ts, 51),
            Outcome::Fired(TargetId(2))
        );
    }

    #[test]
    fn release_inside_other_target_is_drop_not_fire() {
        let mut g = Gestures::new();
        let ts = two();
        g.press(1, 350.0, 350.0, &ts, 0);
        assert_eq!(
            g.release(1, 550.0, 350.0, &ts, 1),
            Outcome::Dropped {
                from: TargetId(1),
                to: TargetId(2)
            }
        );
    }

    #[test]
    fn margin_of_source_does_not_reach_into_neighbour() {
        // Зазор 40: точка в 10 точках от соседа лежит в запасе исходной цели и вне соседа.
        let mut g = Gestures::new();
        let ts = two();
        g.press(1, 350.0, 350.0, &ts, 0);
        assert_eq!(
            g.release(1, 490.0, 350.0, &ts, 1),
            Outcome::Fired(TargetId(1))
        );
    }

    #[test]
    fn second_finger_is_ignored() {
        let mut g = Gestures::new();
        let ts = two();
        g.press(1, 350.0, 350.0, &ts, 0);
        assert_eq!(g.press(2, 550.0, 350.0, &ts, 0), Outcome::None);
        assert_eq!(g.release(2, 550.0, 350.0, &ts, 1), Outcome::None);
        assert_eq!(
            g.release(1, 350.0, 350.0, &ts, 2),
            Outcome::Fired(TargetId(1))
        );
    }

    #[test]
    fn finger_outside_targets_does_not_own_gesture_or_block_next() {
        let mut g = Gestures::new();
        let ts = two();
        assert_eq!(g.press(1, 10.0, 10.0, &ts, 0), Outcome::None);
        assert!(!g.busy());
        // Палец на краю экрана следующему пальцу не мешает и задним числом не нажимает.
        assert_eq!(
            g.press(2, 350.0, 350.0, &ts, 0),
            Outcome::Feedback(TargetId(1))
        );
        assert_eq!(g.release(1, 350.0, 350.0, &ts, 1), Outcome::None);
    }

    #[test]
    fn cancel_gives_no_action() {
        let mut g = Gestures::new();
        let ts = two();
        g.press(1, 350.0, 350.0, &ts, 0);
        assert_eq!(g.cancel(), Outcome::Cancelled(TargetId(1)));
        assert_eq!(g.release(1, 350.0, 350.0, &ts, 1), Outcome::None);
        assert_eq!(g.cancel(), Outcome::None);
    }

    #[test]
    fn same_target_is_debounced_250ms_but_other_target_works() {
        let mut g = Gestures::new();
        let ts = two();
        g.press(1, 350.0, 350.0, &ts, 0);
        g.release(1, 350.0, 350.0, &ts, 0);
        assert_eq!(g.press(1, 350.0, 350.0, &ts, 14), Outcome::None);
        assert_eq!(
            g.press(1, 550.0, 350.0, &ts, 14),
            Outcome::Feedback(TargetId(2))
        );
        g.cancel();
        assert_eq!(
            g.press(1, 350.0, 350.0, &ts, 15),
            Outcome::Feedback(TargetId(1))
        );
    }

    #[test]
    fn on_touch_target_fires_at_press_and_not_again_at_release() {
        let mut g = Gestures::new();
        let ts = vec![t(1, 300, Trigger::OnTouch)];
        assert_eq!(
            g.press(1, 350.0, 350.0, &ts, 0),
            Outcome::Fired(TargetId(1))
        );
        assert!(!g.busy());
        assert_eq!(g.release(1, 350.0, 350.0, &ts, 1), Outcome::None);
        // Дребезг 80 мс это 5 шагов.
        assert_eq!(g.press(1, 350.0, 350.0, &ts, 4), Outcome::None);
        assert_eq!(
            g.press(1, 350.0, 350.0, &ts, 5),
            Outcome::Fired(TargetId(1))
        );
    }

    #[test]
    fn resting_palm_does_not_stop_on_touch_targets() {
        let ts = vec![
            t(1, 300, Trigger::OnTouch),
            t(2, 500, Trigger::OnTouch),
            t(3, 700, Trigger::OnRelease),
        ];
        let mut g = Gestures::new();
        let (a, b) = (Outcome::Fired(TargetId(1)), Outcome::Fired(TargetId(2)));
        // Ладонь осталась на первой цели, второй палец играет дальше.
        assert_eq!(g.press(1, 350.0, 350.0, &ts, 0), a);
        assert_eq!(g.press(2, 550.0, 350.0, &ts, 3), b);
        assert_eq!(g.release(2, 550.0, 350.0, &ts, 6), Outcome::None);
        // Ладонь на кнопке «назад» не мешает играть, а кнопка срабатывает при подъёме.
        assert_eq!(
            g.press(3, 750.0, 350.0, &ts, 20),
            Outcome::Feedback(TargetId(3))
        );
        assert_eq!(g.press(4, 350.0, 350.0, &ts, 21), a);
        assert_eq!(
            g.release(3, 750.0, 350.0, &ts, 22),
            Outcome::Fired(TargetId(3))
        );
    }

    #[test]
    fn first_matching_target_wins_so_background_goes_last() {
        let bg = Target {
            id: TargetId(99),
            shape: Shape::Rect {
                x: 240,
                y: 0,
                w: 1440,
                h: 1080,
            },
            trigger: Trigger::OnRelease,
        };
        let ts = vec![t(1, 300, Trigger::OnRelease), bg];
        let mut g = Gestures::new();
        assert_eq!(
            g.press(1, 350.0, 350.0, &ts, 0),
            Outcome::Feedback(TargetId(1))
        );
        g.cancel();
        assert_eq!(
            g.press(1, 900.0, 900.0, &ts, 0),
            Outcome::Feedback(TargetId(99))
        );
    }

    #[test]
    fn background_under_button_does_not_block_release_or_margin() {
        let bg = Target {
            id: TargetId(99),
            shape: Shape::Rect {
                x: 240,
                y: 0,
                w: 1440,
                h: 1080,
            },
            trigger: Trigger::OnRelease,
        };
        let ts = vec![
            t(1, 300, Trigger::OnRelease),
            t(2, 500, Trigger::OnRelease),
            bg,
        ];
        let mut g = Gestures::new();
        g.press(1, 350.0, 350.0, &ts, 0);
        assert_eq!(
            g.release(1, 350.0, 350.0, &ts, 1),
            Outcome::Fired(TargetId(1))
        );
        // Запас 30 точек над кнопкой работает и на фоне.
        g.press(1, 350.0, 350.0, &ts, 100);
        assert_eq!(
            g.release(1, 350.0, 275.0, &ts, 101),
            Outcome::Fired(TargetId(1))
        );
        // Дальше запаса это отмена: тележка на фоне не едет.
        g.press(1, 350.0, 350.0, &ts, 200);
        assert_eq!(
            g.release(1, 350.0, 200.0, &ts, 201),
            Outcome::Cancelled(TargetId(1))
        );
        // Соседняя кнопка остаётся другой целью.
        g.press(1, 350.0, 350.0, &ts, 300);
        assert_eq!(
            g.release(1, 550.0, 350.0, &ts, 301),
            Outcome::Dropped {
                from: TargetId(1),
                to: TargetId(2)
            }
        );
        // Нажали фон, отпустили на кнопке: кнопка выше, это не действие фона.
        g.press(1, 900.0, 900.0, &ts, 400);
        assert_eq!(
            g.release(1, 350.0, 350.0, &ts, 401),
            Outcome::Dropped {
                from: TargetId(99),
                to: TargetId(1)
            }
        );
    }

    #[test]
    fn point_target_fires_only_near_press_point() {
        let bg = Target {
            id: TargetId(99),
            shape: Shape::Rect {
                x: 240,
                y: 0,
                w: 1440,
                h: 1080,
            },
            trigger: Trigger::OnRelease,
        };
        let ts = vec![bg];
        let mut g = Gestures::new();
        g.set_point_target(Some(TargetId(99)));
        g.press(1, 300.0, 900.0, &ts, 0);
        assert_eq!(
            g.release(1, 330.0, 900.0, &ts, 1),
            Outcome::Fired(TargetId(99))
        );
        g.press(1, 300.0, 900.0, &ts, 100);
        assert_eq!(
            g.release(1, 331.0, 900.0, &ts, 101),
            Outcome::Cancelled(TargetId(99))
        );
        // Мазок через всю площадь действием не считается.
        g.press(1, 300.0, 900.0, &ts, 200);
        assert_eq!(
            g.release(1, 1600.0, 900.0, &ts, 201),
            Outcome::Cancelled(TargetId(99))
        );
    }

    #[test]
    fn lost_up_does_not_kill_next_press_of_same_pointer() {
        let mut g = Gestures::new();
        let ts = two();
        g.press(MOUSE, 350.0, 350.0, &ts, 0);
        // Подъём потерян. Новое нажатие той же мышью начинает новый жест.
        assert_eq!(
            g.press(MOUSE, 550.0, 350.0, &ts, 50),
            Outcome::Feedback(TargetId(2))
        );
        assert_eq!(
            g.release(MOUSE, 550.0, 350.0, &ts, 51),
            Outcome::Fired(TargetId(2))
        );
        // Новое нажатие мимо целей снимает старый жест и ничего не начинает.
        g.press(MOUSE, 350.0, 350.0, &ts, 100);
        assert_eq!(
            g.press(MOUSE, 10.0, 10.0, &ts, 150),
            Outcome::Cancelled(TargetId(1))
        );
        assert!(!g.busy());
    }

    #[test]
    fn random_sequences_never_give_two_actions_for_one_press() {
        // Простой генератор, чтобы тест был одинаков при каждом запуске.
        let mut seed = 12345u32;
        let mut rnd = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % n
        };
        let ts = two();
        let mut g = Gestures::new();
        let (mut presses, mut fired) = (0u32, 0u32);
        for step in 0..20_000u64 {
            let pointer = rnd(3) as u64;
            let (x, y) = (250.0 + rnd(500) as f32, 250.0 + rnd(300) as f32);
            let o = match rnd(5) {
                0 | 1 => {
                    let o = g.press(pointer, x, y, &ts, step * 20);
                    if matches!(o, Outcome::Feedback(_)) {
                        presses += 1;
                    }
                    o
                }
                // Иногда подъём теряется: этот случай просто пропускается.
                2 | 3 => g.release(pointer, x, y, &ts, step * 20),
                _ => g.cancel(),
            };
            if matches!(o, Outcome::Fired(_)) {
                fired += 1;
            }
            assert!(fired <= presses, "действий больше, чем принятых нажатий");
        }
        assert!(fired > 100, "тест ничего не проверил");
    }

    #[test]
    fn target_gone_during_gesture_cancels() {
        let mut g = Gestures::new();
        g.press(1, 350.0, 350.0, &two(), 0);
        assert_eq!(
            g.release(1, 350.0, 350.0, &[], 1),
            Outcome::Cancelled(TargetId(1))
        );
    }

    #[test]
    fn feed_converts_screen_points_and_pause_cancels() {
        // Экран 960×540: масштаб 0,5 по высоте не подходит, вписывается 1440×1080 в 960×540 с масштабом 0,5.
        let v = Viewport::fit(960.0, 540.0);
        let ts = two();
        let mut g = Gestures::new();
        // Точка холста (350, 350) это точка экрана (175, 175).
        assert_eq!(
            g.feed(
                RawInput::Down {
                    pointer: 1,
                    x: 175.0,
                    y: 175.0
                },
                &v,
                &ts,
                0
            ),
            Outcome::Feedback(TargetId(1))
        );
        assert_eq!(
            g.feed(RawInput::Cancel { pointer: 2 }, &v, &ts, 0),
            Outcome::None
        );
        assert_eq!(
            g.feed(RawInput::Paused, &v, &ts, 0),
            Outcome::Cancelled(TargetId(1))
        );
        assert_eq!(
            g.feed(
                RawInput::Up {
                    pointer: 1,
                    x: 175.0,
                    y: 175.0
                },
                &v,
                &ts,
                1
            ),
            Outcome::None
        );
        assert_eq!(
            g.feed(
                RawInput::Down {
                    pointer: 1,
                    x: 175.0,
                    y: 175.0
                },
                &v,
                &ts,
                2
            ),
            Outcome::Feedback(TargetId(1))
        );
        assert_eq!(
            g.feed(RawInput::Cancel { pointer: 1 }, &v, &ts, 2),
            Outcome::Cancelled(TargetId(1))
        );
        assert_eq!(g.feed(RawInput::Resumed, &v, &ts, 2), Outcome::None);
    }

    #[test]
    fn debounce_constants() {
        assert_eq!(DEBOUNCE_STEPS, 15);
        assert_eq!(DEBOUNCE_STEPS_ON_TOUCH, 5);
    }
}
