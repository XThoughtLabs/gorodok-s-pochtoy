//! Звук по кодам. Сцена называет код, а не файл.
//!
//! Неизвестный код и сбой загрузки не роняют игру: звук просто не играет, а в журнал
//! идёт строка.

use crate::wav::wav_bytes;
use macroquad::audio::{self, PlaySoundParams, Sound};
use std::collections::HashMap;

#[derive(Default)]
pub struct Sounds {
    map: HashMap<String, Sound>,
    looping: Vec<String>,
}

impl Sounds {
    pub fn new() -> Sounds {
        Sounds::default()
    }

    /// Регистрирует звук, посчитанный в памяти.
    pub async fn add_generated(&mut self, code: &str, samples: &[f32]) {
        self.add_bytes(code, &wav_bytes(samples)).await;
    }

    /// Регистрирует звук из содержимого файла WAV или OGG.
    pub async fn add_bytes(&mut self, code: &str, bytes: &[u8]) {
        match audio::load_sound_from_bytes(bytes).await {
            Ok(s) => {
                self.map.insert(code.to_string(), s);
            }
            Err(e) => {
                macroquad::logging::warn!("zvuk {code}: {e:?}");
            }
        }
    }

    pub fn has(&self, code: &str) -> bool {
        self.map.contains_key(code)
    }

    /// Играет звук один раз.
    pub fn play(&self, code: &str, volume: f32) {
        if let Some(s) = self.map.get(code) {
            audio::play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume,
                },
            );
        }
    }

    /// Запускает звук по кругу. Повторный вызов для уже играющего ничего не делает.
    pub fn start_loop(&mut self, code: &str, volume: f32) {
        if self.looping.iter().any(|c| c == code) {
            return;
        }
        if let Some(s) = self.map.get(code) {
            audio::play_sound(
                s,
                PlaySoundParams {
                    looped: true,
                    volume,
                },
            );
            self.looping.push(code.to_string());
        }
    }

    /// Останавливает звук, запущенный по кругу.
    pub fn stop_loop(&mut self, code: &str) {
        if let Some(i) = self.looping.iter().position(|c| c == code) {
            self.looping.remove(i);
            if let Some(s) = self.map.get(code) {
                audio::stop_sound(s);
            }
        }
    }

    /// Останавливает всё, что играет по кругу. Вызывается при сворачивании.
    pub fn stop_all_loops(&mut self) {
        for code in std::mem::take(&mut self.looping) {
            if let Some(s) = self.map.get(&code) {
                audio::stop_sound(s);
            }
        }
    }
}
