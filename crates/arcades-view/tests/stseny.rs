//! Проверки сцен: рисуют в записывающий холст.

use arcades::dogovor::*;
use arcades::muzyka::EV_MUZYKA;
use arcades::orehopad::Orehopad;
use arcades::progon::ProstoyRng;
use arcades::shar::PoletNaShare;
use arcades_view::holst::{Holst, Okno, Tsvet};
use arcades_view::muzyka::Sloi;
use arcades_view::vvod::{tsel_pod_tochkoy, Paltsy, Shagi, Tishina, Zashchita};
use arcades_view::zvuki::Tablitsa;
use arcades_view::{obshchee, orehopad, resursy, shar};

/// Холст, который запоминает рамку каждой фигуры.
#[derive(Default)]
struct Zapis {
    ramki: Vec<(f32, f32, f32, f32, f32)>,
    /// Середины овалов и их цвет без прозрачности.
    ovaly: Vec<(f32, f32, (u8, u8, u8))>,
}

impl Zapis {
    fn dobavit(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: Tsvet) {
        assert!(
            [x0, y0, x1, y1, t.a].iter().all(|v| v.is_finite()),
            "не число в фигуре"
        );
        assert!((0.0..=1.0).contains(&t.a));
        self.ramki
            .push((x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1), t.a));
    }
}

impl Holst for Zapis {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, t: Tsvet) {
        self.dobavit(x, y, x + w, y + h, t);
    }
    fn krug(&mut self, cx: f32, cy: f32, r: f32, t: Tsvet) {
        self.dobavit(cx - r, cy - r, cx + r, cy + r, t);
    }
    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, t: Tsvet) {
        self.dobavit(cx - rx, cy - ry, cx + rx, cy + ry, t);
        self.ovaly.push((cx, cy, (t.r, t.g, t.b)));
    }
    fn liniya(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, _tolshchina: f32, t: Tsvet) {
        self.dobavit(x1, y1, x2, y2, t);
    }
    fn treugolnik(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), t: Tsvet) {
        self.dobavit(
            a.0.min(b.0).min(c.0),
            a.1.min(b.1).min(c.1),
            a.0.max(b.0).max(c.0),
            a.1.max(b.1).max(c.1),
            t,
        );
    }
}

#[test]
fn chisla_v_resursah_ravny_vstroennym() {
    let (c, o) = arcades::orehopad::Chisla::iz_teksta_s_oshibkoy(resursy::OREHOPAD_CHISLA);
    assert!(o.is_none(), "{o:?}");
    assert_eq!(c, arcades::orehopad::Chisla::default());
    let (c, o) = arcades::shar::Chisla::iz_teksta_s_oshibkoy(resursy::SHAR_CHISLA);
    assert!(o.is_none(), "{o:?}");
    assert_eq!(c, arcades::shar::Chisla::default());
}

#[test]
fn tablitsy_zvukov_chitayutsya_i_nazyvayut_nastoyashchie_sobytiya() {
    use arcades::{orehopad as o, shar as s};
    let orehopad = [
        o::EV_START,
        o::EV_KORZINKA,
        o::EV_OREH,
        o::EV_OREH_LEGKIY,
        o::EV_POYMAN,
        o::EV_MIMO,
        o::EV_SCHET,
        o::EV_KONETS,
    ];
    let shar = [
        s::EV_START,
        s::EV_VZLETEL,
        s::EV_ISKRA,
        s::EV_ISKRA_LEGKAYA,
        s::EV_LETIT,
        s::EV_SOBRANA,
        s::EV_GASNET,
        s::EV_SCHET,
        s::EV_SADITSYA,
        s::EV_KONETS,
    ];
    for (tekst, sobytiya) in [
        (resursy::OREHOPAD_ZVUKI, &orehopad[..]),
        (resursy::SHAR_ZVUKI, &shar[..]),
    ] {
        let t = Tablitsa::iz_json(tekst).unwrap();
        assert!(t.sobytiya().count() > 0);
        for kod in t.sobytiya() {
            assert!(sobytiya.contains(&kod), "в таблице неизвестное событие {kod}");
        }
    }
    let t = Tablitsa::iz_json(resursy::OREHOPAD_ZVUKI).unwrap();
    assert_eq!(
        t.zvuk(&Event::new(o::EV_SCHET, 3), 0).as_deref(),
        Some("lesenka-3")
    );
    assert_eq!(t.zvuk(&Event::new(o::EV_OREH, 0), 0), None);
    assert_eq!(
        t.zvuk(&Event::new(EV_MUZYKA, 1), 0),
        None,
        "музыку ведёт отдельный код"
    );
    for plohoy in [
        "",
        "[]",
        "{\"a\": 1}",
        "{\"a\": \"b\",}",
        "{\"a\": \"b\"} x",
        "{\"a\": \"b\", \"a\": \"c\"}",
        "{\"a\": \"b",
    ] {
        assert!(
            Tablitsa::iz_json(plohoy).is_err(),
            "{plohoy:?} должен быть отвергнут"
        );
    }
    assert_eq!(Tablitsa::iz_json("{}").unwrap(), Tablitsa::default());
}

