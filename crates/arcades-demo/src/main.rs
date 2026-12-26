//! Пробный запуск мини-аркад без городка: выбор аркады и ступени, игра
//! мышью или пальцем, музыка по этапам.
//!
//! Запуск: `arcades-demo [папка со звуками]`. В папке ждём `muzyka/*.ogg` и
//! `zvuki/*.ogg`; без папки игра идёт молча. Папку можно назвать и
//! переменной `GORODOK_RESURSY`.
//!
//! `--snimki <папка>`: игра играет сама и сохраняет снимки экрана; так
//! пробный запуск проверяется там, где нет человека с мышью.

mod zvuk;

use arcades::dogovor::{Action, Event, Game, Rng, Shape, Status, Target, TargetId};
use arcades::muzyka::EV_MUZYKA;
use arcades::orehopad::Orehopad;
use arcades::progon::ProstoyRng;
use arcades::shar::PoletNaShare;
use arcades_view::holst::{Holst, Okno, Tsvet};
use arcades_view::obshchee::{self, BELYY, TYOMNYY, ZOLOTOY};
use arcades_view::vvod::{tsel_pod_tochkoy, v_figure, Shagi, Tishina, Zashchita};
use arcades_view::zvuki::Tablitsa;
use arcades_view::{orehopad, resursy, shar};
use macroquad::prelude::*;
use zvuk::{Muzykant, Zvuki};

fn nastroyki_okna() -> Conf {
    Conf {
        window_title: "Городок с почтой: проба аркад".to_string(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        ..Default::default()
    }
}

/// Холст поверх macroquad.
struct Ekran {
    okno: Okno,
}

fn tsvet(t: Tsvet) -> Color {
    Color::new(
        f32::from(t.r) / 255.0,
        f32::from(t.g) / 255.0,
        f32::from(t.b) / 255.0,
        t.a,
    )
}

impl Holst for Ekran {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, t: Tsvet) {
        let (x, y) = self.okno.v_okno(x, y);
        draw_rectangle(x, y, w * self.okno.masshtab, h * self.okno.masshtab, tsvet(t));
    }
    fn krug(&mut self, cx: f32, cy: f32, r: f32, t: Tsvet) {
        self.oval(cx, cy, r, r, t);
    }
    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, t: Tsvet) {
        let (x, y) = self.okno.v_okno(cx, cy);
        draw_ellipse(
            x,
            y,
            rx * self.okno.masshtab,
            ry * self.okno.masshtab,
            0.0,
            tsvet(t),
        );
    }
    fn liniya(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, tolshchina: f32, t: Tsvet) {
        let (a, b) = (self.okno.v_okno(x1, y1), self.okno.v_okno(x2, y2));
        draw_line(a.0, a.1, b.0, b.1, tolshchina * self.okno.masshtab, tsvet(t));
    }
    fn treugolnik(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), t: Tsvet) {
        let p = |(x, y): (f32, f32)| {
            let (x, y) = self.okno.v_okno(x, y);
            vec2(x, y)
        };
        draw_triangle(p(a), p(b), p(c), tsvet(t));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Arkada {
    Orehopad,
    Shar,
}

impl Arkada {
    fn kod(self) -> &'static str {
        match self {
            Arkada::Orehopad => "orehopad",
            Arkada::Shar => "shar",
        }
    }

    /// Через сколько секунд после начала вступления запускаются петли
    /// (поле `osnova_cherez` в списке звуков).
    fn osnova_cherez(self) -> f32 {
        match self {
            Arkada::Orehopad => 2.0,
            Arkada::Shar => 2.5,
        }
    }
}

enum Igra {
    Orehopad(Orehopad, orehopad::Stsena),
    Shar(PoletNaShare),
}

