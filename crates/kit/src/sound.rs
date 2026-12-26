//! Звук по кодам. Сцена называет код, а не файл.
//!
//! Движок просто складывает всё, что играет, и не сообщает, когда звук кончился.
//! Поэтому счёт ведётся здесь (раздел 15 архитектуры): коротких эффектов не больше
//! четырёх, и одно место из четырёх всегда оставлено звуку нажатия; музыка одна и
//! меняется плавно. Неизвестный код и сбой загрузки не роняют игру: звук просто не
//! играет, а в журнал идёт строка.

use crate::ogg;
use crate::wav::wav_bytes;
use macroquad::audio::{self, PlaySoundParams, Sound};
use std::collections::HashMap;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::task::Poll;

/// Сколько коротких эффектов играет сразу, не считая звука нажатия.
const EFFECTS: usize = 3;
/// Громкость музыки: тише эффектов.
const MUSIC_VOLUME: f32 = 0.7;
/// Громкость фона. Файлы и сами тихие.
const AIR_VOLUME: f32 = 0.8;
/// За сколько секунд музыка приходит.
const FADE_IN: f32 = 0.6;
/// За сколько секунд музыка уходит. Меньше, чем закрывается занавес между сценами
/// (0,3 с): за ним музыку убирают из памяти, и она не должна обрываться.
pub const FADE_OUT: f32 = 0.25;
/// Доля громкости музыки, пока кто-то говорит, и за сколько секунд она стихает.
const DUCK: f32 = 0.35;
const DUCK_SECONDS: f32 = 0.2;
/// Громкость голоса: он громче всего остального.
const VOICE_VOLUME: f32 = 1.0;

struct Loaded {
    sound: Sound,
    seconds: f32,
}

/// Набор звуков, загруженных по кодам.
#[derive(Default)]
pub struct Sounds {
    map: HashMap<String, Loaded>,
    looping: Vec<String>,
    effects: Slots,
    music: Fader,
    /// Тихий фон места.
    air: Fader,
    intro: Option<Intro>,
    /// Чья запись голоса звучит. Голос всегда один.
    voice: Option<String>,
    duck: Duck,
    volumes: Volumes,
    /// Громкость сменили: её надо сказать музыке и фону, которые уже играют.
    retune: bool,
    /// Секунды активного времени.
    now: f64,
    silent: bool,
}

/// Громкость, которую выбрал взрослый: доли от обычной, от 0 до 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub voice: f32,
    pub music: f32,
    pub effects: f32,
}

impl Default for Volumes {
    fn default() -> Volumes {
        Volumes {
            voice: 1.0,
            music: 1.0,
            effects: 1.0,
        }
    }
}

/// Насколько музыка стихла под речь: 1 это полная громкость.
struct Duck(f32);

impl Default for Duck {
    fn default() -> Duck {
        Duck(1.0)
    }
}

impl Duck {
    /// Двигает громкость к нужной. `true`, если она изменилась.
    fn tick(&mut self, speaking: bool, seconds: f32) -> bool {
        let goal = if speaking { DUCK } else { 1.0 };
        let step = seconds / DUCK_SECONDS * (1.0 - DUCK);
        let before = self.0;
        self.0 = if before > goal {
            (before - step).max(goal)
        } else {
            (before + step).min(goal)
        };
        self.0 != before
    }
}

/// Вступление, которое звучит один раз.
struct Intro {
    code: String,
    /// Доля громкости.
    level: f32,
    leaving: bool,
}

impl Intro {
    /// Новая доля громкости, если она изменилась. Ноль значит, что вступление ушло.
    fn tick(&mut self, fall: f32) -> Option<f32> {
        self.leaving.then(|| {
            self.level = (self.level - fall).max(0.0);
            self.level
        })
    }
}

fn params(looped: bool, volume: f32) -> PlaySoundParams {
    PlaySoundParams { looped, volume }
}

impl Sounds {
    pub fn new() -> Sounds {
        Sounds::default()
    }

