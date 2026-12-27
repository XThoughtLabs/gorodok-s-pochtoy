//! Заставка в игре: пока она идёт, по одной картинке загружается площадь.
//!
//! Что и когда движется, решает [`Show`]. Здесь её картинки, звук и порядок загрузки.

use crate::art::{Loading, Town};
use crate::zastavka::{self, Cast, Pictures, Show, HOMES};
use gorodok_core::content;
use kit::assets::Manifest;
use kit::gfx::Painter;
use kit::sound::Sounds;
use macroquad::texture::Texture2D;
use std::time::Instant;

/// Луна на ночной заставке: середина и ширина.
const NIGHT_MOON: (f32, f32, f32) = (1700.0, 190.0, 170.0);

pub struct Title {
    art: Pictures,
    show: Show,
    /// Песенка уже включена.
    song: bool,
    /// Мелодию начала оборвала пауза, с середины её не продолжить: остаток заставки
    /// пройдёт быстро, как только всё загрузится.
    cut_short: bool,
    began: Instant,
    /// Городок спит: ни движения, ни песенки, кнопка не зовёт.
    night: bool,
    /// Секунды на экране: по ним мерцают звёзды.
    now: f32,
}

impl Title {
    /// Картинки заставки. Без них она не начинается.
    pub async fn load(manifest: &Manifest) -> Result<Title, String> {
        Ok(Title {
            art: Pictures::load(async |code| crate::art::image(manifest, code).await).await?,
            show: Show::new(),
            song: false,
            cut_short: false,
            began: Instant::now(),
            night: false,
            now: 0.0,
        })
    }

    /// Начинает заставку: мелодия и движение идут от одного мига.
    pub fn start(&mut self, sounds: &mut Sounds) {
        self.began = Instant::now();
        sounds.play_intro(content::MUSIC_INTRO);
    }

    /// Сразу готовое название с кнопкой: на заставку вернулись с площади.
    pub fn finish(&mut self) {
        self.show = Show::finished();
    }

    /// Наступила ночь или утро. Ночью заставка сразу готова.
    pub fn set_night(&mut self, night: bool) {
        if night && !self.night {
            self.show = Show::still();
        }
        self.night = night;
    }

    /// Прошло `seconds` настоящих секунд. Возвращает, на какой секунде началась песенка,
    /// если она началась сейчас.
    pub fn tick(
        &mut self,
        seconds: f64,
        ready: [bool; HOMES],
        loaded: bool,
        sounds: &mut Sounds,
    ) -> Option<f64> {
        self.now += seconds as f32;
        if self.night {
            return None;
        }
        self.show.tick(seconds as f32, ready, loaded);
        if self.cut_short && self.show.skip() {
            self.cut_short = false;
        }
        if self.show.hurrying() {
            sounds.fade_intro();
        }
        if self.song || !self.show.song_due() {
            return None;
        }
        self.song = true;
        sounds.start_music(content::MUSIC_TITLE);
        self.show.song_started();
        Some(self.began.elapsed().as_secs_f64())
    }

    /// Касание до появления кнопки.
    pub fn touched(&mut self) {
        self.show.skip();
    }

    /// Вернулись после паузы.
    pub fn resumed(&mut self) {
        if self.song {
            self.show.song_restarted();
        } else {
            self.cut_short = true;
        }
    }

    pub fn button_shown(&self) -> bool {
        self.show.button_shown()
    }

    /// `moon` есть, когда площадь уже загружена.
    pub fn draw(
        &self,
        painter: &mut Painter,
        cast: &Cast,
        moon: Option<&Texture2D>,
        pressed: bool,
    ) {
        if self.night {
            let moon = moon.map(|t| (t, NIGHT_MOON));
            let sky = |p: &mut Painter| crate::view::sky(p, moon, 1.0, 330.0, self.now);
            zastavka::draw_night(painter, &self.art, cast, &self.show, pressed, sky);
        } else {
            zastavka::draw(painter, &self.art, cast, &self.show, pressed);
        }
    }
}

/// Кто участвует в заставке, когда площадь уже загружена.
pub fn cast(town: &Town) -> Cast<'_> {
    Cast {
        pigeon: &town.pigeon,
        homes: std::array::from_fn(|i| {
            Some(zastavka::Home {
                house: town.houses.get(i)?,
                who: town.residents.get(i)?,
            })
        }),
    }
}

/// То же во время загрузки: дом появляется, когда готовы и он, и его житель.
pub fn partial_cast(loading: &Loading) -> Cast<'_> {
    Cast {
        pigeon: &loading.pigeon,
        homes: std::array::from_fn(|i| {
            let (house, who) = loading.home(i)?;
            Some(zastavka::Home { house, who })
        }),
    }
}
