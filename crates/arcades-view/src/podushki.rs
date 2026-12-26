//! Сцена «По подушкам в кровать»: вечер, ленивец идёт спать.

use crate::holst::{Holst, Kartinka, Tsvet};
use crate::obshchee::{self, dyhanie, plavno, Geroy};
use arcades::podushki::{Faza, Vid, KUVYROK, MESTA, PODUSHEK};
use std::f32::consts::PI;

const LENIVETS: f32 = 0.78;
/// Где ленивец стоит в начале и куда забирается в конце.
pub const U_OKNA: (f32, f32) = (300.0, 950.0);
pub const V_KROVATI: (f32, f32) = (1545.0, 640.0);
/// Ширина подушки и насколько она сплющена: подушка лежит на полу.
const PODUSHKA: f32 = 232.0;
const LEZHIT: f32 = 0.6;
/// Где ленивец встаёт на задние лапы и кладёт передние на край кровати.
pub const U_KROVATI: (f32, f32) = (1361.0, 890.0);
/// Где он уже в кровати, прежде чем ляжет.
const V_POSTELI: (f32, f32) = (V_KROVATI.0 - 80.0, V_KROVATI.1 + 40.0);
/// Какие доли последнего отрезка: дошёл до кровати, полез, лёг.
const DOSHYOL: f32 = 0.35;
const POLEZ: f32 = 0.55;
const ZALEZAET: f32 = 0.78;
/// Как ленивец движется: по полу и подушкам на четвереньках, потом в кровать.
const POLZYOT: &str = "na-chetyryoh";
const LEZET: &str = "lezet-v-krovat";
pub const PODUSHKA_KOD: &str = "podushki/podushka-pered.png";
/// Собранная подушка в счёте: тёплая, как та, что светилась.
const SOBRANA: Tsvet = Tsvet::rgb(255, 205, 96);
pub const PRODAVLENA: &str = "podushki/podushka-prodavlena.png";

/// То, что сцена помнит сама для плавности. На игру не влияет.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stsena {
    lenivets: Geroy,
    /// Насколько ярко светится каждая подушка, от 0 до 1.
    svet: [f32; PODUSHEK],
    sobrano: u32,
    /// Сколько секунд назад ленивец встал на последнюю подушку.
    vstal_nazad: f32,
    /// Насколько ленивец уже уснул, от 0 до 1.
    spit: f32,
    /// Сколько секунд назад он лёг.
    lyog_nazad: f32,
    /// Сколько каждой подушке осталось кувыркаться, от 1 до 0.
    kuvyrok: [f32; PODUSHEK],
}

impl Default for Stsena {
    fn default() -> Self {
        Stsena {
            lenivets: Geroy::novyy("lenivets"),
            svet: [0.0; PODUSHEK],
            sobrano: 0,
            vstal_nazad: 60.0,
            spit: 0.0,
            lyog_nazad: 0.0,
            kuvyrok: [0.0; PODUSHEK],
        }
    }
}

fn mesto(podushka: usize) -> (f32, f32) {
    let (x, y) = MESTA[podushka % PODUSHEK];
    (x as f32, y as f32)
}

impl Stsena {
    pub fn obnovit(&mut self, v: &Vid, dt: f32) {
        let dt = dt.max(0.0);
        if v.sobrano < self.sobrano {
            // Началась новая игра.
            *self = Self::default();
        }
        self.vstal_nazad += dt;
        if v.sobrano != self.sobrano {
            self.sobrano = v.sobrano;
            self.vstal_nazad = 0.0;
        }
        for (k, s) in self.svet.iter_mut().enumerate() {
            let svetitsya = match v.faza {
                Faza::Zhdyot { podushka, .. } => usize::from(podushka) == k,
                _ => false,
            };
            *s = if svetitsya {
                (*s + dt / 0.5).min(1.0)
            } else {
                (*s - dt / 0.4).max(0.0)
            };
        }
        for (k, v) in self.kuvyrok.iter_mut().zip(v.kuvyrok) {
            // По правилам подушка могла лечь сразу: рисунок докручивает её быстро.
            *k = if v > 0 {
                v as f32 / KUVYROK as f32
            } else {
                (*k - dt / 0.2).max(0.0)
            };
        }
        let lyog = match v.faza {
            Faza::VKrovat { .. } => dolya(v) > ZALEZAET,
            Faza::Konets => true,
            _ => false,
        };
        self.spit = if lyog {
            (self.spit + dt / 0.3).min(1.0)
        } else {
            0.0
        };
        self.lyog_nazad = if lyog { self.lyog_nazad + dt } else { 0.0 };
        match v.faza {
            // Ленивец никуда не торопится.
            Faza::Konets => self.lenivets.delaet(LEZET, dt),
            Faza::VKrovat { .. } if dolya(v) > DOSHYOL => self.lenivets.delaet(LEZET, dt),
            Faza::Idyot { .. } | Faza::VKrovat { .. } => self.lenivets.delaet(POLZYOT, dt * 1.2),
            _ if self.vstal_nazad < 1.2 => self.lenivets.delaet(Geroy::RAD, dt * 0.8),
            _ => self.lenivets.delaet(Geroy::STOIT, dt),
        }
    }

