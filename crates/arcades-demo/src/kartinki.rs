//! Картинки и герои пробного запуска: чтение и рисование поверх общего набора.

use arcades_view::holst::{Holst, Kartinka, Kukla, Tsvet};
use arcades_view::resursy::fayl_kukly;
use kit::assets::load_texture;
use kit::gfx::{Painter, PuppetSprite};
use kit::puppet::Placement;
use macroquad::experimental::coroutines::{start_coroutine, Coroutine};
use macroquad::prelude::{draw_mesh, next_frame, Color, Mesh, Texture2D, Vertex};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Прочитанные картинки и герои. Чего нет, то не рисуется.
#[derive(Clone, Default)]
pub struct Kartinki {
    kartinki: Arc<Mutex<HashMap<String, Texture2D>>>,
    geroi: Arc<Mutex<HashMap<String, Arc<PuppetSprite>>>>,
}

impl Kartinki {
    /// Начинает читать картинки (пути от `assets/arcades`) и кукол. Куклы и
    /// картинки читаются сразу в несколько рядов: на странице в браузере
    /// каждый файл это отдельный запрос.
    pub fn zagruzit(&self, kartinki: Vec<String>, kukly: &[&'static str]) -> Vec<Coroutine<()>> {
        const RYADOV: usize = 6;
        let mut ryady: Vec<Vec<String>> = vec![Vec::new(); RYADOV];
        for (i, kod) in kartinki.into_iter().enumerate() {
            ryady[i % RYADOV].push(kod);
        }
        let mut chtenie: Vec<_> = ryady
            .into_iter()
            .map(|ryad| {
                let sklad = self.kartinki.clone();
                start_coroutine(async move {
                    for kod in ryad {
                        match load_texture(&format!("arcades/{kod}")).await {
                            Ok(t) => {
                                if let Ok(mut s) = sklad.lock() {
                                    s.insert(kod, t);
                                }
                            }
                            Err(e) => eprintln!("Нет картинки: {e}"),
                        }
                        next_frame().await;
                    }
                })
            })
            .collect();
        chtenie.extend(kukly.iter().map(|&imya| {
            let sklad = self.geroi.clone();
            start_coroutine(async move {
                match PuppetSprite::load(&fayl_kukly(imya)).await {
                    Ok(g) => {
                        if let Ok(mut s) = sklad.lock() {
                            s.insert(imya.to_string(), Arc::new(g));
                        }
                    }
                    Err(e) => eprintln!("Нет героя: {e}"),
                }
            })
        }));
        chtenie
    }
}

impl Kartinki {
    /// Начинает читать картинки одной игры или меню. Прежние такие картинки больше не нужны,
    /// а те, что были с самого начала (`vsegda`), остаются.
    pub fn smenit(&self, nuzhny: Vec<String>, vsegda: impl Fn(&str) -> bool) -> Vec<Coroutine<()>> {
        let mut net = nuzhny.clone();
        if let Ok(mut s) = self.kartinki.lock() {
            s.retain(|kod, _| vsegda(kod) || nuzhny.contains(kod));
            net.retain(|kod| !s.contains_key(kod));
        }
        self.zagruzit(net, &[])
    }
}

/// Холст поверх общего набора и macroquad.
pub struct Ekran<'a> {
    pub hudozhnik: &'a mut Painter,
    pub sklad: &'a Kartinki,
}

fn tsvet(t: Tsvet) -> Color {
    Color::new(
        f32::from(t.r) / 255.0,
        f32::from(t.g) / 255.0,
        f32::from(t.b) / 255.0,
        t.a,
    )
}

impl Holst for Ekran<'_> {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, t: Tsvet) {
        self.hudozhnik.rect(x, y, w, h, tsvet(t));
    }
    fn kartinka(&mut self, k: &Kartinka) {
        self.kartinka_po_uglam(k, &[k.tsvet; 4]);
    }
    fn kartinka_po_uglam(&mut self, k: &Kartinka, tsveta: &[Tsvet; 4]) {
        let Some(tekstura) = self
            .sklad
            .kartinki
            .lock()
            .ok()
            .and_then(|s| s.get(k.kod).cloned())
        else {
            return;
        };
        let ugly = k.ugly(tekstura.height() / tekstura.width().max(1.0));
        let [u, v, w, h] = k.kusok;
        let vertices = ugly
            .iter()
            .zip([(u, v), (u + w, v), (u + w, v + h), (u, v + h)])
            .zip(tsveta)
            .map(|((&(x, y), (tu, tv)), &t)| {
                let (x, y) = self.hudozhnik.view().to_screen(x, y);
                Vertex::new(x, y, 0.0, tu, tv, tsvet(t))
            })
            .collect();
        draw_mesh(&Mesh {
            vertices,
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Some(tekstura),
        });
    }
    fn kukla(&mut self, k: &Kukla) {
        let Some(geroy) = self.sklad.geroi.lock().ok().and_then(|s| s.get(k.geroy).cloned()) else {
            return;
        };
        self.hudozhnik.puppet(
            &geroy,
            k.dvizhenie,
            k.vremya,
            &Placement {
                x: k.x,
                y: k.y,
                scale: k.k,
                flip: k.zerkalno,
            },
            tsvet(Tsvet::rgb(255, 255, 255).s_prozrachnostyu(k.vidimost)),
        );
    }
}
