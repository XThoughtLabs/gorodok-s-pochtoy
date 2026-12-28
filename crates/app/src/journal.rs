//! Журнал касаний и состояния: по нему видно, куда попал палец и что игра ответила.
//!
//! Пишется в файл рядом с сохранением и в журнал Android. Строки копятся и пишутся
//! пачкой, чтобы не трогать диск при каждом касании.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "zhurnal.txt";
const OLD: &str = "zhurnal-prezhniy.txt";
/// Больше этого файл не растёт: прежний откладывается и потом заменяется.
const LIMIT: u64 = 512 * 1024;

pub struct Journal {
    path: PathBuf,
    /// Ещё не записанное. Общее с обработчиком падения.
    lines: Arc<Mutex<String>>,
}

/// Время суток UTC из секунд с начала эпохи.
fn clock_text(since_epoch: std::time::Duration) -> String {
    let s = since_epoch.as_secs() % 86_400;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        s / 3600,
        s / 60 % 60,
        s % 60,
        since_epoch.subsec_millis()
    )
}

/// Текст с временем UTC и концом строки.
fn stamped(text: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{} {text}\n", clock_text(now))
}

fn append(path: &Path, text: &str) {
    if fs::metadata(path).is_ok_and(|m| m.len() > LIMIT) {
        let _ = fs::rename(path, path.with_file_name(OLD));
    }
    let file = fs::OpenOptions::new().create(true).append(true).open(path);
    if let Ok(mut f) = file {
        let _ = f.write_all(text.as_bytes());
    }
}

/// Причина падения для журнала: что случилось и в каком файле кода. Папки не пишутся:
/// в них может быть имя пользователя компьютера, на котором игру собирали.
fn reason(info: &std::panic::PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    let text = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("bez teksta");
    let place = info.location().map_or(String::new(), |l| {
        let file = l.file().rsplit(['/', '\\']).next().unwrap_or_default();
        format!(" ({file}:{})", l.line())
    });
    format!("PADENIE: {text}{place}")
}

impl Journal {
    pub fn new(dir: &Path) -> Journal {
        Journal {
            path: dir.join(FILE),
            lines: Arc::default(),
        }
    }

    /// При падении дописывает в файл накопленные строки и причину. Падение потока
    /// звука, когда в компьютере нет звуковой карты, тоже попадает сюда: игра идёт дальше.
    pub fn write_on_panic(&self) {
        let (path, lines) = (self.path.clone(), Arc::clone(&self.lines));
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            // Замок может держать сам упавший поток: ждать нельзя.
            let mut text = lines
                .try_lock()
                .map(|mut l| std::mem::take(&mut *l))
                .unwrap_or_default();
            text += &stamped(&reason(info));
            append(&path, &text);
            before(info);
        }));
    }

    /// Добавляет строку с временем UTC.
    pub fn line(&mut self, text: &str) {
        macroquad::logging::info!("{}", text);
        if let Ok(mut lines) = self.lines.lock() {
            lines.push_str(&stamped(text));
        }
    }

    /// Дописывает накопленное в файл. Ошибка журнала игре не мешает.
    pub fn flush(&mut self) {
        let Ok(mut lines) = self.lines.lock() else {
            return;
        };
        if !lines.is_empty() {
            append(&self.path, &lines);
            lines.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn time_of_day_is_utc() {
        // 26 декабря 2026 года, 18:29:05.007 UTC.
        let t = Duration::from_millis(1_798_309_745_007);
        assert_eq!(clock_text(t), "18:29:05.007");
    }

    #[test]
    fn lines_go_to_the_file_and_the_file_does_not_grow_forever() {
        let d = std::env::temp_dir().join(format!("gorodok-zhurnal-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(FILE), vec![b'x'; LIMIT as usize + 1]).unwrap();
        let mut j = Journal::new(&d);
        j.line("kasanie 1");
        j.flush();
        j.line("kasanie 2");
        j.flush();
        let text = fs::read_to_string(d.join(FILE)).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("kasanie 1") && d.join(OLD).exists());
        fs::remove_dir_all(&d).unwrap();
    }
}
