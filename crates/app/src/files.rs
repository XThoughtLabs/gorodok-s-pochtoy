//! Файлы сохранения: два поколения снимка, один писатель (раздел 17 архитектуры).
//!
//! Новый снимок пишется во временный файл, сбрасывается на диск и заменяет более
//! старый из двух файлов. Файл с последним записанным снимком при этом не трогается,
//! поэтому остановка игры на любом шаге записи оставляет целый снимок.

use gorodok_core::save::{self, LoadStatus, Slot, Snapshot};
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const FILES: [&str; 2] = ["save-a.json", "save-b.json"];
const TEMP: &str = "save.tmp";
const LOCK: &str = "save.lock";

/// Имя пакета Android. Тест сверяет его с Cargo.toml.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const ANDROID_PACKAGE: &str = "io.github.xthoughtlabs.proba.gorodok";

/// Папка сохранения этой программы.
pub fn save_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        // Личная папка у того пользователя планшета, который запустил игру. Запасной
        // путь верен только для первого пользователя.
        kit::android::files_dir()
            .unwrap_or_else(|| PathBuf::from(format!("/data/data/{ANDROID_PACKAGE}/files")))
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

/// Шаги записи на диск. Проверки подменяют их, чтобы остановить запись на любом шаге.
pub trait Disk {
    fn write_temp(&mut self, path: &Path, text: &[u8]) -> io::Result<()>;
    fn replace(&mut self, from: &Path, to: &Path) -> io::Result<()>;
    fn sync_dir(&mut self, dir: &Path) -> io::Result<()>;
}

/// Настоящий диск.
pub struct RealDisk;

impl Disk for RealDisk {
    fn write_temp(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
        let mut f = fs::File::create(path)?;
        f.write_all(text)?;
        f.sync_all()
    }

    fn replace(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn sync_dir(&mut self, dir: &Path) -> io::Result<()> {
        // На Windows папку так не сбросить; там порядок замены держит журнал NTFS.
        #[cfg(unix)]
        fs::File::open(dir)?.sync_all()?;
        #[cfg(not(unix))]
        let _ = dir;
        Ok(())
    }
}

/// Почему сохранение не открылось.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Игра уже запущена: папкой владеет другая программа.
    Busy,
}

pub struct Store<D: Disk = RealDisk> {
    dir: PathBuf,
    disk: D,
    slots: [Slot; 2],
    /// Держит исключительную блокировку, пока игра открыта.
    _lock: Option<fs::File>,
}

fn read_slot(path: &Path) -> Slot {
    // При ошибке чтения файл читается ещё раз.
    for _ in 0..2 {
        match fs::read(path) {
            Ok(bytes) => return save::decode(&bytes),
            Err(e) if e.kind() == ErrorKind::NotFound => return Slot::Missing,
            Err(_) => {}
        }
    }
    Slot::Unreadable
}

/// Берёт блокировку папки. На Android второй копии игры не бывает, а новое окно живёт
/// в том же процессе, поэтому там блокировка только мешала бы.
fn take_lock(dir: &Path) -> Result<Option<fs::File>, OpenError> {
    if cfg!(target_os = "android") {
        return Ok(None);
    }
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK));
    match file {
        Ok(f) => match f.try_lock() {
            Ok(()) => Ok(Some(f)),
            Err(fs::TryLockError::WouldBlock) => Err(OpenError::Busy),
            // Диск не умеет блокировок: играем без неё.
            Err(fs::TryLockError::Error(_)) => Ok(None),
        },
        Err(_) => Ok(None),
    }
}

/// Свободное имя для файла более новой версии: прежний отложенный файл не затирается.
fn newer_name(dir: &Path, file: &str) -> Option<PathBuf> {
    let base = file.trim_end_matches(".json");
    (1..100)
        .map(|n| match n {
            1 => dir.join(format!("{base}.novee.json")),
            n => dir.join(format!("{base}.novee-{n}.json")),
        })
        .find(|p| !p.exists())
}

