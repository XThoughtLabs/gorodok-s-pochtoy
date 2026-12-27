//! Мини-игры со второй по шестую в каждом домике: тридцать игр на десяти видах правил.
//!
//! Вид правил это одно занятие: протри, поймай, найди тень. У каждого вида три игры в
//! разных домиках, они отличаются картинками, словами и числами из [`nabor`].
//!
//! Проиграть нельзя, и сама собой игра не кончается: она ждёт ребёнка сколько угодно.
//! После двух ошибок подряд показывает ответ.
//!
//! Два вида игр (протри и дорожка) идут за пальцем, а в двух предмет можно нести. Поэтому
//! кроме [`Game`] у игры есть [`Mini::palets`]: где сейчас палец, каждый шаг.

pub mod dorozhka;
pub mod kartinka;
pub mod nabor;
pub mod pary;
pub mod povtori;
pub mod poymay;
pub mod protri;
pub mod razlozhi;
pub mod robot;
pub mod schet;
pub mod uzor;
pub mod vyberi;

use crate::muzyka::Muzyka;
use contract::{codes, Action, Event, Game, Rng, Shape, Status, Target, TargetId, Trigger};
use nabor::Nastroyka;
pub use nabor::{Igra, IGRY};

pub const EV_START: &str = "mini-start";
/// Верное действие.
pub const EV_VERNO: &str = "mini-verno";
/// Не то: предмет вернулся, карточка качнулась.
pub const EV_MIMO: &str = "mini-mimo";
/// Предмет взят, карточка открыта.
pub const EV_VZYAL: &str = "mini-vzyal";
/// Предмет вернулся сам, карточки закрылись.
pub const EV_OTKAT: &str = "mini-otkat";
/// Счёт вслух, число при событии.
pub const EV_SCHET: &str = "mini-schet";
/// Нота предмета, число при событии: номер предмета с единицы.
pub const EV_NOTA: &str = "mini-nota";
/// Палец трёт или ведёт.
pub const EV_VEDYOT: &str = "mini-vedyot";
/// Игра показывает, что повторить.
pub const EV_SMOTRI: &str = "mini-smotri";
/// Пройден кон, число при событии: который.
pub const EV_KON: &str = "mini-kon";
/// Две ошибки подряд: игра подсказывает.
pub const EV_POMOSHCH: &str = "mini-pomoshch";
pub const EV_KONETS: &str = codes::FINISHED;

/// Вся поляна игры как одна цель: на ней начинается движение, за которым игра идёт.
/// Номер тот же, что у земли на площади: палец, который на ней просто лежит, уступает новому.
pub const POLYANA: TargetId = TargetId(99);

/// Середина поля игры по ширине: справа от него стоит хозяин.
pub const POLE_X: i32 = 815;

/// Столько шагов игра показывает новый кон, прежде чем слушать.
const VSTUPLENIE: u32 = 30;
/// Столько шагов радуется каждому кону.
pub const RADOST: u32 = 120;
/// Столько ошибок подряд до помощи. Узоры самые трудные, там помощь сразу.
const OSHIBOK_DO_POMOSHCHI: u8 = 2;
const V_UZORE: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faza {
    NeNachata,
    /// Кон разложен, игра ещё не слушает. Число: сколько шагов осталось.
    Vstuplenie(u32),
    Idyot,
    /// Кон пройден.
    Radost(u32),
    Konets,
}

/// Ход игры, общий для всех видов.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hod {
    /// Который кон идёт, с нуля.
    pub kon: u8,
    pub konov: u8,
    pub faza: Faza,
    pub muzyka: Muzyka,
    /// Ошибок с последнего верного действия.
    pub oshibok: u8,
    /// После скольких приходит помощь.
    do_pomoshchi: u8,
    pub pomoshchey: u32,
}

impl Hod {
    pub fn idyot(&self) -> bool {
        self.faza == Faza::Idyot
    }

    /// Пора ли показывать ответ.
    pub fn pomoshch(&self) -> bool {
        self.oshibok >= self.do_pomoshchi
    }

    /// Который это кон из трёх ступеней трудности, даже если конов больше.
    pub fn v_kone<T: Copy>(&self, znacheniya: &[T]) -> T {
        znacheniya[usize::from(self.kon).min(znacheniya.len() - 1)]
    }
}

