//! «Городок с почтой»: оболочка игры.
//!
//! Читает касания, рисует, проигрывает звук и пишет файлы. Что происходит в игре,
//! решает ядро (`gorodok-core`): оболочка передаёт ему события и выполняет команды.

// В готовой сборке для Windows не открывается чёрное окно консоли.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod art;
mod band;
mod dates;
mod files;
mod journal;
mod motion;
mod parent;
mod stage;
mod title;
mod update;
mod view;
mod voice;
mod zastavka;

use art::{Loading, PrankArt, Town};
use band::Band;
use contract::{Action, Target, TargetId};
use files::{OpenError, RealDisk, Store};
use gorodok_core::arcade::Play;
use gorodok_core::content;
use gorodok_core::day::{Channel, Phase, Settings, LOUDEST};
use gorodok_core::game::{Command, Game, Input, Op, OpResult, Parent, Scene};
use gorodok_core::lines::{self, Speaker};
use gorodok_core::save::LoadStatus;
use gorodok_core::tasks;
use gorodok_core::town::{self, Point};
use journal::Journal;
use kit::assets::{self, Manifest};
use kit::canvas::Viewport;
use kit::clock::StepClock;
use kit::gesture::{Gestures, Outcome, RawInput};
use kit::gfx::{colors, Painter};
use kit::sound::{Sounds, Volumes};
use kit::wav;
use macroquad::color::Color;
use macroquad::miniquad;
use macroquad::texture::{Image, Texture2D};
use macroquad::window::{clear_background, next_frame, Conf};
use motion::{Reactions, Ride, Slides};
use parent::Decision;
use stage::Stage;
use std::time::{Duration, Instant};
use title::Title;
use update::Updates;
use voice::Voice;

/// Цвет до загрузки картинок: заставка выходит из этой же темноты.
const BACKDROP: Color = Color::new(24.0 / 255.0, 16.0 / 255.0, 44.0 / 255.0, 1.0);
/// Цвет занавеса между сценами.
const CURTAIN: Color = Color::new(0.98, 0.90, 0.68, 1.0);
/// За сколько секунд занавес закрывается и открывается.
const CURTAIN_SECONDS: f32 = 0.3;
// Музыка уходит раньше, чем занавес закроется: за ним её убирают из памяти.
const _: () = assert!(kit::sound::FADE_OUT < CURTAIN_SECONDS);
/// Звук нажатия, посчитанный программой.
const TAP: &str = "kasanie";
/// Сколько времени за один кадр заставки уходит на загрузку. На медленном планшете это
/// всегда одна картинка, на компьютере несколько.
const LOAD_BUDGET: Duration = Duration::from_millis(4);
/// Строка состояния в журнал раз в столько шагов.
const STATUS_EVERY_STEPS: u64 = 600;

fn conf() -> Conf {
    Conf {
        window_title: "Городок с почтой".to_string(),
        icon: Some(icon()),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        window_resizable: true,
        fullscreen: cfg!(target_os = "android"),
        // Сглаживание не нужно: рисуем готовые картинки. Значение 1 по умолчанию на Android
        // означает «не меньше одной выборки», и в эмуляторе такого режима экрана нет.
        sample_count: 0,
        platform: miniquad::conf::Platform {
            // На Android движок ждёт просьбы о следующем кадре. Без этого свёрнутая игра
            // крутила бы пустой цикл и держала занятым одно ядро. Просит `frame`.
            blocking_event_loop: cfg!(target_os = "android"),
            ..Default::default()
        },
    }
}

/// Значок окна. Значок самой программы вкладывает `build.rs`, на Android он в папке `res`.
fn icon() -> miniquad::conf::Icon {
    fn read<const N: usize>(png: &[u8]) -> [u8; N] {
        let image = Image::from_file_with_format(png, None);
        let bytes = image.expect("значок цел, есть тест").bytes;
        bytes.try_into().expect("размер верный, есть тест")
    }
    miniquad::conf::Icon {
        small: read(include_bytes!("../znachok/16.png")),
        medium: read(include_bytes!("../znachok/32.png")),
        big: read(include_bytes!("../znachok/64.png")),
    }
}

/// Показывает кадр и просит следующий. На паузе следующий кадр не нужен: на Android игра
/// спит до возврата, на Windows окно остаётся видимым и рисуется изредка.
async fn frame(paused: bool) {
    if !paused {
        miniquad::window::schedule_update();
    } else if cfg!(not(target_os = "android")) {
        std::thread::sleep(Duration::from_millis(40));
    }
    next_frame().await;
}

/// Показывает причину вместо падения программы. `seconds` ограничивает показ.
async fn show_failure(title: &str, message: &str, seconds: Option<f64>) {
    macroquad::logging::error!("{}: {}", title, message);
    let mut painter = Painter::new();
    let begin = Instant::now();
    while seconds.is_none_or(|s| begin.elapsed().as_secs_f64() < s) {
        clear_background(Color::new(0.35, 0.1, 0.1, 1.0));
        painter.begin();
        painter.debug_text(title, 280.0, 300.0, 48.0, colors::WHITE);
        for (i, line) in message.as_bytes().chunks(70).enumerate() {
            painter.debug_text(
                &String::from_utf8_lossy(line),
                280.0,
                370.0 + 50.0 * i as f32,
                36.0,
                colors::WHITE,
            );
        }
        frame(false).await;
    }
}

/// Без этого файла играть нельзя: причина остаётся на экране и в журнале.
async fn loading_failed(journal: &mut Journal, message: &str) {
    journal.line(&format!("zagruzka NE UDALAS: {message}"));
    journal.flush();
    show_failure("Zagruzka ne udalas", message, None).await;
}

/// Пробует загрузить ещё один раз, если первый не удался.
async fn twice<T>(mut load: impl AsyncFnMut() -> Result<T, String>) -> Result<T, String> {
    match load().await {
        Ok(t) => Ok(t),
        Err(e) => {
            macroquad::logging::error!("zagruzka: {}", e);
            load().await
        }
    }
}

/// Загружает запись голоса, если она есть в игре, и начинает реплику, которая ждала.
async fn begin_line(shell: &mut Shell) {
    let Some(line) = shell.voice.due() else {
        return;
    };
    let before = Instant::now();
    if shell.manifest.sounds.contains_key(&line.code) {
        add_sound(
            &mut shell.sounds,
            &shell.manifest,
            &line.code,
            &mut shell.journal,
        )
        .await;
    }
    let recorded = shell.sounds.play_voice(&line.code);
    let mark = if recorded.is_some() {
        ""
    } else {
        ", zapisi net"
    };
    shell.journal.line(&format!("replika {}{mark}", line.code));
    shell.voice.begin(recorded, before.elapsed().as_secs_f32());
}