impl Igra {
    fn act(&mut self, id: TargetId, rng: &mut dyn Rng) -> Vec<Event> {
        match self {
            Igra::Orehopad(g, _) => g.act(Action::Select(id), rng),
            Igra::Shar(g) => g.act(Action::Select(id), rng),
        }
    }
    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event> {
        match self {
            Igra::Orehopad(g, _) => g.step(rng),
            Igra::Shar(g) => g.step(rng),
        }
    }
    fn targets(&self) -> Vec<Target> {
        match self {
            Igra::Orehopad(g, _) => g.targets(),
            Igra::Shar(g) => g.targets(),
        }
    }
    fn hint(&self) -> Option<TargetId> {
        match self {
            Igra::Orehopad(g, _) => g.hint(),
            Igra::Shar(g) => g.hint(),
        }
    }
    fn proydena(&self) -> bool {
        let status = match self {
            Igra::Orehopad(g, _) => g.status(),
            Igra::Shar(g) => g.status(),
        };
        matches!(status, Status::Done { .. })
    }
    fn narisovat(&mut self, h: &mut dyn Holst, dt: f32, vremya: f32) {
        match self {
            Igra::Orehopad(g, stsena) => {
                stsena.obnovit(g.view(), dt);
                stsena.narisovat(h, g.view(), vremya);
            }
            Igra::Shar(g) => shar::narisovat(h, g.view(), vremya),
        }
    }
}

/// Одна игра от выбора в меню до похвалы.
struct Seans {
    igra: Igra,
    rng: ProstoyRng,
    tablitsa: Tablitsa,
    shagi: Shagi,
    zashchita: Zashchita,
    tishina: Tishina,
    /// Касания, которые ждут первого шага следующего кадра с шагами.
    zhdut: Vec<TargetId>,
    muzykant: Muzykant,
    vremya: f32,
    /// Сколько секунд назад игра пройдена.
    posle_kontsa: Option<f32>,
    podskazka_zvuchala: bool,
}

impl Seans {
    fn novyy(arkada: Arkada, stupen: u8, zerno: u32, zvuki: &Zvuki) -> Self {
        let mut rng = ProstoyRng::new(zerno);
        let (mut igra, chisla, tablitsa) = match arkada {
            Arkada::Orehopad => (
                Igra::Orehopad(Orehopad::new(), orehopad::Stsena::default()),
                resursy::OREHOPAD_CHISLA,
                resursy::OREHOPAD_ZVUKI,
            ),
            Arkada::Shar => (
                Igra::Shar(PoletNaShare::new()),
                resursy::SHAR_CHISLA,
                resursy::SHAR_ZVUKI,
            ),
        };
        let sobytiya = match &mut igra {
            Igra::Orehopad(g, _) => g.start(stupen, chisla, &mut rng),
            Igra::Shar(g) => g.start(stupen, chisla, &mut rng),
        };
        let mut seans = Seans {
            igra,
            rng,
            // Таблица проверена тестом; если её испортили, игра идёт без звуков событий.
            tablitsa: Tablitsa::iz_json(tablitsa).unwrap_or_default(),
            shagi: Shagi::default(),
            zashchita: Zashchita::default(),
            tishina: Tishina::default(),
            zhdut: Vec::new(),
            muzykant: Muzykant::novyy(zvuki.muzyka(arkada.kod()), arkada.osnova_cherez()),
            vremya: 0.0,
            posle_kontsa: None,
            podskazka_zvuchala: false,
        };
        seans.muzykant.nachat();
        seans.sobytiya(&sobytiya, zvuki);
        seans
    }

    fn sobytiya(&mut self, sobytiya: &[Event], zvuki: &Zvuki) {
        for s in sobytiya {
            if s.code == EV_MUZYKA {
                self.muzykant.uroven(s.n);
            } else if let Some(kod) = self.tablitsa.zvuk(s) {
                zvuki.sygrat(&kod);
            }
        }
    }

