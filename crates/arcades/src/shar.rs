//! «Полёт на шаре»: ребёнок касается искорки, шар дракончика летит к ней.
//!
//! Искорка одна за раз. Нажатая искорка собирается всегда. Проиграть нельзя:
//! непойманная искорка тихо гаснет, а после трёх погасших подряд следующая
//! сама летит к шару.
//!
//! Все положения в долях точки холста: 256 долей в одной точке.

use crate::muzyka::Muzyka;
use crate::{chisla, NAIBOLSHIY_SCHYOT};
use contract::{codes, Action, Event, Game, Rng, Shape, Status, Target, TargetId, Trigger};

pub const DOLEY: i32 = 256;
pub const ISKRA_ID: TargetId = TargetId(0);
/// Радиус зоны нажатия искорки: круг 200 px.
pub const ISKRA_R: i32 = 100;
/// Где может находиться центр искорки (точки холста).
pub const POLE_X0: i32 = 340;
pub const POLE_X1: i32 = 1580;
pub const POLE_Y0: i32 = 300;
pub const POLE_Y1: i32 = 800;
/// Где шар висит после взлёта.
pub const SHAR_X: i32 = 960;
pub const SHAR_Y: i32 = 620;

pub const EV_START: &str = "shar-start";
pub const EV_VZLETEL: &str = "shar-vzletel";
pub const EV_ISKRA: &str = "iskra-poyavilas";
pub const EV_ISKRA_LEGKAYA: &str = "iskra-legkaya";
pub const EV_LETIT: &str = "shar-letit";
pub const EV_SOBRANA: &str = "iskra-zvon";
pub const EV_GASNET: &str = "iskra-gasnet";
pub const EV_SCHET: &str = "schet";
pub const EV_SADITSYA: &str = "shar-saditsya";
pub const EV_KONETS: &str = codes::FINISHED;
pub const EV_CHISLA_OSHIBKA: &str = "chisla-oshibka";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chisla {
    /// Сколько искорок собрать на ступенях 1, 2, 3.
    pub iskorok: [u32; 3],
    /// Сколько шагов живёт искорка.
    pub zhizn: [u32; 3],
    /// Наибольшая скорость искорки по каждой оси, долей точки за шаг.
    pub skorost: [i32; 3],
    /// За сколько шагов шар долетает до нажатой искорки.
    pub polet: u32,
    /// За сколько шагов облегчённая искорка долетает до шара.
    pub polet_legkoy: u32,
    pub pauza: u32,
    pub vzlet: u32,
    pub posadka: u32,
    pub promahov_do_pomoshchi: u32,
    /// Не ближе этого к шару появляется обычная искорка (точки).
    pub daleko_ot_shara: i32,
    /// Мёртвая зона экрана (разбитое стекло): x, y, ширина, высота в точках.
    /// Нулевая ширина значит, что зоны нет.
    pub mertvaya_zona: [i32; 4],
}

impl Default for Chisla {
    fn default() -> Self {
        Chisla {
            iskorok: [3, 4, 5],
            zhizn: [480, 420, 360],
            skorost: [128, 192, 256],
            polet: 75,
            polet_legkoy: 600,
            pauza: 60,
            vzlet: 120,
            posadka: 120,
            promahov_do_pomoshchi: 3,
            daleko_ot_shara: 300,
            mertvaya_zona: [0, 0, 0, 0],
        }
    }
}

