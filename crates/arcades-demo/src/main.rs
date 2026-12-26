//! Пробный запуск мини-аркад без городка: выбор аркады и ступени, игра
//! мышью или пальцем, музыка по этапам.
//!
//! Запуск: `arcades-demo [папка со звуками]`. В папке ждём `muzyka/*.ogg` и
//! `zvuki/*.ogg`; без папки игра идёт молча. Папку можно назвать и
//! переменной `GORODOK_RESURSY`; иначе ищем папку `resursy` рядом с программой.
//!
//! `--snimki <папка>`: игра играет сама и сохраняет снимки экрана; так
//! пробный запуск проверяется там, где нет человека с мышью.

mod nazhatiya;
mod zvuk;

use arcades::dogovor::{Action, Event, Game, Rng, Shape, Status, Target, TargetId};
use arcades::muzyka::EV_MUZYKA;
use arcades::orehopad::Orehopad;
use arcades::progon::ProstoyRng;
use arcades::shar::PoletNaShare;
use arcades_view::holst::{Holst, Okno, Tsvet, HOLST_H, HOLST_W};
use arcades_view::obshchee::{self, BELYY, TYOMNYY, ZOLOTOY};
use arcades_view::vvod::{tsel_pod_tochkoy, Paltsy, Shagi, Tishina, Zashchita};
use arcades_view::zvuki::Tablitsa;
use arcades_view::{orehopad, resursy, shar};
use macroquad::experimental::coroutines::Coroutine;
use macroquad::prelude::*;
use nazhatiya::{Nazhatie, Nazhatiya};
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
    /// Сколько звуков событий уже сыграно: по нему чередуются варианты.
    sygrano: u32,
    shagi: Shagi,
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
            sygrano: 0,
            shagi: Shagi::default(),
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
            } else if let Some(kod) = self.tablitsa.zvuk(s, self.sygrano) {
                zvuki.sygrat(&kod);
                self.sygrano = self.sygrano.wrapping_add(1);
            }
        }
    }

    /// Все цели на экране: цели игры и кнопка «назад». После похвалы вместо
    /// целей игры весь экран возвращает в меню.
    fn tseli(&self) -> Vec<Target> {
        let mut tseli = vec![Target {
            id: NAZAD,
            shape: Shape::Circle {
                cx: obshchee::NAZAD_X as i32,
                cy: obshchee::NAZAD_Y as i32,
                r: obshchee::NAZAD_R as i32,
            },
            on_touch: true,
        }];
        match self.posle_kontsa {
            None => tseli.extend(self.igra.targets()),
            Some(t) if t > 1.0 => tseli.push(Target {
                id: NAZAD,
                shape: Shape::Rect {
                    x: 0,
                    y: 0,
                    w: 1920,
                    h: 1080,
                },
                on_touch: true,
            }),
            Some(_) => {}
        }
        tseli
    }

    fn kadr(&mut self, dt: f32, zvuki: &Zvuki) {
        self.vremya += dt;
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

/// Кнопка «назад» и касание после похвалы.
const NAZAD: TargetId = 1000;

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
                y: 180,
                w: 560,
                h: 560,
            },
            on_touch: true,
        },
        Target {
            id: MENYU_SHAR,
            shape: Shape::Rect {
                x: 1060,
                y: 180,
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
    h.pryamougolnik(300.0, 180.0, 560.0, 560.0, Tsvet::rgb(244, 222, 184));
    let prygaet = 20.0 * (vremya * 2.0).sin();
    h.oval(580.0, 330.0 + prygaet, 70.0, 85.0, Tsvet::rgb(160, 100, 50));
    h.oval(580.0, 275.0 + prygaet, 76.0, 40.0, Tsvet::rgb(95, 65, 40));
    h.oval(580.0, 540.0, 190.0, 40.0, Tsvet::rgb(150, 95, 50));
    h.pryamougolnik(415.0, 540.0, 330.0, 90.0, Tsvet::rgb(150, 95, 50));
    h.oval(580.0, 540.0, 160.0, 26.0, Tsvet::rgb(95, 60, 35));
    // «Полёт на шаре»: шар и искорка.
    h.pryamougolnik(1060.0, 180.0, 560.0, 560.0, Tsvet::rgb(150, 205, 245));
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

/// Чёрные поля вокруг холста, поверх всего, что вылезло за его край.
fn polya(okno: &Okno) {
    let (sh, v) = (screen_width(), screen_height());
    let (x0, y0) = okno.v_okno(0.0, 0.0);
    let (x1, y1) = okno.v_okno(HOLST_W, HOLST_H);
    if x0 > 0.0 {
        draw_rectangle(0.0, 0.0, x0, v, BLACK);
        draw_rectangle(x1, 0.0, sh - x1, v, BLACK);
    }
    if y0 > 0.0 {
        draw_rectangle(0.0, 0.0, sh, y0, BLACK);
        draw_rectangle(0.0, y1, sh, v - y1, BLACK);
    }
}

/// Пока читается музыка: три кружка по очереди подпрыгивают.
fn narisovat_zagruzku(h: &mut dyn Holst, vremya: f32) {
    h.pryamougolnik(0.0, 0.0, HOLST_W, HOLST_H, Tsvet::rgb(250, 240, 215));
    for i in 0..3u8 {
        let y = 540.0 - 40.0 * (vremya * 4.0 - f32::from(i) * 0.7).sin().max(0.0);
        h.krug(860.0 + 100.0 * f32::from(i), y, 30.0, TYOMNYY);
    }
}

/// Папка со звуками: из запуска, из переменной или рядом с программой.
fn papka_zvukov(argumenty: &[String]) -> String {
    let nazvana = argumenty
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && (*i == 0 || argumenty[i - 1] != "--snimki"))
        .map(|(_, a)| a.clone())
        .or_else(|| std::env::var_os("GORODOK_RESURSY").map(|v| v.to_string_lossy().into_owned()));
    if let Some(papka) = nazvana {
        return papka;
    }
    let ryadom = std::env::current_exe()
        .ok()
        .and_then(|p| Some(p.parent()?.join("resursy")));
    match ryadom {
        Some(p) if p.is_dir() => p.to_string_lossy().into_owned(),
        _ => "resursy".to_string(),
    }
}

/// Что сейчас на экране.
enum Mesto {
    Menyu,
    /// Музыка выбранной аркады ещё читается.
    Zagruzka {
        arkada: Arkada,
        chtenie: Coroutine<()>,
        proshlo: f32,
    },
    Igra(Box<Seans>),
}

/// Больше пяти предметов в этих аркадах не собирают.
const NAIBOLSHIY_SCHYOT: u32 = 5;

/// Дольше этого музыку не ждём: играем без неё.
const ZHDAT_MUZYKU: f32 = 15.0;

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

impl Snimki {
    /// Касание, которое игра делает сама за человека.
    fn kasanie(&mut self, mesto: &Mesto) -> Option<(f32, f32)> {
        match mesto {
            Mesto::Menyu => {
                // Выбор второй ступени, потом по очереди обе аркады.
                self.v_menyu += 1;
                match (self.seansov, self.v_menyu) {
                    (0, 14) => Some((960.0, 900.0)),
                    (0, 28) => Some((580.0, 430.0)),
                    (1, 14) => Some((1340.0, 430.0)),
                    _ => None,
                }
            }
            Mesto::Zagruzka { .. } => None,
            Mesto::Igra(s) => {
                // Нажимает на подсказанную цель, но с перерывами: на снимках
                // видны и промахи, и подсказка, и помощь.
                let shag = (s.vremya * 60.0) as u32;
                if !shag.is_multiple_of(45) || (shag / 600).is_multiple_of(2) {
                    return None;
                }
                let id = s.igra.hint()?;
                let t = s.igra.targets().into_iter().find(|t| t.id == id)?;
                Some(match t.shape {
                    Shape::Rect { x, y, w, h } => ((x + w / 2) as f32, (y + h / 2) as f32),
                    Shape::Circle { cx, cy, .. } => (cx as f32, cy as f32),
                })
            }
        }
    }

    /// Снимок, если пора. Возвращает `true`, когда игру пора закончить.
    fn posle_kadra(&mut self, mesto: &Mesto) -> bool {
        match mesto {
            Mesto::Menyu if self.seansov == 0 && self.v_menyu == 3 => self.sohranit("menyu"),
            Mesto::Igra(s) => {
                let shag = (s.vremya * 60.0) as u32;
                if s.posle_kontsa.is_some_and(|t| t > 1.5) {
                    self.sohranit(&format!("{}-pohvala", self.seansov));
                    self.seansov += 1;
                    self.v_seanse = 0;
                    self.v_menyu = 0;
                    return true;
                }
                if s.posle_kontsa.is_none() && shag % 300 == 200 && self.v_seanse < 5 {
                    self.sohranit(&format!("{}-igra", self.seansov));
                    self.v_seanse += 1;
                }
            }
            _ => {}
        }
        false
    }
}

#[macroquad::main(nastroyki_okna)]
async fn main() {
    let argumenty: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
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
    if let Some(s) = &snimki {
        if let Err(e) = std::fs::create_dir_all(&s.papka) {
            eprintln!("Не могу создать папку для снимков {}: {e}", s.papka);
            return;
        }
    }

    // Звуки событий читаются, пока на экране меню.
    let zvuki = Zvuki::novye(papka_zvukov(&argumenty));
    let mut kody: Vec<String> = [resursy::OREHOPAD_ZVUKI, resursy::SHAR_ZVUKI]
        .iter()
        .flat_map(|t| {
            Tablitsa::iz_json(t)
                .unwrap_or_default()
                .vse_kody(NAIBOLSHIY_SCHYOT)
        })
        .collect();
    kody.push("podskazka".to_string());
    kody.sort();
    kody.dedup();
    let _chtenie = zvuki.zagruzit_zvuki(kody);

    let mut nazhatiya = Nazhatiya::novye();
    let mut paltsy = Paltsy::default();
    let mut zashchita = Zashchita::default();
    let mut mesto = Mesto::Menyu;
    let mut stupen = 1u8;
    let mut zerno = (macroquad::miniquad::date::now() as u64 % 1_000_000) as u32 + 1;
    let mut vremya = 0.0f32;
    loop {
        // В режиме снимков время идёт ровно по 1/60 секунды.
        let dt = if snimki.is_some() {
            1.0 / 60.0
        } else {
            get_frame_time().min(0.25)
        };
        vremya += dt;
        let okno = Okno::novoe(screen_width(), screen_height());

        let mut sobytiya = nazhatiya.za_kadr();
        if let Some(s) = &mut snimki {
            sobytiya.clear();
            if let Some((x, y)) = s.kasanie(&mesto) {
                let (x, y) = okno.v_okno(x, y);
                sobytiya = vec![
                    Nazhatie::Nachalo { palets: 0, x, y },
                    Nazhatie::Konets { palets: 0 },
                ];
            }
        }

        // Одна защита от дребезга на всё: и на меню, и на игру, и на «назад».
        zashchita.kadr(dt);
        let mut vybrano = Vec::new();
        for n in sobytiya {
            match n {
                Nazhatie::Konets { palets } => paltsy.podnyal(palets),
                Nazhatie::Nachalo { palets, x, y } => {
                    let (x, y) = okno.v_holst(x, y);
                    let tseli = match &mesto {
                        Mesto::Menyu => tseli_menyu(),
                        Mesto::Zagruzka { .. } => Vec::new(),
                        Mesto::Igra(s) => s.tseli(),
                    };
                    let tsel = tsel_pod_tochkoy(&tseli, x, y);
                    if !paltsy.nachal(palets, tsel.is_some()) {
                        continue;
                    }
                    if let Mesto::Igra(s) = &mut mesto {
                        // Любое касание, даже мимо, отодвигает подсказку.
                        s.tishina.kasanie();
                        s.podskazka_zvuchala = false;
                    }
                    if let Some(id) = tsel {
                        if zashchita.prinyat() {
                            vybrano.push(id);
                        }
                    }
                }
            }
        }

        let mut ekran = Ekran { okno };
        clear_background(BLACK);
        let mut dalshe = None;
        match &mut mesto {
            Mesto::Menyu => {
                // За кадр меню слушает одно касание: следующее уже не ему.
                match vybrano.first() {
                    Some(&id) if id >= MENYU_STUPEN => stupen = (id - MENYU_STUPEN + 1) as u8,
                    Some(&id) => {
                        let arkada = if id == MENYU_OREHOPAD {
                            Arkada::Orehopad
                        } else {
                            Arkada::Shar
                        };
                        dalshe = Some(Mesto::Zagruzka {
                            arkada,
                            chtenie: zvuki.zagruzit_muzyku(arkada.kod()),
                            proshlo: 0.0,
                        });
                    }
                    None => {}
                }
                narisovat_menyu(&mut ekran, stupen, vremya);
            }
            Mesto::Zagruzka {
                arkada,
                chtenie,
                proshlo,
            } => {
                *proshlo += dt;
                narisovat_zagruzku(&mut ekran, *proshlo);
                if chtenie.is_done() || *proshlo > ZHDAT_MUZYKU {
                    zerno = zerno.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) | 1;
                    dalshe = Some(Mesto::Igra(Box::new(Seans::novyy(
                        *arkada, stupen, zerno, &zvuki,
                    ))));
                }
            }
            Mesto::Igra(s) => {
                if vybrano.contains(&NAZAD) || s.posle_kontsa.is_some_and(|t| t > 6.0) {
                    s.muzykant.ostanovit();
                    dalshe = Some(Mesto::Menyu);
                } else {
                    s.zhdut.append(&mut vybrano);
                    s.kadr(dt, &zvuki);
                }
                s.narisovat(&mut ekran, dt, &zvuki);
            }
        }
        polya(&okno);
        if let Some(s) = &mut snimki {
            if s.posle_kadra(&mesto) {
                if let Mesto::Igra(i) = &mut mesto {
                    i.muzykant.ostanovit();
                }
                if s.seansov >= 2 {
                    break;
                }
                dalshe = Some(Mesto::Menyu);
            }
        }
        if let Some(m) = dalshe {
            mesto = m;
        }
        next_frame().await;
    }
}
