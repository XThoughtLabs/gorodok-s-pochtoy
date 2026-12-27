//! Пробный запуск мини-игр без городка: выбор жителя, игры и ступени, игра
//! мышью или пальцем, слова хозяина, музыка по этапам.
//!
//! Запуск: `arcades-demo [папка со звуками]`. В папке ждём `muzyka/*.ogg`,
//! `zvuki/*.ogg` и `rech/*.ogg`; без папки игра идёт молча. Папку можно назвать и
//! переменной `GORODOK_RESURSY`; иначе ищем папку `resursy` рядом с программой.
//!
//! `--snimki <папка>`: игра играет сама и сохраняет снимки экрана; так
//! пробный запуск проверяется там, где нет человека с мышью. С добавкой
//! `--tolko <код игры>` играет одна игра до конца, а снимков больше.

mod igra;
mod kartinki;
mod menyu;
mod slova;
mod zvuk;

use arcades::mini::robot::Robot;
use arcades::muzyka::EV_MUZYKA;
use arcades_view::holst::{Holst, Kartinka, Tsvet};
use arcades_view::mini::oblik;
use arcades_view::obshchee;
use arcades_view::resursy::{kukly, osnova_cherez, plitka_mini, KARTINKI, ZVUK_PODSKAZKI};
use arcades_view::zvuki::kody_vseh_arkad;
use contract::rng::Xorshift32;
use contract::{Event, Rng, Shape, Target, TargetId, CANVAS_H, CANVAS_W};
use gorodok_core::arcade::{self, Play, Rules};
use gorodok_core::content::Resident;
use gorodok_core::town;
use igra::Igra;
use kartinki::{Ekran, Kartinki};
use kit::clock::StepClock;
use kit::gesture::{Gestures, Outcome, RawInput};
use kit::gfx::Painter;
use kit::input::Input;
use macroquad::experimental::coroutines::Coroutine;
use macroquad::prelude::{clear_background, get_frame_time, get_screen_data, next_frame, Conf, BLACK};
use menyu::Vybor;
use slova::Slovo;
use zvuk::{Golos, Muzykant, Zvuki};

fn nastroyki_okna() -> Conf {
    // Снимки делаем в полный размер холста.
    let polnyy = std::env::args_os().any(|a| a == "--snimki");
    let (window_width, window_height) = if polnyy { (1920, 1080) } else { (1280, 720) };
    Conf {
        window_title: "Городок с почтой: проба мини-игр".to_string(),
        window_width,
        window_height,
        high_dpi: true,
        // Как в игре: иначе эмулятор Android не находит подходящий режим экрана.
        sample_count: 0,
        ..Default::default()
    }
}

/// Одна игра от выбора в меню до похвалы.
struct Seans {
    p: Play,
    igra: Igra,
    rng: Xorshift32,
    /// Касания, которые ждут первого шага следующего кадра с шагами.
    zhdut: Vec<TargetId>,
    /// Где палец, который что-то ведёт или держит.
    palets: Option<(i32, i32)>,
    muzykant: Muzykant,
    golos: Golos,
}

impl Seans {
    fn novyy(p: Play, stupen: u8, zerno: u32, zvuki: &Zvuki) -> Self {
        let (igra, sobytiya) = Igra::novaya(p, stupen, zerno);
        let kod = p.folder();
        let mut seans = Seans {
            p,
            igra,
            rng: Xorshift32::new(zerno),
            zhdut: Vec::new(),
            palets: None,
            muzykant: Muzykant::novyy(zvuki.muzyka(kod), osnova_cherez(kod)),
            golos: Golos::default(),
        };
        seans.muzykant.nachat();
        seans.skazat(Slovo::Srazu(p.invites()));
        seans.sobytiya(&sobytiya, zvuki);
        seans
    }