impl Chisla {
    /// Числа из текста. Верные строки приняты всегда; вторым возвращается
    /// первая ошибка, если она была.
    pub fn iz_teksta_s_oshibkoy(tekst: &str) -> (Self, Option<chisla::Oshibka>) {
        let mut c = Chisla::default();
        let itog = chisla::razobrat(tekst, |imya, v| {
            let t = |min, max| chisla::v_predelah(v, min, max);
            match imya {
                "iskorok_1" => c.iskorok[0] = t(1, NAIBOLSHIY_SCHYOT) as u32,
                "iskorok_2" => c.iskorok[1] = t(1, NAIBOLSHIY_SCHYOT) as u32,
                "iskorok_3" => c.iskorok[2] = t(1, NAIBOLSHIY_SCHYOT) as u32,
                "zhizn_1" => c.zhizn[0] = t(60, 3600) as u32,
                "zhizn_2" => c.zhizn[1] = t(60, 3600) as u32,
                "zhizn_3" => c.zhizn[2] = t(60, 3600) as u32,
                "skorost_1" => c.skorost[0] = t(0, 1024),
                "skorost_2" => c.skorost[1] = t(0, 1024),
                "skorost_3" => c.skorost[2] = t(0, 1024),
                "polet" => c.polet = t(1, 600) as u32,
                "polet_legkoy" => c.polet_legkoy = t(60, 1200) as u32,
                "pauza" => c.pauza = t(1, 600) as u32,
                "vzlet" => c.vzlet = t(1, 600) as u32,
                "posadka" => c.posadka = t(1, 600) as u32,
                "promahov_do_pomoshchi" => c.promahov_do_pomoshchi = t(1, 10) as u32,
                "daleko_ot_shara" => c.daleko_ot_shara = t(0, 600),
                "mertvaya_zona_x" => c.mertvaya_zona[0] = t(0, 1920),
                "mertvaya_zona_y" => c.mertvaya_zona[1] = t(0, 1080),
                "mertvaya_zona_w" => c.mertvaya_zona[2] = t(0, 1920),
                "mertvaya_zona_h" => c.mertvaya_zona[3] = t(0, 1080),
                _ => return false,
            }
            true
        });
        let mut oshibka = itog.err();
        // Мёртвая зона задаётся целиком. Зона, которая не оставляет искоркам
        // места, тоже ошибка: без неё игра хотя бы идёт.
        let z = c.mertvaya_zona;
        let nepolnaya = (z[2] > 0) != (z[3] > 0);
        if nepolnaya || (z[2] > 0 && samaya_dalnyaya(&z, SHAR_X, SHAR_Y).is_none()) {
            c.mertvaya_zona = [0, 0, 0, 0];
            oshibka.get_or_insert(chisla::Oshibka {
                stroka: 0,
                tekst: "мёртвая зона задана не целиком или закрывает всё поле".to_string(),
            });
        }
        (c, oshibka)
    }

