//! Сцены тридцати мини-игр. Рисунок свой у каждого вида правил, картинки, фон и место
//! хозяина свои у каждой игры ([`oblik`]).
//!
//! Правила сами считают шаги полётов и поворотов, поэтому сцена помнит немного: что делает
//! хозяин и давно ли было последнее верное действие.

mod dorozhka;
mod kartinka;
pub mod oblik;
mod pary;
mod povtori;
mod poymay;
mod protri;
mod razlozhi;
mod schet;
mod uzor;
mod vyberi;

use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, plavno, vyskok, Geroy};
use crate::veshchi::VESHCHI;
use arcades::mini::{Faza, Igra, Mini, Pole, RADOST};
use oblik::{oblik, Oblik};

const SHAGOV_V_SEKUNDE: f32 = 60.0;
/// Столько секунд хозяин радуется верному и отвечает на промах.
const RAD: f32 = 1.3;
const OTVECHAET: f32 = 1.2;
/// Столько предметов звучит в играх «повтори».
const ZVUCHASHCHIH: usize = 4;

/// Что сцена помнит между кадрами.
#[derive(Clone, Debug)]
pub struct Stsena {
    oblik: &'static Oblik,
    kod: &'static str,
    geroy: Geroy,
    /// Который кон и вопрос на экране и сколько секунд назад он появился.
    kon: Option<(u8, u8)>,
    poyavilos: f32,
    sdelano: u32,
    oshibok: u8,
    /// Сколько ещё секунд хозяин радуется и отвечает.
    rad: f32,
    otvechaet: f32,
    /// Секунд с последнего верного действия.
    uspeh: f32,
    /// Секунд с начала последнего звука каждого предмета и который звучал последним.
    zvuchalo: [f32; ZVUCHASHCHIH],
    posledniy: usize,
}

/// Всё, что нужно рисунку вида, кроме его поля.
struct Kadr<'a> {
    m: &'a Mini,
    kod: &'static str,
    vremya: f32,
    /// Секунд с появления кона или вопроса.
    poyavilos: f32,
    uspeh: f32,
    zvuchalo: [f32; ZVUCHASHCHIH],
    posledniy: usize,
    /// Где стоит хозяин.
    geroy: (f32, f32),
}

impl Kadr<'_> {
    /// Предмет номер `i` выскакивает вслед за предыдущими.
    fn poyavlenie(&self, i: usize) -> f32 {
        vyskok((self.poyavilos - 0.05 * i as f32) / 0.4)
    }

    /// Секунд с тех пор, как кон пройден.
    fn radost(&self) -> Option<f32> {
        match self.m.hod.faza {
            Faza::Radost(n) => Some(RADOST.saturating_sub(n) as f32 / SHAGOV_V_SEKUNDE),
            Faza::Konets => Some(RADOST as f32 / SHAGOV_V_SEKUNDE),
            _ => None,
        }
    }

    /// Который кон на экране, от нуля до двух.
    fn kon(&self) -> usize {
        usize::from(self.m.hod.kon)
    }
}

/// Который вопрос внутри кона и сколько уже сделано верно за всю игру.
fn sdelano(m: &Mini) -> (u8, u32) {
    let (vopros, v_kone) = match &m.pole {
        Pole::Protri(p) => (0, p.chistoty() / 30),
        Pole::Poymay(p) => (0, p.poymano),
        Pole::Vyberi(p) => (p.vopros, u32::from(p.vopros) + u32::from(p.ugadano.is_some())),
        Pole::Razlozhi(p) => (0, p.razlozheno as u32),
        Pole::Pary(p) => (0, p.kartochki.iter().filter(|k| k.naydena).count() as u32),
        Pole::Kartinka(p) => (0, p.na_meste.iter().flatten().count() as u32),
        Pole::Uzor(p) => (0, p.gotovo as u32),
        // Положил ещё одну: пока непонятно, верно ли это.
        Pole::Schet(_) => (0, 0),
        Pole::Povtori(p) => (0, p.povtoreno as u32),
        Pole::Dorozhka(p) => (0, p.proydeno() / 34),
    };
    let proydeno = u32::from(matches!(m.hod.faza, Faza::Radost(_) | Faza::Konets));
    (vopros, (u32::from(m.hod.kon) + proydeno) * 1000 + v_kone)
}

impl Stsena {
    pub fn novaya(igra: &'static Igra) -> Self {
        Stsena {
            oblik: oblik(igra.kod),
            kod: igra.kod,
            geroy: Geroy::novyy(igra.hozyain),
            kon: None,
            poyavilos: 0.0,
            sdelano: 0,
            oshibok: 0,
            rad: 0.0,
            otvechaet: 0.0,
            uspeh: 60.0,
            zvuchalo: [60.0; ZVUCHASHCHIH],
            posledniy: 0,
        }
    }

