//! «Полей сад»: кусты по очереди никнут, ребёнок касается поникшего, енот его
//! поливает, и куст расцветает.
//!
//! Поникший куст один за раз. Проиграть нельзя: куст, который долго ждал,
//! поливает дождик, и он снова бодрый, но без цветов. После трёх таких кустов
//! подряд енот поливает следующий сам. Нажатие на бодрый или цветущий куст
//! ничего не меняет: он только шелестит.

use crate::chisla;
use crate::muzyka::Muzyka;
use contract::{codes, Action, Event, Game, Rng, Shape, Status, Target, TargetId, Trigger};

/// Больше кустов на поляну не помещается.
pub const KUSTOV: usize = 5;
/// Радиус зоны нажатия куста (точки холста).
pub const KUST_R: i32 = 130;
/// Сколько шагов шелестит куст после нажатия.
pub const KACHANIE: u32 = 30;

// Число при событии о кусте это номер куста, считая с единицы.
pub const EV_START: &str = "sad-start";
pub const EV_PONIK: &str = "kust-ponik";
/// Поник куст, который енот польёт сам.
pub const EV_PONIK_LEGKIY: &str = "kust-legkiy";
pub const EV_POLIVAET: &str = "kust-polivayut";
pub const EV_RASTSVEL: &str = "kust-rastsvel";
pub const EV_SCHET: &str = "schet";
pub const EV_BODRYY: &str = "kust-bodryy";
pub const EV_TSVETYOT: &str = "kust-tsvetyot";
pub const EV_DOZHDIK: &str = "dozhdik";
pub const EV_KONETS: &str = codes::FINISHED;
pub const EV_CHISLA_OSHIBKA: &str = "chisla-oshibka";

/// Середины кустов, когда их `vsego`. Кусты стоят вперемежку в два ряда, чтобы
/// стрелка подсказки у дальнего куста не ложилась на ближний.
pub fn mesta(vsego: u32) -> &'static [(i32, i32)] {
    const DALNIY: i32 = 400;
    const BLIZHNIY: i32 = 740;
    match vsego {
        0 | 1 => &[(960, BLIZHNIY)],
        2 => &[(640, BLIZHNIY), (1280, BLIZHNIY)],
        3 => &[(480, BLIZHNIY), (960, BLIZHNIY), (1440, BLIZHNIY)],
        4 => &[(480, BLIZHNIY), (800, DALNIY), (1120, BLIZHNIY), (1440, DALNIY)],
        _ => &[
            (480, BLIZHNIY),
            (720, DALNIY),
            (960, BLIZHNIY),
            (1200, DALNIY),
            (1440, BLIZHNIY),
        ],
    }
}

/// Числа настройки. Времена в шагах по 1/60 секунды.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Сколько кустов растёт в саду; расцвести должны все.
    pub kustov: u32,
    /// Самая короткая и самая долгая пауза перед тем, как куст поникнет.
    pub pauza_ot: u32,
    pub pauza_do: u32,
    /// Сколько поникший куст ждёт ребёнка на ступенях 1, 2, 3.
    pub zhdyot: [u32; 3],
    /// Через сколько шагов енот сам идёт к облегчённому кусту.
    pub sam_cherez: u32,
    /// Енот подходит и поливает.
    pub poliv: u32,
    pub dozhd: u32,
    /// Прибавка к первой паузе: ребёнок успевает рассмотреть сад.
    pub nachalo: u32,
    pub promahov_do_pomoshchi: u32,
}

