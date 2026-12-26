//! Звук пробного запуска: звуки событий и музыка по этапам.

use arcades_view::muzyka::Sloi;
use macroquad::audio::{load_sound, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};
use std::collections::HashMap;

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

/// Все загруженные звуки. Чего нет в папке, то молчит.
pub struct Zvuki {
    po_kodu: HashMap<String, Sound>,
    muzyka: HashMap<String, MuzykaArkady>,
}

impl Zvuki {
    pub async fn zagruzit(papka: &str, arkady: &[&str]) -> Self {
        let mut po_kodu = HashMap::new();
        if let Ok(spisok) = std::fs::read_dir(format!("{papka}/zvuki")) {
            for fayl in spisok.flatten() {
                let put = fayl.path();
                if put.extension().is_some_and(|e| e == "ogg") {
                    if let (Some(kod), Some(put)) = (put.file_stem().and_then(|s| s.to_str()), put.to_str()) {
                        if let Ok(zvuk) = load_sound(put).await {
                            po_kodu.insert(kod.to_string(), zvuk);
                        }
                    }
                }
            }
        }
        let mut muzyka = HashMap::new();
        for &arkada in arkady {
            let mut chasti = Vec::new();
            for chast in ["vstuplenie", "osnova", "poluchaetsya", "pochti", "final"] {
                match load_sound(&format!("{papka}/muzyka/muz-{arkada}-{chast}.ogg")).await {
                    Ok(z) => chasti.push(z),
                    Err(_) => break,
                }
            }
            if let Ok([vstuplenie, osnova, poluchaetsya, pochti, final_]) = <[Sound; 5]>::try_from(chasti) {
                muzyka.insert(
                    arkada.to_string(),
                    MuzykaArkady {
                        vstuplenie,
                        petli: [osnova, poluchaetsya, pochti],
                        final_,
                    },
                );
            }
        }
        Zvuki { po_kodu, muzyka }
    }

    pub fn sygrat(&self, kod: &str) {
        if let Some(z) = self.po_kodu.get(kod) {
            play_sound(
                z,
                PlaySoundParams {
                    looped: false,
                    volume: 1.0,
                },
            );
        }
    }

    pub fn muzyka(&self, arkada: &str) -> Option<MuzykaArkady> {
        self.muzyka.get(arkada).cloned()
    }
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
            play_sound(
                &m.vstuplenie,
                PlaySoundParams {
                    looped: false,
                    volume: GROMKOST_MUZYKI,
                },
            );
        }
    }

    /// Уровень из события `muzyka`.
    pub fn uroven(&mut self, n: u32) {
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

    /// Игра пройдена: петли смолкают, звучит финал.
    pub fn final_(&mut self) {
        self.ostanovit();
        if let Some(m) = &self.muzyka {
            play_sound(
                &m.final_,
                PlaySoundParams {
                    looped: false,
                    volume: GROMKOST_MUZYKI,
                },
            );
        }
    }

    pub fn ostanovit(&mut self) {
        if let Some(m) = &self.muzyka {
            stop_sound(&m.vstuplenie);
            stop_sound(&m.final_);
            for z in &m.petli {
                stop_sound(z);
            }
        }
        self.konchena = true;
    }
}