/// Добавляет звук из файлов игры. Без звука игра идёт дальше.
async fn add_sound(sounds: &mut Sounds, manifest: &Manifest, code: &str, journal: &mut Journal) {
    if sounds.has(code) {
        return;
    }
    let result = match manifest.sounds.get(code) {
        Some(file) => match assets::load_bytes(file).await {
            Ok(bytes) => sounds.add_ogg(code, &bytes).await,
            Err(e) => Err(e),
        },
        None => Err("net v spiske".to_string()),
    };
    if let Err(e) = result {
        journal.line(&format!("zvuk {code}: {e}"));
    }
}

/// Переход между сценами: занавес закрывается, сцена грузится, занавес открывается.
#[derive(Default)]
enum Curtain {
    #[default]
    Open,
    Closing {
        op: Op,
        scene: Scene,
        part: f32,
    },
    /// Закрыт. Первый такой кадр уже нарисован, можно грузить.
    Closed {
        op: Op,
        scene: Scene,
    },
    Opening {
        part: f32,
    },
}

impl Curtain {
    fn alpha(&self) -> f32 {
        match self {
            Curtain::Open => 0.0,
            Curtain::Closing { part, .. } => part.min(1.0),
            Curtain::Closed { .. } => 1.0,
            Curtain::Opening { part } => (1.0 - part).max(0.0),
        }
    }

    fn tick(&mut self, seconds: f32) {
        let step = seconds / CURTAIN_SECONDS;
        *self = match std::mem::take(self) {
            Curtain::Closing { op, scene, part } if part >= 1.0 => Curtain::Closed { op, scene },
            Curtain::Closing { op, scene, part } => Curtain::Closing {
                op,
                scene,
                part: part + step,
            },
            Curtain::Opening { part } if part < 1.0 => Curtain::Opening { part: part + step },
            Curtain::Opening { .. } => Curtain::Open,
            other => other,
        };
    }
}

/// Сеть и установка обновлений на этом устройстве.
#[cfg(target_os = "android")]
type Net = update::Tablet;
#[cfg(not(target_os = "android"))]
type Net = update::NoNet;

/// Кольцо на земле в том месте, куда нажали.
struct Ripple {
    at: Point,
    started: f32,
}

struct Shell {
    game: Game,
    manifest: Manifest,
    town: Town,
    /// Заставка, пока она открыта.
    title: Option<Title>,
    /// Фон открытой комнаты.
    room: Option<Texture2D>,
    /// Картинки аркады, пока открыт дом или она сама.
    stage: Stage,
    /// Картинки сегодняшней проказы.
    prank: Option<PrankArt>,
    /// Что сейчас нарисовано. От сцены ядра отстаёт на время занавеса.
    shown: Scene,
    curtain: Curtain,
    ride: Option<Ride>,
    reactions: Reactions,
    /// Предметы задания по дороге на свои места.
    slides: Slides,
    ripple: Option<Ripple>,
    pressed: Option<TargetId>,
    /// Где палец лёг на цель и где он сейчас, в точках холста.
    pressed_at: (f32, f32),
    finger: Option<(f32, f32)>,
    /// Дата, которую ядро уже знает.
    date: Option<i32>,
    sounds: Sounds,
    /// Музыка аркады.
    band: Option<Band>,
    voice: Voice,
    /// Ядру уже сказано, что новую сцену видно.
    told_shown: bool,
    store: Store,
    save_failed: bool,
    /// Как прочиталось сохранение при запуске.
    loaded: LoadStatus,
    /// Взрослый замок и настройки.
    parent: parent::Parent,
    /// Обновления через интернет. На компьютере их нет.
    updates: Option<Updates<Net>>,
    /// Сколько ещё звучит проба громкости голоса.
    sample_left: f32,
    /// Взрослый вышел из игры.
    quit: bool,
    journal: Journal,
    now: f32,
    taps: u32,
    rooms_opened: u32,
}

/// Куда можно нажать прямо сейчас. Пока занавес не открыт, ребёнок сцены не видит, и
/// касания, накопленные за загрузку, к ней не относятся: второе касание дома попало бы
/// в дверь, которая лежит в комнате на том же месте.
fn live_targets(curtain: &Curtain, game: &Game) -> Vec<Target> {
    match curtain {
        Curtain::Open => game.targets(),
        _ => Vec::new(),
    }
}

impl Shell {
    fn targets(&self) -> Vec<Target> {
        match &self.title {
            // Кнопка «играть» ещё не выросла.
            Some(t) if !t.button_shown() => Vec::new(),
            _ => live_targets(&self.curtain, &self.game),
        }
    }

    /// Передаёт событие ядру и выполняет его команды.
    fn tell(&mut self, input: Input) {
        let mut queue = std::collections::VecDeque::from(self.game.handle(input));
        while let Some(command) = queue.pop_front() {
            if let Some(answer) = self.run(command) {
                queue.extend(self.game.handle(answer));
            }
        }
    }

    /// Начало игры. Заставка уже на экране, поэтому её сцена открывается без занавеса, а
    /// музыку она включает сама, точно в долю.
    fn begin(&mut self) {
        for command in self.game.begin() {
            if let Command::OpenScene { op, scene } = command {
                self.journal.line(&format!("scena {scene:?}: Done"));
                self.tell(Input::Finished(op, OpResult::Done));
            }
        }
    }

    /// Выполняет команду. Возвращает итог, если он известен сразу.
    fn run(&mut self, command: Command) -> Option<Input> {
        match command {
            Command::Sound(code) => self.sounds.play(code, 0.9),
            // Песенку заставка включает сама, точно в долю.
            Command::Music(Some(content::MUSIC_TITLE)) if self.title.is_some() => {}
            Command::Music(code) => {
                self.sounds.fade_intro();
                self.sounds.set_music(code);
                if let Some(b) = &mut self.band {
                    b.leave();
                }
            }
            Command::ArcadeMusic(p) => self.band = Some(Band::begin(p, &self.sounds)),
            Command::Layers(n) => {
                if let Some(b) = &mut self.band {
                    b.layers(n);
                }
            }
            Command::Finale => {
                if let Some(b) = &mut self.band {
                    b.finale(&self.sounds);
                }
            }
            Command::React(who) => self.reactions.start(who, self.now),
            Command::Move { op, path } => {
                self.ride = Some(Ride::new(op, self.game.cart(), path));
            }
            Command::Say { op, lines, instead } => {
                let recorded = lines
                    .iter()
                    .any(|l| self.manifest.sounds.contains_key(&l.code));
                if let (false, Some(code)) = (recorded, instead) {
                    self.sounds.play(code, 0.9);
                }
                self.voice.say(op, lines);
            }
            Command::Cancel(op) => {
                self.ride.take_if(|r| r.op == op);
                self.voice.cancel(op, &mut self.sounds);
            }
            Command::OpenScene { op, scene } => {
                self.told_shown = false;
                self.curtain = Curtain::Closing {
                    op,
                    scene,
                    part: self.curtain.alpha(),
                };
            }
            Command::Save { op, snapshot, both } => {
                let begin = Instant::now();
                let mut result = self.store.write(&snapshot);
                if both && result.is_ok() {
                    // Файлы пишутся по очереди: вторая запись попадает во второй.
                    result = self.store.write(&snapshot);
                }
                let took = begin.elapsed().as_millis();
                self.save_failed = result.is_err();
                let result = match result {
                    Ok(()) => {
                        self.journal.line(&format!("zapis {took} ms: {snapshot:?}"));
                        OpResult::Done
                    }
                    Err(e) => {
                        self.journal.line(&format!("zapis NE UDALAS: {e}"));
                        OpResult::Failed
                    }
                };
                // Журнал не отстаёт от сохранения: если игру убьют, видно, что записано.
                self.journal.flush();
                return Some(Input::Finished(op, result));
            }
        }
        None
    }