impl Default for Chisla {
    fn default() -> Self {
        Chisla {
            kustov: 5,
            pauza_ot: 60,
            pauza_do: 120,
            zhdyot: [600, 540, 480],
            sam_cherez: 90,
            poliv: 120,
            dozhd: 120,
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
                "kustov" => c.kustov = t(1, KUSTOV as i32),
                "pauza_ot" => c.pauza_ot = t(1, 1200),
                "pauza_do" => c.pauza_do = t(1, 1200),
                "zhdyot_1" => c.zhdyot[0] = t(60, 3600),
                "zhdyot_2" => c.zhdyot[1] = t(60, 3600),
                "zhdyot_3" => c.zhdyot[2] = t(60, 3600),
                "sam_cherez" => c.sam_cherez = t(1, 600),
                "poliv" => c.poliv = t(1, 600),
                "dozhd" => c.dozhd = t(1, 600),
                "nachalo" => c.nachalo = t(0, 600),
                "promahov_do_pomoshchi" => c.promahov_do_pomoshchi = t(1, 10),
                _ => return false,
            }
            true
        });
        // Долгая пауза не бывает короче короткой.
        c.pauza_do = c.pauza_do.max(c.pauza_ot);
        (c, itog.err())
    }

    pub fn iz_teksta(tekst: &str) -> Result<Self, chisla::Oshibka> {
        match Self::iz_teksta_s_oshibkoy(tekst) {
            (c, None) => Ok(c),
            (_, Some(o)) => Err(o),
        }
    }
}

/// Что происходит сейчас. `kust` везде от 0, `ostalos` это оставшиеся шаги.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faza {
    NeNachata,
    /// Все нерасцветшие кусты бодрые.
    Pauza {
        ostalos: u32,
    },
    /// Куст поник и ждёт. `sam`: облегчённый, енот польёт его сам.
    Ponik {
        kust: u8,
        ostalos: u32,
        sam: bool,
    },
    /// Енот подходит и поливает.
    Polivaet {
        kust: u8,
        ostalos: u32,
    },
    /// Куст поливает дождик.
    Dozhdik {
        kust: u8,
        ostalos: u32,
    },
    Konets,
}

/// Всё состояние игры; оно же отдаётся показу.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vid {
    pub faza: Faza,
    /// Полная длина текущего отрезка в шагах.
    pub faza_vsego: u32,
    /// Какие кусты уже расцвели. Кустов на поляне `kustov`, остальные места пусты.
    pub rastsvel: [bool; KUSTOV],
    /// Сколько ещё шагов шелестит каждый куст.
    pub kachaetsya: [u32; KUSTOV],
    /// Куст, который расцвёл или попал под дождик последним.
    pub posledniy: Option<u8>,
    /// У какого куста стоит енот; `None`, пока он ещё никуда не ходил.
    pub enot_u: Option<u8>,
    pub kustov: u32,
    pub sobrano: u32,
    pub promahov_podryad: u32,
    pub pomoshchey: u32,
    pub stupen: u8,
    /// Последний поникший куст облегчённый.
    pub legkiy: bool,
    /// Какой слой музыки звучит.
    pub muzyka: Muzyka,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoleySad {
    chisla: Chisla,
    vid: Vid,
}

impl Default for PoleySad {
    fn default() -> Self {
        Self::new()
    }
}

/// Номер куста для события: с единицы.
fn nomer(kust: u8) -> i32 {
    i32::from(kust) + 1
}

