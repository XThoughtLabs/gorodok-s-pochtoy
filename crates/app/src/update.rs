//! Обновления через интернет: когда проверять, что скачать, что показать взрослому.
//!
//! Источник один: выпуски на GitHub. В последнем выпуске лежит короткое описание
//! `update.json`: номер версии, размер и сумма файла игры. Игра читает его, скачивает
//! новую версию в свою папку и ждёт взрослого. Ставит её сама система Android: она
//! спрашивает взрослого и не примет файл с чужой подписью или старым номером.
//!
//! Ребёнок ничего этого не видит. Нет сети или что-то не вышло: игра идёт дальше.

// На компьютере обновлений нет: там этот код только проверяется.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Выпуски игры. Других адресов у игры нет.
const RELEASES: &str = "https://github.com/XThoughtLabs/gorodok-s-pochtoy/releases";
/// Файл игры в каждом выпуске.
const APK: &str = "gorodok-android.apk";
const DESCRIPTION: &str = "update.json";
const MEMORY: &str = "pamyat.json";
/// Для проверки обновления до выкладки: в этом файле лежит адрес описания другого выпуска.
/// Положить его в папку игры может только тот, у кого есть полный доступ к устройству.
const OTHER_ADDRESS: &str = "adres.txt";

/// Описание длиннее этого не читается, игра больше этого не скачивается.
const DESCRIPTION_LIMIT: u64 = 10_000;
const APK_LIMIT: u64 = 400_000_000;

/// Первая проверка: через столько секунд игры. Запуску и заставке она не мешает.
const FIRST_AFTER: f32 = 10.0;
/// Нет бесплатной сети: посмотреть ещё раз.
const NETWORK_AFTER: f32 = 60.0;
/// Не вышло: попробовать ещё раз.
const RETRY_AFTER: f32 = 3600.0;
/// Сколько ждать ответа системы, когда окно установки уже закрыто.
const ANSWER_WITHIN: f32 = 30.0;

/// Версия вида «1.1».
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u16,
    minor: u16,
}

impl Version {
    /// Две части из цифр и ничего больше: из этого текста складывается адрес.
    pub fn parse(text: &str) -> Option<Version> {
        let (major, minor) = text.split_once('.')?;
        let number = |s: &str| {
            let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| s.parse().ok()).flatten()
        };
        Some(Version {
            major: number(major)?,
            minor: number(minor)?,
        })
    }

    /// Версия этой программы.
    pub fn own() -> Version {
        let text = env!("CARGO_PKG_VERSION");
        let short = text.rsplit_once('.').map_or(text, |(short, _)| short);
        Version::parse(short).expect("версия в Cargo.toml")
    }

    /// Номер для Android: с каждой версией он растёт.
    #[cfg(test)]
    pub fn code(self) -> u32 {
        self.major as u32 * 1000 + self.minor as u32
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// Как идёт скачивание.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetched {
    Going(u64),
    Done,
    Failed,
}

/// Чем кончилась установка.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installed {
    Going,
    /// Взрослый передумал или ответа нет.
    No,
    /// Число для журнала: 100 и ответ системы, 3 это сбой в самой игре.
    Failed(i32),
}

/// Сеть и установка. На Android это добавка Java, в проверках подделка.
pub trait Port {
    /// Начинает скачивать. Файл появляется на своём месте только целым.
    fn fetch(&mut self, address: &str, to: &Path, limit: u64, sha256: &str);
    fn fetched(&self) -> Fetched;
    fn free_network(&self) -> bool;
    fn install(&mut self, apk: &Path);
    fn installed(&self) -> Installed;
}

#[derive(Deserialize)]
struct Description {
    version: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Offer {
    version: Version,
    size: u64,
    sha256: String,
}

impl Offer {
    fn read(text: &[u8]) -> Option<Offer> {
        let d: Description = serde_json::from_slice(text).ok()?;
        let sum = d.sha256.len() == 64 && d.sha256.bytes().all(|b| b.is_ascii_hexdigit());
        let size = (1..=APK_LIMIT).contains(&d.size);
        (sum && size).then_some(Offer {
            version: Version::parse(&d.version)?,
            size: d.size,
            sha256: d.sha256,
        })
    }
}

/// Что помнится между запусками. Лежит отдельно от сохранения игры: сброс игры это не
/// трогает, а потеря этого файла не страшна.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    auto: bool,
    /// День последней удачной проверки.
    checked: Option<i32>,
    /// Какая версия скачана целиком.
    ready: Option<String>,
}

