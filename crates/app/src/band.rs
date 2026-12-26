//! Музыка аркады: вступление, за ним мелодия из трёх слоёв, в конце концовка.
//!
//! Все три слоя начинаются в одном кадре и идут всё время, слышно их или нет, решает
//! громкость ([`Sloi`]). Поэтому слой вступает в такт.

use arcades_view::muzyka::Sloi;
use arcades_view::resursy::{Arkada, ARKADY, CHASTI_MUZYKI};
use gorodok_core::arcade;
use gorodok_core::content::Resident;
use kit::sound::{Sounds, FADE_OUT};

/// Коды пяти частей: вступление, три слоя, концовка.
pub fn codes(r: Resident) -> [String; 5] {
    CHASTI_MUZYKI.map(|part| format!("muz-{}-{part}", arcade::folder(r)))
}

/// Аркада жителя в списке `ARKADY`.
pub fn number(r: Resident) -> usize {
    let folder = arcade::folder(r);
    // Все папки в списке есть, это проверяет тест.
    ARKADY.iter().position(|a| a.kod == folder).unwrap_or(0)
}

fn row(r: Resident) -> &'static Arkada {
    &ARKADY[number(r)]
}

pub struct Band {
    codes: [String; 5],
    /// Через сколько секунд после вступления вступают слои.
    loops_after: f32,
    layers: Sloi,
    seconds: f32,
    playing: bool,
    finished: bool,
    /// Доля громкости; убывает, когда музыка уходит.
    level: f32,
    leaving: bool,
    /// Громкость, которую слои уже получили.
    given: [f32; 3],
}

impl Band {
    pub fn begin(r: Resident, sounds: &Sounds) -> Band {
        let codes = codes(r);
        sounds.start_part(&codes[0], false, sounds.music_volume());
        Band {
            codes,
            loops_after: row(r).osnova_cherez,
            layers: Sloi::default(),
            seconds: 0.0,
            playing: false,
            finished: false,
            level: 1.0,
            leaving: false,
            given: [0.0; 3],
        }
    }

    /// Какие слои слышны: число из события аркады.
    pub fn layers(&mut self, n: i32) {
        self.layers.uroven(n);
    }

    /// Аркада пройдена: слои смолкают, звучит концовка.
    pub fn finale(&mut self, sounds: &Sounds) {
        self.stop(sounds);
        self.finished = true;
        sounds.start_part(&self.codes[4], false, sounds.music_volume());
    }

    /// Музыка плавно уходит.
    pub fn leave(&mut self) {
        self.leaving = true;
    }

    /// Всё уже смолкло. Слои начнутся снова, когда пойдёт время.
    pub fn paused(&mut self) {
        self.playing = false;
        self.given = [0.0; 3];
    }

    fn stop(&mut self, sounds: &Sounds) {
        for code in &self.codes {
            sounds.stop_part(code);
        }
        self.playing = false;
    }

    /// Ход времени. `false`, когда музыка ушла совсем.
    pub fn tick(&mut self, seconds: f32, sounds: &Sounds) -> bool {
        self.seconds += seconds;
        self.layers.kadr(seconds);
        if self.leaving {
            self.level = (self.level - seconds / FADE_OUT).max(0.0);
        }
        if self.level == 0.0 {
            self.stop(sounds);
            return false;
        }
        let volume = self.level * sounds.music_volume();
        for code in [&self.codes[0], &self.codes[4]] {
            sounds.part_volume(code, volume);
        }
        if self.finished || self.seconds < self.loops_after {
            return true;
        }
        let want = self.layers.gromkost.map(|g| g * volume);
        for (i, code) in self.codes[1..4].iter().enumerate() {
            if !self.playing {
                sounds.start_part(code, true, want[i]);
            } else if want[i] != self.given[i] {
                sounds.part_volume(code, want[i]);
            }
        }
        self.playing = true;
        self.given = want;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_resident_has_an_arcade_in_the_list() {
        for r in Resident::ALL {
            assert_eq!(row(r).kod, arcade::folder(r));
            assert!(row(r).osnova_cherez > 0.0);
        }
    }

    #[test]
    fn layers_begin_after_the_intro_and_leave_smoothly() {
        // Звуков нет, проверяется только ход времени.
        let sounds = Sounds::new();
        let mut b = Band::begin(Resident::Belka, &sounds);
        b.layers(1);
        assert!(b.tick(1.9, &sounds) && !b.playing);
        assert!(b.tick(0.2, &sounds) && b.playing);
        assert!(b.given[0] > 0.0 && b.given[1] == b.given[0] && b.given[2] == 0.0);
        b.paused();
        assert!(
            b.tick(0.1, &sounds) && b.playing,
            "после паузы слои идут снова"
        );
        b.leave();
        assert!(b.tick(FADE_OUT / 2.0, &sounds));
        assert!(b.given[0] < b.layers.gromkost[0]);
        assert!(!b.tick(FADE_OUT, &sounds));
    }

    #[test]
    fn finale_stops_the_layers() {
        let sounds = Sounds::new();
        let mut b = Band::begin(Resident::Yozh, &sounds);
        b.tick(5.0, &sounds);
        assert!(b.playing);
        b.finale(&sounds);
        assert!(b.tick(5.0, &sounds) && !b.playing);
    }
}
