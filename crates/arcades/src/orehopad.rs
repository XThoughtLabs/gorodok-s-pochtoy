//! «Орехопад»: корзинка белки ловит орехи.
//!
//! Ребёнок касается одной из трёх колонок, корзинка переезжает туда. Орех
//! падает один. Проиграть нельзя: пропуск ничего не отнимает, а после трёх
//! пропусков подряд следующий орех падает медленно и следует за корзинкой.
//!
//! Порядок внутри шага (архитектура, раздел 11): действие ребёнка (`act`
//! приходит перед `step`), движение корзинки, падение ореха, проверка
//! поимки, результат.

use crate::muzyka::Muzyka;
use crate::{chisla, nomer, NAIBOLSHIY_SCHYOT};
use contract::{codes, Action, Event, Game, Rng, Shape, Status, Target, TargetId, Trigger};

pub const KOLONOK: u8 = 3;
/// Цели колонок: три прямоугольника с зазором 40 px внутри безопасной области.
pub const KOLONKA_X0: i32 = 260;
pub const KOLONKA_SHAG: i32 = 480;
pub const KOLONKA_W: i32 = 440;
pub const KOLONKA_Y: i32 = 240;
pub const KOLONKA_H: i32 = 840;

// Число при событии о корзинке и орехе это номер колонки, считая с единицы.
pub const EV_START: &str = "orehopad-start";
pub const EV_KORZINKA: &str = "korzinka-edet";
pub const EV_OREH: &str = "oreh-poyavilsya";
pub const EV_OREH_LEGKIY: &str = "oreh-legkiy";
pub const EV_POYMAN: &str = "oreh-tyuk";
pub const EV_MIMO: &str = "oreh-pum";
pub const EV_SCHET: &str = "schet";
pub const EV_KONETS: &str = codes::FINISHED;
pub const EV_CHISLA_OSHIBKA: &str = "chisla-oshibka";

/// Числа настройки. Времена в шагах по 1/60 секунды.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Сколько орехов надо поймать.
    pub tsel: u32,
    /// Время падения обычного ореха на ступенях 1, 2, 3.
    pub padenie: [u32; 3],
    /// Время падения облегчённого ореха.
    pub padenie_legkoe: u32,
    /// Пауза между орехами.
    pub pauza: u32,
    /// После скольких пропусков подряд приходит помощь.
    pub promahov_do_pomoshchi: u32,
}