    fn skazat(&mut self, slovo: Slovo) {
        let (Slovo::Srazu(f) | Slovo::Vsled(f)) = &slovo;
        let kody = slova::varianty(f);
        if kody.is_empty() {
            return;
        }
        let kod = kody[self.rng.below(kody.len() as u32) as usize];
        match slovo {
            Slovo::Srazu(_) => self.golos.skazat(kod),
            Slovo::Vsled(_) => self.golos.vsled(kod),
        }
    }

    fn sobytiya(&mut self, sobytiya: &[Event], zvuki: &Zvuki) {
        for s in sobytiya {
            if s.code == EV_MUZYKA {
                self.muzykant.uroven(s.value);
            } else if let Some(kod) = self.igra.zvuk(self.p, s) {
                zvuki.sygrat(kod);
            }
            if let Some(slovo) = slova::slovo(self.p, &self.igra.pravila, s) {
                self.skazat(slovo);
            }
        }
    }

    fn kadr(&mut self, dt: f32, shagov: u32, zvuki: &Zvuki) {
        self.golos.kadr(dt, zvuki);
        self.muzykant.kadr(dt, self.golos.govorit());
        for nomer in 0..shagov {
            if nomer == 0 {
                // Действия кадра идут перед его первым шагом.
                for id in std::mem::take(&mut self.zhdut) {
                    let s = self.igra.pravila.act(id);
                    self.sobytiya(&s, zvuki);
                }
            }
            let shla = self.igra.pravila.praise().is_none();
            self.igra.pravila.finger(self.palets);
            let s = self.igra.pravila.step();
            self.sobytiya(&s, zvuki);
            if self.igra.pravila.hint_begins() {
                zvuki.sygrat(ZVUK_PODSKAZKI);
                self.skazat(Slovo::Srazu(self.p.hint_words()));
            }
            if shla && self.igra.pravila.praise().is_some() {
                self.muzykant.final_();
            }
        }
    }

    fn zamolchat(&mut self) {
        self.muzykant.ostanovit();
        self.golos.zamolchat();
    }
}

const ZVEZDA: &str = "obshchee/zvezda.png";

/// Пока читаются картинки или музыка: три звезды по очереди подпрыгивают.
fn narisovat_zagruzku(h: &mut dyn Holst, vremya: f32) {
    h.pryamougolnik(
        0.0,
        0.0,
        CANVAS_W as f32,
        CANVAS_H as f32,
        Tsvet::rgb(250, 226, 178),
    );
    for i in 0..3u8 {
        let y = 540.0 - 60.0 * (vremya * 4.0 - f32::from(i) * 0.7).sin().max(0.0);
        h.kartinka(&Kartinka::nova(ZVEZDA, 810.0 + 150.0 * f32::from(i), y, 110.0));
    }
}

/// Папка со звуками: из запуска, из переменной или рядом с программой.
fn papka_zvukov(argumenty: &[String]) -> String {
    let nazvana = argumenty
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && (*i == 0 || !argumenty[i - 1].starts_with("--")))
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
    /// Программа только запущена, картинки ещё читаются.
    Nachalo {
        chtenie: Vec<Coroutine<()>>,
        proshlo: f32,
    },
    /// Жители или игры одного из них. `proshlo`: сколько секунд меню на экране.
    Menyu {
        dom: Option<Resident>,
        proshlo: f32,
    },
    /// Картинки, музыка и голоса выбранной игры ещё читаются.
    Zagruzka {
        p: Play,
        chtenie: Vec<Coroutine<()>>,
        proshlo: f32,
    },
    Igra(Box<Seans>),
}

impl Mesto {
    fn menyu(dom: Option<Resident>) -> Self {
        Mesto::Menyu { dom, proshlo: 0.0 }
    }

    fn tseli(&self) -> Vec<Target> {
        match self {
            // Сразу после игры меню не слушает: второй быстрый удар пальцем
            // после похвалы не должен тут же запустить другую игру.
            Mesto::Menyu { proshlo, .. } if *proshlo < 0.4 => Vec::new(),
            Mesto::Menyu { dom, .. } => menyu::tseli(*dom),
            Mesto::Nachalo { .. } | Mesto::Zagruzka { .. } => Vec::new(),
            Mesto::Igra(s) => s.igra.pravila.targets(),
        }
    }
}

