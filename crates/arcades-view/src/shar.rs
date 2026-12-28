//! Сцена «Полёта на шаре»: дракончик в корзине ловит искорки.

use crate::holst::{Holst, Kartinka, Tsvet, BELYY};
use crate::obshchee::{self, dyhanie, plavno, vyskok, Geroy};
use arcades::shar::{Faza, Iskra, SostoyanieIskry, Vid, DOLEY};
use std::f32::consts::TAU;

/// На сколько точек шар опущен, пока стоит на земле.
const NA_ZEMLE: f32 = 245.0;
/// Ширина шара с корзиной и точка на картинке, которой он прилетает к искорке:
/// это голова дракончика, искорку ловит он.
const SHAR: f32 = 336.0;
const OPORA: (f32, f32) = (0.5, 0.707);
/// Дракончик: где его ступни относительно этой точки и какого он размера. Так
/// его пальцы ложатся на передний край корзины.
const STUPNI: (f32, f32) = (6.0, 129.0);
const DRAKONCHIK: f32 = 0.442;
/// Держится за край корзины. Пальцы рисуются отдельно, поверх края.
pub const DERZHITSYA: &str = "derzhitsya";
const PALTSY: &str = "derzhitsya-paltsy";
const ISKRA: f32 = 176.0;
pub const ISKRA_KOD: &str = "shar/iskra.png";

/// То, что сцена помнит сама для плавности. На игру не влияет.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stsena {
    drakonchik: Geroy,
    sobrano: u32,
    /// Сколько секунд назад собрана последняя искорка.
    sobrana_nazad: f32,
    /// Искорка: размер, яркость и угол поворота. Меняются плавно, даже если
    /// её коснулись в самый первый миг.
    razmer: f32,
    yarkost: f32,
    ugol: f32,
}

impl Default for Stsena {
    fn default() -> Self {
        Stsena {
            drakonchik: Geroy::novyy("drakonchik").v_dvizhenii(DERZHITSYA, 0.0),
            sobrano: 0,
            sobrana_nazad: 60.0,
            razmer: 0.0,
            yarkost: 1.0,
            ugol: 0.0,
        }
    }
}

/// Доли точки холста в точки.
fn tochka(x: i32, y: i32) -> (f32, f32) {
    (x as f32 / DOLEY as f32, y as f32 / DOLEY as f32)
}

impl Stsena {
    pub fn obnovit(&mut self, v: &Vid, dt: f32) {
        let dt = dt.max(0.0);
        if v.sobrano < self.sobrano {
            // Началась новая игра.
            *self = Self::default();
        }
        self.sobrana_nazad += dt;
        if v.sobrano != self.sobrano {
            self.sobrano = v.sobrano;
            self.sobrana_nazad = 0.0;
        }
        // Каким станет размер и яркость, и на сколько искорка повернётся за секунду.
        let iskra = match v.faza {
            Faza::Iskra(Iskra {
                sostoyanie: SostoyanieIskry::Plyvet { ostalos },
                ..
            }) => {
                let proshlo = v.faza_vsego.saturating_sub(ostalos) as f32;
                // Под конец жизни искорка плавно тускнеет, без мигания.
                Some((
                    vyskok(proshlo / 24.0),
                    (ostalos as f32 / 120.0).clamp(0.5, 1.0),
                    0.4,
                ))
            }
            Faza::Iskra(Iskra {
                sostoyanie: SostoyanieIskry::Nazhata { .. },
                ..
            }) => Some((1.15, 1.0, 0.0)),
            Faza::Iskra(_) => Some((1.15, 1.0, 1.5)),
            _ => None,
        };
        if let Some((razmer, yarkost, vertitsya)) = iskra {
            let blizhe = (dt * 14.0).min(1.0);
            self.razmer += (razmer - self.razmer) * blizhe;
            self.yarkost += (yarkost - self.yarkost) * blizhe;
            self.ugol += vertitsya * dt;
        } else {
            (self.razmer, self.yarkost) = (0.0, 1.0);
        }
        let dvizhenie = match v.faza {
            // Огонёк дракончика греет шар, и шар взлетает.
            Faza::Vzlet(_) => "pyhaet-ogonkom",
            Faza::Konets => Geroy::RAD,
            Faza::Pauza(_) if v.posledniy.is_some_and(|s| s.sobrana) => Geroy::RAD,
            // Пока шар летит и плывёт, дракончик держится за край корзины.
            _ => DERZHITSYA,
        };
        self.drakonchik.delaet(dvizhenie, dt);
    }