    /// Сцена за закрытым занавесом: прежнее убирается из памяти, новое грузится.
    async fn load(&mut self, op: Op, scene: Scene) {
        let begin = Instant::now();
        self.room = None;
        self.title = None;
        self.sounds.remove(content::MUSIC_INTRO);
        if !matches!(scene, Scene::House(_) | Scene::Arcade(_)) {
            self.stage.clear();
        }
        let (mut keep, result) = match scene {
            Scene::Title => (
                [content::MUSIC_TITLE, content::MUSIC_LULLABY]
                    .map(str::to_string)
                    .to_vec(),
                Title::load(&self.manifest).await.map(|mut t| {
                    t.finish();
                    self.title = Some(t);
                    None
                }),
            ),
            Scene::Square => {
                let mut music = vec![
                    content::MUSIC_SQUARE.to_string(),
                    content::AIR_SQUARE.to_string(),
                ];
                let day = &self.game.life().day;
                let next = day.reward.map_or(day.phase, |r| r.next);
                if next == Phase::Evening {
                    music.push(content::MUSIC_EVENING.to_string());
                    music.push(content::AIR_EVENING.to_string());
                }
                if self.load_prank().await {
                    music.push(content::MUSIC_CORNER.to_string());
                }
                (music, Ok(None))
            }
            Scene::House(r) => {
                // Без полки с играми комната всё равно открывается.
                if let Err(e) = self.stage.load_shelf(r).await {
                    self.journal.line(&format!("polka {r:?}: {e}"));
                }
                (
                    vec![r.music().to_string()],
                    art::load_room(&self.manifest, r).await.map(Some),
                )
            }
            Scene::Album => (vec![content::MUSIC_ALBUM.to_string()], Ok(None)),
            Scene::Evening => (vec![content::MUSIC_LULLABY.to_string()], Ok(None)),
            Scene::Arcade(p) => (
                band::codes(p).to_vec(),
                self.stage.load_arcade(p).await.map(|()| None),
            ),
        };
        // Фон площади уже назван выше: вечер наступает и при открытом занавесе.
        let asleep = scene == Scene::Title && self.game.asleep();
        keep.extend(scene.air(asleep).map(str::to_string));
        for code in all_music() {
            // Музыка площади остаётся в памяти: на площадь возвращаются чаще всего.
            if !keep.contains(&code) && code != content::MUSIC_SQUARE {
                self.sounds.remove(&code);
            }
        }
        let host = match scene {
            Scene::House(r) => Some(r),
            Scene::Arcade(p) => Some(p.who),
            _ => None,
        };
        let day = &self.game.life().day;
        let with_letter = matches!(day.phase, Phase::Road(_)) || day.task.is_some_and(|t| t.letter);
        if matches!(scene, Scene::House(_)) && with_letter {
            let code = content::MUSIC_REWARD;
            add_sound(&mut self.sounds, &self.manifest, code, &mut self.journal).await;
        }
        for line in lines::all().iter().filter(|l| !voice::stays(l, host)) {
            self.sounds.remove(&line.code);
        }
        let result = match result {
            Ok(room) => {
                self.room = room;
                for code in &keep {
                    add_sound(&mut self.sounds, &self.manifest, code, &mut self.journal).await;
                }
                OpResult::Done
            }
            Err(e) => {
                self.journal.line(&format!("scena {scene:?}: {e}"));
                OpResult::Failed
            }
        };
        if let (Scene::House(_), OpResult::Done) = (scene, result) {
            self.rooms_opened += 1;
        }
        self.journal.line(&format!(
            "scena {scene:?}: {result:?}, {} ms, domov otkryto {}",
            begin.elapsed().as_millis(),
            self.rooms_opened
        ));
        self.curtain = Curtain::Opening { part: 0.0 };
        // Неудача ведёт в другую сцену: ядро само попросит её открыть.
        if result == OpResult::Done {
            self.shown = scene;
        }
        self.journal.flush();
        self.tell(Input::Finished(op, result));
        // Сцене нужно начальное состояние аркады раньше первого шага.
        if let Some(a) = self.game.arcade() {
            self.stage.update(a, 0.0);
        }
    }

    /// Жест распознан: отклик на экране и действие для ядра.
    fn gesture(&mut self, outcome: Outcome, at: (f32, f32)) {
        match outcome {
            Outcome::None => {}
            Outcome::Feedback(id) => {
                self.taps += 1;
                self.pressed = Some(id);
                self.pressed_at = at;
                self.sounds.play_tap(TAP, 0.7);
            }
            Outcome::Fired(id) => {
                self.pressed = None;
                if let Some(r) = &self.ride {
                    let at = r.at();
                    self.tell(Input::CartAt(at));
                }
                // Поляна мини-игры стоит под тем же номером, что и земля на площади.
                if id == town::GROUND && self.game.scene() == Scene::Square {
                    let at = Point::new(at.0, at.1);
                    if !self.game.on_pigeon(at) {
                        self.ripple = Some(Ripple {
                            at,
                            started: self.now,
                        });
                    }
                    self.tell(Input::GoTo(at));
                } else {
                    self.tell(Input::Action(Action::Target(id)));
                }
            }
            // В задании это перенос предмета на место. На площади переносить нечего, ядро
            // такое действие не примет.
            Outcome::Dropped { from, to } => {
                self.pressed = None;
                self.tell(Input::Action(Action::Transfer { from, to }));
            }
            Outcome::Cancelled(_) => {
                if self.drag().is_some() {
                    // Предмет отпустили мимо всего: он катится на своё место.
                    self.sounds.play(content::ROLLS_BACK[0], 0.9);
                }
                self.pressed = None;
            }
        }
    }

    /// Касание взрослого замка. `true`: игра его не видит.
    fn adult_takes(&mut self, raw: &RawInput, view: &Viewport) -> bool {
        let visible = view.visible();
        match *raw {
            RawInput::Down { pointer, x, y } => {
                let shown = self.parent.is_open() || self.calm();
                shown && self.parent.down(pointer, view.to_canvas(x, y), visible)
            }
            RawInput::Up { pointer, x, y } => {
                let now = self.game.life().settings.clone();
                let at = view.to_canvas(x, y);
                let (decision, taken) = self.parent.up(pointer, at, visible, &now);
                if let Some(d) = decision {
                    self.decide(d);
                }
                taken
            }
            RawInput::Cancel { pointer } => self.parent.cancel(pointer),
            // Окно установки ставит игру на паузу. Взрослый вернётся в настройки и увидит,
            // чем кончилось.
            RawInput::Paused if self.updates.as_ref().is_some_and(Updates::installing) => {
                self.parent.release();
                false
            }
            // Свёрнутая игра не должна вернуться к ребёнку с открытыми настройками.
            RawInput::Paused => {
                if let Some(d) = self.parent.dismiss() {
                    self.decide(d);
                }
                false
            }
            RawInput::Resumed => false,
        }
    }

