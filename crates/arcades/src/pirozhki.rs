//! «Пирожки готовы»: на столе три пирожка, ребёнок касается того, который
//! подрумянился, и пирожок едет на тарелку.
//!
//! Румяный пирожок один за раз. Проиграть нельзя: пирожок, который долго ждал,
//! кот сам убирает в корзину, а после трёх убранных подряд следующий румяный
//! пирожок сам едет на тарелку. Нажатие на сырой пирожок ничего не меняет: он
//! качается, и кот говорит, что он ещё не готов.

use crate::chisla;
use crate::muzyka::Muzyka;
use contract::{codes, Action, Event, Game, Rng, Shape, Status, Target, TargetId, Trigger};

/// Сколько мест на столе. Номера целей: 0, 1, 2 слева направо.
pub const MEST: u8 = 3;
/// Середины мест и радиус зоны нажатия (точки холста).
pub const MESTO_X: [i32; MEST as usize] = [480, 960, 1440];
pub const MESTO_Y: i32 = 600;
pub const MESTO_R: i32 = 180;
/// Сколько шагов качается сырой пирожок после нажатия.
pub const KACHANIE: u32 = 30;

// Число при событии о пирожке это номер места, считая с единицы.
pub const EV_START: &str = "pirozhki-start";
pub const EV_GOTOV: &str = "pirozhok-gotov";
/// Готов пирожок, который поедет на тарелку сам.
pub const EV_GOTOV_LEGKIY: &str = "pirozhok-legkiy";
pub const EV_VZYAT: &str = "pirozhok-vzyat";
pub const EV_NA_TARELKE: &str = "pirozhok-na-tarelke";
pub const EV_SCHET: &str = "schet";
pub const EV_SYROY: &str = "pirozhok-syroy";
pub const EV_UBRAN: &str = "pirozhok-ubran";
pub const EV_KONETS: &str = codes::FINISHED;
pub const EV_CHISLA_OSHIBKA: &str = "chisla-oshibka";

/// Числа настройки. Времена в шагах по 1/60 секунды.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Сколько пирожков собрать на тарелке.
    pub tsel: u32,
    /// Самое короткое и самое долгое ожидание, пока пирожок подрумянится, на
    /// ступенях 1, 2, 3.
    pub vypechka_ot: [u32; 3],
    pub vypechka_do: [u32; 3],
    /// Сколько румяный пирожок ждёт ребёнка.
    pub zhdyot: [u32; 3],
    /// Через сколько шагов облегчённый пирожок едет на тарелку сам.
    pub sam_cherez: u32,
    /// Дорога до тарелки.
    pub polet: u32,
    /// Дорога до корзины кота.
    pub uborka: u32,
    /// Прибавка к первому ожиданию: ребёнок успевает рассмотреть стол.
    pub nachalo: u32,
    pub promahov_do_pomoshchi: u32,
}

impl Default for Chisla {
    fn default() -> Self {
        Chisla {
            tsel: 5,
            vypechka_ot: [60, 90, 90],
            vypechka_do: [120, 180, 240],
            zhdyot: [480, 420, 360],
            sam_cherez: 90,
            polet: 45,
            uborka: 75,
            nachalo: 60,
            promahov_do_pomoshchi: 3,
        }
    }
}

impl Chisla {
    /// Числа из текста. Верные строки приняты всегда; вторым возвращается
    /// первая ошибка, если она была.
    pub fn iz_teksta_s_oshibkoy(tekst: &str) -> (Self, Option<chisla::Oshibka>) {
        let mut c = Chisla::default();
        let itog = chisla::razobrat(tekst, |imya, v| {
            let t = |min, max| chisla::v_predelah(v, min, max) as u32;
            match imya {
                "tsel" => c.tsel = t(1, 10),
                "vypechka_ot_1" => c.vypechka_ot[0] = t(1, 1200),
                "vypechka_ot_2" => c.vypechka_ot[1] = t(1, 1200),
                "vypechka_ot_3" => c.vypechka_ot[2] = t(1, 1200),
                "vypechka_do_1" => c.vypechka_do[0] = t(1, 1200),
                "vypechka_do_2" => c.vypechka_do[1] = t(1, 1200),
                "vypechka_do_3" => c.vypechka_do[2] = t(1, 1200),
                "zhdyot_1" => c.zhdyot[0] = t(60, 3600),
                "zhdyot_2" => c.zhdyot[1] = t(60, 3600),
                "zhdyot_3" => c.zhdyot[2] = t(60, 3600),
                "sam_cherez" => c.sam_cherez = t(1, 600),
                "polet" => c.polet = t(1, 600),
                "uborka" => c.uborka = t(1, 600),
                "nachalo" => c.nachalo = t(0, 600),
                "promahov_do_pomoshchi" => c.promahov_do_pomoshchi = t(1, 10),
                _ => return false,
            }
            true
        });
        // Долгое ожидание не бывает короче короткого.
        for (do_, ot) in c.vypechka_do.iter_mut().zip(c.vypechka_ot) {
            *do_ = (*do_).max(ot);
        }
        (c, itog.err())
    }

