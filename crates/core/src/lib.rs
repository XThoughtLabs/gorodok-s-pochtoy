//! Ядро «Городка с почтой».
//!
//! Чистая логика без движка, экрана, звука и файлов (раздел 6 архитектуры). Оболочка
//! передаёт сюда события ([`game::Input`]), обратно получает команды
//! ([`game::Command`]). Состояние и список целей хранит только ядро.

#![forbid(unsafe_code)]

pub mod arcade;
pub mod circles;
pub mod content;
pub mod day;
pub mod game;
pub mod lines;
pub mod prank;
pub mod save;
pub mod speech;
pub mod tasks;
pub mod town;
