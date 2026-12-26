//! Сцены мини-аркад: по состоянию игры (`view()`) решают, что нарисовать.
//!
//! Сцена не меняет состояние игры и не знает, чем её рисуют: она вызывает
//! только функции холста ([`holst::Holst`]). Пока общего набора для сцен
//! (`crates/kit`) нет, холст, ввод и музыка здесь временные заглушки; когда
//! набор появится, они заменяются им.

pub mod holst;
pub mod muzyka;
pub mod obshchee;
pub mod orehopad;
pub mod shar;
pub mod vvod;
pub mod zvuki;

/// Числа и таблицы звуков аркад из `assets/arcades`.
pub mod resursy {
    pub const OREHOPAD_CHISLA: &str = include_str!("../../../assets/arcades/orehopad/chisla.txt");
    pub const OREHOPAD_ZVUKI: &str = include_str!("../../../assets/arcades/orehopad/zvuki.json");
    pub const SHAR_CHISLA: &str = include_str!("../../../assets/arcades/shar/chisla.txt");
    pub const SHAR_ZVUKI: &str = include_str!("../../../assets/arcades/shar/zvuki.json");
}
