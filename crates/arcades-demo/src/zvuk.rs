//! Звук пробного запуска: звуки событий, слова хозяина и музыка по этапам.

use arcades_view::muzyka::Sloi;
use arcades_view::resursy::CHASTI_MUZYKI as CHASTI;
use macroquad::audio::{
    load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound,
};
use macroquad::experimental::coroutines::{start_coroutine, Coroutine};
use macroquad::prelude::{load_file, next_frame};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// Музыка тише звуков событий, чтобы их было слышно.
const GROMKOST_MUZYKI: f32 = 0.6;
/// Пока хозяин говорит, музыка ещё тише.
const POD_SLOVA: f32 = 0.45;
/// Пауза между двумя фразами подряд.
const MEZHDU: f32 = 0.25;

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
    /// Звук и сколько секунд он длится.
    sklad: Arc<Mutex<HashMap<String, (Sound, f32)>>>,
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

    /// Начинает читать музыку игры и записи хозяина; что уже прочитано, не читает снова.
    /// Музыка и голоса прежней игры больше не нужны.
    pub fn zagruzit_igru(&self, igra: &str, golosa: &[&str]) -> Coroutine<()> {
        let muzyka = CHASTI.iter().map(|c| format!("muzyka/muz-{igra}-{c}"));
        let golosa = golosa.iter().map(|k| format!("rech/{k}"));
        let nuzhny: Vec<String> = muzyka.chain(golosa).collect();
        if let Ok(mut s) = self.sklad.lock() {
            s.retain(|imya, _| imya.starts_with("zvuki/") || nuzhny.contains(imya));
        }
        self.zagruzit(nuzhny)
    }

    fn zagruzit(&self, imena: Vec<String>) -> Coroutine<()> {
        let (papka, sklad) = (self.papka.clone(), self.sklad.clone());
        start_coroutine(async move {
            for imya in imena {
                if sklad.lock().is_ok_and(|s| s.contains_key(&imya)) {
                    continue;
                }
                if let Ok(bayty) = load_file(&format!("{papka}/{imya}.ogg")).await {
                    let dlina = kit::ogg::check(&bayty).map_or(0.0, |i| i.seconds);
                    if let Some(zvuk) = razobrat(&bayty).await {
                        if let Ok(mut s) = sklad.lock() {
                            s.insert(imya, (zvuk, dlina));
                        }
                    }
                }
                next_frame().await;
            }
        })
    }

    fn vzyat(&self, imya: &str) -> Option<Sound> {
        Some(self.sklad.lock().ok()?.get(imya)?.0.clone())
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

/// Слова хозяина: одна фраза за другой.
#[derive(Default)]
pub struct Golos {
    ochered: VecDeque<&'static str>,
    /// Что звучит и сколько секунд осталось.
    idyot: Option<(Sound, f32)>,
}

impl Golos {
    /// Говорит сразу: прежние слова смолкают.
    pub fn skazat(&mut self, kod: &'static str) {
        self.zamolchat();
        self.ochered.push_back(kod);
    }

    /// Говорит вслед за прежними словами.
    pub fn vsled(&mut self, kod: &'static str) {
        self.ochered.push_back(kod);
    }

    pub fn govorit(&self) -> bool {
        self.idyot.is_some() || !self.ochered.is_empty()
    }

    pub fn kadr(&mut self, dt: f32, zvuki: &Zvuki) {
        if let Some((_, ostalos)) = &mut self.idyot {
            *ostalos -= dt;
            if *ostalos > 0.0 {
                return;
            }
        }
        self.idyot = None;
        let Some(kod) = self.ochered.pop_front() else {
            return;
        };
        let zapis = zvuki.sklad.lock().ok();
        let Some((zvuk, dlina)) = zapis.and_then(|s| s.get(&format!("rech/{kod}")).cloned()) else {
            return;
        };
        let gromkost = PlaySoundParams {
            looped: false,
            volume: 1.0,
        };
        play_sound(&zvuk, gromkost);
        self.idyot = Some((zvuk, dlina + MEZHDU));
    }

    pub fn zamolchat(&mut self) {
        self.ochered.clear();
        if let Some((zvuk, _)) = self.idyot.take() {
            stop_sound(&zvuk);
        }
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
    /// Громкость под слова хозяина.
    pod_slova: f32,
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
            pod_slova: 1.0,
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

    pub fn kadr(&mut self, dt: f32, govoryat: bool) {
        self.proshlo += dt;
        let nado = if govoryat { POD_SLOVA } else { 1.0 };
        let bylo = self.pod_slova;
        self.pod_slova += (nado - bylo).clamp(-3.0 * dt, 1.5 * dt);
        let izmenilos = self.sloi.kadr(dt) || self.pod_slova != bylo;
        let gromkost = self.pod_slova * GROMKOST_MUZYKI;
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
                        volume: g * gromkost,
                    },
                );
            }
            self.petli_idut = true;
        } else if self.petli_idut && izmenilos {
            for (z, g) in m.petli.iter().zip(self.sloi.gromkost) {
                set_sound_volume(z, g * gromkost);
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
