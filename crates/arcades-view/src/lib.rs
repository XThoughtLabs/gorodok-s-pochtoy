//! Сцены мини-аркад: по состоянию игры (`view()`) решают, что нарисовать.
//!
//! Сцена не меняет состояние игры и не знает, чем её рисуют: она вызывает
//! только функции холста ([`holst::Holst`]): положить картинку или героя. Ввод,
//! шаги времени, картинки и куклы героев даёт общий набор `kit`. Музыку по
//! этапам и таблицу звуков тоже ведём здесь.

pub mod holst;
pub mod karusel;
pub mod mini;
pub mod muzyka;
pub mod obshchee;
pub mod orehopad;
pub mod pirozhki;
pub mod plitka;
pub mod podushki;
pub mod resursy;
pub mod sad;
pub mod shar;
pub mod veshchi;
pub mod zvuki;