    /// Добавляет звук, посчитанный программой.
    pub async fn add_generated(&mut self, code: &str, samples: &[f32]) {
        let seconds = samples.len() as f32 / crate::wav::SAMPLE_RATE as f32;
        if let Err(e) = self.insert(code, &wav_bytes(samples), seconds).await {
            macroquad::logging::warn!("zvuk {}: {}", code, e);
        }
    }

    /// Добавляет звук из файла Ogg Vorbis. Испорченный файл не принимается: движок
    /// остановил бы на нём игру.
    pub async fn add_ogg(&mut self, code: &str, bytes: &[u8]) -> Result<(), String> {
        let info = ogg::check(bytes)?;
        self.insert(code, bytes, info.seconds).await
    }

    async fn insert(&mut self, code: &str, bytes: &[u8], seconds: f32) -> Result<(), String> {
        // Проверка файла уже была. Это запасная защита: движок не возвращает ошибку
        // разбора, а паникует.
        let mut loading = std::pin::pin!(audio::load_sound_from_bytes(bytes));
        let sound = std::future::poll_fn(|cx| {
            let poll = AssertUnwindSafe(|| loading.as_mut().poll(cx));
            match std::panic::catch_unwind(poll) {
                Ok(ready) => ready.map(|r| r.map_err(|e| format!("{e:?}"))),
                Err(_) => Poll::Ready(Err("движок не разобрал файл".to_string())),
            }
        })
        .await?;
        self.map.insert(code.to_string(), Loaded { sound, seconds });
        Ok(())
    }

    /// Убирает звук из памяти.
    pub fn remove(&mut self, code: &str) {
        if let Some(l) = self.map.remove(code) {
            audio::stop_sound(&l.sound);
        }
        self.looping.retain(|c| c != code);
        self.music.forget(code);
        self.air.forget(code);
        self.intro.take_if(|i| i.code == code);
        self.voice.take_if(|c| c == code);
    }

    /// Есть ли такой звук.
    pub fn has(&self, code: &str) -> bool {
        self.map.contains_key(code)
    }

    /// Проигрывает короткий эффект один раз. Тот же звук начинается заново, лишний
    /// четвёртый вытесняет самый старый.
    pub fn play(&mut self, code: &str, volume: f32) {
        if self.silent {
            return;
        }
        let Some(l) = self.map.get(code) else { return };
        if let Some(old) = self.effects.start(code, self.now, l.seconds) {
            if let Some(o) = self.map.get(&old) {
                audio::stop_sound(&o.sound);
            }
        }
        audio::stop_sound(&l.sound);
        audio::play_sound(&l.sound, params(false, volume * self.volumes.effects));
    }

    /// Звук нажатия: у него своё место, другие эффекты его не вытесняют.
    pub fn play_tap(&self, code: &str, volume: f32) {
        if let (false, Some(l)) = (self.silent, self.map.get(code)) {
            audio::stop_sound(&l.sound);
            audio::play_sound(&l.sound, params(false, volume * self.volumes.effects));
        }
    }

    /// Проигрывает запись голоса: прежняя смолкает, музыка становится тише. Возвращает
    /// длину записи в секундах; `None`, если записи нет.
    pub fn play_voice(&mut self, code: &str) -> Option<f32> {
        self.stop_voice();
        let l = self.map.get(code)?;
        if !self.silent {
            let volume = VOICE_VOLUME * self.volumes.voice;
            audio::play_sound(&l.sound, params(false, volume));
            self.voice = Some(code.to_string());
        }
        Some(l.seconds)
    }

    /// Голос смолкает: его оборвали или запись кончилась.
    pub fn stop_voice(&mut self) {
        if let Some(l) = self.voice.take().and_then(|c| self.map.get(&c)) {
            audio::stop_sound(&l.sound);
        }
    }

    /// Включает звук по кругу. Повторный вызов ничего не меняет.
    fn start_loop(&mut self, code: &str, volume: f32) {
        if self.silent || self.looping.iter().any(|c| c == code) {
            return;
        }
        if let Some(l) = self.map.get(code) {
            audio::play_sound(&l.sound, params(true, volume * self.volumes.effects));
            self.looping.push(code.to_string());
        }
    }