/// То, чем пользуются правила вида, пока делают ход.
pub struct Stol<'a> {
    pub hod: &'a mut Hod,
    pub rng: &'a mut dyn Rng,
    pub sobytiya: &'a mut Vec<Event>,
}

impl Stol<'_> {
    pub fn sobytie(&mut self, kod: &'static str) {
        self.sobytiya.push(Event::new(kod));
    }

    pub fn sobytie_s(&mut self, kod: &'static str, chislo: i32) {
        self.sobytiya.push(Event::with(kod, chislo));
    }

    pub fn verno(&mut self) {
        let s_pomoshchyu = self.hod.pomoshch();
        self.hod.oshibok = 0;
        self.sobytie(EV_VERNO);
        // «Почти готово» звучит весь последний кон.
        let ostalos = if self.hod.kon + 1 >= self.hod.konov { 1 } else { 9 };
        let muzyka = self.hod.muzyka.uspeh(s_pomoshchyu, ostalos);
        self.sobytiya.extend(muzyka);
    }

    pub fn mimo(&mut self) {
        self.sobytie(EV_MIMO);
        self.oshibka();
    }

    /// Ошибка без звука промаха.
    pub fn oshibka(&mut self) {
        self.hod.oshibok = self.hod.oshibok.saturating_add(1);
        let muzyka = self.hod.muzyka.promah();
        self.sobytiya.extend(muzyka);
        if self.hod.oshibok == self.hod.do_pomoshchi {
            self.hod.pomoshchey += 1;
            self.sobytie(EV_POMOSHCH);
        }
    }

    pub fn kon_proyden(&mut self) {
        self.hod.faza = Faza::Radost(RADOST);
        self.sobytie_s(EV_KON, i32::from(self.hod.kon) + 1);
    }

    /// Перемешивает как колоду.
    pub fn peremeshat<T>(&mut self, spisok: &mut [T]) {
        for i in (1..spisok.len()).rev() {
            let j = self.rng.below(i as u32 + 1) as usize;
            spisok.swap(i, j);
        }
    }

    pub fn sluchay(&mut self, skolko: u8) -> u8 {
        self.rng.below(u32::from(skolko)) as u8
    }
}

/// Правила одного вида.
pub(crate) trait Pravila {
    /// Раздаёт кон `s.hod.kon`.
    fn razdat(&mut self, s: &mut Stol);
    /// Действие ребёнка. Приходит, только пока кон идёт.
    fn deystvie(&mut self, a: Action, s: &mut Stol);
    /// Где палец; `None`, если его нет. Приходит, только пока кон идёт.
    fn palets(&mut self, _gde: Option<(i32, i32)>, _s: &mut Stol) {}
    /// Шаг времени, в любой фазе от начала до конца.
    fn shag(&mut self, _s: &mut Stol) {}
    /// Цели, пока кон идёт.
    fn tseli(&self, hod: &Hod) -> Vec<Target>;
    /// Что нажать сейчас.
    fn podskazka(&self, hod: &Hod) -> Option<TargetId>;
    /// Дорога руки подсказки. Пусто: рука нажимает на цель из `podskazka`.
    fn ruka(&self) -> Vec<(i32, i32)> {
        Vec::new()
    }
}

/// Поле игры: у каждого вида своё.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pole {
    Protri(protri::Protri),
    Poymay(poymay::Poymay),
    Vyberi(vyberi::Vyberi),
    Razlozhi(razlozhi::Razlozhi),
    Pary(pary::Pary),
    Kartinka(kartinka::Kartinka),
    Uzor(uzor::Uzor),
    Schet(schet::Schet),
    Povtori(povtori::Povtori),
    Dorozhka(dorozhka::Dorozhka),
}

macro_rules! lyuboe {
    ($pole:expr, $p:ident => $chto:expr) => {
        match $pole {
            Pole::Protri($p) => $chto,
            Pole::Poymay($p) => $chto,
            Pole::Vyberi($p) => $chto,
            Pole::Razlozhi($p) => $chto,
            Pole::Pary($p) => $chto,
            Pole::Kartinka($p) => $chto,
            Pole::Uzor($p) => $chto,
            Pole::Schet($p) => $chto,
            Pole::Povtori($p) => $chto,
            Pole::Dorozhka($p) => $chto,
        }
    };
}