    pub fn narisovat(&self, h: &mut dyn Holst, v: &Vid, vremya: f32) {
        h.kartinka(&Kartinka::fon("podushki/fon.jpg"));
        h.kartinka(&Kartinka::nova("podushki/luna.png", 283.0, 246.0, 74.0).ugol(-0.1));
        // Лампа у кровати тепло дышит.
        h.kartinka(
            &Kartinka::nova("obshchee/svet.png", 1583.0, 420.0, 420.0)
                .tsvet(Tsvet::rgb(255, 205, 120).s_prozrachnostyu(0.45 + 0.1 * (vremya * 0.9).sin())),
        );
        obshchee::schyot(h, v.sobrano, v.podushek, 76.0, SOBRANA, self.vstal_nazad, |_| {
            PODUSHKA_KOD
        });

        let otkuda = if v.sobrano == 0 {
            U_OKNA
        } else {
            let (x, y) = mesto(v.sobrano as usize - 1);
            (x, y + 12.0)
        };
        // Где сейчас ступни ленивца.
        let (x, y) = match v.faza {
            Faza::Idyot { podushka, .. } => {
                let (kx, ky) = mesto(usize::from(podushka));
                put(otkuda, (kx, ky + 12.0), dolya(v), 20.0)
            }
            Faza::VKrovat { .. } if dolya(v) < DOSHYOL => put(otkuda, U_KROVATI, dolya(v) / DOSHYOL, 0.0),
            Faza::VKrovat { .. } => put(
                U_KROVATI,
                V_POSTELI,
                (dolya(v) - POLEZ) / (ZALEZAET - POLEZ),
                40.0,
            ),
            Faza::Konets => V_POSTELI,
            _ => otkuda,
        };
        // Ленивец лезет в кровать, а его тень остаётся на полу и тает.
        let ten = match v.faza {
            Faza::VKrovat { .. } if dolya(v) > POLEZ => (
                U_KROVATI.1,
                0.8 * (1.0 - (dolya(v) - POLEZ) / (ZALEZAET - POLEZ) * 2.0).max(0.0),
            ),
            Faza::Konets => (U_KROVATI.1, 0.0),
            _ => (y, 0.8),
        };
        // Сначала дальний ряд подушек, потом ближний; ленивец поверх своей.
        let mut poryadok: Vec<(f32, Option<usize>)> = (0..(v.podushek as usize).min(PODUSHEK))
            .map(|k| (mesto(k).1, Some(k)))
            .collect();
        // Пока он идёт, он поверх обеих подушек: и той, с которой уходит, и той,
        // на которую придёт.
        let nizhe = match v.faza {
            Faza::Idyot { podushka, .. } => otkuda.1.max(mesto(usize::from(podushka)).1),
            Faza::VKrovat { .. } | Faza::Konets => otkuda.1,
            _ => y,
        };
        poryadok.push((nizhe + 1.0, None));
        poryadok.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, kto) in poryadok {
            match kto {
                Some(k) => self.podushka(h, v, k, vremya),
                None => self.lenivets(h, x, y, ten, vremya),
            }
        }
        if self.vstal_nazad < 0.8 && !matches!(v.faza, Faza::VKrovat { .. } | Faza::Konets) {
            obshchee::bryzgi(h, x, y - 20.0, 190.0, self.vstal_nazad / 0.8);
        }
    }

    fn lenivets(&self, h: &mut dyn Holst, x: f32, y: f32, ten: (f32, f32), vremya: f32) {
        if self.spit < 1.0 {
            if ten.1 > 0.0 {
                let shirina = if self.lenivets.dvizhenie() == POLZYOT {
                    330.0
                } else {
                    190.0
                };
                obshchee::ten(h, x, ten.0, shirina, ten.1);
            }
            self.lenivets
                .narisovat_vidno(h, x, y, LENIVETS, false, 2.0 - self.spit * 2.0);
        }
        if self.spit > 0.0 {
            // Спит в кровати, обняв подушку, и дышит во сне. Сначала проступает
            // спящий, потом тает стоячий: сквозь ленивца не видно кровати.
            let d = 1.0 + 0.012 * (vremya * 1.6).sin();
            h.kartinka(
                &Kartinka::nova("podushki/spit.png", V_KROVATI.0 + 10.0, V_KROVATI.1 + 6.0, 330.0)
                    .opora(0.5, 1.0)
                    .k(1.0, d)
                    .vidimost(self.spit * 2.0),
            );
            // Он сменил позу: на миг вокруг рассыпаются звёздочки.
            obshchee::bryzgi(h, V_KROVATI.0, V_KROVATI.1 - 170.0, 290.0, self.lyog_nazad / 0.9);
            for i in 0..3u8 {
                let t = (vremya * 0.28 + f32::from(i) / 3.0).fract();
                h.kartinka(
                    &Kartinka::nova(
                        "obshchee/zvezda.png",
                        V_KROVATI.0 + 60.0 + 34.0 * (t * 5.0).sin(),
                        V_KROVATI.1 - 330.0 - 130.0 * t,
                        20.0 + 22.0 * t,
                    )
                    .vidimost(self.spit * (PI * t).sin()),
                );
            }
        }
    }

    fn podushka(&self, h: &mut dyn Holst, v: &Vid, k: usize, vremya: f32) {
        let (x, y) = mesto(k);
        let svet = plavno(self.svet[k]);
        if svet > 0.0 {
            // Подушка, на которую пора: мягкий тёплый свет, без мигания.
            let d = dyhanie(vremya * 0.5);
            h.kartinka(
                &Kartinka::nova("obshchee/svet.png", x, y, 540.0 + 60.0 * d)
                    .k(1.0, 0.75)
                    .vidimost(svet),
            );
        }
        obshchee::ten(h, x, y + 60.0, 250.0, 0.9);
        let pod_nim = k + 1 == v.sobrano as usize && !matches!(v.faza, Faza::Konets) && self.spit == 0.0;
        // Ленивец встал: подушка просела; ушёл: снова пышная.
        let ushyol = match v.faza {
            Faza::Idyot { .. } | Faza::VKrovat { .. } => dolya(v) > 0.3,
            _ => false,
        };
        // Пока не светится, подушка чуть синее: вечер. Светится тёплым.
        let tsvet = Tsvet::rgb(200, 194, 224).smes(Tsvet::rgb(255, 240, 212), svet);
        if pod_nim && !ushyol {
            let t = self.vstal_nazad;
            let pruzhina = 0.1 * (t * 14.0).cos() * (1.0 - t / 0.6).max(0.0);
            h.kartinka(
                &Kartinka::nova(PRODAVLENA, x, y + 6.0, PODUSHKA * 1.06)
                    .k(1.0 + pruzhina, 0.82 - pruzhina)
                    .tsvet(tsvet),
            );
            return;
        }
        let ostalos = self.kuvyrok[k];
        let podyom = 6.0 * svet * dyhanie(vremya * 0.5);
        if ostalos > 0.0 {
            kuvyrok(h, x, y, 1.0 - ostalos, tsvet);
        } else {
            h.kartinka(
                &Kartinka::nova(PODUSHKA_KOD, x, y - podyom, PODUSHKA)
                    .k(1.0, LEZHIT)
                    .tsvet(tsvet),
            );
        }
    }
}

