//! Звук пробного запуска: звуки событий и музыка по этапам.

use arcades_view::muzyka::Sloi;
use arcades_view::resursy::CHASTI_MUZYKI as CHASTI;
use macroquad::audio::{
    load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound,
};
use macroquad::experimental::coroutines::{start_coroutine, Coroutine};
use macroquad::prelude::{load_file, next_frame};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Музыка тише звуков событий, чтобы их было слышно.
const GROMKOST_MUZYKI: f32 = 0.6;

/// Пять записей музыки одной аркады.
#[derive(Clone)]
pub struct MuzykaArkady {
    vstuplenie: Sound,
    /// Основа и два слоя: «получается», «почти готово».
    petli: [Sound; 3],
    final_: Sound,
}

/// Загруженные звуки. Чего нет или что испорчено, то молчит. Файлы читаются
/// по одному за кадр, поэтому игра в это время не замирает.
pub struct Zvuki {
    papka: String,
    sklad: Arc<Mutex<HashMap<String, Sound>>>,
}

impl Zvuki {
    pub fn novye(papka: String) -> Self {
        Zvuki {
            papka,
            sklad: Arc::default(),
        }
    }

    /// Начинает читать звуки событий.
    pub fn zagruzit_zvuki(&self, kody: Vec<String>) -> Coroutine<()> {
        self.zagruzit(kody.into_iter().map(|k| format!("zvuki/{k}")).collect())
    }

    /// Начинает читать музыку аркады; что уже прочитано, не читает снова.
    pub fn zagruzit_muzyku(&self, arkada: &str) -> Coroutine<()> {
        self.zagruzit(
            CHASTI
                .iter()
                .map(|c| format!("muzyka/muz-{arkada}-{c}"))
                .collect(),
        )
    }

    fn zagruzit(&self, imena: Vec<String>) -> Coroutine<()> {
        let (papka, sklad) = (self.papka.clone(), self.sklad.clone());
        start_coroutine(async move {
            for imya in imena {
                if sklad.lock().is_ok_and(|s| s.contains_key(&imya)) {
                    continue;
                }
                if let Ok(bayty) = load_file(&format!("{papka}/{imya}.ogg")).await {
                    if let Some(zvuk) = razobrat(&bayty).await {
                        if let Ok(mut s) = sklad.lock() {
                            s.insert(imya, zvuk);
                        }
                    }
                }
                next_frame().await;
            }
        })
    }

    fn vzyat(&self, imya: &str) -> Option<Sound> {
        self.sklad.lock().ok()?.get(imya).cloned()
    }

    pub fn sygrat(&self, kod: &str) {
        if let Some(z) = self.vzyat(&format!("zvuki/{kod}")) {
            play_sound(
                &z,
                PlaySoundParams {
                    looped: false,
                    volume: 1.0,
                },
            );
        }
    }

    /// Музыка аркады, если прочитаны все пять частей.
    pub fn muzyka(&self, arkada: &str) -> Option<MuzykaArkady> {
        let chast = |c: &str| self.vzyat(&format!("muzyka/muz-{arkada}-{c}"));
        Some(MuzykaArkady {
            vstuplenie: chast(CHASTI[0])?,
            petli: [chast(CHASTI[1])?, chast(CHASTI[2])?, chast(CHASTI[3])?],
            final_: chast(CHASTI[4])?,
        })
    }
}

/// Похоже ли это на Ogg Vorbis с одним или двумя каналами. Остальное движок
/// разбирать не умеет и вместо ошибки останавливает программу.
fn nash_ogg(bayty: &[u8]) -> bool {
    bayty.starts_with(b"OggS")
        && bayty.get(28..35) == Some(b"\x01vorbis")
        && matches!(bayty.get(39), Some(1 | 2))
}

#[cfg(target_arch = "wasm32")]
async fn razobrat(bayty: &[u8]) -> Option<Sound> {
    if nash_ogg(bayty) {
        load_sound_from_bytes(bayty).await.ok()
    } else {
        None
    }
}