    pub fn iz_teksta(tekst: &str) -> Result<Self, chisla::Oshibka> {
        match Self::iz_teksta_s_oshibkoy(tekst) {
            (c, None) => Ok(c),
            (_, Some(o)) => Err(o),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SostoyanieIskry {
    /// Плывёт и ждёт нажатия; осталось шагов жизни.
    Plyvet { ostalos: u32 },
    /// Нажата: стоит на месте, шар летит к ней; осталось шагов полёта.
    Nazhata { ostalos: u32 },
    /// Облегчённая: сама летит к шару; осталось шагов полёта.
    LetitKSharu { ostalos: u32 },
}

/// Положение и скорость в долях точки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Iskra {
    pub x: i32,
    pub y: i32,
    pub vx: i32,
    pub vy: i32,
    pub sostoyanie: SostoyanieIskry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faza {
    NeNachata,
    Vzlet(u32),
    Pauza(u32),
    Iskra(Iskra),
    Posadka(u32),
    Konets,
}

/// Где и чем кончилась последняя искорка: показ рисует там вспышку или дымок.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sled {
    pub x: i32,
    pub y: i32,
    pub sobrana: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vid {
    pub faza: Faza,
    /// Полная длина текущего отрезка в шагах: взлёта, паузы, жизни искорки,
    /// полёта или посадки. По ней показ считает долю пройденного.
    pub faza_vsego: u32,
    /// Последняя искорка; `None`, пока ни одна не кончилась.
    pub posledniy: Option<Sled>,
    /// Положение шара в долях точки.
    pub shar_x: i32,
    pub shar_y: i32,
    pub sobrano: u32,
    pub tsel: u32,
    pub promahov_podryad: u32,
    pub pomoshchey: u32,
    pub stupen: u8,
    /// Текущая или последняя искорка облегчённая.
    pub legkaya: bool,
    /// Какой слой музыки звучит.
    pub muzyka: Muzyka,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoletNaShare {
    chisla: Chisla,
    vid: Vid,
}

impl Default for PoletNaShare {
    fn default() -> Self {
        Self::new()
    }
}

/// Сдвиг к цели так, чтобы за `ostalos` шагов прийти точно в неё.
fn k_tseli(otkuda: i32, kuda: i32, ostalos: u32) -> i32 {
    otkuda + (kuda - otkuda) / ostalos.max(1) as i32
}

/// Самая дальняя от точки (ot_x, ot_y) точка поля, где искорка не задевает
/// мёртвую зону. Перебор по сетке с шагом 20 px; `None`, если места нет.
fn samaya_dalnyaya(zona: &[i32; 4], ot_x: i32, ot_y: i32) -> Option<(i32, i32)> {
    let mut luchshaya: Option<(i32, i32, i64)> = None;
    let mut y = POLE_Y0;
    while y <= POLE_Y1 {
        let mut x = POLE_X0;
        while x <= POLE_X1 {
            if !v_zone(zona, x, y) {
                let d2 = i64::from(x - ot_x).pow(2) + i64::from(y - ot_y).pow(2);
                if luchshaya.is_none_or(|l| d2 > l.2) {
                    luchshaya = Some((x, y, d2));
                }
            }
            x += 20;
        }
        y += 20;
    }
    luchshaya.map(|l| (l.0, l.1))
}

fn v_zone(zona: &[i32; 4], x: i32, y: i32) -> bool {
    // Искорка задевает зону, если её круг нажатия пересекает прямоугольник.
    zona[2] > 0
        && zona[3] > 0
        && x + ISKRA_R > zona[0]
        && x - ISKRA_R < zona[0] + zona[2]
        && y + ISKRA_R > zona[1]
        && y - ISKRA_R < zona[1] + zona[3]
}

impl PoletNaShare {
    pub fn new() -> Self {
        PoletNaShare {
            chisla: Chisla::default(),
            vid: Vid {
                faza: Faza::NeNachata,
                faza_vsego: 0,
                posledniy: None,
                shar_x: SHAR_X * DOLEY,
                shar_y: SHAR_Y * DOLEY,
                sobrano: 0,
                tsel: 3,
                promahov_podryad: 0,
                pomoshchey: 0,
                stupen: 1,
                legkaya: false,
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
        // Самая долгая обычная искорка: нажата на последнем шаге жизни.
        let obychnaya = c.pauza + c.zhizn[self.i()] + c.polet;
        // Облегчённая: летит сама, а если её нажали в конце, шар ещё летит к ней.
        let legkaya = c.pauza + c.polet_legkoy + c.polet;
        let na_odnu = c.promahov_do_pomoshchi * obychnaya + legkaya;
        c.vzlet + self.vid.tsel * na_odnu + c.posadka + 1
    }

    fn novaya_iskra(&mut self, rng: &mut dyn Rng) -> Event {
        let c = &self.chisla;
        let (bx, by) = (self.vid.shar_x / DOLEY, self.vid.shar_y / DOLEY);
        if self.vid.promahov_podryad >= c.promahov_do_pomoshchi {
            // Облегчённая появляется сбоку от шара, со стороны середины поля.
            // Если с той стороны мёртвая зона, то с другой стороны, снизу или сверху.
            let k_seredine = if bx <= (POLE_X0 + POLE_X1) / 2 { 250 } else { -250 };
            let mesta = [(k_seredine, 0), (-k_seredine, 0), (0, 250), (0, -250)];
            let v_pole = |(dx, dy): (i32, i32)| {
                (
                    (bx + dx).clamp(POLE_X0, POLE_X1),
                    (by + dy).clamp(POLE_Y0, POLE_Y1),
                )
            };
            let (x, y) = mesta
                .iter()
                .map(|&m| v_pole(m))
                .find(|&(x, y)| !v_zone(&c.mertvaya_zona, x, y))
                .unwrap_or(v_pole(mesta[0]));
            self.vid.pomoshchey += 1;
            self.vid.legkaya = true;
            self.vid.faza_vsego = c.polet_legkoy;
            self.vid.faza = Faza::Iskra(Iskra {
                x: x * DOLEY,
                y: y * DOLEY,
                vx: 0,
                vy: 0,
                sostoyanie: SostoyanieIskry::LetitKSharu {
                    ostalos: c.polet_legkoy,
                },
            });
            return Event::new(EV_ISKRA_LEGKAYA);
        }
        // Обычная: случайное место не ближе заданного к шару и вне мёртвой зоны.
        // Попыток конечное число; если все неудачны, берётся самая дальняя из них.
        let daleko2 = i64::from(c.daleko_ot_shara) * i64::from(c.daleko_ot_shara);
        let mut luchshaya: Option<(i32, i32, i64)> = None;
        for _ in 0..16 {
            let x = POLE_X0 + (rng.next_u32() % (POLE_X1 - POLE_X0 + 1) as u32) as i32;
            let y = POLE_Y0 + (rng.next_u32() % (POLE_Y1 - POLE_Y0 + 1) as u32) as i32;
            if v_zone(&c.mertvaya_zona, x, y) {
                continue;
            }
            let d2 = i64::from(x - bx) * i64::from(x - bx) + i64::from(y - by) * i64::from(y - by);
            if luchshaya.is_none_or(|l| d2 > l.2) {
                luchshaya = Some((x, y, d2));
            }
            if d2 >= daleko2 {
                break;
            }
        }
        // Все попытки попали в мёртвую зону: берём самую дальнюю разрешённую
        // точку поля. Она есть всегда, это проверено при разборе чисел.
        let (mx, my) = match luchshaya {
            Some(l) => (l.0, l.1),
            None => samaya_dalnyaya(&c.mertvaya_zona, bx, by).unwrap_or((POLE_X0, POLE_Y0)),
        };
        let zhizn = c.zhizn[self.i()];
        let v = c.skorost[self.i()];
        let sluchaynaya = |rng: &mut dyn Rng| {
            if v == 0 {
                0
            } else {
                (rng.next_u32() % (2 * v as u32 + 1)) as i32 - v
            }
        };
        let (vx, vy) = (sluchaynaya(rng), sluchaynaya(rng));
        self.vid.faza_vsego = zhizn;
        self.vid.legkaya = false;
        self.vid.faza = Faza::Iskra(Iskra {
            x: mx * DOLEY,
            y: my * DOLEY,
            vx,
            vy,
            sostoyanie: SostoyanieIskry::Plyvet {
                ostalos: c.zhizn[self.i()],
            },
        });
        Event::new(EV_ISKRA)
    }

    fn sobrana(&mut self, x: i32, y: i32) -> Vec<Event> {
        let v = &mut self.vid;
        v.posledniy = Some(Sled { x, y, sobrana: true });
        v.sobrano += 1;
        v.promahov_podryad = 0;
        let mut sobytiya = vec![Event::new(EV_SOBRANA), Event::with(EV_SCHET, v.sobrano as i32)];
        sobytiya.extend(v.muzyka.uspeh(v.legkaya, v.tsel.saturating_sub(v.sobrano)));
        if v.sobrano >= v.tsel {
            v.faza = Faza::Posadka(self.chisla.posadka);
            v.faza_vsego = self.chisla.posadka;
            sobytiya.push(Event::new(EV_SADITSYA));
        } else {
            v.faza = Faza::Pauza(self.chisla.pauza);
            v.faza_vsego = self.chisla.pauza;
        }
        sobytiya
    }

    /// Один шаг плывущей искорки: движение с отражением от краёв поля и от
    /// мёртвой зоны.
    fn plyt(&self, mut s: Iskra) -> Iskra {
        let (x0, x1) = (POLE_X0 * DOLEY, POLE_X1 * DOLEY);
        let (y0, y1) = (POLE_Y0 * DOLEY, POLE_Y1 * DOLEY);
        let mut nx = s.x + s.vx;
        let mut ny = s.y + s.vy;
        if nx < x0 || nx > x1 {
            s.vx = -s.vx;
            nx = s.x + s.vx;
        }
        if ny < y0 || ny > y1 {
            s.vy = -s.vy;
            ny = s.y + s.vy;
        }
        let zona = &self.chisla.mertvaya_zona;
        if v_zone(zona, nx / DOLEY, ny / DOLEY) {
            // В мёртвую зону не заплываем: разворачиваемся и этот шаг стоим.
            s.vx = -s.vx;
            s.vy = -s.vy;
            nx = s.x;
            ny = s.y;
        }
        s.x = nx.clamp(x0, x1);
        s.y = ny.clamp(y0, y1);
        s
    }
}

impl Game for PoletNaShare {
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
        let stupen = stupen.clamp(1, 3);
        let (muzyka, sobytie_muzyki) = Muzyka::nachat(self.chisla.iskorok[(stupen - 1) as usize]);
        self.vid = Vid {
            faza: Faza::Vzlet(self.chisla.vzlet),
            faza_vsego: self.chisla.vzlet,
            posledniy: None,
            shar_x: SHAR_X * DOLEY,
            shar_y: SHAR_Y * DOLEY,
            sobrano: 0,
            tsel: self.chisla.iskorok[(stupen - 1) as usize],
            promahov_podryad: 0,
            pomoshchey: 0,
            stupen,
            legkaya: false,
            muzyka,
        };
        sobytiya.push(Event::new(EV_START));
        sobytiya.push(sobytie_muzyki);
        sobytiya
    }

    fn act(&mut self, a: Action, _rng: &mut dyn Rng) -> Vec<Event> {
        if a != Action::Target(ISKRA_ID) {
            return Vec::new();
        }
        if let Faza::Iskra(mut s) = self.vid.faza {
            if matches!(
                s.sostoyanie,
                SostoyanieIskry::Plyvet { .. } | SostoyanieIskry::LetitKSharu { .. }
            ) {
                s.sostoyanie = SostoyanieIskry::Nazhata {
                    ostalos: self.chisla.polet,
                };
                self.vid.faza = Faza::Iskra(s);
                self.vid.faza_vsego = self.chisla.polet;
                return vec![Event::new(EV_LETIT)];
            }
        }
        Vec::new()
    }

    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event> {
        match self.vid.faza {
            Faza::NeNachata | Faza::Konets => Vec::new(),
            Faza::Vzlet(ostalos) => {
                if ostalos > 1 {
                    self.vid.faza = Faza::Vzlet(ostalos - 1);
                    Vec::new()
                } else {
                    self.vid.faza = Faza::Pauza(self.chisla.pauza);
                    self.vid.faza_vsego = self.chisla.pauza;
                    vec![Event::new(EV_VZLETEL)]
                }
            }
            Faza::Pauza(ostalos) => {
                if ostalos > 1 {
                    self.vid.faza = Faza::Pauza(ostalos - 1);
                    Vec::new()
                } else {
                    vec![self.novaya_iskra(rng)]
                }
            }
            Faza::Posadka(ostalos) => {
                // Шар возвращается на своё место и садится.
                self.vid.shar_x = k_tseli(self.vid.shar_x, SHAR_X * DOLEY, ostalos);
                self.vid.shar_y = k_tseli(self.vid.shar_y, SHAR_Y * DOLEY, ostalos);
                if ostalos > 1 {
                    self.vid.faza = Faza::Posadka(ostalos - 1);
                    Vec::new()
                } else {
                    self.vid.faza = Faza::Konets;
                    vec![Event::new(EV_KONETS)]
                }
            }
            Faza::Iskra(mut s) => match s.sostoyanie {
                SostoyanieIskry::Plyvet { ostalos } => {
                    if ostalos > 1 {
                        s = self.plyt(s);
                        s.sostoyanie = SostoyanieIskry::Plyvet { ostalos: ostalos - 1 };
                        self.vid.faza = Faza::Iskra(s);
                        Vec::new()
                    } else {
                        self.vid.promahov_podryad += 1;
                        self.vid.posledniy = Some(Sled {
                            x: s.x,
                            y: s.y,
                            sobrana: false,
                        });
                        self.vid.faza = Faza::Pauza(self.chisla.pauza);
                        self.vid.faza_vsego = self.chisla.pauza;
                        let mut sobytiya = vec![Event::new(EV_GASNET)];
                        sobytiya.extend(self.vid.muzyka.promah());
                        sobytiya
                    }
                }
                SostoyanieIskry::Nazhata { ostalos } => {
                    self.vid.shar_x = k_tseli(self.vid.shar_x, s.x, ostalos);
                    self.vid.shar_y = k_tseli(self.vid.shar_y, s.y, ostalos);
                    if ostalos > 1 {
                        s.sostoyanie = SostoyanieIskry::Nazhata { ostalos: ostalos - 1 };
                        self.vid.faza = Faza::Iskra(s);
                        Vec::new()
                    } else {
                        self.sobrana(s.x, s.y)
                    }
                }
                SostoyanieIskry::LetitKSharu { ostalos } => {
                    s.x = k_tseli(s.x, self.vid.shar_x, ostalos);
                    s.y = k_tseli(s.y, self.vid.shar_y, ostalos);
                    if ostalos > 1 {
                        s.sostoyanie = SostoyanieIskry::LetitKSharu { ostalos: ostalos - 1 };
                        self.vid.faza = Faza::Iskra(s);
                        Vec::new()
                    } else {
                        self.sobrana(s.x, s.y)
                    }
                }
            },
        }
    }

    fn targets(&self) -> Vec<Target> {
        match self.vid.faza {
            Faza::Iskra(s)
                if matches!(
                    s.sostoyanie,
                    SostoyanieIskry::Plyvet { .. } | SostoyanieIskry::LetitKSharu { .. }
                ) && !v_zone(&self.chisla.mertvaya_zona, s.x / DOLEY, s.y / DOLEY) =>
            {
                vec![Target {
                    id: ISKRA_ID,
                    shape: Shape::Circle {
                        cx: s.x / DOLEY,
                        cy: s.y / DOLEY,
                        r: ISKRA_R,
                    },
                    trigger: Trigger::OnTouch,
                }]
            }
            _ => Vec::new(),
        }
    }

    fn hint(&self) -> Option<TargetId> {
        match self.vid.faza {
            Faza::Iskra(s) if matches!(s.sostoyanie, SostoyanieIskry::Plyvet { .. }) => Some(ISKRA_ID),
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