    fn sample_tick(&mut self, seconds: f32) {
        if self.sample_left > 0.0 {
            self.sample_left -= seconds;
            if self.sample_left <= 0.0 {
                self.sounds.stop_voice();
            }
        }
    }

    /// Готовит картинки тому, кто сегодня шалит. `true`, если такой есть.
    async fn load_prank(&mut self) -> bool {
        let who = self.game.life().day.prank;
        self.prank.take_if(|p| Some(p.who) != who);
        let Some(who) = who else { return false };
        if self.prank.is_none() {
            match art::load_prank(&self.manifest, who).await {
                Ok(p) => self.prank = Some(p),
                // Без особых картинок он шалит обычной куклой.
                Err(e) => self.journal.line(&format!("prokaza {who:?}: {e}")),
            }
        }
        true
    }

    /// Предмет, который тянут пальцем, и место пальца.
    fn drag(&self) -> Option<(TargetId, (f32, f32))> {
        /// С такого сдвига палец уже тянет, а не нажимает.
        const PULLED: f32 = 18.0;
        self.game.task()?;
        let (id, at) = (self.pressed?, self.finger?);
        let far = (at.0 - self.pressed_at.0).hypot(at.1 - self.pressed_at.1);
        // Гость, куст или кнопка за пальцем не идут.
        (far > PULLED && tasks::is_item(id)).then_some((id, at))
    }

    /// Говорит ядру дату, если она сменилась.
    fn tell_date(&mut self) {
        let today = dates::today();
        if self.date != Some(today) {
            self.date = Some(today);
            self.journal.line(&format!("data {today}"));
            self.tell(Input::Today(today));
        }
    }

    /// Говорит ядру, что новую сцену уже видно: занавес открыт, на заставке выросла кнопка.
    fn tell_shown(&mut self) {
        let button = self.title.as_ref().is_none_or(Title::button_shown);
        if !self.told_shown && matches!(self.curtain, Curtain::Open) && button {
            self.told_shown = true;
            self.tell(Input::Shown);
        }
    }

    /// Ход речи. Время настоящее: запись голоса играет не шагами игры.
    fn voice_tick(&mut self, seconds: f32) {
        if let Some((op, result)) = self.voice.tick(seconds) {
            self.sounds.stop_voice();
            self.tell(Input::Finished(op, result));
        }
    }

    /// Один шаг активного времени.
    fn step(&mut self) {
        self.now += 1.0 / contract::STEPS_PER_SECOND as f32;
        if self.game.arcade().is_some() {
            let whole = |(x, y): (f32, f32)| (x.round() as i32, y.round() as i32);
            self.tell(Input::Finger(self.finger.map(whole)));
        }
        self.tell(Input::Step);
        let arrived = self.ride.as_mut().and_then(|r| r.step().then_some(r.op));
        if let Some(op) = arrived {
            self.tell(Input::Finished(op, OpResult::Done));
            self.ride.take_if(|r| r.op == op);
        }
        if let Some(a) = self.game.arcade() {
            self.stage
                .update(a, 1.0 / contract::STEPS_PER_SECOND as f32);
        }
        if let Some(task) = self.game.task() {
            let deal = self.rooms_opened * 256 + task.round() as u32;
            self.slides.step(deal, &view::rests(task), self.drag());
        }
    }

    /// Сцену видно целиком: заставка доиграла, занавес открыт. Только тогда взрослый может
    /// остановить игру.
    fn calm(&self) -> bool {
        let title = self.title.as_ref().is_none_or(Title::button_shown);
        title && matches!(self.curtain, Curtain::Open)
    }

    /// Выполняет то, что решил взрослый.
    fn decide(&mut self, d: Decision) {
        self.journal.line(&format!("vzroslyy {d:?}"));
        match d {
            Decision::Pause => self.tell(Input::Pause),
            Decision::Set(act) => {
                self.tell(Input::Parent(act));
                self.tune();
                self.sample(act);
            }
            Decision::Resume(act) => {
                self.sounds.stop_voice();
                self.sample_left = 0.0;
                self.tell_date();
                self.tell(Input::Resume);
                if let Some(act) = act {
                    self.tell(Input::Parent(act));
                    // «Стереть всю игру» возвращает и обычную громкость.
                    self.tune();
                }
            }
            Decision::Auto => {
                if let Some(u) = &mut self.updates {
                    u.set_auto(!u.auto());
                }
            }
            Decision::Renew => {
                if let Some(u) = &mut self.updates {
                    u.press();
                }
            }
            Decision::Quit => self.quit = true,
        }
    }

    /// Ход обновлений. Идёт и под открытыми настройками.
    fn update_tick(&mut self, seconds: f32) {
        let today = self.date.unwrap_or_else(dates::today);
        if let Some(u) = &mut self.updates {
            for line in u.tick(seconds, today) {
                self.journal.line(&format!("obnovlenie: {line}"));
            }
        }
    }

    /// Даёт услышать новую громкость. Музыка и так играет.
    fn sample(&mut self, act: Parent) {
        match act {
            Parent::Volume(Channel::Effects, _) => self.sounds.play(content::BELL[0], 0.9),
            Parent::Volume(Channel::Voice, _) => {
                // Любая фраза голубя, которая уже в памяти.
                let code = lines::all()
                    .iter()
                    .filter(|l| l.who == Speaker::Pigeon)
                    .map(|l| l.code.as_str())
                    .find(|c| self.sounds.has(c));
                let seconds = code.and_then(|c| self.sounds.play_voice(c));
                self.sample_left = seconds.unwrap_or(0.0);
            }
            _ => {}
        }
    }

    fn tune(&mut self) {
        self.sounds.set_volumes(volumes(&self.game.life().settings));
    }

    /// Строка внизу настроек.
    fn about(&self) -> String {
        let trouble = match () {
            _ if self.save_failed => " Последнее сохранение не записалось.",
            _ => match self.loaded {
                LoadStatus::NoFile | LoadStatus::Newest => "",
                LoadStatus::Spare => " Сохранение взято из запасного файла.",
                LoadStatus::Damaged => " Прежнее сохранение испорчено, игра началась заново.",
                LoadStatus::NewerVersion | LoadStatus::ReadError => {
                    " Один из файлов сохранения не прочитан."
                }
            },
        };
        format!(
            "Городок с почтой, версия {}. Голоса синтезированы.{trouble}",
            update::Version::own()
        )
    }