/// Снимки игр жителя для меню и картинки самой игры.
fn kartinki_doma(r: Resident, igra: Option<Play>) -> Vec<String> {
    let svoi = Play::all().filter(|p| p.who == r).filter_map(Play::mini);
    let plitki = svoi.map(|m| plitka_mini(m.kod));
    let mini = igra.and_then(Play::mini);
    let v_igre = mini.map_or(Vec::new(), |m| oblik::kartinki(m.kod));
    plitki.chain(v_igre.into_iter().map(str::to_string)).collect()
}

/// Дольше этого игру не ждём: чего нет, то появится или останется тихим.
const ZHDAT_IGRU: f32 = 30.0;
/// Дольше этого не ждём картинок: какая придёт позже, та позже и появится.
const ZHDAT_KARTINKI: f32 = 60.0;

/// Режим снимков: что игра делает сама и когда сохраняет экран.
struct Snimki {
    papka: String,
    igry: Vec<Play>,
    /// Одна игра до конца: снимков больше.
    odna: bool,
    robot: Robot,
    rng: Xorshift32,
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
    fn novye(papka: String, tolko: Option<&str>) -> Self {
        let igry: Vec<Play> = Play::all()
            .filter(|p| tolko.is_none_or(|kod| p.folder() == kod))
            .collect();
        Snimki {
            papka,
            igry,
            odna: tolko.is_some(),
            robot: Robot::novyy(true),
            rng: Xorshift32::new(7),
            nomer: 0,
            seansov: 0,
            v_menyu: 0,
            v_seanse: 0,
        }
    }

    fn sohranit(&mut self, imya: &str) {
        let put = format!("{}/{:02}-{}.png", self.papka, self.nomer, imya);
        get_screen_data().export_png(&put);
        self.nomer += 1;
    }

    /// Касание меню, которое программа делает сама за человека.
    fn kasanie(&mut self, mesto: &Mesto) -> Option<(f32, f32)> {
        let Mesto::Menyu { dom, .. } = mesto else {
            return None;
        };
        let p = *self.igry.get(self.seansov)?;
        self.v_menyu += 1;
        let nado = match (self.v_menyu, dom) {
            (40, _) => Vybor::Stupen(2),
            (n, Some(r)) if n % 60 == 0 && *r != p.who => Vybor::Nazad,
            (n, Some(_)) if n % 60 == 0 => Vybor::Igra(p),
            (n, None) if n % 60 == 0 => Vybor::Zhitel(p.who),
            _ => return None,
        };
        let tseli = mesto.tseli();
        let tsel = tseli.iter().find(|t| menyu::vybor(*dom, t.id) == Some(nado))?;
        Some(seredina(&tsel.shape))
    }

    /// Ход в самой игре: в новых играх его делает робот, в прежних нажимаем, что просят,
    /// но с перерывами: на снимках видны и промахи, и подсказка, и помощь.
    fn hod(&mut self, s: &mut Seans) {
        let a = &s.igra.pravila;
        if let Rules::Mini(m) = a.rules() {
            let zhest = self.robot.hod(m, &mut self.rng);
            s.palets = zhest.palets;
            s.zhdut.extend(zhest.nazhal);
            return;
        }
        let shag = (a.seconds() * 60.0) as u32;
        if shag.is_multiple_of(45) && !(shag / 600).is_multiple_of(2) {
            s.zhdut.extend(a.wanted());
        }
    }