    /// Касание в точке холста. Возвращает `true`, если нажата кнопка «назад».
    fn kasanie(&mut self, x: f32, y: f32) -> bool {
        let nazad = Shape::Circle {
            cx: obshchee::NAZAD_X as i32,
            cy: obshchee::NAZAD_Y as i32,
            r: obshchee::NAZAD_R as i32,
        };
        if v_figure(&nazad, x, y) {
            return true;
        }
        self.tishina.kasanie();
        self.podskazka_zvuchala = false;
        if let Some(id) = tsel_pod_tochkoy(&self.igra.targets(), x, y) {
            if self.zashchita.prinyat() {
                self.zhdut.push(id);
            }
        }
        false
    }

    fn kadr(&mut self, dt: f32, zvuki: &Zvuki) {
        self.vremya += dt;
        self.zashchita.kadr(dt);
        self.muzykant.kadr(dt);
        if let Some(t) = &mut self.posle_kontsa {
            *t += dt;
            return;
        }
        self.tishina.kadr(dt);
        let shagov = self.shagi.kadr(dt);
        for nomer in 0..shagov {
            if nomer == 0 {
                // Действия кадра идут перед его первым шагом.
                for id in std::mem::take(&mut self.zhdut) {
                    let s = self.igra.act(id, &mut self.rng);
                    self.sobytiya(&s, zvuki);
                }
            }
            let s = self.igra.step(&mut self.rng);
            self.sobytiya(&s, zvuki);
            if self.igra.proydena() {
                self.posle_kontsa = Some(0.0);
                self.muzykant.final_();
                break;
            }
        }
    }

    fn narisovat(&mut self, h: &mut dyn Holst, dt: f32, zvuki: &Zvuki) {
        self.igra.narisovat(h, dt, self.vremya);
        if self.posle_kontsa.is_none() && self.tishina.pora_podskazat() {
            // Подсказку спрашиваем каждый кадр: во время паузы её может не быть.
            if let Some(id) = self.igra.hint() {
                if let Some(t) = self.igra.targets().into_iter().find(|t| t.id == id) {
                    obshchee::podskazka(h, &t.shape, self.vremya);
                    if !self.podskazka_zvuchala {
                        zvuki.sygrat("podskazka");
                        self.podskazka_zvuchala = true;
                    }
                }
            }
        }
        if let Some(t) = self.posle_kontsa {
            obshchee::pohvala(h, t);
        }
        obshchee::knopka_nazad(h);
    }
}

/// Цели меню: две аркады и три ступени.
const MENYU_OREHOPAD: TargetId = 0;
const MENYU_SHAR: TargetId = 1;
const MENYU_STUPEN: TargetId = 10;

fn tseli_menyu() -> Vec<Target> {
    let mut tseli = vec![
        Target {
            id: MENYU_OREHOPAD,
            shape: Shape::Rect {
                x: 300,
                y: 150,
                w: 560,
                h: 560,
            },
            on_touch: true,
        },
        Target {
            id: MENYU_SHAR,
            shape: Shape::Rect {
                x: 1060,
                y: 150,
                w: 560,
                h: 560,
            },
            on_touch: true,
        },
    ];
    for i in 0..3u16 {
        tseli.push(Target {
            id: MENYU_STUPEN + i,
            shape: Shape::Circle {
                cx: 660 + 300 * i32::from(i),
                cy: 900,
                r: 90,
            },
            on_touch: true,
        });
    }
    tseli
}