/// Сцены рисуют на каждом шаге целой игры, фигуры не улетают с холста,
/// а счёт и главные предметы остаются в безопасной области.
#[test]
fn stseny_risuyut_vsyu_igru_v_predelah_holsta() {
    for zerno in 1..=20u32 {
        let stupen = (zerno % 3 + 1) as u8;
        let mut rng = ProstoyRng::new(zerno);
        let mut g = Orehopad::new();
        g.start(stupen, resursy::OREHOPAD_CHISLA, &mut rng);
        let mut stsena = orehopad::Stsena::default();
        let mut shag = 0u32;
        while g.status() == Status::Running {
            if shag.is_multiple_of(90) {
                g.act(Action::Select((shag / 90 % 3) as TargetId), &mut rng);
            }
            g.step(&mut rng);
            shag += 1;
            stsena.obnovit(g.view(), 1.0 / 60.0);
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, g.view(), shag as f32 / 60.0);
            if let Some(id) = g.hint() {
                let t = g
                    .targets()
                    .into_iter()
                    .find(|t| t.id == id)
                    .expect("подсказка называет активную цель");
                obshchee::podskazka(&mut z, &t.shape, shag as f32 / 60.0);
            }
            proverit_ramki(&z, "орехопад");
            assert!((480.0..=1440.0).contains(&stsena.korzinka_x));
        }
        let mut g = PoletNaShare::new();
        g.start(stupen, resursy::SHAR_CHISLA, &mut rng);
        let mut shag = 0u32;
        while g.status() == Status::Running {
            if shag % 200 == 150 {
                g.act(Action::Select(0), &mut rng);
            }
            g.step(&mut rng);
            shag += 1;
            let mut z = Zapis::default();
            shar::narisovat(&mut z, g.view(), shag as f32 / 60.0);
            if let Some(id) = g.hint() {
                if let Some(t) = g.targets().into_iter().find(|t| t.id == id) {
                    obshchee::podskazka(&mut z, &t.shape, shag as f32 / 60.0);
                }
            }
            proverit_ramki(&z, "шар");
        }
        let mut z = Zapis::default();
        obshchee::pohvala(&mut z, zerno as f32 * 0.3);
        obshchee::knopka_nazad(&mut z);
        proverit_ramki(&z, "похвала");
    }
}

fn proverit_ramki(z: &Zapis, gde: &str) {
    assert!(z.ramki.len() > 5, "{gde}: сцена почти пуста");
    for &(x0, y0, x1, y1, _) in &z.ramki {
        // Фон и облака могут выходить за края, но не дальше 400 точек.
        assert!(
            x0 >= -400.0 && x1 <= 2320.0 && y0 >= -400.0 && y1 <= 1480.0,
            "{gde}: фигура далеко за холстом: {x0} {y0} {x1} {y1}"
        );
    }
}

#[test]
fn schyot_i_knopka_nazad_v_bezopasnoy_oblasti_i_ne_meshayut_tselyam() {
    for vsego in 1..=10u32 {
        for i in 0..vsego {
            let (x, y) = obshchee::mesto_schyota(i, vsego);
            assert!(
                x - 50.0 >= 240.0 + 220.0 && x + 50.0 <= 1680.0,
                "значок счёта {i} из {vsego}: {x}"
            );
            assert!(y + 50.0 <= 200.0);
        }
    }
    // Кнопка «назад»: круг 160 px в безопасной области, от целей игры не ближе 40 px.
    let (x, y, r) = (obshchee::NAZAD_X, obshchee::NAZAD_Y, obshchee::NAZAD_R);
    assert!(r * 2.0 >= MIN_TARGET as f32);
    assert!(x - r >= SAFE_X as f32 && y - r >= 0.0);
    assert!(y + r + MIN_GAP as f32 <= arcades::orehopad::KOLONKA_Y as f32);
    assert!(y + r + MIN_GAP as f32 <= (arcades::shar::POLE_Y0 - arcades::shar::ISKRA_R) as f32);
}