    pub fn narisovat(&self, h: &mut dyn Holst, v: &Vid, vremya: f32) {
        h.kartinka(&Kartinka::fon("shar/fon.jpg"));
        // Облака медленно плывут и возвращаются с другого края.
        for (i, (x0, y, shirina)) in [
            (200.0, 300.0, 300.0f32),
            (900.0, 235.0, 210.0),
            (1500.0, 450.0, 360.0),
        ]
        .into_iter()
        .enumerate()
        {
            let x = (x0 + vremya * (8.0 + 4.0 * i as f32)) % 2300.0 - 190.0;
            h.kartinka(&Kartinka::nova("shar/oblako.png", x, y, shirina).vidimost(0.92));
        }
        let dolya = |ostalos: u32| ostalos as f32 / v.faza_vsego.max(1) as f32;
        let opushchen = match v.faza {
            Faza::NeNachata | Faza::Konets => NA_ZEMLE,
            Faza::Vzlet(ostalos) => NA_ZEMLE * plavno(dolya(ostalos)),
            Faza::Posadka(ostalos) => NA_ZEMLE * plavno(1.0 - dolya(ostalos)),
            _ => 0.0,
        };
        // Чем выше шар, тем слабее он качается и тем бледнее тень на траве.
        let v_vozduhe = 1.0 - opushchen / NA_ZEMLE;
        let kachanie = 7.0 * (vremya * 1.5).sin() * v_vozduhe;
        let (x, y) = tochka(v.shar_x, v.shar_y);
        obshchee::ten(h, x, 1020.0, 330.0, 0.75 - 0.55 * v_vozduhe);
        shar_s_drakonchikom(h, x, y + opushchen + kachanie, &self.drakonchik);

        if let (Faza::Pauza(ostalos), Some(s)) = (v.faza, v.posledniy) {
            if !s.sobrana {
                // Погасшая искорка превращается в облачко дыма и улетает вверх.
                let d = 1.0 - dolya(ostalos);
                let (x, y) = tochka(s.x, s.y);
                h.kartinka(
                    &Kartinka::nova("shar/oblako.png", x, y - 70.0 * d, 90.0 + 60.0 * d)
                        .tsvet(Tsvet::rgb(200, 205, 220).s_prozrachnostyu(0.8 * (1.0 - d))),
                );
            }
        }
        if let Faza::Iskra(i) = v.faza {
            let (x, y) = tochka(i.x, i.y);
            let puls = dyhanie(vremya * 0.8);
            let povorot = match i.sostoyanie {
                SostoyanieIskry::Nazhata { ostalos } => {
                    // Нажатая искорка кружится на месте, как монетка, и ждёт
                    // дракончика. Оборотов целое число: в конце она снова лицом.
                    let oborotov = (v.faza_vsego as f32 / 42.0).round().max(1.0);
                    (oborotov * TAU * (1.0 - dolya(ostalos))).cos()
                }
                _ => 1.0,
            };
            self.iskra(h, x, y, povorot, puls);
        }
        if let Some(s) = v.posledniy.filter(|s| s.sobrana) {
            let (x, y) = tochka(s.x, s.y);
            obshchee::bryzgi(h, x, y, 230.0, self.sobrana_nazad / 0.8);
        }
        obshchee::schyot(h, v.sobrano, v.tsel, 92.0, BELYY, self.sobrana_nazad, |_| {
            ISKRA_KOD
        });
    }

    /// Искорка с сиянием. `povorot`: ширина от -1 до 1, так она переворачивается,
    /// как монетка.
    fn iskra(&self, h: &mut dyn Holst, x: f32, y: f32, povorot: f32, puls: f32) {
        let k = self.razmer;
        h.kartinka(
            &Kartinka::nova("obshchee/svet.png", x, y, (330.0 + 50.0 * puls) * k).vidimost(self.yarkost),
        );
        h.kartinka(
            &Kartinka::nova(ISKRA_KOD, x, y, ISKRA * (1.0 + 0.08 * puls))
                .k(k * povorot, k)
                .ugol(self.ugol)
                .vidimost(self.yarkost),
        );
    }
}

/// Шар, в корзине дракончик: он за передним краем, но перед задним. Точка
/// (`x`, `y`) это голова дракончика.
pub fn shar_s_drakonchikom(h: &mut dyn Holst, x: f32, y: f32, drakonchik: &Geroy) {
    let shar = |kod| Kartinka::nova(kod, x, y, SHAR).opora(OPORA.0, OPORA.1);
    h.kartinka(&shar("shar/shar.png"));
    let (dx, dy) = (x + STUPNI.0, y + STUPNI.1);
    drakonchik.narisovat(h, dx, dy, DRAKONCHIK, false);
    h.kartinka(&shar("shar/shar-pered.png"));
    if drakonchik.dvizhenie() == DERZHITSYA {
        drakonchik
            .v_dvizhenii(PALTSY, drakonchik.vremya())
            .narisovat(h, dx, dy, DRAKONCHIK, false);
    }
}
