//! Сегодняшняя дата и случайное число: то, чего ядро само узнать не может.

use chrono::{Datelike, Local};
use std::time::{SystemTime, UNIX_EPOCH};

/// Номер сегодняшнего дня по местному времени.
pub fn today() -> i32 {
    Local::now().date_naive().num_days_from_ce()
}

/// Случайное число для самого первого запуска: доли секунды, в которые его начали.
pub fn seed() -> u32 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(1, |d| d.subsec_nanos() ^ d.as_secs() as u32)
}
