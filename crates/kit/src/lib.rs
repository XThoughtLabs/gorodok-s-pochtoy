//! Набор для сцен «Городка с почтой».
//!
//! Им пользуются и оболочка игры, и сцены мини-аркад. Сцена получает отсюда холст,
//! готовые действия по целям, картинки и куклы по кодам, звук по кодам. Напрямую
//! macroquad сцена не вызывает.
//!
//! Модули `canvas`, `gesture`, `clock`, `ogg`, `puppet`, `wav` не зависят от движка и
//! проверяются обычными тестами. Модули `gfx`, `input`, `sound`, `assets` работают
//! через macroquad. Модуль `android` есть только в сборке для Android.

#[cfg(target_os = "android")]
pub mod android;
pub mod assets;
pub mod canvas;
pub mod clock;
pub mod gesture;
pub mod gfx;
pub mod input;
pub mod ogg;
pub mod puppet;
pub mod sound;
pub mod wav;

pub use contract;