impl<D: Disk> Store<D> {
    /// Читает оба файла и выбирает снимок.
    pub fn open(
        dir: PathBuf,
        disk: D,
    ) -> Result<(Store<D>, Option<Snapshot>, LoadStatus), OpenError> {
        // Не вышло создать папку: запись потом тоже не выйдет, и это будет видно.
        let _ = fs::create_dir_all(&dir);
        let lock = take_lock(&dir)?;
        let mut slots = FILES.map(|f| read_slot(&dir.join(f)));
        let (snapshot, status) = save::choose(&slots);
        for (slot, file) in slots.iter_mut().zip(FILES) {
            // Файл более новой версии не наш: откладываем, не меняя.
            if *slot == Slot::Newer
                && newer_name(&dir, file).is_some_and(|to| fs::rename(dir.join(file), to).is_ok())
            {
                *slot = Slot::Missing;
            }
        }
        let store = Store {
            dir,
            disk,
            slots,
            _lock: lock,
        };
        Ok((store, snapshot, status))
    }

    /// Записывает снимок. При ошибке прежний снимок цел.
    pub fn write(&mut self, snapshot: &Snapshot) -> io::Result<()> {
        for i in 0..2 {
            if self.slots[i] == Slot::Unreadable {
                self.slots[i] = read_slot(&self.dir.join(FILES[i]));
            }
        }
        let (place, record) = save::next_write(&self.slots)
            .ok_or_else(|| io::Error::other("файл сохранения не читается"))?;
        fs::create_dir_all(&self.dir)?;
        let (temp, file) = (self.dir.join(TEMP), self.dir.join(FILES[place]));
        let text = save::encode(record, snapshot);
        self.disk.write_temp(&temp, text.as_bytes())?;
        let replaced = self.disk.replace(&temp, &file);
        // Что теперь лежит в файле, решает диск, а не наше ожидание.
        self.slots[place] = read_slot(&file);
        replaced?;
        self.disk.sync_dir(&self.dir)?;
        let expected = Slot::Good {
            record,
            snapshot: *snapshot,
        };
        if self.slots[place] == expected {
            Ok(())
        } else {
            Err(io::Error::other("записанное не читается обратно"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gorodok_core::content::Resident;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gorodok-files-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn snap(n: u32) -> Snapshot {
        Snapshot {
            house: Some(Resident::Kot),
            cart_x: n as f32,
            cart_y: 700.0,
            cart_left: n.is_multiple_of(2),
        }
    }

    fn open(d: &Path) -> (Store, Option<Snapshot>, LoadStatus) {
        open_with(d, || RealDisk)
    }

    /// Соседняя проверка запускает программы, и на Linux новый процесс мгновение держит
    /// копии всех открытых здесь файлов, а с ними и блокировку уже закрытой папки.
    /// Поэтому занятую папку проверки пробуют открыть ещё раз.
    fn open_with<D: Disk>(
        d: &Path,
        disk: impl Fn() -> D,
    ) -> (Store<D>, Option<Snapshot>, LoadStatus) {
        let begin = std::time::Instant::now();
        loop {
            match Store::open(d.to_path_buf(), disk()) {
                Ok(opened) => return opened,
                Err(e) if begin.elapsed().as_secs() >= 5 => panic!("папка занята: {e:?}"),
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(1)),
            }
        }
    }

    fn number(s: Option<Snapshot>) -> Option<u32> {
        s.map(|s| s.cart_x as u32)
    }

    #[test]
    fn snapshots_go_to_two_files_in_turn_and_the_newest_is_read() {
        let d = temp_dir("turn");
        let (mut s, first, status) = open(&d);
        assert_eq!((first, status), (None, LoadStatus::NoFile));
        for n in 1..=5 {
            s.write(&snap(n)).unwrap();
        }
        drop(s);
        let (_, got, status) = open(&d);
        assert_eq!((number(got), status), (Some(5), LoadStatus::Newest));
        assert!(!d.join(TEMP).exists());
        let kept = FILES.map(|f| match read_slot(&d.join(f)) {
            Slot::Good { record, .. } => record,
            other => panic!("{other:?}"),
        });
        assert_eq!(kept, [5, 4]);
        fs::remove_dir_all(&d).unwrap();
    }

    /// Где остановить запись.
    #[derive(Clone, Copy, Debug)]
    enum Stop {
        /// Временный файл записан не весь (столько байт).
        Temp(usize),
        BeforeReplace,
        AfterReplace,
        BeforeSync,
    }

    struct Failing(Option<Stop>);

    impl Disk for Failing {
        fn write_temp(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
            if let Some(Stop::Temp(n)) = self.0 {
                fs::write(path, &text[..n.min(text.len())])?;
                return Err(io::Error::other("остановка"));
            }
            RealDisk.write_temp(path, text)
        }
        fn replace(&mut self, from: &Path, to: &Path) -> io::Result<()> {
            match self.0 {
                Some(Stop::BeforeReplace) => Err(io::Error::other("остановка")),
                Some(Stop::AfterReplace) => {
                    RealDisk.replace(from, to)?;
                    Err(io::Error::other("остановка"))
                }
                _ => RealDisk.replace(from, to),
            }
        }
        fn sync_dir(&mut self, dir: &Path) -> io::Result<()> {
            match self.0 {
                Some(Stop::BeforeSync) => Err(io::Error::other("остановка")),
                _ => RealDisk.sync_dir(dir),
            }
        }
    }

    #[test]
    fn stop_at_any_step_keeps_the_previous_or_the_new_snapshot() {
        let mut stops = vec![Stop::BeforeReplace, Stop::AfterReplace, Stop::BeforeSync];
        stops.extend((0..200).step_by(7).map(Stop::Temp));
        for (i, stop) in stops.into_iter().enumerate() {
            // Записей до остановки одна, две или три: разное положение файлов.
            for before in 1..=3 {
                let d = temp_dir(&format!("stop-{i}-{before}"));
                let (mut s, ..) = open_with(&d, || Failing(None));
                for n in 1..=before {
                    s.write(&snap(n)).unwrap();
                }
                s.disk.0 = Some(stop);
                assert!(s.write(&snap(before + 1)).is_err());
                drop(s);
                let (mut again, got, _) = open(&d);
                let got = number(got).unwrap_or_else(|| panic!("{stop:?}: снимок потерян"));
                assert!(got == before || got == before + 1, "{stop:?}: {got}");
                // После остановки запись идёт как обычно.
                again.write(&snap(50)).unwrap();
                drop(again);
                assert_eq!(number(open(&d).1), Some(50));
                fs::remove_dir_all(&d).unwrap();
            }
        }
    }

    #[test]
    fn failed_write_can_be_repeated_in_the_same_run() {
        for stop in [
            Stop::Temp(10),
            Stop::BeforeReplace,
            Stop::AfterReplace,
            Stop::BeforeSync,
        ] {
            let d = temp_dir(&format!("repeat-{stop:?}").replace(['(', ')'], "-"));
            let (mut s, ..) = open_with(&d, || Failing(None));
            s.write(&snap(1)).unwrap();
            s.write(&snap(2)).unwrap();
            s.disk.0 = Some(stop);
            assert!(s.write(&snap(3)).is_err());
            s.disk.0 = None;
            s.write(&snap(4)).unwrap();
            drop(s);
            assert_eq!(number(open(&d).1), Some(4), "{stop:?}");
            fs::remove_dir_all(&d).unwrap();
        }
    }

    #[test]
    fn damaged_newest_file_gives_the_spare_one_and_is_written_next() {
        let d = temp_dir("spare");
        let (mut s, ..) = open(&d);
        s.write(&snap(1)).unwrap();
        s.write(&snap(2)).unwrap();
        drop(s);
        fs::write(d.join(FILES[1]), b"{\"format\":1").unwrap();
        let (mut s, got, status) = open(&d);
        assert_eq!((number(got), status), (Some(1), LoadStatus::Spare));
        s.write(&snap(3)).unwrap();
        assert!(matches!(
            read_slot(&d.join(FILES[0])),
            Slot::Good { record: 1, .. }
        ));
        drop(s);
        assert_eq!(number(open(&d).1), Some(3));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn file_of_a_newer_version_is_set_aside_untouched() {
        let d = temp_dir("newer");
        fs::create_dir_all(&d).unwrap();
        let text = b"{\"format\":9}\nchto-to\n";
        fs::write(d.join(FILES[0]), text).unwrap();
        let (mut s, got, status) = open(&d);
        assert_eq!((got, status), (None, LoadStatus::NewerVersion));
        s.write(&snap(1)).unwrap();
        assert_eq!(fs::read(d.join("save-a.novee.json")).unwrap(), text);
        // Второй возврат к старой версии не затирает то, что отложено в первый раз.
        drop(s);
        let later = b"{\"format\":9}\npozzhe\n";
        fs::write(d.join(FILES[0]), later).unwrap();
        open(&d);
        assert_eq!(fs::read(d.join("save-a.novee.json")).unwrap(), text);
        assert_eq!(fs::read(d.join("save-a.novee-2.json")).unwrap(), later);
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unreadable_file_blocks_writing_until_it_can_be_read() {
        let d = temp_dir("unreadable");
        // Папка на месте файла: прочитать нельзя, но это не «испорченный файл».
        fs::create_dir_all(d.join(FILES[1])).unwrap();
        fs::write(d.join(FILES[0]), save::encode(7, &snap(7))).unwrap();
        let (mut s, got, status) = open(&d);
        assert_eq!((number(got), status), (Some(7), LoadStatus::ReadError));
        assert!(s.write(&snap(8)).is_err());
        assert!(d.join(FILES[1]).is_dir(), "не тронут");
        fs::remove_dir(d.join(FILES[1])).unwrap();
        fs::write(d.join(FILES[1]), save::encode(9, &snap(9))).unwrap();
        s.write(&snap(10)).unwrap();
        assert!(matches!(
            read_slot(&d.join(FILES[0])),
            Slot::Good { record: 10, .. }
        ));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn second_copy_of_the_game_is_refused() {
        let d = temp_dir("lock");
        let first = open(&d);
        assert_eq!(
            Store::open(d.clone(), RealDisk).err(),
            Some(OpenError::Busy)
        );
        drop(first);
        open(&d);
        fs::remove_dir_all(&d).unwrap();
    }

    const CHILD_DIR: &str = "GORODOK_TEST_KILL_DIR";

    /// Не проверка сама по себе: это программа, которую убивает следующая проверка.
    /// Без переменной окружения сразу кончается.
    #[test]
    fn child_that_writes_until_it_is_killed() {
        let Some(dir) = std::env::var_os(CHILD_DIR).map(PathBuf::from) else {
            return;
        };
        let (mut s, got, _) = open(&dir);
        let mut n = number(got).unwrap_or(0);
        loop {
            n += 1;
            s.write(&snap(n)).unwrap();
            // Подтверждение: после него снимок обязан пережить остановку.
            fs::write(dir.join("podtverzhdeno.tmp"), n.to_string()).unwrap();
            fs::rename(dir.join("podtverzhdeno.tmp"), dir.join("podtverzhdeno")).unwrap();
        }
    }

    #[test]
    fn killed_program_never_loses_a_confirmed_snapshot() {
        let d = temp_dir("kill");
        fs::create_dir_all(&d).unwrap();
        let mut last = 0;
        for round in 0..12u64 {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "files::tests::child_that_writes_until_it_is_killed",
                ])
                .env(CHILD_DIR, &d)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap();
            // Останавливаем в разные мгновения, но не раньше первой новой записи.
            let confirmed = || -> u32 {
                fs::read_to_string(d.join("podtverzhdeno"))
                    .ok()
                    .and_then(|t| t.parse().ok())
                    .unwrap_or(0)
            };
            let begin = std::time::Instant::now();
            while confirmed() <= last && begin.elapsed().as_secs() < 20 {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            std::thread::sleep(std::time::Duration::from_micros(round * 1370));
            child.kill().unwrap();
            child.wait().unwrap();
            let sure = confirmed();
            assert!(sure > last, "запись не идёт");
            let (_, got, _) = open(&d);
            let got = number(got).expect("снимок потерян");
            assert!(got >= sure, "подтверждён {sure}, прочитан {got}");
            last = got;
        }
        fs::remove_dir_all(&d).unwrap();
    }
}