impl Default for Memory {
    fn default() -> Memory {
        Memory {
            auto: true,
            checked: None,
            ready: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Work {
    Nothing,
    Asking,
    Loading(Offer),
    Installing(Version),
}

/// Чем кончилось последнее дело.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Last {
    Nothing,
    Newest,
    NoAnswer,
    NotLoaded,
    NotInstalled,
}

/// Что делает большая кнопка обновлений.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offered {
    Check,
    Install,
    /// Дело уже идёт.
    Wait,
}

pub struct Updates<P: Port> {
    port: P,
    dir: PathBuf,
    own: Version,
    memory: Memory,
    ready: Option<Version>,
    work: Work,
    last: Last,
    /// Через сколько секунд проверить самой.
    wait: f32,
    /// Сколько секунд ещё ждать ответа системы об установке, когда игра снова на экране.
    silence: Option<f32>,
    news: Vec<String>,
}

impl<P: Port> Updates<P> {
    /// `dir` это личная папка игры. Уже поставленное и недокачанное из неё убирается.
    pub fn new(port: P, dir: &Path, own: Version) -> Updates<P> {
        let dir = dir.join("obnovlenie");
        let memory: Memory = fs::read(dir.join(MEMORY))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        let ready = memory.ready.as_deref().and_then(Version::parse);
        let mut all = Updates {
            port,
            dir,
            own,
            memory,
            ready: None,
            work: Work::Nothing,
            last: Last::Nothing,
            wait: FIRST_AFTER,
            silence: None,
            news: Vec::new(),
        };
        all.ready = ready.filter(|v| *v > own && all.apk(*v).is_file());
        all.sweep();
        all
    }

    fn apk(&self, v: Version) -> PathBuf {
        self.dir.join(format!("gorodok-{v}.apk"))
    }

