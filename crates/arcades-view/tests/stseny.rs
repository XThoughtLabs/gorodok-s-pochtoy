//! Проверки сцен: рисуют в записывающий холст.

use arcades::muzyka::EV_MUZYKA;
use arcades::orehopad::{self as ao, Orehopad};
use arcades::pirozhki::{self as ap, Pirozhki};
use arcades::sad::{self as asd, PoleySad};
use arcades::shar::{self as ash, PoletNaShare};
use arcades_view::holst::{Chast, Holst, Tsvet};
use arcades_view::muzyka::Sloi;
use arcades_view::obshchee::Tishina;
use arcades_view::resursy::{self, Arkada, ARKADY};
use arcades_view::zvuki::{kody_vseh_arkad, Ozvuchka, Tablitsa};
use arcades_view::{obshchee, orehopad, pirozhki, sad, shar};
use contract::rng::Xorshift32;
use contract::*;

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
    fn proverit<C: Default + PartialEq + std::fmt::Debug, O: std::fmt::Debug>(
        a: &Arkada,
        razbor: impl Fn(&str) -> (C, Option<O>),
    ) {
        let (c, o) = razbor(a.chisla);
        assert!(o.is_none(), "{}: {o:?}", a.kod);
        assert_eq!(c, C::default(), "{}", a.kod);
    }
    proverit(&resursy::OREHOPAD, ao::Chisla::iz_teksta_s_oshibkoy);
    proverit(&resursy::SHAR, ash::Chisla::iz_teksta_s_oshibkoy);
    proverit(&resursy::PIROZHKI, ap::Chisla::iz_teksta_s_oshibkoy);
    proverit(&resursy::SAD, asd::Chisla::iz_teksta_s_oshibkoy);
}