#[test]
fn okno_pokazyvaet_bezopasnuyu_oblast_pri_lyubom_razmere() {
    for (w, h) in [
        (1920.0, 1080.0),
        (1920.0, 1200.0),
        (1280.0, 720.0),
        (1024.0, 768.0),
        (800.0, 1280.0),
        (3088.0, 1440.0),
    ] {
        let o = Okno::novoe(w, h);
        let (x0, y0) = o.v_okno(240.0, 0.0);
        let (x1, y1) = o.v_okno(1680.0, 1080.0);
        assert!(
            x0 >= -0.01 && y0 >= -0.01 && x1 <= w + 0.01 && y1 <= h + 0.01,
            "{w}×{h}"
        );
        let (x, y) = o.v_holst(x0, y0);
        assert!((x - 240.0).abs() < 0.01 && y.abs() < 0.01);
    }
}

#[test]
fn vvod_shagi_tishina_i_sloi() {
    let tseli = [
        Target {
            id: 0,
            shape: Shape::Rect {
                x: 260,
                y: 240,
                w: 440,
                h: 840,
            },
            on_touch: true,
        },
        Target {
            id: 7,
            shape: Shape::Circle {
                cx: 1000,
                cy: 500,
                r: 100,
            },
            on_touch: true,
        },
    ];
    assert_eq!(tsel_pod_tochkoy(&tseli, 300.0, 300.0), Some(0));
    assert_eq!(
        tsel_pod_tochkoy(&tseli, 700.0, 300.0),
        None,
        "правый край не входит"
    );
    assert_eq!(tsel_pod_tochkoy(&tseli, 1070.0, 570.0), Some(7));
    assert_eq!(
        tsel_pod_tochkoy(&tseli, 1090.0, 590.0),
        None,
        "угол рамки круга не входит"
    );
    // Защита 80 мс.
    let mut z = Zashchita::default();
    assert!(z.prinyat());
    z.kadr(0.05);
    assert!(!z.prinyat());
    z.kadr(0.04);
    assert!(z.prinyat());
    // Шаги: 60 кадров дают по шагу, долгий кадр не больше шести.
    let mut s = Shagi::default();
    let vsego: u32 = (0..600).map(|_| s.kadr(1.0 / 60.0)).sum();
    assert!((599..=600).contains(&vsego), "{vsego}");
    let mut s = Shagi::default();
    assert_eq!(s.kadr(1.0), 6);
    assert_eq!(s.kadr(0.0), 0, "лишнее время пропало");
    let mut s = Shagi::default();
    let vsego: u32 = (0..1440).map(|_| s.kadr(1.0 / 144.0)).sum();
    assert!((599..=600).contains(&vsego), "{vsego}");
    // Подсказка через 8 секунд тишины.
    let mut t = Tishina::default();
    t.kadr(7.9);
    assert!(!t.pora_podskazat());
    t.kadr(0.2);
    assert!(t.pora_podskazat());
    t.kasanie();
    assert!(!t.pora_podskazat());
    // Слои музыки: переход полсекунды, основа звучит всегда.
    let mut m = Sloi::default();
    m.uroven(1);
    m.kadr(0.25);
    assert!((m.gromkost[1] - 0.5).abs() < 0.001);
    m.kadr(0.5);
    assert_eq!(m.gromkost, [1.0, 1.0, 0.0]);
    m.uroven(2);
    m.kadr(1.0);
    assert_eq!(m.gromkost, [1.0, 1.0, 1.0]);
    m.uroven(0);
    assert!(m.kadr(0.1));
    m.kadr(1.0);
    assert_eq!(m.gromkost, [1.0, 0.0, 0.0]);
    assert!(!m.kadr(0.1));
}

#[test]
fn varianty_zvukov_idut_po_ocheredi() {
    let t =
        Tablitsa::iz_json("{\"oreh-tyuk\": \"tyuk-{1-3}\", \"schet\": \"nota-{n}\", \"a\": \"b\"}").unwrap();
    let e = Event::new("oreh-tyuk", 2);
    let ryad: Vec<String> = (0..4).map(|raz| t.zvuk(&e, raz).unwrap()).collect();
    assert_eq!(ryad, ["tyuk-1", "tyuk-2", "tyuk-3", "tyuk-1"]);
    assert_eq!(
        t.vse_kody(2),
        ["b", "nota-1", "nota-2", "tyuk-1", "tyuk-2", "tyuk-3"]
    );
    // Каждый звук, который может прозвучать в игре, есть в списке загрузки.
    for tekst in [resursy::OREHOPAD_ZVUKI, resursy::SHAR_ZVUKI] {
        let t = Tablitsa::iz_json(tekst).unwrap();
        let kody = t.vse_kody(10);
        for sobytie in t.sobytiya() {
            let sobytie: &'static str = Box::leak(sobytie.to_string().into_boxed_str());
            for raz in 0..7 {
                let kod = t.zvuk(&Event::new(sobytie, raz + 1), raz).unwrap();
                assert!(kody.contains(&kod), "{kod} не попал в список загрузки");
                assert!(!kod.contains('{'), "в таблице непонятная запись: {kod}");
            }
        }
    }
}