    /// Ход заставки. Время настоящее, не обрезанное: иначе движения отстанут от музыки.
    fn title_tick(&mut self, seconds: f64) {
        if let Some(t) = &mut self.title {
            // Кнопкой ночь кончилась, но пока занавес закрывается, на экране ещё ночь.
            let asleep = self.game.asleep();
            if asleep || matches!(self.curtain, Curtain::Open) {
                t.set_night(asleep);
            }
            let ready = title::cast(&self.town).ready();
            if let Some(at) = t.tick(seconds, ready, true, &mut self.sounds) {
                self.journal.line(&song_line(at));
            }
        }
    }

    fn draw(&self, painter: &mut Painter, alpha: f32) {
        clear_background(BACKDROP);
        let moment = view::Moment {
            game: &self.game,
            stage: &self.stage,
            // Утро могло наступить прямо на площади: картинки прежнего жителя чужому не годятся.
            prank: self
                .prank
                .as_ref()
                .filter(|p| Some(p.who) == self.game.life().day.prank),
            slides: &self.slides,
            reactions: &self.reactions,
            now: self.now,
            cart: self
                .ride
                .as_ref()
                .map_or(self.game.cart(), |r| r.shown(alpha)),
            riding: self.ride.is_some(),
            pressed: self.pressed,
            speaking: self.voice.speaking(),
        };
        match (self.shown, &self.room) {
            (Scene::House(r), Some(back)) => view::room(painter, &self.town, back, r, &moment),
            (Scene::Arcade(_), _) => {
                if let Some(a) = self.game.arcade() {
                    self.stage.draw(painter, &self.town, a);
                }
            }
            (Scene::Title, _) => {
                if let Some(t) = &self.title {
                    let pressed = self.pressed == Some(town::PLAY);
                    let moon = Some(&self.town.moon);
                    t.draw(painter, &title::cast(&self.town), moon, pressed);
                }
            }
            (Scene::Album, _) => view::album(painter, &self.town, &moment),
            _ => {
                view::square(painter, &self.town, &moment);
                if let Some(r) = &self.ripple {
                    let part = (self.now - r.started) / 0.5;
                    if part < 1.0 {
                        let color = Color::new(1.0, 1.0, 0.9, 0.8 * (1.0 - part));
                        painter.ring(r.at.x, r.at.y, 20.0 + 45.0 * part, 7.0, color);
                    }
                }
            }
        }
        if self.parent.is_open() {
            let now = &self.game.life().settings;
            let news = self.updates.as_ref().map(|u| view::News {
                status: u.status(),
                auto: u.auto(),
                offered: u.offered(),
            });
            view::parent(painter, &self.town, &self.parent, now, news, &self.about());
        } else if self.calm() {
            let fresh = self.updates.as_ref().is_some_and(Updates::fresh);
            view::gear(painter, &self.town, &self.parent, fresh);
        }
        let alpha = self.curtain.alpha();
        if alpha > 0.0 {
            painter.cover(Color {
                a: alpha,
                ..CURTAIN
            });
        }
        painter.bars();
    }

    fn status(&self, painter: &Painter, step: u64) -> String {
        let v = painter.view();
        let cart = self.game.cart();
        format!(
            "FPS {} scena {:?} ekran {:.0}x{:.0} shag {step} kasaniy {} domov {} telezhka {:.0},{:.0}{}{}",
            macroquad::time::get_fps(),
            self.game.scene(),
            v.screen_w,
            v.screen_h,
            self.taps,
            self.rooms_opened,
            cart.at.x,
            cart.at.y,
            if self.save_failed { " ZAPIS NE UDALAS" } else { "" },
            match self.game.failed_scene() {
                Some(s) => format!(" ne otkrylas {s:?}"),
                None => String::new(),
            },
        )
    }
}

/// Громкость, которую выбрал взрослый. На слух ступени должны быть ровными, поэтому тихие
/// растут медленнее.
fn volumes(s: &Settings) -> Volumes {
    let part = |c| (s.volume(c).min(LOUDEST) as f32 / LOUDEST as f32).powf(1.6);
    Volumes {
        voice: part(Channel::Voice),
        music: part(Channel::Music),
        effects: part(Channel::Effects),
    }
}

fn all_music() -> Vec<String> {
    let mut all = vec![
        content::MUSIC_TITLE,
        content::MUSIC_SQUARE,
        content::MUSIC_CORNER,
        content::MUSIC_EVENING,
        content::MUSIC_ALBUM,
        content::MUSIC_LULLABY,
        content::MUSIC_REWARD,
    ];
    all.extend(content::Resident::ALL.map(content::Resident::music));
    all.extend(content::AIRS);
    let mut all: Vec<String> = all.into_iter().map(str::to_string).collect();
    all.extend(Play::all().flat_map(band::codes));
    all
}

/// Строка журнала для события ввода.
fn describe(raw: &RawInput, at: Option<(f32, f32)>, outcome: Outcome, step: u64) -> String {
    let what = match raw {
        RawInput::Down { .. } => "vniz",
        RawInput::Up { .. } => "vverh",
        RawInput::Cancel { .. } => "otmena",
        RawInput::Paused => "pauza",
        RawInput::Resumed => "vozvrat",
    };
    let place = match (raw, at) {
        (RawInput::Down { pointer, .. } | RawInput::Up { pointer, .. }, Some((x, y))) => {
            let who = match u64::MAX - pointer {
                n @ 0..=3 => format!("mysh-{n}"),
                _ => format!("palec-{pointer}"),
            };
            format!(" {who} {x:.0},{y:.0}")
        }
        _ => String::new(),
    };
    format!("kasanie shag {step} {what}{place} {outcome:?}")
}

fn song_line(at: f64) -> String {
    format!("pesnya cherez {at:.3} s posle nachala")
}

/// Начало заставки. Она идёт, а площадь тем временем загружается по одной картинке.
/// Нажимать ещё нечего. Возвращает площадь и время последнего кадра: заставка
/// продолжается с него без скачка.
async fn opening(
    title: &mut Title,
    mut loading: Loading,
    manifest: &Manifest,
    painter: &mut Painter,
    input: &mut kit::input::Input,
    sounds: &mut Sounds,
    journal: &mut Journal,
) -> Result<(Town, Instant), String> {
    let begin = Instant::now();
    let mut effects = content::effects().into_iter();
    let mut failed = false;
    let mut paused = false;
    let mut longest = 0.0f64;
    let mut last_frame = Instant::now();
    loop {
        let now = Instant::now();
        let seconds = now.duration_since(last_frame).as_secs_f64();
        last_frame = now;
        // Время паузы в заставку не идёт. Пауза и возврат могут прийти и за один опрос.
        let mut active = !paused;
        for raw in input.poll() {
            match raw {
                RawInput::Paused if !paused => {
                    paused = true;
                    active = false;
                    sounds.pause();
                    journal.line("pauza vo vremya zagruzki");
                    // Свёрнутую игру система может закрыть без предупреждения.
                    journal.flush();
                }
                RawInput::Resumed if paused => {
                    paused = false;
                    sounds.resume();
                    title.resumed();
                    journal.line("vozvrat");
                }
                _ => {}
            }
        }
        if active {
            longest = longest.max(seconds);
            let ready = title::partial_cast(&loading).ready();
            if let Some(at) = title.tick(seconds, ready, false, sounds) {
                journal.line(&song_line(at));
            }
            sounds.tick(seconds.min(0.05) as f32);
        }
        painter.begin();
        clear_background(BACKDROP);
        title.draw(painter, &title::partial_cast(&loading), None, false);
        painter.bars();
        frame(paused).await;
        if paused {
            continue;
        }
        let work = Instant::now();
        while work.elapsed() < LOAD_BUDGET {
            match loading.step(manifest).await {
                Ok(true) => failed = false,
                Ok(false) => match effects.next() {
                    Some(code) => add_sound(sounds, manifest, code, journal).await,
                    None => {
                        journal.line(&format!(
                            "zagruzka {} ms, samyy dolgiy kadr {:.0} ms",
                            begin.elapsed().as_millis(),
                            longest * 1000.0
                        ));
                        return loading.finish(manifest).map(|t| (t, last_frame));
                    }
                },
                // Каждая картинка пробуется два раза.
                Err(e) if failed => return Err(e),
                Err(e) => {
                    failed = true;
                    journal.line(&format!("zagruzka: {e}"));
                }
            }
        }
    }
}