    /// По кругу идут только эти звуки: лишние смолкают, новые начинаются.
    pub fn keep_loops(&mut self, wanted: &[&str], volume: f32) {
        let (map, looping) = (&self.map, &mut self.looping);
        looping.retain(|code| {
            let keep = wanted.contains(&code.as_str());
            if let (false, Some(l)) = (keep, map.get(code)) {
                audio::stop_sound(&l.sound);
            }
            keep
        });
        for code in wanted {
            self.start_loop(code, volume);
        }
    }

    /// Плавно меняет тихий фон места. `None` убирает его.
    pub fn set_air(&mut self, code: Option<&str>) {
        self.air.wish(code);
    }

    /// Плавно меняет музыку: прежняя уходит, новая приходит. `None` убирает музыку.
    pub fn set_music(&mut self, code: Option<&str>) {
        self.music.wish(code);
    }

    /// Включает музыку сразу на полной громкости: она вступает точно в долю.
    pub fn start_music(&mut self, code: &str) {
        self.music.wish(Some(code));
        // На паузе только запоминаем: при возврате музыка начнётся сама.
        if self.silent || self.music() == Some(code) {
            return;
        }
        let before = self.music.at_once(code);
        if let Some(l) = before.and_then(|c| self.map.get(&c)) {
            audio::stop_sound(&l.sound);
        }
        if let Some(l) = self.map.get(code) {
            audio::play_sound(&l.sound, params(true, self.music_volume()));
        }
    }

    /// Проигрывает вступление один раз с громкостью музыки. Музыка может начаться поверх
    /// его последних нот.
    pub fn play_intro(&mut self, code: &str) {
        if let (false, Some(l)) = (self.silent, self.map.get(code)) {
            audio::play_sound(&l.sound, params(false, self.music_volume()));
            self.intro = Some(Intro {
                code: code.to_string(),
                level: 1.0,
                leaving: false,
            });
        }
    }

    /// Вступление плавно уходит.
    pub fn fade_intro(&mut self) {
        if let Some(i) = &mut self.intro {
            i.leaving = true;
        }
    }

    /// Громкость музыки сейчас: под речь она тише.
    pub fn music_volume(&self) -> f32 {
        MUSIC_VOLUME * self.duck.0 * self.volumes.music
    }

    /// Громкость, которую выбрал взрослый. Музыка меняется сразу, остальное со следующего
    /// звука.
    pub fn set_volumes(&mut self, volumes: Volumes) {
        self.retune |= volumes != self.volumes;
        self.volumes = volumes;
    }

    /// Включает часть мелодии, которую по слоям ведёт сама сцена. На паузе молчит.
    pub fn start_part(&self, code: &str, looped: bool, volume: f32) {
        if let (false, Some(l)) = (self.silent, self.map.get(code)) {
            audio::play_sound(&l.sound, params(looped, volume));
        }
    }

    pub fn part_volume(&self, code: &str, volume: f32) {
        if let Some(l) = self.map.get(code) {
            audio::set_sound_volume(&l.sound, volume);
        }
    }

    pub fn stop_part(&self, code: &str) {
        if let Some(l) = self.map.get(code) {
            audio::stop_sound(&l.sound);
        }
    }

    /// Какая музыка ещё слышна.
    pub fn music(&self) -> Option<&str> {
        self.music.playing.as_ref().map(|(c, _)| c.as_str())
    }