impl PoleySad {
    pub fn new() -> Self {
        PoleySad {
            chisla: Chisla::default(),
            vid: Vid {
                faza: Faza::NeNachata,
                faza_vsego: 0,
                rastsvel: [false; KUSTOV],
                kachaetsya: [0; KUSTOV],
                posledniy: None,
                enot_u: None,
                kustov: 5,
                sobrano: 0,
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
        let zhdyot = c.zhdyot[self.i()];
        let promah = c.pauza_do + zhdyot + c.dozhd;
        let uspeh = c.pauza_do + zhdyot.max(c.sam_cherez) + c.poliv;
        c.nachalo + self.vid.kustov * (c.promahov_do_pomoshchi * promah + uspeh)
    }

    fn nachat_fazu(&mut self, faza: Faza, vsego: u32) {
        self.vid.faza = faza;
        self.vid.faza_vsego = vsego;
    }

    fn pauza(&mut self, pribavka: u32, rng: &mut dyn Rng) {
        let (ot, do_) = (self.chisla.pauza_ot, self.chisla.pauza_do);
        let ostalos = pribavka + ot + rng.below(do_ - ot + 1);
        self.nachat_fazu(Faza::Pauza { ostalos }, ostalos);
    }

    /// Никнет один из нерасцветших кустов. Тот, что только что попал под
    /// дождик, пропускает очередь, если есть другие.
    fn ponik(&mut self, rng: &mut dyn Rng) -> Vec<Event> {
        let mut ocheredi: Vec<u8> = (0..self.vid.kustov as u8)
            .filter(|&k| !self.vid.rastsvel[usize::from(k)])
            .collect();
        if ocheredi.len() > 1 {
            ocheredi.retain(|&k| Some(k) != self.vid.posledniy);
        }
        let zhrebiy = rng.below(ocheredi.len() as u32) as usize;
        let Some(&kust) = ocheredi.get(zhrebiy) else {
            // Нерасцветших кустов нет только в конце игры, сюда не попадаем.
            return Vec::new();
        };
        let sam = self.vid.promahov_podryad >= self.chisla.promahov_do_pomoshchi;
        self.vid.legkiy = sam;
        let ostalos = if sam {
            self.vid.pomoshchey += 1;
            self.chisla.sam_cherez
        } else {
            self.chisla.zhdyot[self.i()]
        };
        // Поникший куст больше не шелестит.
        self.vid.kachaetsya[usize::from(kust)] = 0;
        self.nachat_fazu(Faza::Ponik { kust, ostalos, sam }, ostalos);
        vec![Event::with(
            if sam { EV_PONIK_LEGKIY } else { EV_PONIK },
            nomer(kust),
        )]
    }

    fn polit(&mut self, kust: u8) -> Event {
        let ostalos = self.chisla.poliv;
        self.nachat_fazu(Faza::Polivaet { kust, ostalos }, ostalos);
        Event::with(EV_POLIVAET, nomer(kust))
    }

    fn dozhdik(&mut self, kust: u8) -> Vec<Event> {
        let ostalos = self.chisla.dozhd;
        self.vid.promahov_podryad += 1;
        self.nachat_fazu(Faza::Dozhdik { kust, ostalos }, ostalos);
        let mut sobytiya = vec![Event::with(EV_DOZHDIK, nomer(kust))];
        sobytiya.extend(self.vid.muzyka.promah());
        sobytiya
    }

    fn rastsvel(&mut self, kust: u8, rng: &mut dyn Rng) -> Vec<Event> {
        let v = &mut self.vid;
        v.rastsvel[usize::from(kust)] = true;
        v.posledniy = Some(kust);
        v.enot_u = Some(kust);
        v.sobrano += 1;
        v.promahov_podryad = 0;
        let mut sobytiya = vec![
            Event::with(EV_RASTSVEL, nomer(kust)),
            Event::with(EV_SCHET, v.sobrano as i32),
        ];
        sobytiya.extend(v.muzyka.uspeh(v.legkiy, v.kustov.saturating_sub(v.sobrano)));
        if v.sobrano >= v.kustov {
            v.kachaetsya = [0; KUSTOV];
            self.nachat_fazu(Faza::Konets, 0);
            sobytiya.push(Event::new(EV_KONETS));
        } else {
            self.pauza(0, rng);
        }
        sobytiya
    }

    /// Занят ли куст: его уже поливают енот или дождик.
    fn zanyat(&self, kust: u8) -> bool {
        matches!(
            self.vid.faza,
            Faza::Polivaet { kust: k, .. } | Faza::Dozhdik { kust: k, .. } if k == kust
        )
    }
}

impl Game for PoleySad {
    type View = Vid;

    fn start(&mut self, stupen: u8, chisla: &str, rng: &mut dyn Rng) -> Vec<Event> {
        let mut sobytiya = Vec::new();
        // Плохая строка настройки не ломает игру: верные строки приняты,
        // вместо плохой остаётся встроенное число, а ядро получает событие.
        let (c, oshibka) = Chisla::iz_teksta_s_oshibkoy(chisla);
        if let Some(o) = oshibka {
            sobytiya.push(Event::with(EV_CHISLA_OSHIBKA, o.stroka as i32));
        }
        let (muzyka, sobytie_muzyki) = Muzyka::nachat(c.kustov);
        *self = PoleySad::new();
        self.vid.kustov = c.kustov;
        self.vid.stupen = stupen.clamp(1, 3);
        self.vid.muzyka = muzyka;
        self.chisla = c;
        self.pauza(self.chisla.nachalo, rng);
        sobytiya.push(Event::new(EV_START));
        sobytiya.push(sobytie_muzyki);
        sobytiya
    }

    fn act(&mut self, a: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        // Переносить здесь нечего: енот сам несёт лейку.
        let Action::Target(TargetId(id)) = a else {
            return Vec::new();
        };
        let idyot = !matches!(self.vid.faza, Faza::NeNachata | Faza::Konets);
        if !idyot || id >= self.vid.kustov || self.zanyat(id as u8) {
            return Vec::new();
        }
        let nazhat = id as u8;
        match self.vid.faza {
            Faza::Ponik { kust, .. } if kust == nazhat => vec![self.polit(kust)],
            _ => {
                // Куст шелестит. Пока он шелестит, новые нажатия молчат.
                let kachaetsya = &mut self.vid.kachaetsya[usize::from(nazhat)];
                if *kachaetsya > 0 {
                    return Vec::new();
                }
                *kachaetsya = KACHANIE;
                let kod = if self.vid.rastsvel[usize::from(nazhat)] {
                    EV_TSVETYOT
                } else {
                    EV_BODRYY
                };
                vec![Event::with(kod, nomer(nazhat))]
            }
        }
    }

    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event> {
        for k in &mut self.vid.kachaetsya {
            *k = k.saturating_sub(1);
        }
        match &mut self.vid.faza {
            Faza::NeNachata | Faza::Konets => return Vec::new(),
            Faza::Pauza { ostalos }
            | Faza::Ponik { ostalos, .. }
            | Faza::Polivaet { ostalos, .. }
            | Faza::Dozhdik { ostalos, .. } => {
                if *ostalos > 1 {
                    *ostalos -= 1;
                    return Vec::new();
                }
            }
        }
        // Отрезок кончился.
        match self.vid.faza {
            Faza::NeNachata | Faza::Konets => Vec::new(),
            Faza::Pauza { .. } => self.ponik(rng),
            Faza::Ponik { kust, sam: true, .. } => vec![self.polit(kust)],
            Faza::Ponik { kust, sam: false, .. } => self.dozhdik(kust),
            Faza::Polivaet { kust, .. } => self.rastsvel(kust, rng),
            Faza::Dozhdik { kust, .. } => {
                self.vid.posledniy = Some(kust);
                self.pauza(0, rng);
                Vec::new()
            }
        }
    }

    fn targets(&self) -> Vec<Target> {
        if matches!(self.vid.faza, Faza::NeNachata | Faza::Konets) {
            return Vec::new();
        }
        mesta(self.vid.kustov)
            .iter()
            .zip(0u8..)
            .filter(|&(_, k)| !self.zanyat(k))
            .map(|(&(cx, cy), k)| Target {
                id: TargetId(u32::from(k)),
                shape: Shape::Circle { cx, cy, r: KUST_R },
                trigger: Trigger::OnTouch,
            })
            .collect()
    }

    fn hint(&self) -> Option<TargetId> {
        match self.vid.faza {
            // К облегчённому кусту енот придёт сам, показывать нечего.
            Faza::Ponik { kust, sam: false, .. } => Some(TargetId(u32::from(kust))),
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