    pub fn iz_teksta(tekst: &str) -> Result<Self, chisla::Oshibka> {
        match Self::iz_teksta_s_oshibkoy(tekst) {
            (c, None) => Ok(c),
            (_, Some(o)) => Err(o),
        }
    }
}

/// Что происходит сейчас. `mesto` везде от 0, `ostalos` это оставшиеся шаги.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faza {
    NeNachata,
    /// Все пирожки сырые; этот подрумянится следующим.
    Pechyotsya {
        mesto: u8,
        ostalos: u32,
    },
    /// Румяный пирожок ждёт. `sam`: облегчённый, поедет на тарелку сам.
    Gotov {
        mesto: u8,
        ostalos: u32,
        sam: bool,
    },
    /// Пирожок едет на тарелку.
    NaTarelku {
        mesto: u8,
        ostalos: u32,
    },
    /// Кот уносит пирожок в корзину.
    Ubiraet {
        mesto: u8,
        ostalos: u32,
    },
    Konets,
}

/// Куда делся последний пирожок; на его месте теперь лежит новый, сырой.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ishod {
    pub mesto: u8,
    pub na_tarelke: bool,
}

/// Всё состояние игры; оно же отдаётся показу.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vid {
    pub faza: Faza,
    /// Полная длина текущего отрезка в шагах.
    pub faza_vsego: u32,
    pub posledniy: Option<Ishod>,
    /// Сколько ещё шагов качается пирожок на каждом месте.
    pub kachaetsya: [u32; MEST as usize],
    pub sobrano: u32,
    pub tsel: u32,
    pub promahov_podryad: u32,
    pub pomoshchey: u32,
    pub stupen: u8,
    /// Последний румяный пирожок облегчённый.
    pub legkiy: bool,
    /// Какой слой музыки звучит.
    pub muzyka: Muzyka,
}