/// Испорченный в середине файл движок тоже встречает остановкой программы.
/// Ловим её: игра без одного звука лучше, чем закрывшаяся игра.
#[cfg(not(target_arch = "wasm32"))]
async fn razobrat(bayty: &[u8]) -> Option<Sound> {
    use std::future::Future;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::task::{Context, Poll, Waker};
    if !nash_ogg(bayty) {
        return None;
    }
    // Вне браузера разбор идёт сразу, за один вызов, без ожидания.
    let itog = catch_unwind(AssertUnwindSafe(|| {
        let mut razbor = Box::pin(load_sound_from_bytes(bayty));
        match razbor.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(z) => z.ok(),
            Poll::Pending => None,
        }
    }));
    itog.unwrap_or(None)
}

/// Ведёт музыку одной игры: вступление, три петли вместе, финал.
pub struct Muzykant {
    muzyka: Option<MuzykaArkady>,
    osnova_cherez: f32,
    proshlo: f32,
    petli_idut: bool,
    konchena: bool,
    sloi: Sloi,
}

impl Muzykant {
    pub fn novyy(muzyka: Option<MuzykaArkady>, osnova_cherez: f32) -> Self {
        Muzykant {
            muzyka,
            osnova_cherez,
            proshlo: 0.0,
            petli_idut: false,
            konchena: false,
            sloi: Sloi::default(),
        }
    }

    pub fn nachat(&mut self) {
        if let Some(m) = &self.muzyka {
            odin_raz(&m.vstuplenie);
        }
    }

    /// Уровень из события `muzyka`.
    pub fn uroven(&mut self, n: i32) {
        self.sloi.uroven(n);
    }

    pub fn kadr(&mut self, dt: f32) {
        self.proshlo += dt;
        let izmenilos = self.sloi.kadr(dt);
        let Some(m) = &self.muzyka else { return };
        if self.konchena {
            return;
        }
        if !self.petli_idut && self.proshlo >= self.osnova_cherez {
            // Все три петли стартуют в одном кадре и дальше идут вместе.
            for (z, g) in m.petli.iter().zip(self.sloi.gromkost) {
                play_sound(
                    z,
                    PlaySoundParams {
                        looped: true,
                        volume: g * GROMKOST_MUZYKI,
                    },
                );
            }
            self.petli_idut = true;
        } else if self.petli_idut && izmenilos {
            for (z, g) in m.petli.iter().zip(self.sloi.gromkost) {
                set_sound_volume(z, g * GROMKOST_MUZYKI);
            }
        }
    }

    /// Окно не активно: всё смолкает. Петли сами начнутся снова, когда пойдёт
    /// время (`kadr`).
    pub fn pauza(&mut self) {
        self.zamolchat();
        self.petli_idut = false;
    }

    /// Игра пройдена: петли смолкают, звучит финал.
    pub fn final_(&mut self) {
        self.ostanovit();
        if let Some(m) = &self.muzyka {
            odin_raz(&m.final_);
        }
    }

    pub fn ostanovit(&mut self) {
        self.zamolchat();
        self.konchena = true;
    }

    fn zamolchat(&self) {
        if let Some(m) = &self.muzyka {
            stop_sound(&m.vstuplenie);
            stop_sound(&m.final_);
            for z in &m.petli {
                stop_sound(z);
            }
        }
    }
}

fn odin_raz(z: &Sound) {
    play_sound(
        z,
        PlaySoundParams {
            looped: false,
            volume: GROMKOST_MUZYKI,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zagolovok(kodek: &[u8; 7], kanalov: u8) -> Vec<u8> {
        let mut b = b"OggS".to_vec();
        b.resize(28, 0);
        b.extend_from_slice(kodek);
        b.extend_from_slice(&[0, 0, 0, 0, kanalov, 0x44, 0xac, 0, 0]);
        b
    }

    #[test]
    fn chuzhie_fayly_ne_dohodyat_do_dvizhka() {
        assert!(nash_ogg(&zagolovok(b"\x01vorbis", 1)));
        assert!(nash_ogg(&zagolovok(b"\x01vorbis", 2)));
        assert!(!nash_ogg(&zagolovok(b"\x01vorbis", 6)), "шесть каналов");
        assert!(!nash_ogg(&zagolovok(b"OpusHea", 2)), "другой кодек");
        assert!(!nash_ogg("просто текст".as_bytes()));
        assert!(!nash_ogg(b""));
        assert!(!nash_ogg(b"OggS"));
    }
}