impl Default for Chisla {
    fn default() -> Self {
        Chisla {
            tsel: 5,
            padenie: [240, 192, 156],
            padenie_legkoe: 360,
            pauza: 60,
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
                "tsel" => c.tsel = t(1, NAIBOLSHIY_SCHYOT),
                "padenie_1" => c.padenie[0] = t(30, 1200),
                "padenie_2" => c.padenie[1] = t(30, 1200),
                "padenie_3" => c.padenie[2] = t(30, 1200),
                "padenie_legkoe" => c.padenie_legkoe = t(30, 1200),
                "pauza" => c.pauza = t(1, 600),
                "promahov_do_pomoshchi" => c.promahov_do_pomoshchi = t(1, 10),
                _ => return false,
            }
            true
        });
        // Облегчённый орех не бывает быстрее обычного ни на одной ступени.
        let samoe_dolgoe = c.padenie.iter().copied().max().unwrap_or(0);
        c.padenie_legkoe = c.padenie_legkoe.max(samoe_dolgoe);
        (c, itog.err())
    }

    pub fn iz_teksta(tekst: &str) -> Result<Self, chisla::Oshibka> {
        match Self::iz_teksta_s_oshibkoy(tekst) {
            (c, None) => Ok(c),
            (_, Some(o)) => Err(o),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oreh {
    pub kolonka: u8,
    /// Сколько шагов орех уже падает.
    pub proshlo: u32,
    /// За сколько шагов он долетит до линии корзинки.
    pub vsego: u32,
    /// Облегчённый: следует за корзинкой и ловится всегда.
    pub legkiy: bool,
    /// Вид ореха, 0..4. На правила не влияет.
    pub vid: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faza {
    NeNachata,
    /// Пауза перед следующим орехом, осталось шагов.
    Pauza(u32),
    Padaet(Oreh),
    Konets,
}

/// Чем кончился последний орех: показ рисует по нему орех в корзинке или
/// в траве, пока идёт пауза.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ishod {
    pub kolonka: u8,
    pub poyman: bool,
    pub vid: u8,
}

/// Всё состояние игры; оно же отдаётся показу.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vid {
    pub faza: Faza,
    /// Полная длина текущей паузы в шагах (у ореха она в `Oreh::vsego`).
    pub pauza_vsego: u32,
    /// Последний долетевший орех; `None`, пока ни один не долетел.
    pub posledniy: Option<Ishod>,
    pub korzinka: u8,
    pub poymano: u32,
    pub tsel: u32,
    pub promahov_podryad: u32,
    pub pomoshchey: u32,
    pub orehov_bylo: u32,
    pub stupen: u8,
    /// Какой слой музыки звучит.
    pub muzyka: Muzyka,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orehopad {
    chisla: Chisla,
    vid: Vid,
}

impl Default for Orehopad {
    fn default() -> Self {
        Self::new()
    }
}

impl Orehopad {
    pub fn new() -> Self {
        Orehopad {
            chisla: Chisla::default(),
            vid: Vid {
                faza: Faza::NeNachata,
                pauza_vsego: 0,
                posledniy: None,
                korzinka: 1,
                poymano: 0,
                tsel: 5,
                promahov_podryad: 0,
                pomoshchey: 0,
                orehov_bylo: 0,
                stupen: 1,
                muzyka: Muzyka::tishina(),
            },
        }
    }

    pub fn chisla(&self) -> &Chisla {
        &self.chisla
    }

    /// Наибольшее число шагов до конца игры при любых действиях.
    /// На каждый пойманный орех приходится не больше `promahov` пропусков
    /// и один облегчённый орех, который ловится всегда.
    pub fn predel_shagov(&self) -> u32 {
        let c = &self.chisla;
        let obychnoe = c.padenie[(self.vid.stupen - 1) as usize];
        let na_odin = c.promahov_do_pomoshchi * (c.pauza + obychnoe) + c.pauza + c.padenie_legkoe;
        self.vid.tsel * na_odin + 1
    }

    fn novyy_oreh(&mut self, rng: &mut dyn Rng) -> Event {
        let v = &mut self.vid;
        let legkiy = v.promahov_podryad >= self.chisla.promahov_do_pomoshchi;
        // Случайных чисел берётся поровну на каждый орех, нужны они или нет:
        // так помощь не сдвигает жребий следующих орехов.
        let (zhrebiy_kolonki, zhrebiy_vida) = (rng.next_u32(), rng.next_u32());
        let kolonka = if legkiy || v.orehov_bylo == 0 {
            // Первый орех и облегчённый орех падают туда, где стоит корзинка.
            v.korzinka
        } else if v.stupen == 1 {
            // Ступень 1: в колонке корзинки или в соседней.
            let lo = v.korzinka.saturating_sub(1);
            let hi = (v.korzinka + 1).min(KOLONOK - 1);
            lo + (zhrebiy_kolonki % u32::from(hi - lo + 1)) as u8
        } else {
            (zhrebiy_kolonki % u32::from(KOLONOK)) as u8
        };
        let vid = if v.stupen >= 3 {
            (zhrebiy_vida % 4) as u8
        } else {
            0
        };
        let vsego = if legkiy {
            v.pomoshchey += 1;
            self.chisla.padenie_legkoe
        } else {
            self.chisla.padenie[(v.stupen - 1) as usize]
        };
        v.orehov_bylo += 1;
        v.faza = Faza::Padaet(Oreh {
            kolonka,
            proshlo: 0,
            vsego,
            legkiy,
            vid,
        });
        Event::with(if legkiy { EV_OREH_LEGKIY } else { EV_OREH }, nomer(kolonka))
    }
}

impl Game for Orehopad {
    type View = Vid;

    fn start(&mut self, stupen: u8, chisla: &str, _rng: &mut dyn Rng) -> Vec<Event> {
        let mut sobytiya = Vec::new();
        // Плохая строка настройки не ломает игру: верные строки приняты,
        // вместо плохой остаётся встроенное число, а ядро получает событие.
        let (c, oshibka) = Chisla::iz_teksta_s_oshibkoy(chisla);
        if let Some(o) = oshibka {
            sobytiya.push(Event::with(EV_CHISLA_OSHIBKA, o.stroka as i32));
        }
        self.chisla = c;
        let (muzyka, sobytie_muzyki) = Muzyka::nachat(self.chisla.tsel);
        self.vid = Vid {
            faza: Faza::Pauza(self.chisla.pauza),
            pauza_vsego: self.chisla.pauza,
            posledniy: None,
            korzinka: 1,
            poymano: 0,
            tsel: self.chisla.tsel,
            promahov_podryad: 0,
            pomoshchey: 0,
            orehov_bylo: 0,
            stupen: stupen.clamp(1, 3),
            muzyka,
        };
        sobytiya.push(Event::new(EV_START));
        sobytiya.push(sobytie_muzyki);
        sobytiya
    }

    fn act(&mut self, a: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        // Переносить здесь нечего: перенос с цели на цель не действие этой игры.
        let Action::Target(TargetId(id)) = a else {
            return Vec::new();
        };
        let idyot = matches!(self.vid.faza, Faza::Pauza(_) | Faza::Padaet(_));
        if !idyot || id >= u32::from(KOLONOK) {
            return Vec::new();
        }
        let kolonka = id as u8;
        if kolonka == self.vid.korzinka {
            return Vec::new();
        }
        self.vid.korzinka = kolonka;
        vec![Event::with(EV_KORZINKA, nomer(kolonka))]
    }

    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event> {
        match self.vid.faza {
            Faza::NeNachata | Faza::Konets => Vec::new(),
            Faza::Pauza(ostalos) => {
                if ostalos > 1 {
                    self.vid.faza = Faza::Pauza(ostalos - 1);
                    Vec::new()
                } else {
                    vec![self.novyy_oreh(rng)]
                }
            }
            Faza::Padaet(mut oreh) => {
                // Корзинка уже стоит там, куда её послало действие этого шага.
                if oreh.legkiy {
                    oreh.kolonka = self.vid.korzinka;
                }
                oreh.proshlo += 1;
                if oreh.proshlo < oreh.vsego {
                    self.vid.faza = Faza::Padaet(oreh);
                    return Vec::new();
                }
                let v = &mut self.vid;
                let poyman = oreh.kolonka == v.korzinka;
                v.posledniy = Some(Ishod {
                    kolonka: oreh.kolonka,
                    poyman,
                    vid: oreh.vid,
                });
                if poyman {
                    v.poymano += 1;
                    v.promahov_podryad = 0;
                    let mut sobytiya = vec![
                        Event::with(EV_POYMAN, nomer(oreh.kolonka)),
                        Event::with(EV_SCHET, v.poymano as i32),
                    ];
                    sobytiya.extend(v.muzyka.uspeh(oreh.legkiy, v.tsel.saturating_sub(v.poymano)));
                    if v.poymano >= v.tsel {
                        v.faza = Faza::Konets;
                        sobytiya.push(Event::new(EV_KONETS));
                    } else {
                        v.faza = Faza::Pauza(self.chisla.pauza);
                    }
                    sobytiya
                } else {
                    v.promahov_podryad += 1;
                    v.faza = Faza::Pauza(self.chisla.pauza);
                    let mut sobytiya = vec![Event::with(EV_MIMO, nomer(oreh.kolonka))];
                    sobytiya.extend(v.muzyka.promah());
                    sobytiya
                }
            }
        }
    }

    fn targets(&self) -> Vec<Target> {
        if !matches!(self.vid.faza, Faza::Pauza(_) | Faza::Padaet(_)) {
            return Vec::new();
        }
        (0..KOLONOK)
            .map(|k| Target {
                id: TargetId(u32::from(k)),
                shape: Shape::Rect {
                    x: KOLONKA_X0 + KOLONKA_SHAG * i32::from(k),
                    y: KOLONKA_Y,
                    w: KOLONKA_W,
                    h: KOLONKA_H,
                },
                trigger: Trigger::OnTouch,
            })
            .collect()
    }

    fn hint(&self) -> Option<TargetId> {
        match self.vid.faza {
            // Облегчённый орех сам придёт в корзинку, показывать нечего.
            Faza::Padaet(o) if !o.legkiy && o.kolonka != self.vid.korzinka => {
                Some(TargetId(u32::from(o.kolonka)))
            }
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
