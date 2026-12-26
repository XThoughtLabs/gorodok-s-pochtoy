//! «Заведи карусель»: ребёнок нажимает на ключ, с каждым нажатием карусель
//! крутится быстрее и играет музыка.
//!
//! Проиграть нельзя и промахнуться тоже. Без нажатий карусель медленно
//! останавливается; если восемь секунд никто не нажимает, ключ подкручивает
//! ёж. Карусель сделала пять кругов: игра пройдена.

use crate::chisla;
use crate::muzyka::Muzyka;
use contract::{codes, Action, Event, Game, Rng, Shape, Status, Target, TargetId, Trigger};

/// Путь карусели за один круг. Скорость считается в этих же долях за шаг.
pub const KRUG: u32 = 1_000_000;
/// Сколько есть ступеней скорости: у каждой своя нота.
pub const SKOROSTEY: u32 = 5;

/// Единственная цель: заводной ключ.
pub const KLYUCH: TargetId = TargetId(0);
/// Середина и радиус зоны нажатия ключа (точки холста).
pub const KLYUCH_X: i32 = 820;
pub const KLYUCH_Y: i32 = 880;
pub const KLYUCH_R: i32 = 165;

pub const EV_START: &str = "karusel-start";
/// Ключ повернул ребёнок.
pub const EV_KLYUCH: &str = "klyuch-povorot";
/// Ключ повернул ёж.
pub const EV_YOZH: &str = "klyuch-yozh";
/// Карусель разогналась до следующей ступени скорости (число: от 1 до 5).
pub const EV_BYSTREE: &str = "karusel-bystree";
pub const EV_VSTALA: &str = "karusel-vstala";
pub const EV_SCHET: &str = "schet";
pub const EV_KONETS: &str = codes::FINISHED;
pub const EV_CHISLA_OSHIBKA: &str = "chisla-oshibka";

/// Числа настройки. Времена в шагах по 1/60 секунды, скорости в миллионных
/// долях круга за шаг.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Сколько кругов проехать до конца игры.
    pub krugov: u32,
    /// На сколько ускоряет одно нажатие на ступенях 1, 2, 3.
    pub tolchok: [u32; 3],
    /// На сколько ускоряет ёж.
    pub tolchok_yozha: u32,
    pub skorost_ne_bolshe: u32,
    /// Сколько скорости теряется за шаг.
    pub trenie: u32,
    /// Через сколько шагов без нажатий ключ крутит ёж.
    pub yozh_cherez: u32,
}