/// Какая часть текущего отрезка прошла, от 0 до 1.
fn dolya(v: &Vid) -> f32 {
    let ostalos = match v.faza {
        Faza::Zhdyot { ostalos, .. } | Faza::Idyot { ostalos, .. } | Faza::VKrovat { ostalos } => ostalos,
        Faza::NeNachata | Faza::Konets => 0,
    };
    1.0 - ostalos as f32 / v.faza_vsego.max(1) as f32
}

/// Путь из точки в точку с подъёмом посередине.
fn put(a: (f32, f32), b: (f32, f32), d: f32, podyom: f32) -> (f32, f32) {
    let p = plavno(d);
    (
        a.0 + (b.0 - a.0) * p,
        a.1 + (b.1 - a.1) * p - podyom * (PI * p).sin(),
    )
}

/// Подушка подпрыгивает и переворачивается: видно её со всех сторон. `d`: от 0 до 1.
fn kuvyrok(h: &mut dyn Holst, x: f32, y: f32, d: f32, tsvet: Tsvet) {
    // Картинка, её ширина относительно лежащей подушки, растяжение, наклон.
    let (kod, shirina, k, ugol) = match (d * 8.0) as u32 {
        0 => (PODUSHKA_KOD, 1.0, (1.0, LEZHIT + 0.2), 0.0),
        1 => ("podushki/podushka-letit.png", 1.18, (1.0, 0.95), 0.0),
        2 => ("podushki/podushka-bok.png", 0.49, (1.0, 0.9), 0.35),
        3 | 4 => (PODUSHKA_KOD, 1.0, (-1.0, 0.95), 0.12),
        5 => ("podushki/podushka-bok.png", 0.49, (-1.0, 0.9), -0.35),
        6 => ("podushki/podushka-letit.png", 1.18, (-1.0, 0.95), 0.0),
        _ => (PODUSHKA_KOD, 1.0, (1.0, LEZHIT + 0.1), 0.0),
    };
    h.kartinka(
        &Kartinka::nova(kod, x, y - 150.0 * (PI * d).sin(), PODUSHKA * shirina)
            .k(k.0, k.1)
            .ugol(ugol)
            .tsvet(tsvet),
    );
}
