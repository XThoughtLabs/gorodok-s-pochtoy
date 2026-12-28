//! «Поймай»: листья падают, пузыри поднимаются, светлячки кружат. Нажал, и он пойман.
//!
//! Все летят медленно и по своим дорожкам, поэтому цели никогда не слипаются. Кто улетел,
//! за тем прилетит другой, и он будет ещё медленнее.

use super::{volna, Hod, Pravila, Stol};
use contract::{gap, Action, Shape, Target, TargetId, Trigger, MIN_GAP};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Polyot {
    /// Падает сверху.
    Vniz,
    /// Поднимается снизу.
    Vverh,
    /// Кружит у своего места, пока не поймают.
    Kruzhit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chisla {
    pub polyot: Polyot,
    /// Сколько разных картинок.
    pub vidov: u8,
}

/// Сколько поймать в каждом коне и сколько летает сразу.
pub const NADO: [u32; 3] = [5, 7, 9];
const SRAZU: [usize; 3] = [3, 3, 4];
/// Точек за секунду.
const SKOROST: [i32; 3] = [95, 110, 125];
/// На столько медленнее после каждого, кто улетел.
const MEDLENNEE: i32 = 15;
const SAMAYA_MALAYA: i32 = 60;

/// Радиус цели.
pub const R: i32 = 95;
/// Дорожки листьев и пузырей и общее качание от ветра.
const DOROZHKI: [i32; 5] = [400, 640, 880, 1120, 1360];
const KACHAET: i32 = 38;
/// Где появляется лист и где он ложится на землю; у пузырей наоборот.
const VERH: i32 = -110;
pub const NIZ: i32 = 960;
/// Выше этого места нажать ещё нельзя: наверху кнопка «назад».
const NAZHIMAT_OT: i32 = 200;
/// Места светлячков: четыре столбца, две строки.
const STOLBTSY: [i32; 4] = [375, 690, 1005, 1320];
const STROKI: [i32; 2] = [340, 680];

/// Столько шагов пойманный летит к хозяину.
pub const LETIT_K_HOZYAINU: u32 = 36;
/// Столько шагов лист лежит на земле, пузырь лопается.
pub const UHODIT: u32 = 50;
/// Между появлениями.
const PAUZA: u32 = 45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sudba {
    Letit,
    Poyman(u32),
    Uletel(u32),
}

/// Один летающий предмет.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letun {
    pub nomer: u32,
    pub vid: u8,
    pub dorozhka: u8,
    /// Сколько он пролетел, в сотых точки; у светлячка возраст в шагах.
    put: i32,
    skorost: i32,
    pub vozrast: u32,
    pub sudba: Sudba,
    /// Где он сейчас.
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Poymay {
    pub chisla: Chisla,
    pub letuny: Vec<Letun>,
    pub poymano: u32,
    pub nado: u32,
    uletelo: i32,
    nomer: u32,
    do_novogo: u32,
    chasy: u32,
    posledniy: Option<u8>,
}

impl Poymay {
    pub fn new(c: &Chisla) -> Self {
        Poymay {
            chisla: *c,
            letuny: Vec::new(),
            poymano: 0,
            nado: NADO[0],
            uletelo: 0,
            nomer: 0,
            do_novogo: 0,
            chasy: 0,
            posledniy: None,
        }
    }

    fn mesto(&self, l: &Letun) -> (i32, i32) {
        let d = usize::from(l.dorozhka);
        let veter = volna(self.chasy, 360, KACHAET);
        match self.chisla.polyot {
            Polyot::Vniz => (DOROZHKI[d] + veter, VERH + l.put / 100),
            Polyot::Vverh => (DOROZHKI[d] + veter, NIZ - l.put / 100),
            Polyot::Kruzhit => {
                let t = l.vozrast + 90 * u32::from(l.dorozhka);
                (
                    STOLBTSY[d % 4] + volna(t, 480, 42),
                    STROKI[d / 4] + volna(t + 100, 340, 46),
                )
            }
        }
    }

    fn novyy(&mut self, s: &mut Stol) {
        let dorozhek = match self.chisla.polyot {
            Polyot::Kruzhit => STOLBTSY.len() * STROKI.len(),
            _ => DOROZHKI.len(),
        } as u8;
        let zanyata = |d: u8| self.letuny.iter().any(|l| l.dorozhka == d);
        let svobodnye: Vec<u8> = (0..dorozhek)
            .filter(|&d| !zanyata(d) && Some(d) != self.posledniy)
            .collect();
        if svobodnye.is_empty() {
            return;
        }
        let dorozhka = svobodnye[s.rng.below(svobodnye.len() as u32) as usize];
        let skorost = (s.hod.v_kone(&SKOROST) - MEDLENNEE * self.uletelo).max(SAMAYA_MALAYA);
        self.nomer += 1;
        self.posledniy = Some(dorozhka);
        self.do_novogo = PAUZA;
        let mut letun = Letun {
            nomer: self.nomer,
            vid: s.sluchay(self.chisla.vidov),
            dorozhka,
            put: 0,
            skorost,
            vozrast: 0,
            sudba: Sudba::Letit,
            x: 0,
            y: 0,
        };
        (letun.x, letun.y) = self.mesto(&letun);
        self.letuny.push(letun);
    }

    fn mozhno(&self, l: &Letun) -> bool {
        let krug = Shape::Circle {
            cx: l.x,
            cy: l.y,
            r: R,
        };
        let nazad = Shape::Circle {
            cx: 340,
            cy: 80,
            r: 80,
        };
        l.sudba == Sudba::Letit
            && l.vozrast > 20
            && (NAZHIMAT_OT..=NIZ - R).contains(&l.y)
            && gap(&krug, &nazad) >= MIN_GAP as f32
    }

    /// Номер цели летуна.
    fn id(l: &Letun) -> u32 {
        1 + l.nomer % 90
    }
}

impl Pravila for Poymay {
    fn razdat(&mut self, s: &mut Stol) {
        self.letuny.clear();
        self.poymano = 0;
        self.nado = s.hod.v_kone(&NADO);
        self.uletelo = 0;
        self.do_novogo = 0;
    }

    fn deystvie(&mut self, a: Action, s: &mut Stol) {
        let Action::Target(TargetId(id)) = a else { return };
        let nazhat = (0..self.letuny.len()).find(|&i| {
            let l = &self.letuny[i];
            Self::id(l) == id && self.mozhno(l)
        });
        let Some(i) = nazhat else { return };
        self.letuny[i].sudba = Sudba::Poyman(LETIT_K_HOZYAINU);
        self.poymano += 1;
        self.uletelo = 0;
        s.verno();
        if self.poymano >= self.nado {
            s.kon_proyden();
        }
    }

    fn shag(&mut self, s: &mut Stol) {
        self.chasy = self.chasy.wrapping_add(1);
        self.do_novogo = self.do_novogo.saturating_sub(1);
        let kruzhit = self.chisla.polyot == Polyot::Kruzhit;
        for i in 0..self.letuny.len() {
            let mut l = self.letuny[i];
            l.vozrast += 1;
            match &mut l.sudba {
                Sudba::Poyman(n) | Sudba::Uletel(n) => *n = n.saturating_sub(1),
                Sudba::Letit => {
                    l.put += l.skorost * 100 / 60;
                    (l.x, l.y) = self.mesto(&l);
                    if !kruzhit && l.put >= (NIZ - VERH) * 100 {
                        l.sudba = Sudba::Uletel(UHODIT);
                        self.uletelo += 1;
                    }
                }
            }
            self.letuny[i] = l;
        }
        self.letuny
            .retain(|l| !matches!(l.sudba, Sudba::Poyman(0) | Sudba::Uletel(0)));
        let letaet = self.letuny.iter().filter(|l| l.sudba == Sudba::Letit).count();
        let hvatit = self.poymano as usize + letaet >= self.nado as usize;
        if s.hod.idyot() && self.do_novogo == 0 && letaet < s.hod.v_kone(&SRAZU) && !hvatit {
            self.novyy(s);
        }
    }

    fn tseli(&self, _: &Hod) -> Vec<Target> {
        let vidno = self.letuny.iter().filter(|l| self.mozhno(l));
        vidno
            .map(|l| Target {
                id: TargetId(Self::id(l)),
                shape: Shape::Circle {
                    cx: l.x,
                    cy: l.y,
                    r: R,
                },
                trigger: Trigger::OnTouch,
            })
            .collect()
    }

    /// Того, кто летит дольше всех.
    fn podskazka(&self, _: &Hod) -> Option<TargetId> {
        let vidno = self.letuny.iter().filter(|l| self.mozhno(l));
        vidno.max_by_key(|l| l.vozrast).map(|l| TargetId(Self::id(l)))
    }
}