impl Vid {
    /// Лежит ли пирожок на этом месте стола.
    pub fn na_stole(&self, mesto: u8) -> bool {
        match self.faza {
            Faza::NaTarelku { mesto: m, .. } | Faza::Ubiraet { mesto: m, .. } => m != mesto,
            // Последний пирожок уехал, нового на его место уже не кладут.
            Faza::Konets => self.posledniy.is_none_or(|i| i.mesto != mesto),
            _ => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pirozhki {
    chisla: Chisla,
    vid: Vid,
}

impl Default for Pirozhki {
    fn default() -> Self {
        Self::new()
    }
}

/// Номер места для события: с единицы.
fn nomer(mesto: u8) -> i32 {
    i32::from(mesto) + 1
}

impl Pirozhki {
    pub fn new() -> Self {
        Pirozhki {
            chisla: Chisla::default(),
            vid: Vid {
                faza: Faza::NeNachata,
                faza_vsego: 0,
                posledniy: None,
                kachaetsya: [0; MEST as usize],
                sobrano: 0,
                tsel: 5,
                promahov_podryad: 0,
                pomoshchey: 0,
                stupen: 1,
                legkiy: false,
                muzyka: Muzyka::tishina(),
            },
        }
    }

    pub fn chisla(&self) -> &Chisla {
        &self.chisla
    }

    fn i(&self) -> usize {
        (self.vid.stupen - 1) as usize
    }

    /// Наибольшее число шагов до конца игры при любых действиях.
    pub fn predel_shagov(&self) -> u32 {
        let c = &self.chisla;
        let (vypechka, zhdyot) = (c.vypechka_do[self.i()], c.zhdyot[self.i()]);
        let promah = vypechka + zhdyot + c.uborka;
        let uspeh = vypechka + zhdyot.max(c.sam_cherez) + c.polet;
        c.nachalo + self.vid.tsel * (c.promahov_do_pomoshchi * promah + uspeh)
    }

    fn nachat_fazu(&mut self, faza: Faza, vsego: u32) {
        self.vid.faza = faza;
        self.vid.faza_vsego = vsego;
    }

    /// Выбирает, какой пирожок подрумянится следующим и когда.
    fn sleduyushchiy(&mut self, pribavka: u32, rng: &mut dyn Rng) {
        // На месте последнего пирожка лежит только что положенный сырой:
        // подрумянится один из двух других.
        let mesto = match self.vid.posledniy {
            None => rng.below(u32::from(MEST)) as u8,
            Some(i) => (i.mesto + 1 + rng.below(u32::from(MEST) - 1) as u8) % MEST,
        };
        let (ot, do_) = (
            self.chisla.vypechka_ot[self.i()],
            self.chisla.vypechka_do[self.i()],
        );
        let ostalos = pribavka + ot + rng.below(do_ - ot + 1);
        self.nachat_fazu(Faza::Pechyotsya { mesto, ostalos }, ostalos);
    }

    fn podrumyanilsya(&mut self, mesto: u8) -> Event {
        let sam = self.vid.promahov_podryad >= self.chisla.promahov_do_pomoshchi;
        self.vid.legkiy = sam;
        let ostalos = if sam {
            self.vid.pomoshchey += 1;
            self.chisla.sam_cherez
        } else {
            self.chisla.zhdyot[self.i()]
        };
        // Он больше не сырой и качаться перестаёт.
        self.vid.kachaetsya[usize::from(mesto)] = 0;
        self.nachat_fazu(Faza::Gotov { mesto, ostalos, sam }, ostalos);
        Event::with(if sam { EV_GOTOV_LEGKIY } else { EV_GOTOV }, nomer(mesto))
    }

    fn vzyat(&mut self, mesto: u8) -> Event {
        let ostalos = self.chisla.polet;
        self.nachat_fazu(Faza::NaTarelku { mesto, ostalos }, ostalos);
        Event::with(EV_VZYAT, nomer(mesto))
    }

    fn ubrat(&mut self, mesto: u8) -> Vec<Event> {
        let ostalos = self.chisla.uborka;
        self.vid.promahov_podryad += 1;
        self.nachat_fazu(Faza::Ubiraet { mesto, ostalos }, ostalos);
        let mut sobytiya = vec![Event::with(EV_UBRAN, nomer(mesto))];
        sobytiya.extend(self.vid.muzyka.promah());
        sobytiya
    }

    fn priehal(&mut self, mesto: u8, rng: &mut dyn Rng) -> Vec<Event> {
        let v = &mut self.vid;
        v.posledniy = Some(Ishod {
            mesto,
            na_tarelke: true,
        });
        v.sobrano += 1;
        v.promahov_podryad = 0;
        let mut sobytiya = vec![
            Event::with(EV_NA_TARELKE, nomer(mesto)),
            Event::with(EV_SCHET, v.sobrano as i32),
        ];
        sobytiya.extend(v.muzyka.uspeh(v.legkiy, v.tsel.saturating_sub(v.sobrano)));
        if v.sobrano >= v.tsel {
            v.kachaetsya = [0; MEST as usize];
            self.nachat_fazu(Faza::Konets, 0);
            sobytiya.push(Event::new(EV_KONETS));
        } else {
            self.sleduyushchiy(0, rng);
        }
        sobytiya
    }
}

impl Game for Pirozhki {
    type View = Vid;

    fn start(&mut self, stupen: u8, chisla: &str, rng: &mut dyn Rng) -> Vec<Event> {
        let mut sobytiya = Vec::new();
        // Плохая строка настройки не ломает игру: верные строки приняты,
        // вместо плохой остаётся встроенное число, а ядро получает событие.
        let (c, oshibka) = Chisla::iz_teksta_s_oshibkoy(chisla);
        if let Some(o) = oshibka {
            sobytiya.push(Event::with(EV_CHISLA_OSHIBKA, o.stroka as i32));
        }
        let (muzyka, sobytie_muzyki) = Muzyka::nachat(c.tsel);
        *self = Pirozhki::new();
        self.vid.tsel = c.tsel;
        self.vid.stupen = stupen.clamp(1, 3);
        self.vid.muzyka = muzyka;
        self.chisla = c;
        self.sleduyushchiy(self.chisla.nachalo, rng);
        sobytiya.push(Event::new(EV_START));
        sobytiya.push(sobytie_muzyki);
        sobytiya
    }

    fn act(&mut self, a: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        // Переносить здесь нечего: пирожок едет на тарелку сам.
        let Action::Target(TargetId(id)) = a else {
            return Vec::new();
        };
        let idyot = !matches!(self.vid.faza, Faza::NeNachata | Faza::Konets);
        if !idyot || id >= u32::from(MEST) || !self.vid.na_stole(id as u8) {
            return Vec::new();
        }
        let nazhato = id as u8;
        match self.vid.faza {
            Faza::Gotov { mesto, .. } if mesto == nazhato => vec![self.vzyat(mesto)],
            _ => {
                // Сырой пирожок качается. Пока он качается, новые нажатия
                // молчат: кот не повторяет одно и то же без остановки.
                let kachaetsya = &mut self.vid.kachaetsya[usize::from(nazhato)];
                if *kachaetsya > 0 {
                    return Vec::new();
                }
                *kachaetsya = KACHANIE;
                vec![Event::with(EV_SYROY, nomer(nazhato))]
            }
        }
    }

    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event> {
        for k in &mut self.vid.kachaetsya {
            *k = k.saturating_sub(1);
        }
        match &mut self.vid.faza {
            Faza::NeNachata | Faza::Konets => return Vec::new(),
            Faza::Pechyotsya { ostalos, .. }
            | Faza::Gotov { ostalos, .. }
            | Faza::NaTarelku { ostalos, .. }
            | Faza::Ubiraet { ostalos, .. } => {
                if *ostalos > 1 {
                    *ostalos -= 1;
                    return Vec::new();
                }
            }
        }
        // Отрезок кончился.
        match self.vid.faza {
            Faza::NeNachata | Faza::Konets => Vec::new(),
            Faza::Pechyotsya { mesto, .. } => vec![self.podrumyanilsya(mesto)],
            Faza::Gotov { mesto, sam: true, .. } => vec![self.vzyat(mesto)],
            Faza::Gotov {
                mesto, sam: false, ..
            } => self.ubrat(mesto),
            Faza::NaTarelku { mesto, .. } => self.priehal(mesto, rng),
            Faza::Ubiraet { mesto, .. } => {
                self.vid.posledniy = Some(Ishod {
                    mesto,
                    na_tarelke: false,
                });
                self.sleduyushchiy(0, rng);
                Vec::new()
            }
        }
    }

    fn targets(&self) -> Vec<Target> {
        if matches!(self.vid.faza, Faza::NeNachata | Faza::Konets) {
            return Vec::new();
        }
        (0..MEST)
            .filter(|&m| self.vid.na_stole(m))
            .map(|m| Target {
                id: TargetId(u32::from(m)),
                shape: Shape::Circle {
                    cx: MESTO_X[usize::from(m)],
                    cy: MESTO_Y,
                    r: MESTO_R,
                },
                trigger: Trigger::OnTouch,
            })
            .collect()
    }

    fn hint(&self) -> Option<TargetId> {
        match self.vid.faza {
            // Облегчённый пирожок поедет сам, показывать нечего.
            Faza::Gotov {
                mesto, sam: false, ..
            } => Some(TargetId(u32::from(mesto))),
            _ => None,
        }
    }

    fn view(&self) -> &Vid {
        &self.vid
    }

    fn status(&self) -> Status {
        match self.vid.faza {
            Faza::Konets => Status::Finished {
                hints_after_misses: self.vid.pomoshchey,
            },
            _ => Status::Running,
        }
    }
}
