//! Временная копия общего договора игр.
//!
//! Настоящий договор живёт в крейте `contract`, который ведёт задание основной
//! игры. Пока его нет в репозитории, здесь лежит согласованный набросок
//! (docs/pravila.md, раздел 2). Когда `contract` появится, этот файл удаляется,
//! а `use crate::dogovor::...` меняется на `use contract::...`.

/// Генератор случайных чисел ядра. Один метод, целое 32 бита.
pub trait Rng {
    fn next_u32(&mut self) -> u32;
}

/// Номер цели внутри одной игры.
pub type TargetId = u16;

/// Форма цели в точках холста 1920×1080.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rect { x: i32, y: i32, w: i32, h: i32 },
    Circle { cx: i32, cy: i32, r: i32 },
}

/// Цель, на которую сейчас можно нажать.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub id: TargetId,
    pub shape: Shape,
    /// Срабатывает при касании, а не при подъёме пальца.
    pub on_touch: bool,
}

/// Действие ребёнка. Номер шага ставит оболочка: действие приходит перед
/// шагом с этим номером.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Select(TargetId),
}

/// Событие игры. В реплики и звуки его переводит ядро по таблице
/// `assets/arcades/<игра>/zvuki.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub code: &'static str,
    /// Число при событии: счёт, номер колонки. Ноль, если числа нет.
    pub n: u32,
}

impl Event {
    pub const fn new(code: &'static str, n: u32) -> Self {
        Event { code, n }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    /// Игра пройдена. `helps`: сколько раз сработала помощь после промахов.
    Done {
        helps: u32,
    },
}

pub trait Game {
    /// Что нужно показу: позиции, счёт, фаза.
    type View;
    fn start(&mut self, stupen: u8, chisla: &str, rng: &mut dyn Rng) -> Vec<Event>;
    fn act(&mut self, a: Action, rng: &mut dyn Rng) -> Vec<Event>;
    /// Один шаг 1/60 секунды активного времени.
    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event>;
    fn targets(&self) -> Vec<Target>;
    fn hint(&self) -> Option<TargetId>;
    fn view(&self) -> &Self::View;
    fn status(&self) -> Status;
}

/// Безопасная область холста: всё, на что можно нажать, лежит внутри неё.
pub const SAFE_X: i32 = 240;
pub const SAFE_Y: i32 = 0;
pub const SAFE_W: i32 = 1440;
pub const SAFE_H: i32 = 1080;
/// Правило Д2: наименьшая цель и наименьший зазор.
pub const MIN_TARGET: i32 = 160;
pub const MIN_GAP: i32 = 40;