    pub fn obnovit(&mut self, m: &Mini, dt: f32) {
        let dt = dt.max(0.0);
        for t in [&mut self.poyavilos, &mut self.uspeh]
            .into_iter()
            .chain(&mut self.zvuchalo)
        {
            *t += dt;
        }
        self.rad = (self.rad - dt).max(0.0);
        self.otvechaet = (self.otvechaet - dt).max(0.0);
        let (vopros, sdelano) = sdelano(m);
        let kon = (m.hod.kon, vopros);
        if self.kon != Some(kon) {
            self.kon = Some(kon);
            self.poyavilos = 0.0;
        } else if sdelano > self.sdelano {
            self.uspeh = 0.0;
            self.rad = RAD;
            self.otvechaet = 0.0;
        }
        self.sdelano = sdelano;
        if m.hod.oshibok > self.oshibok {
            self.otvechaet = OTVECHAET;
            self.rad = 0.0;
        }
        self.oshibok = m.hod.oshibok;
        if let Pole::Povtori(p) = &m.pole {
            if let Some((i, n)) = p.zvuchit {
                let i = usize::from(i) % ZVUCHASHCHIH;
                let proshlo = arcades::mini::povtori::ZVUCHIT.saturating_sub(n) as f32 / SHAGOV_V_SEKUNDE;
                self.zvuchalo[i] = proshlo;
                self.posledniy = i;
            }
        }
        let raduetsya = self.rad > 0.0 || matches!(m.hod.faza, Faza::Radost(_) | Faza::Konets);
        self.geroy.delaet(
            if raduetsya {
                Geroy::RAD
            } else if self.otvechaet > 0.0 {
                Geroy::GOVORIT
            } else {
                Geroy::STOIT
            },
            dt,
        );
    }

    pub fn narisovat(&self, h: &mut dyn Holst, m: &Mini, vremya: f32) {
        let o = self.oblik;
        // Часть фона: (0, 0, 1) это весь фон.
        let (u, v, k) = o.kusok;
        h.kartinka(&Kartinka::nova(o.fon, 960.0, 540.0, 1920.0 / k).kusok([u, v, k, k]));
        let kadr = Kadr {
            m,
            kod: self.kod,
            vremya,
            poyavilos: self.poyavilos,
            uspeh: self.uspeh,
            zvuchalo: self.zvuchalo,
            posledniy: self.posledniy,
            geroy: (o.geroy.0, o.geroy.1),
        };
        let (x, y, rost) = o.geroy;
        obshchee::ten(h, x, y - 4.0, 420.0 * rost, 0.9);
        self.geroy.narisovat(h, x, y, rost, false);
        match &m.pole {
            Pole::Protri(p) => protri::narisovat(h, &kadr, p),
            Pole::Poymay(p) => poymay::narisovat(h, &kadr, p),
            Pole::Vyberi(p) => vyberi::narisovat(h, &kadr, p),
            Pole::Razlozhi(p) => razlozhi::narisovat(h, &kadr, p),
            Pole::Pary(p) => pary::narisovat(h, &kadr, p),
            Pole::Kartinka(p) => kartinka::narisovat(h, &kadr, p),
            Pole::Uzor(p) => uzor::narisovat(h, &kadr, p),
            Pole::Schet(p) => schet::narisovat(h, &kadr, p),
            Pole::Povtori(p) => povtori::narisovat(h, &kadr, p),
            Pole::Dorozhka(p) => dorozhka::narisovat(h, &kadr, p),
        }
        if !matches!(m.pole, Pole::Poymay(_)) {
            zvyozdy_konov(h, &kadr);
        }
        if let Some(t) = kadr.radost() {
            for (i, (x, y)) in [(560.0, 420.0), (1070.0, 360.0), (815.0, 640.0)]
                .into_iter()
                .enumerate()
            {
                obshchee::bryzgi(h, x, y, 300.0, (t - 0.18 * i as f32) / 1.0);
            }
        }
    }
}

/// Сколько конов пройдено: звёзды в ряд наверху.
fn zvyozdy_konov(h: &mut dyn Holst, k: &Kadr) {
    let radost = k.radost();
    let est = u32::from(k.m.hod.kon) + u32::from(radost.is_some());
    let popalo = radost.unwrap_or(9.0);
    obshchee::schyot(h, est, u32::from(k.m.hod.konov), 84.0, BELYY, popalo, |_| {
        "obshchee/zvezda.png"
    });
}

