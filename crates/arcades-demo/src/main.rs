//! Пробный запуск мини-аркад без городка: выбор аркады и ступени, игра
//! мышью или пальцем, музыка по этапам.
//!
//! Запуск: `arcades-demo [папка со звуками]`. В папке ждём `muzyka/*.ogg` и
//! `zvuki/*.ogg`; без папки игра идёт молча. Папку можно назвать и
//! переменной `GORODOK_RESURSY`; иначе ищем папку `resursy` рядом с программой.
//!
//! `--snimki <папка>`: игра играет сама и сохраняет снимки экрана; так
//! пробный запуск проверяется там, где нет человека с мышью.

mod igra;
mod menyu;
mod zvuk;

use arcades::muzyka::EV_MUZYKA;
use arcades_view::holst::{Holst, Tsvet};
use arcades_view::obshchee::{self, Tishina, TYOMNYY};
use arcades_view::resursy::{Arkada, ARKADY, ZVUK_PODSKAZKI};
use arcades_view::zvuki::{kody_vseh_arkad, Ozvuchka, Tablitsa};
use contract::rng::Xorshift32;
use contract::{Event, Shape, Target, TargetId, Trigger, CANVAS_H, CANVAS_W};
use igra::{zapustit, Zapushchennaya};
use kit::canvas::Viewport;
use kit::clock::StepClock;
use kit::gesture::{Gestures, Outcome, RawInput};
use kit::gfx::Painter;
use kit::input::Input;
use macroquad::experimental::coroutines::Coroutine;
use macroquad::prelude::{
    clear_background, draw_line, draw_mesh, draw_rectangle, draw_triangle, get_frame_time, get_screen_data,
    next_frame, vec2, Color, Conf, Mesh, Vertex, BLACK,
};
use menyu::Vybor;
use zvuk::{Muzykant, Zvuki};

fn nastroyki_okna() -> Conf {
    Conf {
        window_title: "Городок с почтой: проба аркад".to_string(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        // Как в игре: иначе эмулятор Android не находит подходящий режим экрана.
        sample_count: 0,
        ..Default::default()
    }
}

/// Холст поверх macroquad: простых фигур в общем наборе пока нет.
struct Ekran {
    okno: Viewport,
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
        let (x, y) = self.okno.to_screen(x, y);
        draw_rectangle(x, y, w * self.okno.scale, h * self.okno.scale, tsvet(t));
    }
    fn krug(&mut self, cx: f32, cy: f32, r: f32, t: Tsvet) {
        self.oval(cx, cy, r, r, t);
    }
    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, t: Tsvet) {
        // Готовый овал движка всегда из 20 граней: на больших видны углы.
        let (rx, ry) = (rx * self.okno.scale, ry * self.okno.scale);
        let graney = (rx.max(ry) / 2.0).clamp(16.0, 72.0) as u16;
        let (x, y) = self.okno.to_screen(cx, cy);
        let vershina = |x, y| Vertex::new(x, y, 0.0, 0.0, 0.0, tsvet(t));
        let mut vertices = vec![vershina(x, y)];
        vertices.extend((0..graney).map(|i| {
            let ugol = f32::from(i) * std::f32::consts::TAU / f32::from(graney);
            vershina(x + rx * ugol.cos(), y + ry * ugol.sin())
        }));
        draw_mesh(&Mesh {
            vertices,
            indices: (0..graney)
                .flat_map(|i| [0, i + 1, (i + 1) % graney + 1])
                .collect(),
            texture: None,
        });
    }
    fn liniya(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, tolshchina: f32, t: Tsvet) {
        let (a, b) = (self.okno.to_screen(x1, y1), self.okno.to_screen(x2, y2));
        draw_line(a.0, a.1, b.0, b.1, tolshchina * self.okno.scale, tsvet(t));
    }
    fn treugolnik(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), t: Tsvet) {
        let p = |(x, y): (f32, f32)| {
            let (x, y) = self.okno.to_screen(x, y);
            vec2(x, y)
        };
        draw_triangle(p(a), p(b), p(c), tsvet(t));
    }
}