#[macroquad::main(conf)]
async fn main() {
    // Первый кадр до загрузки, чтобы окно не стояло белым.
    clear_background(BACKDROP);
    frame(false).await;
    // Ввод слушаем уже во время загрузки: в другое окно могли уйти сразу после запуска.
    let mut input = kit::input::Input::new();

    let dir = files::save_dir();
    let (store, snapshot, loaded) = match Store::open(dir.clone(), RealDisk) {
        Ok(s) => s,
        Err(OpenError::Busy) => {
            show_failure("Igra uzhe otkryta", "Zakroyte vtoroe okno.", Some(4.0)).await;
            return;
        }
    };
    let mut journal = Journal::new(&dir);
    journal.write_on_panic();
    journal.line(&format!(
        "zapusk, versiya {}, sohranenie {loaded:?}: {snapshot:?}",
        env!("CARGO_PKG_VERSION")
    ));
    journal.flush();

    let begin = Instant::now();
    let mut painter = Painter::new();
    let manifest = match assets::load_manifest().await {
        Ok(m) => m,
        Err(e) => return loading_failed(&mut journal, &e).await,
    };
    let mut sounds = Sounds::new();
    if let Some(s) = &snapshot {
        // Заставка поёт раньше, чем готова игра.
        sounds.set_volumes(volumes(&s.life.settings));
    }
    sounds.add_generated(TAP, &wav::tap()).await;
    // Городок уже спит: вместо весёлого начала сразу ночная заставка с колыбельной.
    let today = Some(dates::today());
    let night = snapshot.as_ref().is_some_and(|s| s.life.asleep(today));
    let mut tunes = vec![content::MUSIC_TITLE];
    match night {
        true => tunes.extend([content::MUSIC_LULLABY, content::AIR_EVENING]),
        false => tunes.push(content::MUSIC_INTRO),
    }
    for code in tunes {
        add_sound(&mut sounds, &manifest, code, &mut journal).await;
    }
    let ready = twice(async || {
        let pigeon = art::load_pigeon(&manifest).await?;
        Ok((Title::load(&manifest).await?, pigeon))
    });
    let (mut title, pigeon) = match ready.await {
        Ok(r) => r,
        Err(e) => return loading_failed(&mut journal, &e).await,
    };
    journal.line(&format!(
        "zastavka gotova cherez {} ms",
        begin.elapsed().as_millis()
    ));
    if night {
        title.set_night(true);
    } else {
        title.start(&mut sounds);
    }
    let opened = opening(
        &mut title,
        Loading::new(pigeon),
        &manifest,
        &mut painter,
        &mut input,
        &mut sounds,
        &mut journal,
    );
    let (town, mut last_frame) = match opened.await {
        Ok(t) => t,
        Err(e) => {
            // Под экраном с ошибкой музыке играть незачем.
            sounds.pause();
            return loading_failed(&mut journal, &e).await;
        }
    };

    let mut shell = Shell {
        game: Game::new(snapshot, dates::seed()),
        manifest,
        town,
        title: Some(title),
        room: None,
        stage: Stage::default(),
        prank: None,
        shown: Scene::Title,
        curtain: Curtain::Open,
        ride: None,
        reactions: Reactions::default(),
        slides: Slides::default(),
        ripple: None,
        pressed: None,
        pressed_at: (0.0, 0.0),
        finger: None,
        date: None,
        sounds,
        band: None,
        voice: Voice::default(),
        told_shown: false,
        store,
        save_failed: false,
        loaded,
        parent: parent::Parent::new(dates::seed()),
        updates: update::on_this_device(&dir),
        sample_left: 0.0,
        quit: false,
        journal,
        now: 0.0,
        taps: 0,
        rooms_opened: 0,
    };
    shell.parent.updates = shell.updates.is_some();
    shell.tune();
    shell.tell_date();
    shell.begin();

    let mut gestures = Gestures::new();
    gestures.set_point_target(Some(town::GROUND));
    let mut clock = StepClock::new();
    let mut paused = false;
    let mut show_status = false;
    let mut last_status = 0u64;
    // Закрытие окна сначала сохраняет игру.
    macroquad::input::prevent_quit();

    loop {
        // Свои монотонные часы: системные могут быть переведены.
        let now = Instant::now();
        let frame_seconds = now.duration_since(last_frame).as_secs_f64();
        last_frame = now;

        // Смена размера экрана отменяет жест: цель могла уехать из-под пальца.
        if painter.begin() {
            let o = gestures.cancel();
            shell.gesture(o, (0.0, 0.0));
        }
        let view = *painter.view();
        let mut resumed = false;

        for raw in input.poll() {
            // Пауза: приложение свернули или окно потеряло фокус. Событие может прийти
            // дважды, поэтому обработка безопасна при повторе.
            match raw {
                RawInput::Resumed => {
                    if paused {
                        paused = false;
                        resumed = true;
                        shell.sounds.resume();
                        if let Some(t) = &mut shell.title {
                            t.resumed();
                        }
                        shell.journal.line("vozvrat");
                        if let Some(u) = &mut shell.updates {
                            u.resumed();
                        }
                        // Пока игра спала, мог наступить другой день.
                        shell.tell_date();
                        shell.tell(Input::Resume);
                    }
                    continue;
                }
                _ if paused => continue,
                _ => {}
            }
            if let (RawInput::Down { .. }, Some(t)) = (&raw, &mut shell.title) {
                t.touched();
            }
            // Значок шестерёнки и открытый замок забирают касание себе.
            if shell.adult_takes(&raw, &view) {
                continue;
            }
            let step = clock.next_step();
            let at = match raw {
                RawInput::Down { x, y, .. } | RawInput::Up { x, y, .. } => {
                    Some(view.to_canvas(x, y))
                }
                _ => None,
            };
            // Цели берутся заново для каждого события: прошлое могло их изменить.
            let outcome = gestures.feed(raw, &view, &shell.targets(), step);
            shell.journal.line(&describe(&raw, at, outcome, step));
            shell.gesture(outcome, at.unwrap_or_default());
            if raw == RawInput::Paused {
                paused = true;
                shell.tell(Input::Pause);
                shell.sounds.pause();
                if let Some(b) = &mut shell.band {
                    b.paused();
                }
                shell.journal.flush();
            }
        }

        // Мини-игра подхватывает палец, который лёг, пока открывался занавес.
        if shell.game.arcade().is_some() && !shell.parent.is_open() {
            gestures.adopt(&input.held(), &view, &shell.targets());
        }
        shell.finger = gestures
            .holder()
            .and_then(|p| input.position(p))
            .map(|(x, y)| view.to_canvas(x, y));

        let quitting = macroquad::input::is_quit_requested();
        if quitting || shell.quit {
            // Как пауза: идущее движение считается законченным, состояние пишется.
            shell.tell(Input::Pause);
            shell.journal.line("vyhod");
            shell.journal.flush();
            #[cfg(target_os = "android")]
            kit::android::finish();
            #[cfg(not(target_os = "android"))]
            break;
        }

        if resumed {
            // Время паузы в игру не идёт: отсчёт начинается заново.
            clock.resume();
        } else if !paused {
            // Длинный кадр загрузки не должен проглотить занавес целиком.
            let seconds = frame_seconds.min(0.05) as f32;
            shell.title_tick(frame_seconds);
            let calm = shell.calm();
            let life = shell.game.life();
            let circles = &life.keep.circles;
            shell.parent.asleep = life.day.phase == Phase::Night;
            shell.parent.next_circle = circles.next_to_open();
            shell.parent.all_games = circles.open_all;
            if let Some(d) = shell.parent.tick(seconds, calm) {
                if d == Decision::Pause {
                    let o = gestures.cancel();
                    shell.gesture(o, (0.0, 0.0));
                }
                shell.decide(d);
            }
            shell.update_tick(seconds);
            // Под настройками игра стоит, только музыка играет дальше.
            if shell.parent.is_open() {
                shell.sample_tick(seconds);
            } else {
                for _ in 0..clock.advance(frame_seconds) {
                    shell.step();
                }
                shell.tell_shown();
                shell.voice_tick(frame_seconds as f32);
                shell.curtain.tick(seconds);
            }
            shell.sounds.keep_loops(&shell.game.loops(), 0.9);
            shell.sounds.set_air(shell.game.air());
            shell.sounds.tick(seconds);
            shell.band.take_if(|b| !b.tick(seconds, &shell.sounds));
        }

        if !paused && !shell.parent.is_open() {
            begin_line(&mut shell).await;
        }

        let step = clock.next_step();
        if step >= last_status + STATUS_EVERY_STEPS {
            last_status = step;
            shell.tell_date();
            let line = shell.status(&painter, step);
            shell.journal.line(&line);
            shell.journal.flush();
        }
        if macroquad::input::is_key_pressed(macroquad::input::KeyCode::F3) {
            show_status = !show_status;
        }

        shell.draw(&mut painter, clock.alpha());
        if show_status {
            painter.rect(250.0, 10.0, 1420.0, 44.0, Color::new(0.0, 0.0, 0.0, 0.5));
            painter.debug_text(
                &shell.status(&painter, step),
                262.0,
                40.0,
                26.0,
                colors::WHITE,
            );
        }
        frame(paused).await;

        if let Curtain::Closed { op, scene } = shell.curtain {
            shell.load(op, scene).await;
            // Время загрузки в игру не идёт.
            last_frame = Instant::now();
        }
    }
}