#[test]
fn tablitsy_zvukov_chitayutsya_i_nazyvayut_nastoyashchie_sobytiya() {
    let orehopad = [
        ao::EV_START,
        ao::EV_KORZINKA,
        ao::EV_OREH,
        ao::EV_OREH_LEGKIY,
        ao::EV_POYMAN,
        ao::EV_MIMO,
        ao::EV_SCHET,
        ao::EV_KONETS,
    ];
    let shar = [
        ash::EV_START,
        ash::EV_VZLETEL,
        ash::EV_ISKRA,
        ash::EV_ISKRA_LEGKAYA,
        ash::EV_LETIT,
        ash::EV_SOBRANA,
        ash::EV_GASNET,
        ash::EV_SCHET,
        ash::EV_SADITSYA,
        ash::EV_KONETS,
    ];
    let pirozhki = [
        ap::EV_START,
        ap::EV_GOTOV,
        ap::EV_GOTOV_LEGKIY,
        ap::EV_VZYAT,
        ap::EV_NA_TARELKE,
        ap::EV_SCHET,
        ap::EV_SYROY,
        ap::EV_UBRAN,
        ap::EV_KONETS,
    ];
    let sad = [
        asd::EV_START,
        asd::EV_PONIK,
        asd::EV_PONIK_LEGKIY,
        asd::EV_POLIVAET,
        asd::EV_RASTSVEL,
        asd::EV_SCHET,
        asd::EV_BODRYY,
        asd::EV_TSVETYOT,
        asd::EV_DOZHDIK,
        asd::EV_KONETS,
    ];
    let vse = [&orehopad[..], &shar[..], &pirozhki[..], &sad[..]];
    assert_eq!(vse.len(), ARKADY.len());
    for (a, sobytiya) in ARKADY.iter().zip(vse) {
        let t = Tablitsa::iz_json(a.zvuki).unwrap();
        assert!(t.sobytiya().count() > 0);
        for kod in t.sobytiya() {
            assert!(
                sobytiya.contains(&kod),
                "{}: в таблице неизвестное событие {kod}",
                a.kod
            );
        }
    }
    let t = Tablitsa::iz_json(resursy::OREHOPAD.zvuki).unwrap();
    assert_eq!(
        t.zvuk(&Event::with(ao::EV_SCHET, 3), 0).as_deref(),
        Some("lesenka-3")
    );
    assert_eq!(t.zvuk(&Event::new(ao::EV_OREH), 0), None);
    assert_eq!(
        t.zvuk(&Event::with(EV_MUZYKA, 1), 0),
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

/// Играет целую игру с касанием раз в `raz_v` шагов (подсказанной цели или
/// случайной) и после каждого шага рисует кадр вместе с подсказкой.
fn igrat_i_risovat<G: Game>(
    g: &mut G,
    zerno: u32,
    raz_v: u32,
    gde: &str,
    mut risovat: impl FnMut(&mut Zapis, &G::View, f32),
) {
    let mut rng = Xorshift32::new(zerno);
    let mut shag = 0u32;
    while matches!(g.status(), Status::Running) {
        if shag % raz_v == raz_v / 2 {
            let id = match g.hint() {
                Some(id) if shag % (raz_v * 2) == raz_v / 2 => id,
                _ => TargetId(rng.below(6)),
            };
            g.act(Action::Target(id), &mut rng);
        }
        g.step(&mut rng);
        shag += 1;
        let mut z = Zapis::default();
        risovat(&mut z, g.view(), shag as f32 / 60.0);
        if let Some(id) = g.hint() {
            let t = g
                .targets()
                .into_iter()
                .find(|t| t.id == id)
                .expect("подсказка называет активную цель");
            obshchee::podskazka(&mut z, &t.shape, shag as f32 / 60.0);
        }
        proverit_ramki(&z, gde);
    }
}

/// Сцены рисуют на каждом шаге целой игры, и фигуры не улетают с холста.
#[test]
fn stseny_risuyut_vsyu_igru_v_predelah_holsta() {
    const DT: f32 = 1.0 / 60.0;
    for zerno in 1..=20u32 {
        let stupen = (zerno % 3 + 1) as u8;
        let raz_v = 40 + zerno * 13;
        let mut rng = Xorshift32::new(zerno);

        let mut g = Orehopad::new();
        g.start(stupen, resursy::OREHOPAD.chisla, &mut rng);
        let mut stsena = orehopad::Stsena::default();
        igrat_i_risovat(&mut g, zerno, raz_v, "орехопад", |z, v, t| {
            stsena.obnovit(v, DT);
            stsena.narisovat(z, v, t);
            assert!((480.0..=1440.0).contains(&stsena.korzinka_x));
        });

        let mut g = PoletNaShare::new();
        g.start(stupen, resursy::SHAR.chisla, &mut rng);
        igrat_i_risovat(&mut g, zerno, raz_v, "шар", |z, v, t| shar::narisovat(z, v, t));

        let mut g = Pirozhki::new();
        g.start(stupen, resursy::PIROZHKI.chisla, &mut rng);
        igrat_i_risovat(&mut g, zerno, raz_v, "пирожки", |z, v, t| {
            pirozhki::narisovat(z, v, t)
        });

        let mut g = PoleySad::new();
        g.start(
            stupen,
            &format!("{}kustov = {}\n", resursy::SAD.chisla, zerno % 5 + 1),
            &mut rng,
        );
        let mut stsena = sad::Stsena::default();
        igrat_i_risovat(&mut g, zerno, raz_v, "сад", |z, v, t| {
            stsena.obnovit(v, DT);
            stsena.narisovat(z, v, t);
        });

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
    assert!(y + r + MIN_GAP as f32 <= ao::KOLONKA_Y as f32);
    assert!(y + r + MIN_GAP as f32 <= (ap::MESTO_Y - ap::MESTO_R) as f32);
    for kustov in 1..=5 {
        for &(_, cy) in asd::mesta(kustov) {
            assert!(y + r + MIN_GAP as f32 <= (cy - asd::KUST_R) as f32);
        }
    }
    assert!(y + r + MIN_GAP as f32 <= (arcades::shar::POLE_Y0 - arcades::shar::ISKRA_R) as f32);
}

#[test]
fn tishina_i_sloi() {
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
    let e = Event::with("oreh-tyuk", 2);
    let ryad: Vec<String> = (0..4).map(|raz| t.zvuk(&e, raz).unwrap()).collect();
    assert_eq!(ryad, ["tyuk-1", "tyuk-2", "tyuk-3", "tyuk-1"]);
    assert_eq!(
        t.vse_kody(2),
        ["b", "nota-1", "nota-2", "tyuk-1", "tyuk-2", "tyuk-3"]
    );
    // Каждый звук, который может прозвучать в игре, есть в списке загрузки.
    for a in ARKADY {
        let t = Tablitsa::iz_json(a.zvuki).unwrap();
        let kody = t.vse_kody(10);
        for sobytie in t.sobytiya() {
            let sobytie: &'static str = Box::leak(sobytie.to_string().into_boxed_str());
            for raz in 0..7 {
                let kod = t.zvuk(&Event::with(sobytie, raz as i32 + 1), raz).unwrap();
                assert!(kody.contains(&kod), "{kod} не попал в список загрузки");
                assert!(!kod.contains('{'), "в таблице непонятная запись: {kod}");
            }
        }
    }
}

/// У каждого события своя очередь вариантов: другие звуки её не сбивают.
#[test]
fn varianty_kazhdogo_sobytiya_cheredutsya_otdelno() {
    let mut o = Ozvuchka::novaya(
        Tablitsa::iz_json("{\"a\": \"a-{1-2}\", \"b\": \"b-{1-3}\", \"n\": \"n-{n}\"}").unwrap(),
    );
    let mut proigrano = Vec::new();
    for n in 1..=4 {
        for kod in ["a", "tihoe", "b", "n"] {
            proigrano.extend(o.zvuk(&Event::with(kod, n)));
        }
    }
    assert_eq!(
        proigrano,
        ["a-1", "b-1", "n-1", "a-2", "b-2", "n-2", "a-1", "b-3", "n-3", "a-2", "b-1", "n-4"]
    );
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
        let mut rng = Xorshift32::new(zerno);
        let mut sluchay = Xorshift32::new(zerno + 1000);
        let mut g = Orehopad::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        let mut stsena = orehopad::Stsena::default();
        while g.status() == Status::Running {
            let bylo = g.view().clone();
            // Частые переезды, в том числе перед самым прилётом и в паузе.
            if sluchay.next_u32().is_multiple_of(12) {
                g.act(Action::Target(TargetId(sluchay.below(3))), &mut rng);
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

/// Стрелка подсказки не заходит на кнопку «назад» и на ряд счёта.
#[test]
fn strelka_podskazki_ne_na_knopke_nazad() {
    for cx in (340..=1580).step_by(40) {
        for cy in (300..=800).step_by(20) {
            for vremya in [0.0, 0.3, 0.6, 0.9, 1.2] {
                let mut z = Zapis::default();
                obshchee::strelka_podskazki(&mut z, &Shape::Circle { cx, cy, r: 100 }, vremya);
                for &(_, y0, _, y1, _) in &z.ramki {
                    assert!(
                        y0 > 200.0 && y1 < 1080.0,
                        "цель {cx}, {cy}: стрелка от {y0} до {y1}"
                    );
                }
            }
        }
    }
}

/// Стрелка подсказки в новых играх показывает на свою цель и не ложится на
/// соседние, на счёт и на край холста.
#[test]
fn strelka_podskazki_ne_na_sosednih_tselyah() {
    let krug = |cx, cy, r| Shape::Circle { cx, cy, r };
    let mut nabory: Vec<Vec<Shape>> = (1..=5)
        .map(|n| {
            asd::mesta(n)
                .iter()
                .map(|&(x, y)| krug(x, y, asd::KUST_R))
                .collect()
        })
        .collect();
    nabory.push(ap::MESTO_X.map(|x| krug(x, ap::MESTO_Y, ap::MESTO_R)).to_vec());
    for nabor in &nabory {
        for (i, tsel) in nabor.iter().enumerate() {
            for vremya in [0.0, 0.3, 0.6, 0.9, 1.2] {
                let mut z = Zapis::default();
                obshchee::strelka_podskazki(&mut z, tsel, vremya);
                for &(x0, y0, x1, y1, _) in &z.ramki {
                    assert!(y0 > 160.0 && y1 < 1080.0, "{tsel:?}: стрелка от {y0} до {y1}");
                    let strelka = Shape::Rect {
                        x: x0 as i32,
                        y: y0 as i32,
                        w: (x1 - x0) as i32,
                        h: (y1 - y0) as i32,
                    };
                    for (j, sosed) in nabor.iter().enumerate() {
                        assert!(
                            i == j || gap(&strelka, sosed) > 0.0,
                            "стрелка к {tsel:?} задевает {sosed:?}"
                        );
                    }
                }
            }
        }
    }
}

fn rgb(t: Tsvet) -> (u8, u8, u8) {
    (t.r, t.g, t.b)
}

/// Рисунок не спорит с правилами: румяный нарисован ровно тот пирожок, который
/// можно взять, остальные на столе бледные, на тарелке их столько, сколько собрано.
#[test]
fn pirozhki_narisovany_tam_gde_po_pravilam() {
    let (mut rumyanyh, mut na_tarelke) = (0, 0);
    for zerno in 1..=40u32 {
        let mut rng = Xorshift32::new(zerno);
        let mut sluchay = Xorshift32::new(zerno + 1000);
        let mut g = Pirozhki::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        while matches!(g.status(), Status::Running) {
            if sluchay.below(150) == 0 {
                g.act(Action::Target(TargetId(sluchay.below(3))), &mut rng);
            }
            g.step(&mut rng);
            let v = g.view();
            let mut z = Zapis::default();
            pirozhki::narisovat(&mut z, v, 0.0);
            // Середины пирожков каждого места: их тело это овал 134 на 82.
            let yarkiy = rgb(pirozhki::RUMYANOE);
            for m in 0..ap::MEST {
                let x = ap::MESTO_X[usize::from(m)] as f32;
                let telo = z
                    .ovaly
                    .iter()
                    .filter(|o| (o.0 - x).abs() < 25.0 && (o.1 - ap::MESTO_Y as f32).abs() < 1.0)
                    .map(|o| o.2)
                    .next();
                match v.faza {
                    ap::Faza::Gotov { mesto, ostalos, .. } if mesto == m => {
                        // Через четверть секунды румянец полный.
                        if v.faza_vsego - ostalos >= 15 {
                            assert_eq!(telo, Some(yarkiy), "зерно {zerno}, место {m}");
                            rumyanyh += 1;
                        }
                    }
                    ap::Faza::NaTarelku { mesto, ostalos } | ap::Faza::Ubiraet { mesto, ostalos }
                        if mesto == m =>
                    {
                        // Пирожок отъехал, и место опустело.
                        if v.faza_vsego - ostalos >= 15 {
                            assert_eq!(telo, None, "зерно {zerno}: место {m} пусто");
                        }
                    }
                    // Последний пирожок на тарелке, на его место новый не кладут.
                    _ if !v.na_stole(m) => assert_eq!(telo, None, "зерно {zerno}: место {m} пусто"),
                    // Новый пирожок ещё растёт на своём месте.
                    ap::Faza::Pechyotsya { ostalos, .. } if v.faza_vsego - ostalos < 20 => {}
                    _ => {
                        let (r, g, b) = telo.expect("сырой пирожок нарисован");
                        // Даже перед самой готовностью заметно бледнее румяного.
                        assert!(b > 130 && g > 180 && r > 220, "зерно {zerno}: {r} {g} {b}");
                    }
                }
            }
            for i in 0..v.tsel {
                let (x, y) = pirozhki::mesto_na_tarelke(i, v.tsel);
                let lezhit = z
                    .ovaly
                    .iter()
                    .any(|o| (o.0 - x).abs() < 0.1 && (o.1 - y).abs() < 0.1 && o.2 == yarkiy);
                assert_eq!(lezhit, i < v.sobrano, "зерно {zerno}: место {i} на тарелке");
                na_tarelke += u32::from(lezhit);
            }
        }
    }
    assert!(rumyanyh > 1000 && na_tarelke > 1000, "{rumyanyh} и {na_tarelke}");
}

/// Тарелка и корзина кота видны на любом экране, даже на самом узком.
#[test]
fn tarelka_i_korzina_v_bezopasnoy_oblasti() {
    let (levo, pravo) = (SAFE_X as f32, (SAFE_X + SAFE_W) as f32);
    for vsego in 1..=10 {
        for i in 0..vsego {
            let (x, y) = pirozhki::mesto_na_tarelke(i, vsego);
            assert!(x - 76.0 >= levo && x + 76.0 <= pravo && y + 60.0 <= 1080.0);
            // Пирожки на тарелке не лежат под пирожками на столе.
            assert!(y - 48.0 >= (ap::MESTO_Y + ap::MESTO_R) as f32);
        }
    }
    assert!(pirozhki::KORZINA_X + 100.0 <= pravo && pirozhki::KORZINA_Y < 430.0);
}

/// Холст, который запоминает точки по краям фигур.
#[derive(Default)]
struct Kraya(Vec<(f32, f32)>);

impl Holst for Kraya {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, _: Tsvet) {
        self.0.extend([(x, y), (x + w, y), (x, y + h), (x + w, y + h)]);
    }
    fn krug(&mut self, cx: f32, cy: f32, r: f32, t: Tsvet) {
        self.oval(cx, cy, r, r, t);
    }
    fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, _: Tsvet) {
        self.0.extend((0..64).map(|i| {
            let ugol = i as f32 * std::f32::consts::TAU / 64.0;
            (cx + rx * ugol.cos(), cy + ry * ugol.sin())
        }));
    }
    fn liniya(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, _: f32, _: Tsvet) {
        self.0.extend([(x1, y1), (x2, y2)]);
    }
    fn treugolnik(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), _: Tsvet) {
        self.0.extend([a, b, c]);
    }
}

/// Куда ни коснись нарисованного куста, касание попадает в его зону.
#[test]
fn kust_narisovan_vnutri_svoey_zony() {
    for (vyalost, tsvetenie) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 1.0)] {
        for naklon in [-18.0, 0.0, 18.0] {
            let mut k = Kraya::default();
            sad::kust(&mut k, vyalost, tsvetenie, naklon, sad::TSVETY[0]);
            for (x, y) in k.0 {
                let ot_serediny = x.hypot(y - sad::KUST_VYSHE);
                assert!(
                    ot_serediny <= asd::KUST_R as f32,
                    "вялость {vyalost}, наклон {naklon}: точка ({x}, {y}) в {ot_serediny} от середины зоны"
                );
            }
        }
    }
}

/// Куст вянет и расцветает плавно, а главное, вид куста верен: поникший вялый,
/// расцветший в цветах, остальные бодрые и без цветов.
#[test]
fn kusty_vyglyadyat_tak_kak_po_pravilam() {
    const DT: f32 = 1.0 / 60.0;
    let mut vyalyh = 0;
    for zerno in 1..=40u32 {
        let mut rng = Xorshift32::new(zerno);
        let mut sluchay = Xorshift32::new(zerno + 1000);
        let mut g = PoleySad::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        let mut stsena = sad::Stsena::default();
        // Сколько шагов каждый куст находится в нынешнем положении.
        let mut davno = [0u32; 5];
        let mut prezhde = [None; 5];
        let mut rastsvetali = Vec::new();
        while matches!(g.status(), Status::Running) {
            if sluchay.below(120) == 0 {
                g.act(Action::Target(TargetId(sluchay.below(5))), &mut rng);
            }
            let sobytiya = g.step(&mut rng);
            let v = g.view();
            let bylo = stsena;
            stsena.obnovit(v, DT);
            // Цветы в счёте идут в том порядке, в каком расцветали кусты.
            rastsvetali.extend(
                sobytiya
                    .iter()
                    .filter(|s| s.code == asd::EV_RASTSVEL)
                    .map(|s| Some(s.value as u8 - 1)),
            );
            let (est, net) = stsena.poryadok.split_at(rastsvetali.len());
            assert_eq!(est, rastsvetali, "зерно {zerno}");
            assert!(net.iter().all(Option::is_none));
            for k in 0..5usize {
                assert!(
                    (stsena.vyalost[k] - bylo.vyalost[k]).abs() < 0.03,
                    "увядание без прыжков"
                );
                assert!((stsena.tsvetenie[k] - bylo.tsvetenie[k]).abs() < 0.04);
                let seychas = match v.faza {
                    asd::Faza::Ponik { kust, .. } if usize::from(kust) == k => "вялый",
                    // Пока поливают, куст оживает: вид меняется, не проверяем.
                    asd::Faza::Polivaet { kust, .. } | asd::Faza::Dozhdik { kust, .. }
                        if usize::from(kust) == k =>
                    {
                        "оживает"
                    }
                    _ if v.rastsvel[k] => "цветёт",
                    _ => "бодрый",
                };
                davno[k] = if prezhde[k] == Some(seychas) {
                    davno[k] + 1
                } else {
                    0
                };
                prezhde[k] = Some(seychas);
                // К концу полива и дождика куст уже ожил, поэтому бодрым и
                // цветущим он выглядит сразу, вялым и в цветах через секунду.
                let vid = (stsena.vyalost[k], stsena.tsvetenie[k]);
                match seychas {
                    "вялый" if davno[k] >= 45 => {
                        assert_eq!(vid, (1.0, 0.0), "зерно {zerno}, куст {k}");
                        vyalyh += 1;
                    }
                    "цветёт" if davno[k] >= 45 => {
                        assert_eq!(vid, (0.0, 1.0), "зерно {zerno}, куст {k}")
                    }
                    "цветёт" | "бодрый" => assert_eq!(vid.0, 0.0, "зерно {zerno}, куст {k}"),
                    _ => {}
                }
                if seychas != "цветёт" {
                    assert_eq!(vid.1, 0.0, "зерно {zerno}, куст {k}: цветы раньше времени");
                }
            }
        }
    }
    assert!(vyalyh > 1000, "{vyalyh}");
}

#[test]
fn chast_holsta_sdvigaet_i_umenshaet_vse_figury() {
    let mut z = Zapis::default();
    let t = Tsvet::rgb(1, 2, 3);
    let mut c = Chast {
        h: &mut z,
        x: 100.0,
        y: 200.0,
        k: 0.5,
    };
    c.pryamougolnik(-10.0, -20.0, 20.0, 40.0, t);
    c.krug(0.0, 0.0, 10.0, t);
    c.oval(0.0, 0.0, 10.0, 20.0, t);
    c.liniya(-10.0, -20.0, 10.0, 20.0, 4.0, t);
    c.treugolnik((-10.0, -20.0), (10.0, -20.0), (0.0, 20.0), t);
    let po_oy = |dy: f32| (95.0, 200.0 - dy, 105.0, 200.0 + dy, 1.0);
    assert_eq!(
        z.ramki,
        [po_oy(10.0), po_oy(5.0), po_oy(10.0), po_oy(10.0), po_oy(10.0)]
    );
}

#[test]
fn spisok_zvukov_bez_povtorov_i_s_podskazkoy() {
    let kody = kody_vseh_arkad().unwrap();
    let mut bez_povtorov = kody.clone();
    bez_povtorov.dedup();
    assert_eq!(kody, bez_povtorov);
    for nuzhen in [
        "podskazka",
        "lesenka-5",
        "kolokol-5",
        "pirog-2",
        "leyka",
        "kust-3",
    ] {
        assert!(kody.iter().any(|k| k == nuzhen), "{nuzhen}");
    }
}