/// Рисунок не спорит с правилами: пойманный орех лежит в корзинке, упущенный
/// на полу в своей колонке, корзинка в эти мгновения стоит там, где по правилам.
#[test]
fn oreh_i_korzinka_narisovany_tam_gde_po_pravilam() {
    use arcades::orehopad::Faza;
    let tsveta: Vec<(u8, u8, u8)> = orehopad::OREHI.iter().map(|t| (t.r, t.g, t.b)).collect();
    let tk = (orehopad::KORZINKA.r, orehopad::KORZINKA.g, orehopad::KORZINKA.b);
    let (mut poymano, mut mimo) = (0, 0);
    for zerno in 1..=60u32 {
        let mut rng = ProstoyRng::new(zerno);
        let mut sluchay = ProstoyRng::new(zerno + 1000);
        let mut g = Orehopad::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        let mut stsena = orehopad::Stsena::default();
        while g.status() == Status::Running {
            let bylo = g.view().clone();
            // Частые переезды, в том числе перед самым прилётом и в паузе.
            if sluchay.next_u32().is_multiple_of(12) {
                g.act(Action::Select((sluchay.next_u32() % 3) as TargetId), &mut rng);
            }
            g.step(&mut rng);
            let x_do = stsena.korzinka_x;
            stsena.obnovit(g.view(), 1.0 / 60.0);
            let v = g.view();
            let doletel = matches!(bylo.faza, Faza::Padaet(_)) && !matches!(v.faza, Faza::Padaet(_));
            if doletel {
                assert_eq!(
                    stsena.korzinka_x,
                    orehopad::seredina_kolonki(v.korzinka),
                    "зерно {zerno}"
                );
            } else {
                // Вне мига прилёта корзинка едет плавно, без прыжков.
                assert!(
                    (stsena.korzinka_x - x_do).abs() <= 230.0,
                    "зерно {zerno}: прыжок с {x_do} на {}",
                    stsena.korzinka_x
                );
            }
            let Some(i) = v
                .posledniy
                .filter(|_| matches!(v.faza, Faza::Pauza(_) | Faza::Konets))
            else {
                continue;
            };
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, v, 0.0);
            let korzinka = z.ovaly.iter().find(|o| o.2 == tk).expect("корзинка нарисована").0;
            assert_eq!(korzinka, stsena.korzinka_x);
            // Последний орех ниже счёта: значки счёта наверху, у самого края.
            let o = z
                .ovaly
                .iter()
                .find(|o| o.1 > 300.0 && tsveta.contains(&o.2))
                .expect("орех нарисован");
            if i.poyman {
                assert_eq!(o.0, korzinka, "зерно {zerno}: пойманный орех не в корзинке");
                assert!(o.1 < orehopad::KORZINKA_Y);
                poymano += 1;
            } else {
                assert_eq!(
                    o.0,
                    orehopad::seredina_kolonki(i.kolonka),
                    "зерно {zerno}: упущенный орех не в своей колонке"
                );
                if doletel {
                    assert_ne!(
                        korzinka, o.0,
                        "зерно {zerno}: упущенный орех нарисован над корзинкой"
                    );
                }
                mimo += 1;
            }
        }
    }
    assert!(
        poymano > 1000 && mimo > 1000,
        "проверено слишком мало: {poymano} и {mimo}"
    );
}

#[test]
fn vtoroy_palets_ne_schitaetsya_a_palets_na_krayu_ne_meshaet() {
    let mut p = Paltsy::default();
    assert!(p.nachal(1, true), "первый палец в цели");
    assert!(!p.nachal(2, true), "второй, пока первый лежит");
    p.podnyal(2);
    assert!(!p.nachal(3, true), "чужой подъём ничего не освобождает");
    p.podnyal(1);
    assert!(p.nachal(4, true));
    p.podnyal(4);
    // Большой палец держит планшет за край: мимо целей.
    assert!(p.nachal(5, false));
    assert!(p.nachal(6, true), "палец на краю не мешает играть");
}

/// Стрелка подсказки не заходит на кнопку «назад» и на ряд счёта.
#[test]
fn strelka_podskazki_ne_na_knopke_nazad() {
    for cx in (340..=1580).step_by(40) {
        for cy in (300..=800).step_by(20) {
            for vremya in [0.0, 0.3, 0.6, 0.9, 1.2] {
                let mut z = Zapis::default();
                obshchee::podskazka(&mut z, &Shape::Circle { cx, cy, r: 100 }, vremya);
                // Первая фигура это свечение вокруг цели, дальше стрелка.
                for &(_, y0, _, y1, _) in &z.ramki[1..] {
                    assert!(
                        y0 > 200.0 && y1 < 1080.0,
                        "цель {cx}, {cy}: стрелка от {y0} до {y1}"
                    );
                }
            }
        }
    }
}