fn narisovat_menyu(h: &mut dyn Holst, stupen: u8, vremya: f32) {
    h.pryamougolnik(0.0, 0.0, 1920.0, 1080.0, Tsvet::rgb(250, 240, 215));
    // «Орехопад»: орех над корзинкой.
    h.pryamougolnik(300.0, 150.0, 560.0, 560.0, Tsvet::rgb(244, 222, 184));
    let prygaet = 20.0 * (vremya * 2.0).sin();
    h.oval(580.0, 330.0 + prygaet, 70.0, 85.0, Tsvet::rgb(160, 100, 50));
    h.oval(580.0, 275.0 + prygaet, 76.0, 40.0, Tsvet::rgb(95, 65, 40));
    h.oval(580.0, 540.0, 190.0, 40.0, Tsvet::rgb(150, 95, 50));
    h.pryamougolnik(415.0, 540.0, 330.0, 90.0, Tsvet::rgb(150, 95, 50));
    h.oval(580.0, 540.0, 160.0, 26.0, Tsvet::rgb(95, 60, 35));
    // «Полёт на шаре»: шар и искорка.
    h.pryamougolnik(1060.0, 150.0, 560.0, 560.0, Tsvet::rgb(150, 205, 245));
    let letit = 15.0 * (vremya * 1.5).sin();
    h.pryamougolnik(1270.0, 560.0 + letit, 80.0, 50.0, Tsvet::rgb(150, 100, 60));
    h.oval(1310.0, 410.0 + letit, 130.0, 145.0, Tsvet::rgb(235, 90, 80));
    h.oval(1310.0, 410.0 + letit, 60.0, 145.0, Tsvet::rgb(250, 190, 90));
    obshchee::zvezda(h, 1520.0, 250.0, 60.0, ZOLOTOY);
    // Ступени: один, два и три кружка; выбранная обведена.
    for i in 0..3u8 {
        let x = 660.0 + 300.0 * f32::from(i);
        if i + 1 == stupen {
            h.krug(x, 900.0, 108.0, ZOLOTOY);
        }
        h.krug(x, 900.0, 90.0, BELYY);
        for k in 0..=i {
            let dx = (f32::from(k) - f32::from(i) / 2.0) * 44.0;
            h.krug(x + dx, 900.0, 17.0, TYOMNYY);
        }
    }
}

/// Режим снимков: какие касания делает игра сама и когда сохраняет экран.
struct Snimki {
    papka: String,
    nomer: u32,
    /// Сколько игр уже сыграно, сколько кадров прошло в меню и сколько снимков в этой игре.
    seansov: u32,
    v_menyu: u32,
    v_seanse: u32,
}

impl Snimki {
    fn sohranit(&mut self, imya: &str) {
        let put = format!("{}/{:02}-{}.png", self.papka, self.nomer, imya);
        get_screen_data().export_png(&put);
        self.nomer += 1;
    }
}

