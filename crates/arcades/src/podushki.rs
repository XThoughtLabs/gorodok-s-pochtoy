//! «По подушкам в кровать»: ребёнок касается подушки, которая светится, и
//! ленивец медленно перебирается по подушкам к своей кровати.
//!
//! Игра вечерняя и спокойная: промахнуться нельзя, подушка ждёт сколько
//! угодно. Восемь секунд без касаний, и рука показывает на подушку, ещё через
//! восемь ленивец шагает сам. Нажатие на другую подушку ничего не меняет: она
//! переворачивается на месте.

use crate::muzyka::Muzyka;
use crate::{chisla, nomer};
use contract::{codes, Action, Event, Game, Rng, Shape, Status, Target, TargetId, Trigger};

/// Больше подушек на ковёр не помещается.
pub const PODUSHEK: usize = 5;
/// Зона нажатия подушки (точки холста).
pub const PODUSHKA_W: i32 = 240;
pub const PODUSHKA_H: i32 = 160;
/// Сколько шагов подушка переворачивается после нажатия.
pub const KUVYROK: u32 = 48;

/// Середины подушек по порядку: от окна к кровати, вперемежку в два ряда.
pub const MESTA: [(i32, i32); PODUSHEK] = [(480, 950), (670, 750), (860, 950), (1050, 750), (1240, 950)];

pub const EV_START: &str = "podushki-start";
/// Подушка засветилась и ждёт. Число при событии это номер подушки с единицы.
pub const EV_SVETITSYA: &str = "podushka-svetitsya";
pub const EV_IDYOT: &str = "lenivec-idyot";
/// Ленивец не дождался и пошёл сам.
pub const EV_SAM: &str = "lenivec-sam";
pub const EV_NA_PODUSHKE: &str = "na-podushke";
pub const EV_KUVYROK: &str = "podushka-kuvyrok";
pub const EV_SCHET: &str = "schet";
pub const EV_V_KROVAT: &str = "v-krovat";
pub const EV_KONETS: &str = codes::FINISHED;
pub const EV_CHISLA_OSHIBKA: &str = "chisla-oshibka";

/// Числа настройки. Времена в шагах по 1/60 секунды.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Сколько подушек лежит на пути.
    pub podushek: u32,
    /// Сколько ленивец перебирается на следующую подушку на ступенях 1, 2, 3.
    pub perehod: [u32; 3],
    /// Сколько подушка ждёт касания, потом ленивец идёт сам.
    pub sam_cherez: u32,
    /// Сколько ленивец забирается в кровать.
    pub v_krovat: u32,
}

impl Default for Chisla {
    fn default() -> Self {
        Chisla {
            podushek: 5,
            perehod: [130, 110, 90],
            sam_cherez: 960,
            v_krovat: 130,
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
                "podushek" => c.podushek = t(1, PODUSHEK as i32),
                "perehod_1" => c.perehod[0] = t(1, 600),
                "perehod_2" => c.perehod[1] = t(1, 600),
                "perehod_3" => c.perehod[2] = t(1, 600),
                "sam_cherez" => c.sam_cherez = t(60, 3600),
                "v_krovat" => c.v_krovat = t(60, 600),
                _ => return false,
            }
            true
        });
        (c, itog.err())
    }

    pub fn iz_teksta(tekst: &str) -> Result<Self, chisla::Oshibka> {
        match Self::iz_teksta_s_oshibkoy(tekst) {
            (c, None) => Ok(c),
            (_, Some(o)) => Err(o),
        }
    }
}