impl Pole {
    fn novoe(n: &Nastroyka) -> (Pole, u8) {
        match n {
            Nastroyka::Protri(c) => (Pole::Protri(protri::Protri::new(c)), 3),
            Nastroyka::Poymay(c) => (Pole::Poymay(poymay::Poymay::new(c)), 3),
            Nastroyka::Vyberi(c) => (Pole::Vyberi(vyberi::Vyberi::new(c)), 3),
            Nastroyka::Razlozhi => (Pole::Razlozhi(razlozhi::Razlozhi::new()), 3),
            Nastroyka::Pary => (Pole::Pary(pary::Pary::new()), 3),
            Nastroyka::Kartinka => (Pole::Kartinka(kartinka::Kartinka::new()), 3),
            Nastroyka::Uzor => (Pole::Uzor(uzor::Uzor::new()), 3),
            Nastroyka::Schet(c) => (Pole::Schet(schet::Schet::new(c)), schet::KONOV),
            Nastroyka::Povtori(c) => (Pole::Povtori(povtori::Povtori::new(c)), povtori::KONOV),
            Nastroyka::Dorozhka(c) => (Pole::Dorozhka(dorozhka::Dorozhka::new(c)), 3),
        }
    }

    fn pravila(&self) -> &dyn Pravila {
        lyuboe!(self, p => p)
    }

    fn pravila_mut(&mut self) -> &mut dyn Pravila {
        lyuboe!(self, p => p)
    }
}

/// Одна мини-игра.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mini {
    pub igra: &'static Igra,
    pub hod: Hod,
    pub pole: Pole,
}

impl Mini {
    pub fn new(igra: &'static Igra) -> Self {
        let (pole, konov) = Pole::novoe(&igra.nastroyka);
        let (muzyka, _) = Muzyka::nachat(u32::from(konov));
        Mini {
            igra,
            hod: Hod {
                kon: 0,
                konov,
                faza: Faza::NeNachata,
                muzyka,
                oshibok: 0,
                do_pomoshchi: match igra.nastroyka {
                    Nastroyka::Uzor => V_UZORE,
                    _ => OSHIBOK_DO_POMOSHCHI,
                },
                pomoshchey: 0,
            },
            pole,
        }
    }

    /// Делает ход правилами вида и собирает события.
    fn hod(&mut self, rng: &mut dyn Rng, delo: impl FnOnce(&mut dyn Pravila, &mut Stol)) -> Vec<Event> {
        let mut sobytiya = Vec::new();
        let mut stol = Stol {
            hod: &mut self.hod,
            rng,
            sobytiya: &mut sobytiya,
        };
        delo(self.pole.pravila_mut(), &mut stol);
        sobytiya
    }

    /// Где сейчас палец, который держит жест: точка холста. Вызывать каждый шаг перед
    /// [`Game::step`].
    pub fn palets(&mut self, gde: Option<(i32, i32)>, rng: &mut dyn Rng) -> Vec<Event> {
        if !self.hod.idyot() {
            return Vec::new();
        }
        self.hod(rng, |p, s| p.palets(gde, s))
    }

    /// Дорога, по которой рука подсказки ведёт палец. Из одной точки: просто нажимает.
    pub fn ruka(&self) -> Vec<(i32, i32)> {
        if !self.hod.idyot() {
            return Vec::new();
        }
        let doroga = self.pole.pravila().ruka();
        if !doroga.is_empty() {
            return doroga;
        }
        let Some(id) = self.hint() else {
            return Vec::new();
        };
        let tseli = self.targets();
        tseli
            .iter()
            .find(|t| t.id == id)
            .map(|t| vec![seredina(&t.shape)])
            .unwrap_or_default()
    }
}

/// Середина цели.
pub fn seredina(f: &Shape) -> (i32, i32) {
    let (x, y, w, h) = f.bounds();
    (x + w / 2, y + h / 2)
}

/// Прямоугольная цель серединой в точке.
fn tsel(id: u32, (x, y): (i32, i32), (w, h): (i32, i32), trigger: Trigger) -> Target {
    Target {
        id: TargetId(id),
        shape: Shape::Rect {
            x: x - w / 2,
            y: y - h / 2,
            w,
            h,
        },
        trigger,
    }
}