    /// Ход времени: плавная смена музыки. На паузе не вызывается.
    pub fn tick(&mut self, seconds: f32) {
        self.now += seconds as f64;
        let retuned = std::mem::take(&mut self.retune);
        let ducked = self.duck.tick(self.voice.is_some(), seconds) | retuned;
        let volume = self.music_volume();
        if let Some(i) = &mut self.intro {
            let level = i.tick(seconds / FADE_OUT).or(ducked.then_some(i.level));
            if let (Some(level), Some(l)) = (level, self.map.get(&i.code)) {
                audio::set_sound_volume(&l.sound, level * volume);
                if level == 0.0 {
                    audio::stop_sound(&l.sound);
                    self.intro = None;
                }
            }
        }
        let air = AIR_VOLUME * self.volumes.effects;
        let layers = [
            (&mut self.music, volume, ducked),
            (&mut self.air, air, retuned),
        ];
        for (fader, volume, changed) in layers {
            for change in fader.changes(seconds, changed) {
                let (Change::Start(code) | Change::Volume(code, _) | Change::Stop(code)) = &change;
                let Some(l) = self.map.get(code) else {
                    continue;
                };
                match change {
                    Change::Start(_) => audio::play_sound(&l.sound, params(true, 0.0)),
                    Change::Volume(_, v) => audio::set_sound_volume(&l.sound, v * volume),
                    Change::Stop(_) => audio::stop_sound(&l.sound),
                }
            }
        }
    }

    /// Пауза: всё смолкает.
    pub fn pause(&mut self) {
        self.silent = true;
        self.looping.clear();
        for l in self.map.values() {
            audio::stop_sound(&l.sound);
        }
        self.effects = Slots::default();
        self.intro = None;
        self.voice = None;
        self.duck = Duck::default();
        self.music.interrupted();
        self.air.interrupted();
    }

    /// Возврат: музыка начинается заново и плавно.
    pub fn resume(&mut self) {
        self.silent = false;
    }
}

/// Места коротких эффектов.
#[derive(Default)]
struct Slots {
    /// Код и время, когда звук кончится; самый старый первый.
    playing: Vec<(String, f64)>,
}

impl Slots {
    /// Занимает место. Возвращает звук, который пришлось вытеснить.
    fn start(&mut self, code: &str, now: f64, seconds: f32) -> Option<String> {
        self.playing.retain(|(c, end)| *end > now && c != code);
        let out = (self.playing.len() >= EFFECTS).then(|| self.playing.remove(0).0);
        self.playing.push((code.to_string(), now + seconds as f64));
        out
    }
}

/// Плавная смена музыки. Только расчёт, без движка.
#[derive(Default)]
struct Fader {
    /// Что звучит и на какой доле громкости.
    playing: Option<(String, f32)>,
    wanted: Option<String>,
}

#[derive(Debug, PartialEq)]
enum Change {
    Start(String),
    Volume(String, f32),
    Stop(String),
}

impl Fader {
    fn wish(&mut self, code: Option<&str>) {
        self.wanted = code.map(str::to_string);
    }

    /// Музыка включена сразу, без плавного прихода. Возвращает прежнюю.
    fn at_once(&mut self, code: &str) -> Option<String> {
        self.playing.replace((code.to_string(), 1.0)).map(|p| p.0)
    }

    fn forget(&mut self, code: &str) {
        self.playing.take_if(|(c, _)| c == code);
        self.wanted.take_if(|c| c == code);
    }

    /// Звук остановлен снаружи: при возврате нужная музыка начнётся с нуля.
    fn interrupted(&mut self) {
        self.playing = None;
    }

    /// Что сказать движку за эти секунды. `louder`: сменилась общая громкость.
    fn changes(&mut self, seconds: f32, louder: bool) -> Vec<Change> {
        let mut out = self.tick(seconds / FADE_IN, seconds / FADE_OUT);
        if let (true, true, Some((code, level))) = (louder, out.is_empty(), &self.playing) {
            out.push(Change::Volume(code.clone(), *level));
        }
        out
    }