/// Что происходит сейчас. `podushka` везде от 0, `ostalos` это оставшиеся шаги.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faza {
    NeNachata,
    /// Подушка светится и ждёт касания.
    Zhdyot {
        podushka: u8,
        ostalos: u32,
    },
    /// Ленивец перебирается на подушку.
    Idyot {
        podushka: u8,
        ostalos: u32,
    },
    /// Все подушки пройдены, ленивец забирается в кровать.
    VKrovat {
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
    pub podushek: u32,
    /// Сколько подушек пройдено; на последней из них ленивец и стоит.
    pub sobrano: u32,
    /// Сколько ещё шагов переворачивается каждая подушка.
    pub kuvyrok: [u32; PODUSHEK],
    /// На эту подушку ленивец пошёл сам.
    pub sam: bool,
    pub pomoshchey: u32,
    pub stupen: u8,
    /// Какой слой музыки звучит.
    pub muzyka: Muzyka,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoPodushkam {
    chisla: Chisla,
    vid: Vid,
}

impl Default for PoPodushkam {
    fn default() -> Self {
        Self::new()
    }
}

impl PoPodushkam {
    pub fn new() -> Self {
        PoPodushkam {
            chisla: Chisla::default(),
            vid: Vid {
                faza: Faza::NeNachata,
                faza_vsego: 0,
                podushek: PODUSHEK as u32,
                sobrano: 0,
                kuvyrok: [0; PODUSHEK],
                sam: false,
                pomoshchey: 0,
                stupen: 1,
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
        self.vid.podushek * (c.sam_cherez + c.perehod[self.i()]) + c.v_krovat
    }

    fn nachat_fazu(&mut self, faza: Faza, vsego: u32) {
        self.vid.faza = faza;
        self.vid.faza_vsego = vsego;
    }

    /// Засветилась следующая подушка.
    fn zasvetit(&mut self) -> Event {
        let podushka = self.vid.sobrano as u8;
        let ostalos = self.chisla.sam_cherez;
        self.nachat_fazu(Faza::Zhdyot { podushka, ostalos }, ostalos);
        Event::with(EV_SVETITSYA, nomer(podushka))
    }

    fn idti(&mut self, podushka: u8, sam: bool) -> Event {
        self.vid.sam = sam;
        self.vid.pomoshchey += u32::from(sam);
        // Подушка ложится ровно: сейчас на неё встанут.
        self.vid.kuvyrok[usize::from(podushka)] = 0;
        let ostalos = self.chisla.perehod[self.i()];
        self.nachat_fazu(Faza::Idyot { podushka, ostalos }, ostalos);
        Event::with(if sam { EV_SAM } else { EV_IDYOT }, nomer(podushka))
    }

    fn doshyol(&mut self, podushka: u8) -> Vec<Event> {
        let v = &mut self.vid;
        v.sobrano += 1;
        let mut sobytiya = vec![
            Event::with(EV_NA_PODUSHKE, nomer(podushka)),
            Event::with(EV_SCHET, v.sobrano as i32),
        ];
        sobytiya.extend(v.muzyka.uspeh(v.sam, v.podushek.saturating_sub(v.sobrano)));
        if v.sobrano >= v.podushek {
            let ostalos = self.chisla.v_krovat;
            self.nachat_fazu(Faza::VKrovat { ostalos }, ostalos);
            sobytiya.push(Event::new(EV_V_KROVAT));
        } else {
            sobytiya.push(self.zasvetit());
        }
        sobytiya
    }

    /// Под ленивцем подушка или он уже идёт на неё: её не переворачивают.
    fn zanyata(&self, podushka: u8) -> bool {
        u32::from(podushka) + 1 == self.vid.sobrano
            || matches!(self.vid.faza, Faza::Idyot { podushka: p, .. } if p == podushka)
    }
}

impl Game for PoPodushkam {
    type View = Vid;

    fn start(&mut self, stupen: u8, chisla: &str, _rng: &mut dyn Rng) -> Vec<Event> {
        let mut sobytiya = Vec::new();
        // Плохая строка настройки не ломает игру: верные строки приняты,
        // вместо плохой остаётся встроенное число, а ядро получает событие.
        let (c, oshibka) = Chisla::iz_teksta_s_oshibkoy(chisla);
        if let Some(o) = oshibka {
            sobytiya.push(Event::with(EV_CHISLA_OSHIBKA, o.stroka as i32));
        }
        let (muzyka, sobytie_muzyki) = Muzyka::nachat(c.podushek);
        *self = PoPodushkam::new();
        self.vid.podushek = c.podushek;
        self.vid.stupen = stupen.clamp(1, 3);
        self.vid.muzyka = muzyka;
        self.chisla = c;
        // Первая подушка светится сразу, но звучит в начале только вступление.
        self.zasvetit();
        sobytiya.push(Event::new(EV_START));
        sobytiya.push(sobytie_muzyki);
        sobytiya
    }

    fn act(&mut self, a: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        // Переносить здесь нечего.
        let Action::Target(TargetId(id)) = a else {
            return Vec::new();
        };
        let idyot = !matches!(self.vid.faza, Faza::NeNachata | Faza::Konets);
        if !idyot || id >= self.vid.podushek || self.zanyata(id as u8) {
            return Vec::new();
        }
        let nazhata = id as u8;
        match self.vid.faza {
            Faza::Zhdyot { podushka, .. } if podushka == nazhata => vec![self.idti(podushka, false)],
            _ => {
                // Пока подушка переворачивается, новые нажатия молчат.
                let kuvyrok = &mut self.vid.kuvyrok[usize::from(nazhata)];
                if *kuvyrok > 0 {
                    return Vec::new();
                }
                *kuvyrok = KUVYROK;
                vec![Event::with(EV_KUVYROK, nomer(nazhata))]
            }
        }
    }

    fn step(&mut self, _rng: &mut dyn Rng) -> Vec<Event> {
        for k in &mut self.vid.kuvyrok {
            *k = k.saturating_sub(1);
        }
        match &mut self.vid.faza {
            Faza::NeNachata | Faza::Konets => return Vec::new(),
            Faza::Zhdyot { ostalos, .. } | Faza::Idyot { ostalos, .. } | Faza::VKrovat { ostalos } => {
                if *ostalos > 1 {
                    *ostalos -= 1;
                    return Vec::new();
                }
            }
        }
        // Отрезок кончился.
        match self.vid.faza {
            Faza::NeNachata | Faza::Konets => Vec::new(),
            Faza::Zhdyot { podushka, .. } => vec![self.idti(podushka, true)],
            Faza::Idyot { podushka, .. } => self.doshyol(podushka),
            Faza::VKrovat { .. } => {
                self.vid.kuvyrok = [0; PODUSHEK];
                self.nachat_fazu(Faza::Konets, 0);
                vec![Event::new(EV_KONETS)]
            }
        }
    }

    fn targets(&self) -> Vec<Target> {
        if matches!(self.vid.faza, Faza::NeNachata | Faza::Konets) {
            return Vec::new();
        }
        MESTA
            .iter()
            .zip(0u8..)
            .take(self.vid.podushek as usize)
            .filter(|&(_, k)| !self.zanyata(k))
            .map(|(&(cx, cy), k)| Target {
                id: TargetId(u32::from(k)),
                shape: Shape::Rect {
                    x: cx - PODUSHKA_W / 2,
                    y: cy - PODUSHKA_H / 2,
                    w: PODUSHKA_W,
                    h: PODUSHKA_H,
                },
                trigger: Trigger::OnTouch,
            })
            .collect()
    }

    fn hint(&self) -> Option<TargetId> {
        match self.vid.faza {
            Faza::Zhdyot { podushka, .. } => Some(TargetId(u32::from(podushka))),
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