/// Размер картинки из списка мини-игр.
fn razmer(kod: &str) -> (f32, f32) {
    let nayden = VESHCHI.iter().find(|v| v.0 == kod);
    nayden.map_or((1.0, 1.0), |&(_, w, h)| (f32::from(w), f32::from(h)))
}

/// Предмет серединой в точке, вписанный в квадрат со стороной `storona`.
fn veshch(kod: &str, x: f32, y: f32, storona: f32) -> Kartinka<'_> {
    let (w, h) = razmer(kod);
    Kartinka::nova(kod, x, y, storona * w / w.max(h))
}

/// Предмет, который стоит: `y` это его низ, `vysota` это его высота.
fn stoit(kod: &str, x: f32, y: f32, vysota: f32) -> Kartinka<'_> {
    let (w, h) = razmer(kod);
    Kartinka::nova(kod, x, y, vysota * w / h).opora(0.5, 1.0)
}

fn v_tochkah((x, y): (i32, i32)) -> (f32, f32) {
    (x as f32, y as f32)
}

/// Точка между двумя: 0 это первая, 1 это вторая.
fn mezhdu(a: (f32, f32), b: (f32, f32), dolya: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * dolya, a.1 + (b.1 - a.1) * dolya)
}

/// То же по дуге: на полпути предмет выше на `dugoy`.
fn poletom(a: (f32, f32), b: (f32, f32), dolya: f32, dugoy: f32) -> (f32, f32) {
    let d = plavno(dolya);
    let (x, y) = mezhdu(a, b, d);
    (x, y - dugoy * 4.0 * d * (1.0 - d))
}

/// Полёт туда и обратно за `vsego` шагов: на какой он доле пути.
fn tuda_i_obratno(proshlo: u32, vsego: u32) -> f32 {
    let t = proshlo as f32 / vsego.max(1) as f32;
    1.0 - (2.0 * t - 1.0).abs()
}

/// Прямая линия с мягкими краями.
fn liniya(h: &mut dyn Holst, a: (f32, f32), b: (f32, f32), tolshchina: f32, tsvet: Tsvet) {
    let dlina = (b.0 - a.0).hypot(b.1 - a.1);
    if dlina < 0.5 {
        return;
    }
    // Картинка линии вдвое шире своей высоты.
    let (x, y) = mezhdu(a, b, 0.5);
    h.kartinka(
        &Kartinka::nova("veshchi/liniya.png", x, y, dlina)
            .k(1.0, tolshchina / (dlina * 0.5))
            .ugol((b.1 - a.1).atan2(b.0 - a.0))
            .tsvet(tsvet),
    );
}

/// Ровный кружок.
fn kruzhok(h: &mut dyn Holst, (x, y): (f32, f32), poperechnik: f32, tsvet: Tsvet) {
    h.kartinka(&Kartinka::nova("veshchi/tochka.png", x, y, poperechnik).tsvet(tsvet));
}

/// Свет вокруг точки.
fn svet(h: &mut dyn Holst, x: f32, y: f32, poperechnik: f32, tsvet: Tsvet) {
    h.kartinka(&Kartinka::nova("obshchee/svet.png", x, y, poperechnik).tsvet(tsvet));
}

/// Деревянная полка: доска с целыми краями и растянутой серединой.
fn polka(h: &mut dyn Holst, levo: f32, pravo: f32, y: f32) {
    let vysota = 0.22;
    let shirina = 376.0;
    let kray = 0.12;
    let doska = Kartinka::nova("veshchi/doska.png", levo, y, shirina).opora(0.0, 0.5);
    obshchee::ten(h, (levo + pravo) / 2.0, y + 34.0, (pravo - levo) * 1.02, 0.8);
    h.kartinka(&doska.kusok([0.0, 0.0, kray, 1.0]).k(1.0, vysota));
    let seredina = pravo - levo - 2.0 * kray * shirina;
    h.kartinka(
        &Kartinka {
            x: levo + kray * shirina,
            ..doska
        }
        .kusok([kray, 0.0, 1.0 - 2.0 * kray, 1.0])
        .k(seredina / (shirina * (1.0 - 2.0 * kray)), vysota),
    );
    h.kartinka(
        &Kartinka { x: pravo, ..doska }
            .opora(1.0, 0.5)
            .kusok([1.0 - kray, 0.0, kray, 1.0])
            .k(1.0, vysota),
    );
}

/// Качание «нет»: угол, который затихает за `vsego` шагов. `ostalos`: сколько их осталось.
fn net(ostalos: u32, vsego: u32) -> f32 {
    let dolya = ostalos as f32 / vsego.max(1) as f32;
    0.16 * dolya * (dolya * 5.0 * std::f32::consts::PI).sin()
}