/// Кнопка «назад» и касание после похвалы.
const NAZAD: TargetId = TargetId(1000);

/// Сколько секунд похвалу нельзя пропустить касанием: ребёнок, который ещё
/// стучит по экрану, должен успеть её увидеть.
const POHVALA_NE_MENSHE: f32 = 2.5;

/// Одна игра от выбора в меню до похвалы.
struct Seans {
    igra: Box<dyn Zapushchennaya>,
    rng: Xorshift32,
    ozvuchka: Ozvuchka,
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
    fn novyy(arkada: &Arkada, stupen: u8, zerno: u32, zvuki: &Zvuki) -> Self {
        let mut rng = Xorshift32::new(zerno);
        let (igra, sobytiya) = zapustit(arkada, stupen, &mut rng);
        let mut seans = Seans {
            igra,
            rng,
            // Таблица проверена тестом; если её испортили, игра идёт без звуков событий.
            ozvuchka: Ozvuchka::novaya(Tablitsa::iz_json(arkada.zvuki).unwrap_or_default()),
            tishina: Tishina::default(),
            zhdut: Vec::new(),
            muzykant: Muzykant::novyy(zvuki.muzyka(arkada.kod), arkada.osnova_cherez),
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
                self.muzykant.uroven(s.value);
            } else if let Some(kod) = self.ozvuchka.zvuk(s) {
                zvuki.sygrat(&kod);
            }
        }
    }

    /// Все цели на экране: цели игры и кнопка «назад». После похвалы вместо
    /// целей игры весь экран возвращает в меню.
    fn tseli(&self) -> Vec<Target> {
        let nazad = |shape| Target {
            id: NAZAD,
            shape,
            trigger: Trigger::OnTouch,
        };
        let mut tseli = vec![nazad(Shape::Circle {
            cx: obshchee::NAZAD_X as i32,
            cy: obshchee::NAZAD_Y as i32,
            r: obshchee::NAZAD_R as i32,
        })];
        match self.posle_kontsa {
            None => tseli.extend(self.igra.targets()),
            Some(t) if t > POHVALA_NE_MENSHE => tseli.push(nazad(Shape::Rect {
                x: 0,
                y: 0,
                w: CANVAS_W,
                h: CANVAS_H,
            })),
            Some(_) => {}
        }
        tseli
    }

    /// Касание, даже мимо целей, отодвигает подсказку.
    fn kosnulis(&mut self) {
        self.tishina.kasanie();
        self.podskazka_zvuchala = false;
    }

    fn kadr(&mut self, dt: f32, shagov: u32, zvuki: &Zvuki) {
        self.vremya += dt;
        self.muzykant.kadr(dt);
        if let Some(t) = &mut self.posle_kontsa {
            *t += dt;
            return;
        }
        self.tishina.kadr(dt);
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
                        zvuki.sygrat(ZVUK_PODSKAZKI);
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

/// Пока читается музыка: три кружка по очереди подпрыгивают.
fn narisovat_zagruzku(h: &mut dyn Holst, vremya: f32) {
    h.pryamougolnik(
        0.0,
        0.0,
        CANVAS_W as f32,
        CANVAS_H as f32,
        Tsvet::rgb(250, 240, 215),
    );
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
    /// `proshlo`: сколько секунд меню на экране.
    Menyu {
        proshlo: f32,
    },
    /// Музыка выбранной аркады ещё читается.
    Zagruzka {
        arkada: &'static Arkada,
        chtenie: Coroutine<()>,
        proshlo: f32,
    },
    Igra(Box<Seans>),
}

impl Mesto {
    fn menyu() -> Self {
        Mesto::Menyu { proshlo: 0.0 }
    }

    fn tseli(&self) -> Vec<Target> {
        match self {
            // Сразу после игры меню не слушает: второй быстрый удар пальцем
            // после похвалы не должен тут же запустить другую аркаду.
            Mesto::Menyu { proshlo } if *proshlo < 0.4 => Vec::new(),
            Mesto::Menyu { .. } => menyu::tseli(),
            Mesto::Zagruzka { .. } => Vec::new(),
            Mesto::Igra(s) => s.tseli(),
        }
    }
}

/// Дольше этого музыку не ждём: играем без неё.
const ZHDAT_MUZYKU: f32 = 15.0;

/// Режим снимков: какие касания делает игра сама и когда сохраняет экран.
#[derive(Default)]
struct Snimki {
    papka: String,
    nomer: u32,
    /// Сколько игр уже сыграно, сколько кадров прошло в меню и сколько снимков в этой игре.
    seansov: usize,
    v_menyu: u32,
    v_seanse: u32,
}

/// Середина цели.
fn seredina(f: &Shape) -> (f32, f32) {
    let (x, y, w, h) = f.bounds();
    ((x + w / 2) as f32, (y + h / 2) as f32)
}

impl Snimki {
    fn sohranit(&mut self, imya: &str) {
        let put = format!("{}/{:02}-{}.png", self.papka, self.nomer, imya);
        get_screen_data().export_png(&put);
        self.nomer += 1;
    }

    /// Касание, которое игра делает сама за человека.
    fn kasanie(&mut self, mesto: &Mesto) -> Option<(f32, f32)> {
        let tseli = mesto.tseli();
        let nazhat =
            |tak: &dyn Fn(&Target) -> bool| tseli.iter().find(|t| tak(t)).map(|t| seredina(&t.shape));
        match mesto {
            Mesto::Menyu { .. } => {
                // Выбор второй ступени, потом по очереди все аркады.
                self.v_menyu += 1;
                match self.v_menyu {
                    40 if self.seansov == 0 => nazhat(&|t| menyu::vybor(t.id) == Some(Vybor::Stupen(2))),
                    60 => nazhat(&|t| menyu::vybor(t.id) == Some(Vybor::Arkada(self.seansov))),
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
                nazhat(&|t| t.id == id)
            }
        }
    }

    /// Снимок, если пора. Возвращает `true`, когда игру пора закончить.
    fn posle_kadra(&mut self, mesto: &Mesto) -> bool {
        match mesto {
            Mesto::Menyu { .. } if self.seansov == 0 && self.v_menyu == 3 => self.sohranit("menyu"),
            Mesto::Igra(s) => {
                let shag = (s.vremya * 60.0) as u32;
                if s.posle_kontsa.is_some_and(|t| t > 1.5) {
                    self.sohranit(&format!("{}-pohvala", self.seansov));
                    self.seansov += 1;
                    self.v_seanse = 0;
                    self.v_menyu = 0;
                    return true;
                }
                if s.posle_kontsa.is_none() && shag % 300 == 200 && self.v_seanse < 8 {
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
            ..Default::default()
        });
    if let Some(s) = &snimki {
        if let Err(e) = std::fs::create_dir_all(&s.papka) {
            eprintln!("Не могу создать папку для снимков {}: {e}", s.papka);
            return;
        }
    }

    // Звуки событий читаются, пока на экране меню.
    let zvuki = Zvuki::novye(papka_zvukov(&argumenty));
    let _chtenie = zvuki.zagruzit_zvuki(kody_vseh_arkad().unwrap_or_default());

    let mut hudozhnik = Painter::new();
    let mut vvod = Input::new();
    let mut zhesty = Gestures::new();
    let mut chasy = StepClock::new();
    let mut mesto = Mesto::menyu();
    let mut stupen = 1u8;
    // Окно не активно: игра и музыка стоят. Продолжает возврат в окно или любое
    // касание: в браузере о возврате сообщают не всегда.
    let mut pauza = false;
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
        if hudozhnik.begin() {
            // Размер окна сменился: начатое касание уже не там.
            zhesty.cancel();
        }
        let okno = *hudozhnik.view();

        let mut syroe = vvod.poll();
        if let Some(s) = &mut snimki {
            syroe.clear();
            if let Some((x, y)) = s.kasanie(&mesto) {
                let (x, y) = okno.to_screen(x, y);
                syroe = vec![
                    RawInput::Down { pointer: 0, x, y },
                    RawInput::Up { pointer: 0, x, y },
                ];
            }
        }
        let mut vybrano = Vec::new();
        for s in syroe {
            let kosnulis = matches!(s, RawInput::Down { .. });
            match s {
                RawInput::Paused => pauza = true,
                RawInput::Down { .. } | RawInput::Resumed if pauza => {
                    pauza = false;
                    chasy.resume();
                    // В игре это касание только снимает паузу.
                    if kosnulis && matches!(mesto, Mesto::Igra(_)) {
                        continue;
                    }
                }
                _ => {}
            }
            // Пока один палец лежит на цели, другие не учитываются: такие
            // касания ничего не дают и подсказку не отодвигают.
            let zanyato = zhesty.busy();
            let itog = zhesty.feed(s, &okno, &mesto.tseli(), chasy.next_step());
            if let Mesto::Igra(i) = &mut mesto {
                if kosnulis && (!zanyato || itog != Outcome::None) {
                    i.kosnulis();
                }
            }
            // Все цели пробы срабатывают при касании.
            if let Outcome::Fired(id) = itog {
                vybrano.push(id);
            }
        }
        // На паузе часы не идут: пропущенное время в игру не попадает.
        let stoit = pauza && matches!(mesto, Mesto::Igra(_));
        let shagov = if stoit { 0 } else { chasy.advance(f64::from(dt)) };

        let mut ekran = Ekran { okno };
        clear_background(BLACK);
        let mut dalshe = None;
        match &mut mesto {
            Mesto::Menyu { proshlo } => {
                *proshlo += dt;
                // За кадр меню слушает одно касание: следующее уже не ему.
                match vybrano.first().and_then(|&id| menyu::vybor(id)) {
                    Some(Vybor::Stupen(s)) => stupen = s,
                    Some(Vybor::Arkada(i)) => {
                        dalshe = ARKADY.get(i).map(|arkada| Mesto::Zagruzka {
                            arkada,
                            chtenie: zvuki.zagruzit_muzyku(arkada.kod),
                            proshlo: 0.0,
                        });
                    }
                    None => {}
                }
                menyu::narisovat(&mut ekran, stupen, vremya);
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
                    dalshe = Some(Mesto::Igra(Box::new(Seans::novyy(arkada, stupen, zerno, &zvuki))));
                }
            }
            Mesto::Igra(s) => {
                if vybrano.contains(&NAZAD) || s.posle_kontsa.is_some_and(|t| t > 6.0) {
                    s.muzykant.ostanovit();
                    dalshe = Some(Mesto::menyu());
                } else if stoit {
                    s.muzykant.pauza();
                } else {
                    s.zhdut.append(&mut vybrano);
                    s.kadr(dt, shagov, &zvuki);
                }
                s.narisovat(&mut ekran, if stoit { 0.0 } else { dt }, &zvuki);
                if stoit {
                    obshchee::pauza(&mut ekran);
                }
            }
        }
        hudozhnik.bars();
        if let Some(s) = &mut snimki {
            if s.posle_kadra(&mesto) {
                if let Mesto::Igra(i) = &mut mesto {
                    i.muzykant.ostanovit();
                }
                if s.seansov >= ARKADY.len() {
                    break;
                }
                dalshe = Some(Mesto::menyu());
            }
        }
        if let Some(m) = dalshe {
            mesto = m;
        }
        next_frame().await;
    }
}
