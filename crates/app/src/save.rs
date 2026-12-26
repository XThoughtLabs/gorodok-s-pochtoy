//! Сохранение пробной сборки: один маленький файл.
//!
//! Запись идёт во временный файл, который затем заменяет основной, поэтому
//! прерванная запись не портит прежнее сохранение. Файл, который не читается,
//! откладывается в сторону, а игра начинает с чистого состояния.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;
const FILE: &str = "sostoyanie.json";
const TEMP: &str = "sostoyanie.tmp";
const BAD: &str = "sostoyanie.isporchen.json";
const NEWER: &str = "sostoyanie.novee.json";
/// Имя пакета Android. Тест сверяет его с Cargo.toml.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const ANDROID_PACKAGE: &str = "io.github.xthoughtlabs.proba.gorodok";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u32,
    pub taps: u32,
    pub cart_x: f32,
    pub cart_y: f32,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            version: VERSION,
            taps: 0,
            cart_x: 960.0,
            cart_y: 960.0,
        }
    }
}

/// Что случилось при чтении.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loaded {
    /// Сохранения ещё нет.
    Fresh,
    /// Сохранение прочитано.
    Restored,
    /// Файл был испорчен, отложен в сторону.
    Damaged,
    /// Файл записан более новой версией игры, отложен в сторону под своим именем.
    Newer,
    /// Файл есть, но не читается (занят другой программой, нет доступа). Он не
    /// тронут, и игра в него не пишет, чтобы не затереть хорошее сохранение.
    Unreadable,
}

/// Папка сохранения этой программы.
pub fn save_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        // Личная папка приложения. Имя пакета пробной сборки задано в Cargo.toml;
        // в настоящей игре папку нужно спрашивать у системы.
        PathBuf::from(format!("/data/data/{ANDROID_PACKAGE}/files"))
    }
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("GorodokSPochtoyProba")
    }
    #[cfg(not(any(target_os = "android", target_os = "windows")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("gorodok-s-pochtoy-proba")
    }
}

/// Читает сохранение из папки.
pub fn load(dir: &Path) -> (Snapshot, Loaded) {
    use std::io::ErrorKind;
    let path = dir.join(FILE);
    // При ошибке чтения файл читается ещё раз.
    let mut read = fs::read_to_string(&path);
    if matches!(&read, Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData))
    {
        read = fs::read_to_string(&path);
    }
    let text = match read {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return (Snapshot::default(), Loaded::Fresh),
        // Не текст: файл испорчен.
        Err(e) if e.kind() == ErrorKind::InvalidData => String::new(),
        Err(_) => return (Snapshot::default(), Loaded::Unreadable),
    };
    // Версия читается отдельно: у файла новой версии могут быть другие поля.
    let version = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v["version"].as_u64());
    match serde_json::from_str::<Snapshot>(&text) {
        Ok(s) if s.version == VERSION && s.cart_x.is_finite() && s.cart_y.is_finite() => {
            (s, Loaded::Restored)
        }
        _ if version.is_some_and(|v| v > VERSION as u64) => {
            set_aside(dir, &path, NEWER, Loaded::Newer)
        }
        // Испорченный файл не удаляется: его можно будет посмотреть.
        _ => set_aside(dir, &path, BAD, Loaded::Damaged),
    }
}

/// Откладывает файл в сторону. Если отложить не вышло, файл остаётся на месте и
/// игра в него не пишет.
fn set_aside(dir: &Path, path: &Path, name: &str, outcome: Loaded) -> (Snapshot, Loaded) {
    match fs::rename(path, dir.join(name)) {
        Ok(()) => (Snapshot::default(), outcome),
        Err(_) => (Snapshot::default(), Loaded::Unreadable),
    }
}

/// Записывает сохранение: временный файл, сброс на диск, замена основного.
pub fn store(dir: &Path, snapshot: &Snapshot) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(TEMP);
    let text = serde_json::to_string(snapshot).map_err(std::io::Error::other)?;
    let mut f = fs::File::create(&temp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    drop(f);
    fs::rename(&temp, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("gorodok-save-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn missing_file_is_fresh_start() {
        let d = temp_dir("fresh");
        assert_eq!(load(&d), (Snapshot::default(), Loaded::Fresh));
    }

    #[test]
    fn stored_snapshot_is_read_back_and_replaced() {
        let d = temp_dir("roundtrip");
        let a = Snapshot {
            version: VERSION,
            taps: 7,
            cart_x: 500.0,
            cart_y: 800.0,
        };
        store(&d, &a).unwrap();
        assert_eq!(load(&d), (a, Loaded::Restored));
        let b = Snapshot { taps: 8, ..a };
        store(&d, &b).unwrap();
        assert_eq!(load(&d), (b, Loaded::Restored));
        assert!(!d.join(TEMP).exists(), "временный файл не остаётся");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn damaged_file_is_set_aside_and_game_starts_fresh() {
        let cases: [(&str, &[u8]); 3] = [
            ("cut", b"{\"version\":1,\"taps\":"),
            ("empty", b""),
            ("notext", &[0xff, 0xfe, 0x00]),
        ];
        for (name, text) in cases {
            let d = temp_dir(name);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join(FILE), text).unwrap();
            assert_eq!(load(&d), (Snapshot::default(), Loaded::Damaged), "{name}");
            assert!(d.join(BAD).exists() && !d.join(FILE).exists());
            // После этого игра сохраняется как обычно.
            store(&d, &Snapshot::default()).unwrap();
            assert_eq!(load(&d).1, Loaded::Restored);
            fs::remove_dir_all(&d).unwrap();
        }
    }

    #[test]
    fn file_of_newer_version_is_set_aside_under_its_own_name() {
        let d = temp_dir("newer");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(FILE), "{\"version\":99,\"chto-to\":1}").unwrap();
        assert_eq!(load(&d), (Snapshot::default(), Loaded::Newer));
        assert!(d.join(NEWER).exists() && !d.join(BAD).exists());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unreadable_file_is_left_alone() {
        // Папка на месте файла: читать нельзя, но это не «испорченный файл».
        let d = temp_dir("unreadable");
        fs::create_dir_all(d.join(FILE)).unwrap();
        assert_eq!(load(&d), (Snapshot::default(), Loaded::Unreadable));
        assert!(d.join(FILE).is_dir(), "файл не тронут");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn interrupted_write_keeps_previous_save() {
        // Прерванная запись оставляет только временный файл: основной цел.
        let d = temp_dir("interrupted");
        let a = Snapshot {
            version: VERSION,
            taps: 3,
            cart_x: 400.0,
            cart_y: 900.0,
        };
        store(&d, &a).unwrap();
        fs::write(d.join(TEMP), "{\"version\":1,\"ta").unwrap();
        assert_eq!(load(&d), (a, Loaded::Restored));
        // Следующая запись идёт через тот же временный файл и заменяет основной целиком.
        let b = Snapshot { taps: 4, ..a };
        store(&d, &b).unwrap();
        assert_eq!(
            fs::read_to_string(d.join(FILE)).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
        assert!(!d.join(TEMP).exists());
        fs::remove_dir_all(&d).unwrap();
    }
}