    /// Снимок, если пора. Возвращает `true`, когда игру пора закончить.
    fn posle_kadra(&mut self, mesto: &Mesto) -> bool {
        match mesto {
            Mesto::Menyu { dom, proshlo } if (0.6..0.617).contains(proshlo) && self.nomer < 8 => {
                self.sohranit(if dom.is_some() { "menyu-dom" } else { "menyu" });
            }
            Mesto::Igra(s) => {
                let a = &s.igra.pravila;
                let shag = (a.seconds() * 60.0).round() as u32;
                let (kazhdye, ne_bolshe) = if self.odna { (83, 48) } else { (240, 2) };
                let konets = a.praise().is_some_and(|t| t > 1.5);
                let hvatit = !self.odna && self.v_seanse >= ne_bolshe;
                if konets {
                    self.sohranit(&format!("{}-pohvala", s.p.folder()));
                }
                if konets || hvatit {
                    self.seansov += 1;
                    self.v_seanse = 0;
                    self.v_menyu = 0;
                    self.robot = Robot::novyy(self.seansov.is_multiple_of(2));
                    return true;
                }
                let pora = shag % kazhdye == kazhdye * 2 / 3;
                if a.praise().is_none() && pora && self.v_seanse < ne_bolshe {
                    self.sohranit(s.p.folder());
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
    let posle = |imya: &str| {
        let i = argumenty.iter().position(|a| a == imya)?;
        argumenty.get(i + 1)
    };
    let mut snimki =
        posle("--snimki").map(|p| Snimki::novye(p.clone(), posle("--tolko").map(String::as_str)));
    if let Some(s) = &snimki {
        if let Err(e) = std::fs::create_dir_all(&s.papka) {
            eprintln!("Не могу создать папку для снимков {}: {e}", s.papka);
            return;
        }
    }

    // Звуки событий читаются, пока на экране меню.
    let zvuki = Zvuki::novye(papka_zvukov(&argumenty));
    let _chtenie = zvuki.zagruzit_zvuki(kody_vseh_arkad().unwrap_or_default());

    let kartinki = Kartinki::default();
    let mut hudozhnik = Painter::new();
    let mut vvod = Input::new();
    let mut zhesty = Gestures::new();
    // В играх «протри» и «веди» палец ведут по всей поляне.
    zhesty.set_point_target(Some(town::GROUND));
    let mut chasy = StepClock::new();
    // Звёздочки загрузки читаем первыми: они видны, пока читается остальное.
    let mut poryadok: Vec<String> = KARTINKI.iter().map(|k| k.to_string()).collect();
    poryadok.sort_by_key(|kod| kod != ZVEZDA);
    let mut mesto = Mesto::Nachalo {
        chtenie: kartinki.zagruzit(poryadok, &kukly()),
        proshlo: 0.0,
    };
    let mut stupen = 1u8;
    // Окно не активно: игра и музыка стоят. Продолжает возврат в окно или любое
    // касание: в браузере о возврате сообщают не всегда.
    let mut pauza = false;
    let mut zerno = (macroquad::miniquad::date::now() as u64 % 1_000_000) as u32 + 1;
    let mut vremya = 0.0f32;
    // Снимки игр для меню читаются, пока оно уже на экране.
    let mut chitaem: Vec<Coroutine<()>> = Vec::new();
    let vsegda = |kod: &str| KARTINKI.contains(&kod);
    loop {
        // В режиме снимков время идёт ровно по 1/60 секунды.
        let dt = if snimki.is_some() {
            1.0 / 60.0
        } else {
            // Часы устройства могли перевести назад: время в игре назад не идёт.
            get_frame_time().clamp(0.0, 0.25)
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
            // Предмет, который несут, игра видит по пальцу, поэтому `Dropped` ей не нужен.
            let itog = zhesty.feed(s, &okno, &mesto.tseli(), chasy.next_step());
            if let Outcome::Fired(id) = itog {
                vybrano.push(id);
            }
        }
        if matches!(mesto, Mesto::Igra(_)) {
            zhesty.adopt(&vvod.held(), &okno, &mesto.tseli());
        }
        if let Mesto::Igra(i) = &mut mesto {
            let palets = zhesty.holder().and_then(|p| vvod.position(p));
            i.palets = palets.map(|(x, y)| {
                let (x, y) = okno.to_canvas(x, y);
                (x.round() as i32, y.round() as i32)
            });
            if let Some(s) = &mut snimki {
                s.hod(i);
            }
        }
        // На паузе часы не идут: пропущенное время в игру не попадает.
        let stoit = pauza && matches!(mesto, Mesto::Igra(_));
        let shagov = if stoit { 0 } else { chasy.advance(f64::from(dt)) };

        let mut ekran = Ekran {
            hudozhnik: &mut hudozhnik,
            sklad: &kartinki,
        };
        clear_background(BLACK);
        let mut dalshe = None;
        match &mut mesto {
            Mesto::Nachalo { chtenie, proshlo } => {
                *proshlo += dt;
                narisovat_zagruzku(&mut ekran, vremya);
                if chtenie.iter().all(Coroutine::is_done) || *proshlo > ZHDAT_KARTINKI {
                    dalshe = Some(Mesto::menyu(None));
                }
            }
            Mesto::Menyu { dom, proshlo } => {
                *proshlo += dt;
                // За кадр меню слушает одно касание: следующее уже не ему.
                match vybrano.first().and_then(|&id| menyu::vybor(*dom, id)) {
                    Some(Vybor::Stupen(s)) => stupen = s,
                    Some(Vybor::Nazad) => dalshe = Some(Mesto::menyu(None)),
                    Some(Vybor::Zhitel(r)) => {
                        // Снимки игр появятся, как только прочитаются.
                        chitaem = kartinki.smenit(kartinki_doma(r, None), vsegda);
                        dalshe = Some(Mesto::menyu(Some(r)));
                    }
                    Some(Vybor::Igra(p)) => {
                        chitaem.clear();
                        let mut chtenie = kartinki.smenit(kartinki_doma(p.who, Some(p)), vsegda);
                        chtenie.push(zvuki.zagruzit_igru(p.folder(), &slova::zapisi(p)));
                        dalshe = Some(Mesto::Zagruzka {
                            p,
                            chtenie,
                            proshlo: 0.0,
                        });
                    }
                    None => {}
                }
                menyu::narisovat(&mut ekran, *dom, stupen, vremya);
            }
            Mesto::Zagruzka { p, chtenie, proshlo } => {
                *proshlo += dt;
                narisovat_zagruzku(&mut ekran, *proshlo);
                if chtenie.iter().all(Coroutine::is_done) || *proshlo > ZHDAT_IGRU {
                    zerno = zerno.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) | 1;
                    dalshe = Some(Mesto::Igra(Box::new(Seans::novyy(*p, stupen, zerno, &zvuki))));
                }
            }
            Mesto::Igra(s) => {
                let ushli = vybrano.contains(&arcade::BACK) || vybrano.contains(&arcade::LEAVE);
                // Последние слова хозяин договаривает.
                if ushli || s.igra.pravila.over() && !s.golos.govorit() {
                    s.zamolchat();
                    dalshe = Some(Mesto::menyu(Some(s.p.who)));
                } else if stoit {
                    s.muzykant.pauza();
                } else {
                    s.zhdut.append(&mut vybrano);
                    s.kadr(dt, shagov, &zvuki);
                }
                s.igra.narisovat(&mut ekran, if stoit { 0.0 } else { dt });
                if stoit {
                    obshchee::pauza(&mut ekran);
                }
            }
        }
        hudozhnik.bars();
        if let Some(s) = &mut snimki {
            if s.posle_kadra(&mesto) {
                let mut dom = None;
                if let Mesto::Igra(i) = &mut mesto {
                    i.zamolchat();
                    dom = Some(i.p.who);
                }
                if s.seansov >= s.igry.len() {
                    break;
                }
                dalshe = Some(Mesto::menyu(dom));
            }
        }
        if let Some(m) = dalshe {
            mesto = m;
        }
        next_frame().await;
    }
}