fn polyana() -> Target {
    Target {
        id: POLYANA,
        shape: contract::MEADOW,
        trigger: Trigger::OnRelease,
    }
}

/// Середины `n` мест в ряд с шагом `shag`, середина ряда посередине поля.
pub fn v_ryad(i: usize, n: usize, shag: i32) -> i32 {
    POLE_X - shag * (n as i32 - 1) / 2 + shag * i as i32
}

/// Плавное качание от `-razmah` до `razmah` в целых числах: дуги парабол вместо синуса.
pub fn volna(vremya: u32, period: u32, razmah: i32) -> i32 {
    let pol = i64::from(period / 2).max(1);
    let t = i64::from(vremya % period.max(2));
    let x = t % pol;
    let vysota = i64::from(razmah) * 4 * x * (pol - x) / (pol * pol);
    let znak = if t < pol { 1 } else { -1 };
    (znak * vysota) as i32
}

impl Mini {
    /// В этой игре пальцем трут или ведут, а не нажимают.
    fn vedut_palets(&self) -> bool {
        matches!(self.pole, Pole::Protri(_) | Pole::Dorozhka(_))
    }

    /// Ждёт ли игра ребёнка. В «поймай» ждёт, даже пока ловить нечего: иначе тишина
    /// начиналась бы заново с каждым листком и помощь опаздывала.
    pub fn zhdyot(&self) -> bool {
        self.hod.idyot() && (matches!(self.pole, Pole::Poymay(_)) || self.hint().is_some())
    }
}

impl Game for Mini {
    type View = Mini;

    /// Ступень тут не нужна: трудность растёт от кона к кону.
    fn start(&mut self, _stupen: u8, _chisla: &str, rng: &mut dyn Rng) -> Vec<Event> {
        *self = Mini::new(self.igra);
        let (muzyka, uroven) = Muzyka::nachat(u32::from(self.hod.konov));
        self.hod.muzyka = muzyka;
        self.hod.faza = Faza::Vstuplenie(VSTUPLENIE);
        let mut sobytiya = vec![Event::new(EV_START), uroven];
        sobytiya.extend(self.hod(rng, |p, s| p.razdat(s)));
        sobytiya
    }

    fn act(&mut self, a: Action, rng: &mut dyn Rng) -> Vec<Event> {
        if !self.hod.idyot() {
            return Vec::new();
        }
        self.hod(rng, |p, s| p.deystvie(a, s))
    }

    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event> {
        match &mut self.hod.faza {
            Faza::NeNachata | Faza::Konets => return Vec::new(),
            Faza::Vstuplenie(n) | Faza::Radost(n) if *n > 1 => *n -= 1,
            Faza::Vstuplenie(_) => self.hod.faza = Faza::Idyot,
            Faza::Radost(_) if self.hod.kon + 1 >= self.hod.konov => {
                self.hod.faza = Faza::Konets;
                return vec![Event::new(EV_KONETS)];
            }
            Faza::Radost(_) => {
                self.hod.kon += 1;
                self.hod.oshibok = 0;
                self.hod.faza = Faza::Vstuplenie(VSTUPLENIE);
                return self.hod(rng, |p, s| p.razdat(s));
            }
            Faza::Idyot => {}
        }
        self.hod(rng, |p, s| p.shag(s))
    }

    fn targets(&self) -> Vec<Target> {
        match self.hod.faza {
            Faza::Idyot => self.pole.pravila().tseli(&self.hod),
            // Палец ложится и раньше, чем игра начнёт слушать, и остаётся лежать между
            // конами. Поле его принимает, иначе он ничего не вёл бы, пока его не поднимут.
            Faza::Vstuplenie(_) | Faza::Radost(_) if self.vedut_palets() => vec![polyana()],
            _ => Vec::new(),
        }
    }

    fn hint(&self) -> Option<TargetId> {
        if !self.hod.idyot() {
            return None;
        }
        self.pole.pravila().podskazka(&self.hod)
    }

    fn view(&self) -> &Mini {
        self
    }

    fn status(&self) -> Status {
        match self.hod.faza {
            Faza::Konets => Status::Finished {
                hints_after_misses: self.hod.pomoshchey,
            },
            _ => Status::Running,
        }
    }
}