    /// `rise` и `fall`: на какую долю громкости музыка приходит и уходит за это время.
    fn tick(&mut self, rise: f32, fall: f32) -> Vec<Change> {
        let mut out = Vec::new();
        match &mut self.playing {
            Some((code, level)) => {
                let up = self.wanted.as_ref() == Some(code);
                let next = if up {
                    (*level + rise).min(1.0)
                } else {
                    *level - fall
                };
                if next <= 0.0 {
                    out.push(Change::Stop(code.clone()));
                    self.playing = None;
                } else if next != *level {
                    *level = next;
                    out.push(Change::Volume(code.clone(), next));
                }
            }
            None => {
                if let Some(code) = self.wanted.clone() {
                    out.push(Change::Start(code.clone()));
                    self.playing = Some((code, 0.0));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourth_effect_replaces_the_oldest_one() {
        let mut s = Slots::default();
        assert_eq!(s.start("a", 0.0, 2.0), None);
        assert_eq!(s.start("b", 0.1, 2.0), None);
        assert_eq!(s.start("c", 0.2, 2.0), None);
        assert_eq!(s.start("d", 0.3, 2.0), Some("a".into()));
    }

    #[test]
    fn finished_and_repeated_effects_free_their_place() {
        let mut s = Slots::default();
        s.start("a", 0.0, 1.0);
        s.start("b", 0.0, 5.0);
        s.start("b", 0.5, 5.0);
        s.start("c", 0.6, 5.0);
        assert_eq!(s.playing.len(), 3);
        assert_eq!(s.start("d", 1.5, 5.0), None, "«a» уже кончился");
    }

    #[test]
    fn music_goes_out_before_the_next_one_comes_in() {
        let mut f = Fader::default();
        f.wish(Some("a"));
        assert_eq!(f.tick(0.5, 0.5), [Change::Start("a".into())]);
        assert_eq!(f.tick(0.5, 0.5), [Change::Volume("a".into(), 0.5)]);
        assert_eq!(f.tick(0.5, 0.5), [Change::Volume("a".into(), 1.0)]);
        assert_eq!(f.tick(0.5, 0.5), []);
        f.wish(Some("b"));
        assert_eq!(f.tick(0.5, 0.5), [Change::Volume("a".into(), 0.5)]);
        assert_eq!(f.tick(0.5, 0.5), [Change::Stop("a".into())]);
        assert_eq!(f.tick(0.5, 0.5), [Change::Start("b".into())]);
    }

    #[test]
    fn new_volume_is_told_to_what_already_plays() {
        let mut f = Fader::default();
        assert_eq!(f.changes(1.0, true), [], "ничего не играет");
        f.wish(Some("a"));
        f.at_once("a");
        assert_eq!(f.changes(1.0, false), []);
        assert_eq!(f.changes(1.0, true), [Change::Volume("a".into(), 1.0)]);
    }

    #[test]
    fn music_started_at_once_is_loud_and_leaves_smoothly() {
        let mut f = Fader::default();
        f.wish(Some("a"));
        assert_eq!(f.at_once("a"), None);
        assert_eq!(f.tick(0.5, 0.5), [], "второй раз не начинается");
        f.wish(None);
        assert_eq!(f.tick(0.5, 0.5), [Change::Volume("a".into(), 0.5)]);
        assert_eq!(f.tick(0.5, 0.5), [Change::Stop("a".into())]);
    }

    #[test]
    fn intro_plays_untouched_until_it_is_asked_to_leave() {
        let mut i = Intro {
            code: "a".into(),
            level: 1.0,
            leaving: false,
        };
        assert_eq!(i.tick(0.75), None);
        i.leaving = true;
        assert_eq!(i.tick(0.75), Some(0.25));
        assert_eq!(i.tick(0.75), Some(0.0));
    }

    #[test]
    fn music_goes_down_for_the_voice_and_comes_back() {
        let mut d = Duck::default();
        assert!(!d.tick(false, 0.1), "никто не говорит");
        assert!(d.tick(true, DUCK_SECONDS / 2.0));
        assert!(d.0 < 1.0 && d.0 > DUCK);
        d.tick(true, DUCK_SECONDS);
        assert_eq!(d.0, DUCK);
        assert!(!d.tick(true, 1.0));
        d.tick(false, 1.0);
        assert_eq!(d.0, 1.0);
    }

    #[test]
    fn music_returns_after_a_pause_and_forgets_a_removed_file() {
        let mut f = Fader::default();
        f.wish(Some("a"));
        f.tick(1.0, 1.0);
        f.tick(1.0, 1.0);
        f.interrupted();
        assert_eq!(f.tick(1.0, 1.0), [Change::Start("a".into())]);
        f.forget("a");
        assert_eq!(f.tick(1.0, 1.0), []);
    }
}
