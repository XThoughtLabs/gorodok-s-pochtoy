//! Сцена «Полёта на шаре» простыми фигурами.

use crate::holst::{Holst, Tsvet};
use crate::obshchee::{mesto_schyota, zvezda, BELYY, ZOLOTOY};
use arcades::shar::{Faza, SostoyanieIskry, Vid, DOLEY};

const NEBO_VERH: Tsvet = Tsvet::rgb(120, 190, 240);
const NEBO_NIZ: Tsvet = Tsvet::rgb(190, 225, 250);
const TRAVA: Tsvet = Tsvet::rgb(120, 190, 110);
const SHAR: Tsvet = Tsvet::rgb(235, 90, 80);
const SHAR_POLOSA: Tsvet = Tsvet::rgb(250, 190, 90);
const KORZINA: Tsvet = Tsvet::rgb(150, 100, 60);
const DYMOK: Tsvet = Tsvet::rgb(150, 160, 175);

/// На сколько точек шар опущен, пока стоит на земле.
const NA_ZEMLE: f32 = 260.0;

pub fn narisovat(h: &mut dyn Holst, v: &Vid, vremya: f32) {
    h.pryamougolnik(0.0, 0.0, 1920.0, 540.0, NEBO_VERH);
    h.pryamougolnik(0.0, 540.0, 1920.0, 540.0, NEBO_NIZ);
    // Облака медленно плывут и возвращаются с другого края.
    for (i, (x0, y, razmer)) in [(200.0, 330.0, 1.0f32), (900.0, 300.0, 0.7), (1500.0, 420.0, 1.2)]
        .into_iter()
        .enumerate()
    {
        let x = (x0 + vremya * (8.0 + 4.0 * i as f32)) % 2300.0 - 190.0;
        oblako(h, x, y, razmer);
    }
    h.oval(960.0, 1080.0, 1300.0, 110.0, TRAVA);
    // Счёт: звёздочки.
    for i in 0..v.tsel {
        let (x, y) = mesto_schyota(i, v.tsel);
        let tsvet = if i < v.sobrano {
            ZOLOTOY
        } else {
            BELYY.s_prozrachnostyu(0.45)
        };
        zvezda(h, x, y, 48.0, tsvet);
    }
    let dolya = |ostalos: u32| ostalos as f32 / v.faza_vsego.max(1) as f32;
    let plavno = |t: f32| t * t * (3.0 - 2.0 * t);
    let opushchen = match v.faza {
        Faza::NeNachata | Faza::Konets => NA_ZEMLE,
        Faza::Vzlet(ostalos) => NA_ZEMLE * plavno(dolya(ostalos)),
        Faza::Posadka(ostalos) => NA_ZEMLE * plavno(1.0 - dolya(ostalos)),
        _ => 0.0,
    };
    let (sx, sy) = (v.shar_x as f32 / DOLEY as f32, v.shar_y as f32 / DOLEY as f32);
    // След последней искорки, пока идёт пауза.
    if let (Faza::Pauza(ostalos), Some(s)) = (v.faza, v.posledniy) {
        let d = dolya(ostalos);
        let (x, y) = (s.x as f32 / DOLEY as f32, s.y as f32 / DOLEY as f32);
        if s.sobrana {
            for i in 0..6 {
                let ugol = i as f32 * std::f32::consts::PI / 3.0;
                let r = 60.0 + 120.0 * (1.0 - d);
                zvezda(
                    h,
                    x + r * ugol.cos(),
                    y + r * ugol.sin(),
                    22.0,
                    ZOLOTOY.s_prozrachnostyu(d),
                );
            }
        } else {
            h.krug(
                x,
                y - 40.0 * (1.0 - d),
                50.0 + 30.0 * (1.0 - d),
                DYMOK.s_prozrachnostyu(0.5 * d),
            );
        }
    }
    let kachanie = 6.0 * (vremya * 1.5).sin();
    shar(h, sx, sy + opushchen + kachanie);
    if let Faza::Iskra(i) = v.faza {
        let (x, y) = (i.x as f32 / DOLEY as f32, i.y as f32 / DOLEY as f32);
        let puls = 0.5 + 0.5 * (vremya * 4.0).sin();
        match i.sostoyanie {
            SostoyanieIskry::Plyvet { ostalos } => {
                // Под конец жизни искорка плавно тускнеет, без мигания.
                let yarkost = (ostalos as f32 / 120.0).clamp(0.35, 1.0);
                iskra(h, x, y, puls, yarkost, false);
            }
            SostoyanieIskry::Nazhata { .. } => {
                h.krug(x, y, 120.0, BELYY.s_prozrachnostyu(0.5));
                iskra(h, x, y, 1.0, 1.0, false);
            }
            SostoyanieIskry::LetitKSharu { .. } => iskra(h, x, y, puls, 1.0, true),
        }
    }
}

fn oblako(h: &mut dyn Holst, x: f32, y: f32, razmer: f32) {
    let b = BELYY.s_prozrachnostyu(0.85);
    h.oval(x, y, 150.0 * razmer, 50.0 * razmer, b);
    h.krug(x - 60.0 * razmer, y - 30.0 * razmer, 55.0 * razmer, b);
    h.krug(x + 30.0 * razmer, y - 45.0 * razmer, 70.0 * razmer, b);
}

fn shar(h: &mut dyn Holst, x: f32, y: f32) {
    // Корзина висит под куполом, середина шара это середина купола.
    h.liniya(x - 70.0, y + 80.0, x - 40.0, y + 170.0, 6.0, KORZINA);
    h.liniya(x + 70.0, y + 80.0, x + 40.0, y + 170.0, 6.0, KORZINA);
    h.pryamougolnik(x - 50.0, y + 165.0, 100.0, 60.0, KORZINA);
    h.oval(x, y, 120.0, 135.0, SHAR);
    h.oval(x, y, 60.0, 135.0, SHAR_POLOSA);
    h.oval(x, y, 18.0, 135.0, SHAR);
    h.krug(x - 55.0, y - 60.0, 22.0, BELYY.s_prozrachnostyu(0.45));
}

fn iskra(h: &mut dyn Holst, x: f32, y: f32, puls: f32, yarkost: f32, legkaya: bool) {
    let svet = if legkaya { 0.5 } else { 0.3 };
    h.krug(x, y, 100.0, ZOLOTOY.s_prozrachnostyu(svet * yarkost));
    zvezda(h, x, y, 78.0 + 10.0 * puls, ZOLOTOY.s_prozrachnostyu(yarkost));
    zvezda(h, x, y, 36.0 + 6.0 * puls, BELYY.s_prozrachnostyu(0.9 * yarkost));
}