#[macroquad::main(nastroyki_okna)]
async fn main() {
    let argumenty: Vec<String> = std::env::args().skip(1).collect();
    let mut snimki = argumenty
        .iter()
        .position(|a| a == "--snimki")
        .and_then(|i| argumenty.get(i + 1))
        .map(|p| Snimki {
            papka: p.clone(),
            nomer: 0,
            seansov: 0,
            v_menyu: 0,
            v_seanse: 0,
        });
    let papka_zvukov = argumenty
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && (*i == 0 || argumenty[i - 1] != "--snimki"))
        .map(|(_, a)| a.clone())
        .or_else(|| std::env::var("GORODOK_RESURSY").ok())
        .unwrap_or_else(|| "resursy".to_string());

    // Пока звуки читаются, на экране три точки.
    clear_background(Color::new(0.98, 0.94, 0.84, 1.0));
    for i in 0..3 {
        draw_circle(
            screen_width() / 2.0 - 60.0 + 60.0 * i as f32,
            screen_height() / 2.0,
            14.0,
            DARKBROWN,
        );
    }
    next_frame().await;
    let zvuki = Zvuki::zagruzit(&papka_zvukov, &["orehopad", "shar"]).await;

    let mut seans: Option<Seans> = None;
    let mut stupen = 1u8;
    let mut zerno = (macroquad::miniquad::date::now() as u64 % 1_000_000) as u32 + 1;
    let mut vremya_menyu = 0.0f32;
    loop {
        // В режиме снимков время идёт ровно по 1/60 секунды.
        let dt = if snimki.is_some() {
            1.0 / 60.0
        } else {
            get_frame_time().min(0.25)
        };
        let okno = Okno::novoe(screen_width(), screen_height());
        let mut kasanie = if is_mouse_button_pressed(MouseButton::Left) {
            let (x, y) = mouse_position();
            Some(okno.v_holst(x, y))
        } else {
            None
        };
        if let Some(s) = &mut snimki {
            kasanie = None;
            if seans.is_none() {
                // Меню: снимок, выбор второй ступени, потом по очереди обе аркады.
                s.v_menyu += 1;
                match (s.seansov, s.v_menyu) {
                    (0, 4) => kasanie = Some((960.0, 900.0)),
                    (0, 6) => kasanie = Some((580.0, 430.0)),
                    (1, 3) => kasanie = Some((1340.0, 430.0)),
                    (2, _) => break,
                    _ => {}
                }
            } else if let Some(se) = &mut seans {
                // Игра сама нажимает на подсказанную цель, но не каждый раз:
                // на снимках видны и промахи.
                let idyot = (se.vremya * 60.0) as u32;
                if idyot.is_multiple_of(45) && (idyot / 600) % 2 == 1 {
                    if let Some(t) = se
                        .igra
                        .hint()
                        .and_then(|id| se.igra.targets().into_iter().find(|t| t.id == id))
                    {
                        kasanie = Some(match t.shape {
                            Shape::Rect { x, y, w, h } => ((x + w / 2) as f32, (y + h / 2) as f32),
                            Shape::Circle { cx, cy, .. } => (cx as f32, cy as f32),
                        });
                    }
                }
            }
        }

        let mut ekran = Ekran { okno };
        clear_background(BLACK);
        let mut v_menyu = false;
        match &mut seans {
            None => {
                vremya_menyu += dt;
                if let Some((x, y)) = kasanie {
                    match tsel_pod_tochkoy(&tseli_menyu(), x, y) {
                        Some(id) if id >= MENYU_STUPEN => stupen = (id - MENYU_STUPEN + 1) as u8,
                        Some(id) => {
                            let arkada = if id == MENYU_OREHOPAD {
                                Arkada::Orehopad
                            } else {
                                Arkada::Shar
                            };
                            zerno = zerno.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) | 1;
                            seans = Some(Seans::novyy(arkada, stupen, zerno, &zvuki));
                        }
                        None => {}
                    }
                }
                narisovat_menyu(&mut ekran, stupen, vremya_menyu);
                if let Some(sn) = &mut snimki {
                    if sn.seansov == 0 && sn.v_menyu == 3 {
                        sn.sohranit("menyu");
                    }
                }
            }
            Some(s) => {
                if let Some((x, y)) = kasanie {
                    // После похвалы любое касание возвращает в меню.
                    v_menyu = s.kasanie(x, y) || s.posle_kontsa.is_some_and(|t| t > 1.0);
                }
                s.kadr(dt, &zvuki);
                s.narisovat(&mut ekran, dt, &zvuki);
                v_menyu |= s.posle_kontsa.is_some_and(|t| t > 6.0);
                if let Some(sn) = &mut snimki {
                    let idyot = (s.vremya * 60.0) as u32;
                    if s.posle_kontsa.is_some_and(|t| t > 1.5) {
                        sn.sohranit(&format!("{}-pohvala", sn.seansov));
                        v_menyu = true;
                    } else if s.posle_kontsa.is_none() && idyot % 300 == 200 && sn.v_seanse < 5 {
                        sn.sohranit(&format!("{}-igra", sn.seansov));
                        sn.v_seanse += 1;
                    }
                    if v_menyu {
                        sn.seansov += 1;
                        sn.v_seanse = 0;
                        sn.v_menyu = 0;
                    }
                }
            }
        }
        if v_menyu {
            if let Some(s) = &mut seans {
                s.muzykant.ostanovit();
            }
            seans = None;
        }
        next_frame().await;
    }
}