#[cfg(test)]
mod asset_tests {
    //! Проверка, что файлы игры в репозитории целы и согласованы с кодом.
    use crate::art;
    use gorodok_core::content::{self, Resident};
    use kit::assets::Manifest;
    use kit::puppet::{Puppet, PuppetData};
    use std::path::{Path, PathBuf};

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn manifest() -> Manifest {
        serde_json::from_slice(&std::fs::read(root().join("assets/manifest.json")).unwrap())
            .unwrap()
    }

    #[test]
    fn every_picture_the_game_asks_for_is_there() {
        let m = manifest();
        let rooms = Resident::ALL
            .into_iter()
            .filter(|r| r.at_home_by_day())
            .map(art::room_code);
        for code in art::town_codes().into_iter().chain(rooms) {
            let file = m
                .images
                .get(&code)
                .unwrap_or_else(|| panic!("нет картинки {code}"));
            assert!(root().join("assets").join(file).is_file(), "нет {file}");
        }
        for point in ["derevo/ptichka", "kolokol/os", "dom-kot/dym"] {
            assert!(m.points.contains_key(point), "нет точки {point}");
        }
    }

    #[test]
    fn every_hero_is_whole_and_knows_its_movements() {
        let m = manifest();
        let who = Resident::ALL.map(|r| (r.code(), art::needed_animations(Some(r))));
        for (code, need) in who
            .into_iter()
            .chain([("golub", art::needed_animations(None))])
        {
            let rel = &m.puppets[code];
            let data: PuppetData =
                serde_json::from_slice(&std::fs::read(root().join("assets").join(rel)).unwrap())
                    .unwrap();
            let dir = root().join("assets").join(kit::assets::parent_dir(rel));
            for part in &data.parts {
                assert!(dir.join(&part.file).is_file(), "{code}: {}", part.file);
            }
            let puppet = Puppet::new(data).unwrap_or_else(|e| panic!("{code}: {e}"));
            for a in need {
                assert!(puppet.has_animation(a), "{code}: нет движения {a}");
            }
            // Заставка поворачивает руку и голову сама; без гнезда кукла молча не двинется.
            let mut pose = puppet.pose(art::anim::IDLE, 0.0).unwrap();
            for slot in ["arm_l", "head"] {
                let found = puppet.slot_mut(&mut pose, slot).is_some();
                assert!(found, "{code}: нет гнезда {slot}");
            }
        }
    }

    #[test]
    fn every_sound_the_game_asks_for_is_a_whole_file() {
        let m = manifest();
        // У дома ленивца днём музыки нет: дом закрыт.
        let music = super::all_music()
            .into_iter()
            .filter(|c| c != Resident::Lenivets.music());
        let all = content::effects().into_iter().map(str::to_string);
        for code in all.chain(music).chain([content::MUSIC_INTRO.to_string()]) {
            check_sound(&m, &code);
        }
    }

    /// Каждая реплика записана, и лишних записей нет: одну букву в имени файла на слух
    /// не заметить, игра просто промолчит.
    #[test]
    fn every_line_has_a_whole_recording() {
        let m = manifest();
        let lines = gorodok_core::lines::all();
        for l in lines {
            check_sound(&m, &l.code);
        }
        let recorded = m.sounds.values().filter(|f| f.starts_with("rech/")).count();
        assert_eq!(recorded, lines.len());
    }