    /// Убирает скачанное, которое больше не нужно.
    fn sweep(&self) {
        let keep = self.ready.map(|v| self.apk(v));
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let extra = path
                .extension()
                .is_some_and(|e| e == "apk" || e == "part" || e == "tmp");
            if extra && Some(&path) != keep.as_ref() {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn remember(&mut self) {
        self.memory.ready = self.ready.map(|v| v.to_string());
        let text = serde_json::to_vec(&self.memory).expect("простая запись");
        let temp = self.dir.join("pamyat.tmp");
        let result = fs::create_dir_all(&self.dir)
            .and_then(|()| fs::write(&temp, text))
            .and_then(|()| fs::rename(&temp, self.dir.join(MEMORY)));
        if let Err(e) = result {
            self.news.push(format!("pamyat ne zapisana: {e}"));
        }
    }

    pub fn auto(&self) -> bool {
        self.memory.auto
    }

    /// Взрослый включил или выключил проверку. Начатое скачивание доходит до конца.
    pub fn set_auto(&mut self, on: bool) {
        self.memory.auto = on;
        self.wait = 0.0;
        self.remember();
    }

    /// Новая версия скачана и ждёт взрослого.
    pub fn fresh(&self) -> bool {
        self.ready.is_some()
    }

    pub fn offered(&self) -> Offered {
        match (&self.work, self.ready) {
            (Work::Nothing, Some(_)) => Offered::Install,
            (Work::Nothing, None) => Offered::Check,
            _ => Offered::Wait,
        }
    }

    /// Систему попросили поставить новую версию, ответа ещё нет.
    pub fn installing(&self) -> bool {
        matches!(self.work, Work::Installing(_))
    }

    /// Взрослый нажал большую кнопку.
    pub fn press(&mut self) {
        match (self.offered(), self.ready) {
            (Offered::Install, Some(v)) => {
                self.news.push(format!("stavlyu {v}"));
                self.work = Work::Installing(v);
                self.silence = None;
                let apk = self.apk(v);
                self.port.install(&apk);
            }
            (Offered::Check, _) => self.ask(),
            _ => {}
        }
    }

    /// Строка для настроек.
    pub fn status(&self) -> String {
        let own = self.own;
        match &self.work {
            Work::Asking => return format!("Версия {own}. Проверяю, есть ли новая"),
            Work::Loading(o) => {
                let part = match self.port.fetched() {
                    Fetched::Going(n) => n.min(o.size) * 100 / o.size,
                    _ => 100,
                };
                return format!("Скачиваю версию {}: {part}%", o.version);
            }
            Work::Installing(v) => return format!("Ставлю версию {v}. Потом откройте игру снова"),
            Work::Nothing => {}
        }
        match (self.last, self.ready) {
            (Last::NotInstalled, Some(v)) => format!("Версия {v} не поставилась"),
            (_, Some(v)) => format!("Есть версия {v}. При установке игра закроется"),
            (Last::Newest, _) => format!("Версия {own}. Обновлений нет"),
            (Last::NoAnswer, _) => format!("Версия {own}. Проверить не получилось"),
            (Last::NotLoaded, _) => format!("Версия {own}. Скачать новую не получилось"),
            _ => format!("Версия {own}"),
        }
    }

    /// Адрес описания: последний выпуск или тот, который проверяют до выкладки.
    fn address(&self) -> String {
        fs::read_to_string(self.dir.join(OTHER_ADDRESS))
            .ok()
            .map(|text| text.trim().to_string())
            .filter(|a| a.starts_with(&format!("{RELEASES}/download/")))
            .unwrap_or_else(|| format!("{RELEASES}/latest/download/{DESCRIPTION}"))
    }

    fn ask(&mut self) {
        // Папки ещё нет, если игра не проверяла ни разу.
        let _ = fs::create_dir_all(&self.dir);
        let address = self.address();
        self.news.push(format!("proveryayu {address}"));
        self.work = Work::Asking;
        self.wait = RETRY_AFTER;
        let to = self.dir.join(DESCRIPTION);
        self.port.fetch(&address, &to, DESCRIPTION_LIMIT, "");
    }

    /// Описание получено: что с ним делать.
    fn answered(&mut self, today: i32) {
        let offer = fs::read(self.dir.join(DESCRIPTION))
            .ok()
            .and_then(|text| Offer::read(&text));
        let Some(offer) = offer else {
            return self.failed(Last::NoAnswer);
        };
        self.news.push(format!("na servere {}", offer.version));
        // Скачанную версию могли отозвать: верить надо последнему выпуску.
        // Забыть её надо сразу и на диске: игру могут закрыть до конца новой загрузки.
        if self.ready.take_if(|v| *v > offer.version).is_some() {
            self.remember();
            self.sweep();
        }
        if offer.version <= self.own || Some(offer.version) == self.ready {
            self.last = Last::Newest;
            self.memory.checked = Some(today);
            self.remember();
            return self.sweep();
        }
        let address = format!("{RELEASES}/download/v{}/{APK}", offer.version);
        let to = self.apk(offer.version);
        self.port.fetch(&address, &to, offer.size, &offer.sha256);
        self.work = Work::Loading(offer);
    }

    fn failed(&mut self, last: Last) {
        self.news.push(format!("ne vyshlo: {last:?}"));
        self.last = last;
    }

    /// Прошло `seconds` секунд игры. Возвращает строки для журнала.
    pub fn tick(&mut self, seconds: f32, today: i32) -> Vec<String> {
        self.wait = (self.wait - seconds).max(0.0);
        match std::mem::replace(&mut self.work, Work::Nothing) {
            Work::Nothing => self.auto_check(today),
            Work::Asking => match self.port.fetched() {
                Fetched::Going(_) => self.work = Work::Asking,
                Fetched::Done => self.answered(today),
                Fetched::Failed => self.failed(Last::NoAnswer),
            },
            Work::Loading(offer) => match self.port.fetched() {
                Fetched::Going(_) => self.work = Work::Loading(offer),
                Fetched::Done => {
                    self.news.push(format!("skachana {}", offer.version));
                    self.last = Last::Nothing;
                    self.ready = Some(offer.version);
                    self.memory.checked = Some(today);
                    self.remember();
                    self.sweep();
                }
                Fetched::Failed => self.failed(Last::NotLoaded),
            },
            Work::Installing(v) => match self.port.installed() {
                Installed::Going => {
                    self.silence = self.silence.map(|s| s - seconds);
                    if self.silence.is_some_and(|s| s <= 0.0) {
                        self.last = Last::Nothing;
                    } else {
                        self.work = Work::Installing(v);
                    }
                }
                Installed::No => self.last = Last::Nothing,
                Installed::Failed(code) => {
                    self.news.push(format!("sistema otvetila {code}"));
                    self.failed(Last::NotInstalled);
                }
            },
        }
        std::mem::take(&mut self.news)
    }

    fn auto_check(&mut self, today: i32) {
        if !self.memory.auto || self.wait > 0.0 || self.memory.checked == Some(today) {
            return;
        }
        if self.port.free_network() {
            self.ask();
        } else {
            self.wait = NETWORK_AFTER;
        }
    }

    /// Игра снова на экране: окно установки закрыто. Система либо ещё ставит, либо отвечает
    /// отказом, либо молчит. Если молчит, кнопка «Обновить» вернётся сама.
    pub fn resumed(&mut self) {
        if self.installing() {
            self.silence = Some(ANSWER_WITHIN);
        }
    }
}

/// Обновления на этом устройстве, если оно их умеет.
#[cfg(target_os = "android")]
pub fn on_this_device(dir: &Path) -> Option<Updates<Tablet>> {
    Some(Updates::new(Tablet, dir, Version::own()))
}

/// На компьютере новую версию скачивает человек.
#[cfg(not(target_os = "android"))]
pub fn on_this_device(_: &Path) -> Option<Updates<NoNet>> {
    None
}

/// На компьютере обновлений нет, и такого значения не бывает.
#[cfg(not(target_os = "android"))]
pub enum NoNet {}

#[cfg(not(target_os = "android"))]
impl Port for NoNet {
    fn fetch(&mut self, _: &str, _: &Path, _: u64, _: &str) {
        match *self {}
    }

    fn fetched(&self) -> Fetched {
        match *self {}
    }

    fn free_network(&self) -> bool {
        match *self {}
    }

    fn install(&mut self, _: &Path) {
        match *self {}
    }

    fn installed(&self) -> Installed {
        match *self {}
    }
}

/// Настоящая сеть и установка.
#[cfg(target_os = "android")]
pub struct Tablet;

#[cfg(target_os = "android")]
impl Port for Tablet {
    fn fetch(&mut self, address: &str, to: &Path, limit: u64, sha256: &str) {
        kit::android::update::fetch(address, &to.to_string_lossy(), limit, sha256);
    }

    fn fetched(&self) -> Fetched {
        use kit::android::update::{fetched, DONE};
        match fetched() {
            DONE => Fetched::Done,
            n => u64::try_from(n).map_or(Fetched::Failed, Fetched::Going),
        }
    }

    fn free_network(&self) -> bool {
        kit::android::update::free_network()
    }

    fn install(&mut self, apk: &Path) {
        kit::android::update::install(&apk.to_string_lossy());
    }

    fn installed(&self) -> Installed {
        use kit::android::update::{installed, GOING, NOTHING, REFUSED};
        match installed() {
            GOING => Installed::Going,
            NOTHING | REFUSED => Installed::No,
            code => Installed::Failed(code),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const SUM: &str = "ebe17c8fb1de29e2b473a47b466af28762fc58b1124ba52f1377de3ee55ea502";
    const TODAY: i32 = 739_977;

    /// Подделка сети: проверка сама решает, чем кончится скачивание.
    struct Fake {
        asked: Vec<(String, PathBuf, u64, String)>,
        fetched: Fetched,
        free: bool,
        stolen: Vec<PathBuf>,
        installed: Installed,
    }

    #[derive(Clone)]
    struct Line(Rc<RefCell<Fake>>);

    impl Port for Line {
        fn fetch(&mut self, address: &str, to: &Path, limit: u64, sha256: &str) {
            let mut f = self.0.borrow_mut();
            f.asked
                .push((address.into(), to.into(), limit, sha256.into()));
            f.fetched = Fetched::Going(0);
        }
        fn fetched(&self) -> Fetched {
            self.0.borrow().fetched
        }
        fn free_network(&self) -> bool {
            self.0.borrow().free
        }
        fn install(&mut self, apk: &Path) {
            let mut f = self.0.borrow_mut();
            f.stolen.push(apk.into());
            f.installed = Installed::Going;
        }
        fn installed(&self) -> Installed {
            self.0.borrow().installed
        }
    }

    impl Line {
        fn new() -> Line {
            Line(Rc::new(RefCell::new(Fake {
                asked: Vec::new(),
                fetched: Fetched::Failed,
                free: true,
                stolen: Vec::new(),
                installed: Installed::No,
            })))
        }
        fn asked(&self) -> usize {
            self.0.borrow().asked.len()
        }
        fn address(&self) -> String {
            self.0.borrow().asked.last().unwrap().0.clone()
        }
        /// Скачивание удалось: файл лежит на месте.
        fn done(&self, text: &str) {
            let to = self.0.borrow().asked.last().unwrap().1.clone();
            fs::write(to, text).unwrap();
            self.0.borrow_mut().fetched = Fetched::Done;
        }
        fn fail(&self) {
            self.0.borrow_mut().fetched = Fetched::Failed;
        }
    }

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gorodok-obn-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn start(name: &str) -> (Line, PathBuf, Updates<Line>) {
        let (line, d) = (Line::new(), dir(name));
        let u = Updates::new(line.clone(), &d, v("1.0"));
        (line, d, u)
    }

    fn offer(version: &str) -> String {
        format!(r#"{{"version":"{version}","size":200,"sha256":"{SUM}"}}"#)
    }

    /// Проходит столько секунд игры.
    fn run(u: &mut Updates<Line>, seconds: u32) {
        for _ in 0..seconds * 20 {
            u.tick(0.05, TODAY);
        }
    }

    fn files(d: &Path) -> Vec<String> {
        let mut all: Vec<_> = fs::read_dir(d.join("obnovlenie"))
            .into_iter()
            .flatten()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n != MEMORY && n != DESCRIPTION)
            .collect();
        all.sort();
        all
    }

    /// Скачивает версию 1.1 до конца.
    const READY: &str = "Есть версия 1.1. При установке игра закроется";

    fn load(line: &Line, u: &mut Updates<Line>) {
        run(u, 11);
        line.done(&offer("1.1"));
        run(u, 1);
        line.done("igra");
        run(u, 1);
    }

    #[test]
    fn version_is_two_numbers_and_nothing_else() {
        assert!(v("1.10") > v("1.9") && v("2.0") > v("1.99"));
        assert_eq!(v("1.1").to_string(), "1.1");
        assert_eq!(v("1.1").code(), 1001);
        for bad in [
            "", "1", "1.", ".1", "1.1.1", "v1.1", "1.-1", "1.+1", "1/1.1", "1.99999",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn new_version_loads_by_itself_and_waits_for_the_adult() {
        let (line, d, mut u) = start("sama");
        run(&mut u, 9);
        assert_eq!(line.asked(), 0, "запуску проверка не мешает");
        run(&mut u, 2);
        assert_eq!(
            line.address(),
            "https://github.com/XThoughtLabs/gorodok-s-pochtoy/releases/latest/download/update.json"
        );
        assert_eq!(u.offered(), Offered::Wait);
        line.done(&offer("1.1"));
        run(&mut u, 1);
        let last = line.0.borrow().asked.last().unwrap().clone();
        assert_eq!(
            last.0,
            "https://github.com/XThoughtLabs/gorodok-s-pochtoy/releases/download/v1.1/gorodok-android.apk"
        );
        assert_eq!((last.2, last.3.as_str()), (200, SUM));
        line.0.borrow_mut().fetched = Fetched::Going(50);
        assert_eq!(u.status(), "Скачиваю версию 1.1: 25%");
        assert!(!u.fresh());
        line.done("igra");
        run(&mut u, 1);
        assert!(u.fresh());
        assert_eq!(u.status(), READY);
        assert_eq!(u.offered(), Offered::Install);
        // В этот день больше не спрашивает, назавтра спрашивает снова.
        run(&mut u, 4000);
        assert_eq!(line.asked(), 2);
        u.tick(0.05, TODAY + 1);
        assert_eq!(line.asked(), 3);
        // После перезапуска скачанное на месте.
        let u = Updates::new(line.clone(), &d, v("1.0"));
        assert!(u.fresh());
    }

    #[test]
    fn installed_version_is_removed_from_the_folder() {
        let (line, d, mut u) = start("posle");
        load(&line, &mut u);
        assert_eq!(files(&d), ["gorodok-1.1.apk"]);
        let u = Updates::new(line, &d, v("1.1"));
        assert!(!u.fresh());
        assert_eq!(files(&d), [""; 0]);
        assert_eq!(u.status(), "Версия 1.1");
    }

    #[test]
    fn same_version_is_no_news() {
        let (line, _, mut u) = start("ta-zhe");
        run(&mut u, 11);
        line.done(&offer("1.0"));
        run(&mut u, 4000);
        assert_eq!(line.asked(), 1);
        assert_eq!(u.status(), "Версия 1.0. Обновлений нет");
        assert_eq!(u.offered(), Offered::Check);
        // Взрослый может спросить ещё раз и в тот же день, и без Wi-Fi.
        line.0.borrow_mut().free = false;
        u.press();
        assert_eq!(line.asked(), 2);
    }

    #[test]
    fn withdrawn_version_is_not_offered() {
        for (last, left) in [("1.0", false), ("1.1", true)] {
            let (line, d, mut u) = start("otozvana");
            load(&line, &mut u);
            u.tick(0.05, TODAY + 1);
            assert_eq!(line.asked(), 2, "час ещё не прошёл");
            run(&mut u, 3600);
            u.tick(0.05, TODAY + 1);
            line.done(&offer(last));
            u.tick(0.05, TODAY + 1);
            assert_eq!((u.fresh(), files(&d).len()), (left, left as usize));
        }
    }

    #[test]
    fn withdrawn_version_does_not_come_back_after_restart() {
        let (line, d, mut u) = start("otozvana-zakryli");
        run(&mut u, 11);
        line.done(&offer("1.2"));
        run(&mut u, 1);
        line.done("igra");
        run(&mut u, 1);
        assert!(u.fresh());
        run(&mut u, 3600);
        u.tick(0.05, TODAY + 1);
        line.done(&offer("1.1"));
        u.tick(0.05, TODAY + 1);
        // 1.1 ещё скачивается, а игру закрыли.
        let u = Updates::new(line, &d, v("1.0"));
        assert!(!u.fresh());
        assert_eq!(files(&d), [""; 0]);
    }

    #[test]
    fn failure_is_quiet_and_repeats_in_an_hour() {
        let (line, d, mut u) = start("neudacha");
        run(&mut u, 11);
        line.fail();
        run(&mut u, 1);
        assert_eq!(u.status(), "Версия 1.0. Проверить не получилось");
        run(&mut u, 3500);
        assert_eq!(line.asked(), 1);
        run(&mut u, 100);
        assert_eq!(line.asked(), 2);
        line.done(&offer("1.1"));
        run(&mut u, 1);
        line.fail();
        run(&mut u, 1);
        assert_eq!(u.status(), "Версия 1.0. Скачать новую не получилось");
        assert_eq!(u.offered(), Offered::Check);
        assert_eq!(files(&d), [""; 0]);
        // Неудача не считается проверкой этого дня.
        run(&mut u, 3600);
        assert_eq!(line.asked(), 4);
    }

    #[test]
    fn strange_description_is_refused() {
        let big = APK_LIMIT + 1;
        for bad in [
            String::new(),
            "<html>".into(),
            r#"{"version":"1.1"}"#.into(),
            offer("../../1.1"),
            offer("1.1").replace("200", "0"),
            offer("1.1").replace("200", &big.to_string()),
            offer("1.1").replace(SUM, "abc"),
        ] {
            let (line, _, mut u) = start("strannoe");
            run(&mut u, 11);
            line.done(&bad);
            run(&mut u, 1);
            assert_eq!(line.asked(), 1, "{bad}");
            assert_eq!(u.status(), "Версия 1.0. Проверить не получилось");
        }
    }

    #[test]
    fn paid_network_and_switched_off_check_stay_silent() {
        let (line, d, mut u) = start("tiho");
        line.0.borrow_mut().free = false;
        run(&mut u, 300);
        assert_eq!(line.asked(), 0);
        u.set_auto(false);
        line.0.borrow_mut().free = true;
        run(&mut u, 300);
        assert_eq!(line.asked(), 0);
        let mut u = Updates::new(line.clone(), &d, v("1.0"));
        assert!(!u.auto());
        run(&mut u, 300);
        assert_eq!(line.asked(), 0);
        u.set_auto(true);
        run(&mut u, 1);
        assert_eq!(line.asked(), 1);
    }

    #[test]
    fn adult_installs_changes_mind_and_tries_again() {
        let (line, d, mut u) = start("stavit");
        load(&line, &mut u);
        u.press();
        assert_eq!(
            line.0.borrow().stolen,
            [d.join("obnovlenie/gorodok-1.1.apk")]
        );
        assert_eq!(u.offered(), Offered::Wait);
        assert!(u.installing());
        u.press();
        assert_eq!(line.0.borrow().stolen.len(), 1, "второе нажатие не мешает");
        line.0.borrow_mut().installed = Installed::No;
        run(&mut u, 1);
        assert_eq!(u.status(), READY);
        u.press();
        line.0.borrow_mut().installed = Installed::Failed(3);
        run(&mut u, 1);
        assert_eq!(u.status(), "Версия 1.1 не поставилась");
        assert_eq!(u.offered(), Offered::Install);
        // Окно установки закрыли, а система промолчала.
        u.press();
        u.resumed();
        run(&mut u, 5);
        assert_eq!(u.offered(), Offered::Wait, "система ещё может ставить");
        run(&mut u, ANSWER_WITHIN as u32);
        assert_eq!(u.status(), READY);
        // Окно закрыли, игра снова на экране, и только потом пришёл отказ.
        u.press();
        u.resumed();
        run(&mut u, 5);
        line.0.borrow_mut().installed = Installed::Failed(104);
        run(&mut u, 1);
        assert_eq!(u.status(), "Версия 1.1 не поставилась");
        assert_eq!(files(&d), ["gorodok-1.1.apk"]);
    }

    #[test]
    fn damaged_memory_starts_from_the_beginning() {
        let (line, d, mut u) = start("pamyat");
        load(&line, &mut u);
        fs::write(d.join("obnovlenie").join(MEMORY), "{").unwrap();
        let u = Updates::new(line, &d, v("1.0"));
        assert!(u.auto() && !u.fresh());
        assert_eq!(files(&d), [""; 0]);
    }

    #[test]
    fn other_address_is_only_another_release_of_this_game() {
        let (line, d, mut u) = start("adres");
        let file = d.join("obnovlenie").join(OTHER_ADDRESS);
        fs::create_dir_all(d.join("obnovlenie")).unwrap();
        let other = format!("{RELEASES}/download/v1.1/update.json");
        fs::write(&file, format!("{other}\n")).unwrap();
        u.press();
        assert_eq!(line.address(), other);
        line.fail();
        run(&mut u, 1);
        fs::write(&file, "https://example.com/update.json").unwrap();
        u.press();
        assert!(line
            .address()
            .ends_with("/releases/latest/download/update.json"));
    }
}