impl Default for Chisla {
    fn default() -> Self {
        Chisla {
            krugov: 5,
            tolchok: [1200, 1050, 900],
            tolchok_yozha: 2100,
            skorost_ne_bolshe: 3300,
            trenie: 3,
            yozh_cherez: 720,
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
                "krugov" => c.krugov = t(1, crate::NAIBOLSHIY_SCHYOT),
                "tolchok_1" => c.tolchok[0] = t(300, 5000),
                "tolchok_2" => c.tolchok[1] = t(300, 5000),
                "tolchok_3" => c.tolchok[2] = t(300, 5000),
                "tolchok_yozha" => c.tolchok_yozha = t(300, 5000),
                // Быстрее круга за три секунды карусель не крутится: дальше рябит в глазах.
                "skorost_ne_bolshe" => c.skorost_ne_bolshe = t(300, 5500),
                "trenie" => c.trenie = t(1, 10),
                "yozh_cherez" => c.yozh_cherez = t(60, 3600),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faza {
    NeNachata,
    /// Игра идёт: карусель крутится или ждёт, пока её заведут.
    Idyot,
    Konets,
}

/// Всё состояние игры; оно же отдаётся показу.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vid {
    pub faza: Faza,
    /// Сколько карусель проехала с начала игры: [`KRUG`] это один круг.
    pub put: u32,
    /// Сколько проезжает за шаг.
    pub skorost: u32,
    pub skorost_ne_bolshe: u32,
    pub krugov: u32,
    pub sobrano: u32,
    /// Сколько раз повернули ключ, ребёнок и ёж вместе.
    pub povorotov: u32,
    /// Последний раз ключ повернул ёж.
    pub yozh: bool,
    /// Сколько шагов назад ключ повернули.
    pub bez_nazhatiy: u32,
    pub pomoshchey: u32,
    pub stupen: u8,
    /// На этом круге помогал ёж.
    pub krug_s_pomoshchyu: bool,
    /// Какой слой музыки звучит.
    pub muzyka: Muzyka,
}

impl Vid {
    /// Ступень скорости: 0, если карусель стоит, иначе от 1 до [`SKOROSTEY`].
    pub fn uroven_skorosti(&self) -> u32 {
        (self.skorost * SKOROSTEY).div_ceil(self.skorost_ne_bolshe.max(1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZavediKarusel {
    chisla: Chisla,
    vid: Vid,
}

impl Default for ZavediKarusel {
    fn default() -> Self {
        Self::new()
    }
}

impl ZavediKarusel {
    pub fn new() -> Self {
        let chisla = Chisla::default();
        ZavediKarusel {
            vid: Vid {
                faza: Faza::NeNachata,
                put: 0,
                skorost: 0,
                skorost_ne_bolshe: chisla.skorost_ne_bolshe,
                krugov: chisla.krugov,
                sobrano: 0,
                povorotov: 0,
                yozh: false,
                bez_nazhatiy: 0,
                pomoshchey: 0,
                stupen: 1,
                krug_s_pomoshchyu: false,
                muzyka: Muzyka::tishina(),
            },
            chisla,
        }
    }

    pub fn chisla(&self) -> &Chisla {
        &self.chisla
    }

    fn i(&self) -> usize {
        (self.vid.stupen - 1) as usize
    }

    /// Наибольшее число шагов до конца игры при любых действиях.
    ///
    /// Между двумя толчками проходит не больше `yozh_cherez` шагов, и за такой
    /// отрезок карусель проезжает не меньше, чем от одного слабого толчка.
    pub fn predel_shagov(&self) -> u32 {
        let c = &self.chisla;
        let mut skorost = c.tolchok[self.i()].min(c.tolchok_yozha).min(c.skorost_ne_bolshe);
        let mut otrezok = 0u32;
        for _ in 0..c.yozh_cherez {
            skorost = skorost.saturating_sub(c.trenie);
            otrezok += skorost;
        }
        let otrezkov = (c.krugov * KRUG).div_ceil(otrezok.max(1));
        (otrezkov + 1).saturating_mul(c.yozh_cherez)
    }

    /// Ключ повернули: карусель едет быстрее.
    fn povernut(&mut self, yozh: bool) -> Vec<Event> {
        let tolchok = if yozh {
            self.chisla.tolchok_yozha
        } else {
            self.chisla.tolchok[self.i()]
        };
        let v = &mut self.vid;
        let bylo = v.uroven_skorosti();
        v.skorost = (v.skorost + tolchok).min(v.skorost_ne_bolshe);
        v.povorotov += 1;
        v.yozh = yozh;
        v.bez_nazhatiy = 0;
        if yozh {
            v.pomoshchey += 1;
            v.krug_s_pomoshchyu = true;
        }
        let mut sobytiya = vec![Event::new(if yozh { EV_YOZH } else { EV_KLYUCH })];
        let stalo = v.uroven_skorosti();
        if stalo > bylo {
            sobytiya.push(Event::with(EV_BYSTREE, stalo as i32));
        }
        sobytiya
    }

    fn krug_proyden(&mut self) -> Vec<Event> {
        let v = &mut self.vid;
        v.sobrano += 1;
        let mut sobytiya = vec![Event::with(EV_SCHET, v.sobrano as i32)];
        sobytiya.extend(
            v.muzyka
                .uspeh(v.krug_s_pomoshchyu, v.krugov.saturating_sub(v.sobrano)),
        );
        v.krug_s_pomoshchyu = false;
        if v.sobrano >= v.krugov {
            v.faza = Faza::Konets;
            sobytiya.push(Event::new(EV_KONETS));
        }
        sobytiya
    }
}

impl Game for ZavediKarusel {
    type View = Vid;

    fn start(&mut self, stupen: u8, chisla: &str, _rng: &mut dyn Rng) -> Vec<Event> {
        let mut sobytiya = Vec::new();
        // Плохая строка настройки не ломает игру: верные строки приняты,
        // вместо плохой остаётся встроенное число, а ядро получает событие.
        let (c, oshibka) = Chisla::iz_teksta_s_oshibkoy(chisla);
        if let Some(o) = oshibka {
            sobytiya.push(Event::with(EV_CHISLA_OSHIBKA, o.stroka as i32));
        }
        let (muzyka, sobytie_muzyki) = Muzyka::nachat(c.krugov);
        *self = ZavediKarusel::new();
        self.vid.faza = Faza::Idyot;
        self.vid.krugov = c.krugov;
        self.vid.skorost_ne_bolshe = c.skorost_ne_bolshe;
        self.vid.stupen = stupen.clamp(1, 3);
        self.vid.muzyka = muzyka;
        self.chisla = c;
        sobytiya.push(Event::new(EV_START));
        sobytiya.push(sobytie_muzyki);
        sobytiya
    }

    fn act(&mut self, a: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        // Переносить здесь нечего.
        match a {
            Action::Target(KLYUCH) if self.vid.faza == Faza::Idyot => self.povernut(false),
            _ => Vec::new(),
        }
    }

    fn step(&mut self, _rng: &mut dyn Rng) -> Vec<Event> {
        if self.vid.faza != Faza::Idyot {
            return Vec::new();
        }
        let mut sobytiya = Vec::new();
        let v = &mut self.vid;
        v.bez_nazhatiy += 1;
        let ehala = v.skorost > 0;
        v.skorost = v.skorost.saturating_sub(self.chisla.trenie);
        v.put += v.skorost;
        if ehala && v.skorost == 0 {
            sobytiya.push(Event::new(EV_VSTALA));
            sobytiya.extend(v.muzyka.promah());
        }
        if v.put / KRUG > v.sobrano {
            sobytiya.extend(self.krug_proyden());
        }
        if self.vid.faza == Faza::Idyot && self.vid.bez_nazhatiy >= self.chisla.yozh_cherez {
            sobytiya.extend(self.povernut(true));
        }
        sobytiya
    }

    fn targets(&self) -> Vec<Target> {
        if self.vid.faza != Faza::Idyot {
            return Vec::new();
        }
        vec![Target {
            id: KLYUCH,
            shape: Shape::Circle {
                cx: KLYUCH_X,
                cy: KLYUCH_Y,
                r: KLYUCH_R,
            },
            trigger: Trigger::OnTouch,
        }]
    }

    fn hint(&self) -> Option<TargetId> {
        (self.vid.faza == Faza::Idyot).then_some(KLYUCH)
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