    fn check_sound(m: &Manifest, code: &str) {
        let file = m
            .sounds
            .get(code)
            .unwrap_or_else(|| panic!("нет звука {code}"));
        let bytes = std::fs::read(root().join("assets").join(file)).unwrap();
        let info = kit::ogg::check(&bytes).unwrap_or_else(|e| panic!("{file}: {e}"));
        // Раскодируем до конца тем же разборщиком, что у движка.
        let samples = decoded_samples(&bytes).unwrap_or_else(|e| panic!("{file}: {e}"));
        let seconds = samples as f32 / info.channels as f32 / info.rate as f32;
        assert!((seconds - info.seconds).abs() < 0.05, "{file}: {seconds}");
    }

    fn decoded_samples(bytes: &[u8]) -> Result<usize, String> {
        let mut reader =
            audrey::Reader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let mut n = 0;
        for sample in reader.samples::<f32>() {
            sample.map_err(|e| e.to_string())?;
            n += 1;
        }
        Ok(n)
    }

    /// Настоящий файл без любой одной страницы и файл, склеенный из двух: движок на
    /// таких падает, поэтому проверка обязана их не пропустить.
    #[test]
    fn real_sound_with_a_lost_page_is_refused() {
        let file = &manifest().sounds[content::HINT[0]];
        let bytes = std::fs::read(root().join("assets").join(file)).unwrap();
        let starts: Vec<usize> = bytes
            .windows(4)
            .enumerate()
            .filter_map(|(i, w)| (w == b"OggS").then_some(i))
            .chain([bytes.len()])
            .collect();
        assert!(starts.len() > 3);
        for w in starts.windows(2) {
            let without = [&bytes[..w[0]], &bytes[w[1]..]].concat();
            assert!(kit::ogg::check(&without).is_err(), "страница с {}", w[0]);
        }
        assert!(kit::ogg::check(&[&bytes[..], &bytes[..]].concat()).is_err());
    }

    fn files(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                files(&p, base, out);
            } else {
                let rel = p.strip_prefix(base).unwrap().to_string_lossy();
                out.push(rel.replace('\\', "/"));
            }
        }
    }

    #[test]
    fn every_file_in_assets_has_a_licence_record() {
        let mut records = String::new();
        for e in std::fs::read_dir(root().join("licenses")).unwrap() {
            records += &std::fs::read_to_string(e.unwrap().path()).unwrap();
        }
        // Запись это путь в обратных кавычках; `*` в конце значит «всё внутри».
        let records: Vec<&str> = records.split('`').skip(1).step_by(2).collect();
        let mut all = Vec::new();
        files(&root().join("assets"), &root(), &mut all);
        assert!(all.len() > 100);
        for f in all {
            assert!(
                records.iter().any(|r| match r.strip_suffix('*') {
                    Some(start) => f.starts_with(start),
                    None => *r == f,
                }),
                "нет записи о лицензии: {f}"
            );
        }
    }

    #[test]
    fn android_package_name_matches_save_folder_and_program_name() {
        let manifest = std::fs::read_to_string(root().join("crates/app/Cargo.toml")).unwrap();
        let line = format!("package_name = \"{}\"", crate::files::ANDROID_PACKAGE);
        assert!(
            manifest.contains(&line),
            "имя пакета в Cargo.toml и в files.rs разное"
        );
        // Упаковщик грузит библиотеку по последней части имени пакета.
        assert_eq!(
            crate::files::ANDROID_PACKAGE.rsplit('.').next(),
            Some(env!("CARGO_PKG_NAME"))
        );
    }

    /// Компилятор Java в образе сборки читает файл как ASCII: русская буква даже в
    /// пояснении останавливает сборку APK.
    #[test]
    fn java_files_have_only_ascii() {
        let folder = std::fs::read_dir(root().join("crates/kit/java")).unwrap();
        let files: Vec<_> = folder.map(|e| e.unwrap().path()).collect();
        assert_eq!(files.len(), 3);
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.is_ascii(), "{file:?}");
        }
    }

    #[test]
    fn icon_is_whole() {
        super::icon();
    }

    /// Android ставит новую версию поверх прежней, только если её номер больше.
    #[test]
    fn version_is_the_same_everywhere() {
        let own = crate::update::Version::own();
        assert_eq!(env!("CARGO_PKG_VERSION"), format!("{own}.0"));
        let manifest = include_str!("../Cargo.toml");
        for line in [
            format!("version_name = \"{own}\"\n"),
            format!("version_code = {}\n", own.code()),
        ] {
            assert!(manifest.contains(&line), "в Cargo.toml нет строки {line}");
        }
    }
}

#[cfg(test)]
mod curtain_tests {
    use super::*;
    use kit::canvas::Viewport;

    /// Проводит занавес до конца, как это делает игра: шаг за шагом.
    fn settle(curtain: &mut Curtain) {
        for _ in 0..200 {
            curtain.tick(1.0 / 60.0);
        }
    }

    fn open_scene(game: &mut Game, commands: Vec<Command>) {
        let mut queue = std::collections::VecDeque::from(commands);
        while let Some(c) = queue.pop_front() {
            if let Command::OpenScene { op, .. }
            | Command::Save { op, .. }
            | Command::Say { op, .. }
            | Command::Move { op, .. } = c
            {
                queue.extend(game.handle(Input::Finished(op, OpResult::Done)));
                queue.extend(game.handle(Input::Shown));
            }
        }
    }

    #[test]
    fn touches_gathered_while_a_room_loads_do_not_press_its_door() {
        let mut game = Game::new(None, 1);
        let first = game.begin();
        open_scene(&mut game, first);
        let play = game.handle(Input::Action(Action::Target(town::PLAY)));
        open_scene(&mut game, play);
        let kot = town::house_target(content::Resident::Kot);
        let ride = game.handle(Input::Action(Action::Target(kot)));
        open_scene(&mut game, ride);
        assert_eq!(game.scene(), Scene::House(content::Resident::Kot));

        // Точка и на доме Кота, и на двери комнаты.
        let (x, y) = (400.0, 900.0);
        let covers = |ts: &[Target], id| {
            ts.iter()
                .any(|t: &Target| t.id == id && t.shape.contains(x, y, 0.0))
        };
        assert!(
            covers(&town::square_targets(Phase::Free, &[]), kot)
                && covers(&game.targets(), town::DOOR)
        );

        let view = Viewport::fit(1920.0, 1080.0);
        let mut gestures = Gestures::new();
        let mut tap = |curtain: &Curtain, step: u64| {
            let targets = live_targets(curtain, &game);
            let down = RawInput::Down { pointer: 1, x, y };
            let up = RawInput::Up { pointer: 1, x, y };
            gestures.feed(down, &view, &targets, step);
            gestures.feed(up, &view, &targets, step + 1)
        };
        let mut curtain = Curtain::Opening { part: 0.0 };
        assert_eq!(tap(&curtain, 0), Outcome::None);
        curtain.tick(0.1);
        assert_eq!(tap(&curtain, 10), Outcome::None);
        settle(&mut curtain);
        assert_eq!(tap(&curtain, 60), Outcome::Fired(town::DOOR));
    }
}
