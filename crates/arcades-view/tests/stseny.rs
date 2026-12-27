//! Проверки сцен: рисуют в записывающий холст.

use arcades::karusel::{self as ak, ZavediKarusel};
use arcades::muzyka::EV_MUZYKA;
use arcades::orehopad::{self as ao, Orehopad};
use arcades::pirozhki::{self as ap, Pirozhki};
use arcades::podushki::{self as apo, PoPodushkam};
use arcades::sad::{self as asd, PoleySad};
use arcades::shar::{self as ash, PoletNaShare};
use arcades_view::holst::{Chast, Holst, Kartinka, Kukla, Tsvet, BELYY};
use arcades_view::muzyka::Sloi;
use arcades_view::obshchee::Tishina;
use arcades_view::resursy::{self, Arkada, ARKADY, GEROI, KARTINKI, POZY};
use arcades_view::zvuki::{kody_vseh_arkad, Ozvuchka, Tablitsa};
use arcades_view::{karusel, obshchee, orehopad, pirozhki, podushki, sad, shar};
use contract::rng::Xorshift32;
use contract::*;
use kit::puppet::{Placement, Puppet};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::OnceLock;

fn assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Высота каждой картинки относительно её ширины, из самих файлов.
fn vysota_k_shirine(kod: &str) -> f32 {
    static RAZMERY: OnceLock<HashMap<&str, f32>> = OnceLock::new();
    let razmery = RAZMERY.get_or_init(|| {
        KARTINKI
            .iter()
            .map(|&kod| {
                let (w, h) = image::image_dimensions(assets().join("arcades").join(kod))
                    .unwrap_or_else(|e| panic!("{kod}: {e}"));
                (kod, h as f32 / w as f32)
            })
            .collect()
    });
    *razmery
        .get(kod)
        .unwrap_or_else(|| panic!("картинки {kod} нет в списке"))
}

/// Все куклы аркад из самих файлов.
fn kukly() -> &'static HashMap<&'static str, Puppet> {
    static KUKLY: OnceLock<HashMap<&str, Puppet>> = OnceLock::new();
    KUKLY.get_or_init(|| {
        resursy::kukly()
            .into_iter()
            .map(|imya| {
                let json = std::fs::read_to_string(assets().join(resursy::fayl_kukly(imya)))
                    .unwrap_or_else(|e| panic!("{imya}: {e}"));
                let dannye = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{imya}: {e}"));
                (
                    imya,
                    Puppet::new(dannye).unwrap_or_else(|e| panic!("{imya}: {e}")),
                )
            })
            .collect()
    })
}

/// Картинка на холсте: какая, где её точка опоры, рамка вокруг неё и видимость.
#[derive(Clone, Debug)]
struct Ris {
    kod: String,
    x: f32,
    y: f32,
    k: (f32, f32),
    tsvet: Tsvet,
    /// Лево, верх, право, низ.
    ramka: (f32, f32, f32, f32),
}

#[derive(Clone, Debug)]
struct Geroy {
    imya: String,
    dvizhenie: String,
    x: f32,
    y: f32,
    vidimost: f32,
    /// Видимые части: имя и углы на холсте с левого верхнего по часовой стрелке.
    chasti: Vec<(String, [[f32; 2]; 4])>,
    /// Сколько картинок нарисовано раньше.
    posle_kartinok: usize,
}

impl Geroy {
    /// Точка части на холсте: доли её ширины и высоты.
    fn tochka(&self, chast: &str, u: f32, v: f32) -> Option<(f32, f32)> {
        let (_, [a, b, _, d]) = self.chasti.iter().find(|c| c.0 == chast)?;
        Some((
            a[0] + (b[0] - a[0]) * u + (d[0] - a[0]) * v,
            a[1] + (b[1] - a[1]) * u + (d[1] - a[1]) * v,
        ))
    }
}

/// Холст, который запоминает всё, что на нём нарисовали.
#[derive(Default)]
struct Zapis {
    kartinki: Vec<Ris>,
    geroi: Vec<Geroy>,
    pryamougolniki: Vec<(f32, f32, f32, f32)>,
}

impl Zapis {
    fn s_kodom<'a>(&'a self, kod: &'a str) -> impl Iterator<Item = &'a Ris> {
        self.kartinki.iter().filter(move |r| r.kod == kod)
    }
}

impl Holst for Zapis {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, t: Tsvet) {
        assert!((0.0..=1.0).contains(&t.a));
        self.pryamougolniki.push((x, y, w, h));
    }
    fn kartinka(&mut self, k: &Kartinka) {
        let ugly = k.ugly(vysota_k_shirine(k.kod));
        assert!(
            ugly.iter().all(|(x, y)| x.is_finite() && y.is_finite()),
            "{}: не число",
            k.kod
        );
        assert!((0.0..=1.0).contains(&k.tsvet.a), "{}: видимость", k.kod);
        let [u, v, w, h] = k.kusok;
        assert!(
            u >= 0.0 && v >= 0.0 && w > 0.0 && h > 0.0 && u + w <= 1.001 && v + h <= 1.001,
            "{}: кусок {:?}",
            k.kod,
            k.kusok
        );
        let po = |f: fn(f32, f32) -> f32, n: usize| {
            ugly.iter()
                .map(|u| if n == 0 { u.0 } else { u.1 })
                .reduce(f)
                .unwrap()
        };
        self.kartinki.push(Ris {
            kod: k.kod.to_string(),
            x: k.x,
            y: k.y,
            k: k.k,
            tsvet: k.tsvet,
            ramka: (po(f32::min, 0), po(f32::min, 1), po(f32::max, 0), po(f32::max, 1)),
        });
    }
    fn kartinka_po_uglam(&mut self, k: &Kartinka, _: &[Tsvet; 4]) {
        self.kartinka(k);
    }
    fn kukla(&mut self, k: &Kukla) {
        assert!([k.x, k.y, k.k, k.vremya].iter().all(|v| v.is_finite()));
        let kukla = kukly()
            .get(k.geroy)
            .unwrap_or_else(|| panic!("куклы {} нет в списке", k.geroy));
        assert!(
            kukla.has_animation(k.dvizhenie),
            "{}: нет движения {}",
            k.geroy,
            k.dvizhenie
        );
        let mesto = Placement {
            x: k.x,
            y: k.y,
            scale: k.k,
            flip: k.zerkalno,
        };
        let mut chasti = Vec::new();
        kukla.quads(k.dvizhenie, k.vremya, &mesto, &mut chasti);
        self.geroi.push(Geroy {
            chasti: chasti
                .into_iter()
                .map(|q| (kukla.data().parts[q.part].name.clone(), q.corners))
                .collect(),
            posle_kartinok: self.kartinki.len(),
            imya: k.geroy.to_string(),
            dvizhenie: k.dvizhenie.to_string(),
            x: k.x,
            y: k.y,
            vidimost: k.vidimost,
        });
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
    proverit(&resursy::KARUSEL, ak::Chisla::iz_teksta_s_oshibkoy);
    proverit(&resursy::PODUSHKI, apo::Chisla::iz_teksta_s_oshibkoy);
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
    let karusel = [
        ak::EV_START,
        ak::EV_KLYUCH,
        ak::EV_YOZH,
        ak::EV_BYSTREE,
        ak::EV_VSTALA,
        ak::EV_SCHET,
        ak::EV_KONETS,
    ];
    let podushki = [
        apo::EV_START,
        apo::EV_SVETITSYA,
        apo::EV_IDYOT,
        apo::EV_SAM,
        apo::EV_NA_PODUSHKE,
        apo::EV_KUVYROK,
        apo::EV_SCHET,
        apo::EV_V_KROVAT,
        apo::EV_KONETS,
    ];
    let vse = [
        &orehopad[..],
        &shar[..],
        &pirozhki[..],
        &sad[..],
        &karusel[..],
        &podushki[..],
    ];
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

/// Что встретилось на рисунках: картинки и движения героев.
#[derive(Default)]
struct Vstretilos {
    kartinki: BTreeSet<String>,
    dvizheniya: BTreeSet<(String, String)>,
}

/// Играет целую игру с касанием раз в `raz_v` шагов (подсказанной цели или
/// случайной) и после каждого шага рисует кадр вместе с подсказкой.
fn igrat_i_risovat<G: Game>(
    g: &mut G,
    zerno: u32,
    raz_v: u32,
    gde: &str,
    vstretilos: &mut Vstretilos,
    mut risovat: impl FnMut(&mut Zapis, &G::View, f32),
) {
    let mut rng = Xorshift32::new(zerno);
    let mut shag = 0u32;
    // Ещё секунда после конца: похвала идёт поверх сцены.
    let mut posle = 0;
    while posle < 60 {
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
        for r in z.kartinki {
            vstretilos.kartinki.insert(r.kod);
        }
        for g in z.geroi {
            vstretilos.dvizheniya.insert((g.imya, g.dvizhenie));
        }
        posle += u32::from(!matches!(g.status(), Status::Running));
    }
}

/// Сцены рисуют на каждом шаге целой игры. Всё нарисованное есть в списке
/// файлов и у героев, и наоборот: ни одна картинка не лежит без дела.
#[test]
fn stseny_risuyut_vsyu_igru_i_vsemi_kartinkami() {
    const DT: f32 = 1.0 / 60.0;
    let mut vstretilos = Vstretilos::default();
    for zerno in 1..=12u32 {
        let stupen = (zerno % 3 + 1) as u8;
        // В последней игре касаний нет: приходят все помощники.
        let raz_v = if zerno == 12 { 100_000 } else { 20 + zerno * 21 };
        let mut rng = Xorshift32::new(zerno);
        macro_rules! igra {
            ($g:expr, $stsena:ty, $arkada:expr, $chisla:expr) => {{
                let mut g = $g;
                g.start(stupen, &$chisla, &mut rng);
                let mut stsena = <$stsena>::default();
                igrat_i_risovat(
                    &mut g,
                    zerno,
                    raz_v,
                    $arkada.kod,
                    &mut vstretilos,
                    |z, v, t| {
                        stsena.obnovit(v, DT);
                        stsena.narisovat(z, v, t);
                    },
                );
            }};
        }
        let vsego = zerno % 5 + 1;
        igra!(
            Orehopad::new(),
            orehopad::Stsena,
            resursy::OREHOPAD,
            resursy::OREHOPAD.chisla
        );
        igra!(
            PoletNaShare::new(),
            shar::Stsena,
            resursy::SHAR,
            resursy::SHAR.chisla
        );
        igra!(
            Pirozhki::new(),
            pirozhki::Stsena,
            resursy::PIROZHKI,
            resursy::PIROZHKI.chisla
        );
        igra!(
            PoleySad::new(),
            sad::Stsena,
            resursy::SAD,
            format!("kustov = {vsego}")
        );
        igra!(
            ZavediKarusel::new(),
            karusel::Stsena,
            resursy::KARUSEL,
            format!("krugov = {vsego}")
        );
        igra!(
            PoPodushkam::new(),
            podushki::Stsena,
            resursy::PODUSHKI,
            format!("podushek = {vsego}")
        );

        let mut z = Zapis::default();
        obshchee::pohvala(&mut z, zerno as f32 * 0.3);
        obshchee::knopka_nazad(&mut z);
        obshchee::pauza(&mut z);
        proverit_ramki(&z, "похвала");
        vstretilos.kartinki.extend(z.kartinki.into_iter().map(|r| r.kod));
    }
    // Эти две картинки рисует только меню пробного запуска.
    for kod in ["obshchee/krug.png", "obshchee/ramka.png"] {
        assert!(vstretilos.kartinki.insert(kod.to_string()), "{kod}");
    }
    let spisok: BTreeSet<String> = KARTINKI.iter().map(|k| k.to_string()).collect();
    assert_eq!(spisok.len(), KARTINKI.len(), "повторы в списке картинок");
    let lishnie: Vec<_> = vstretilos.kartinki.symmetric_difference(&spisok).collect();
    assert!(
        lishnie.is_empty(),
        "нарисованы не те картинки, что в списке: {lishnie:?}"
    );
    // Список совпадает с папкой. Картинки мини-игр проверяет `mini.rs`.
    let mut fayly = BTreeSet::new();
    for papka in std::fs::read_dir(assets().join("arcades")).unwrap() {
        let papka = papka.unwrap();
        for f in std::fs::read_dir(papka.path()).unwrap() {
            let imya = f.unwrap().file_name().into_string().unwrap();
            let mini = papka.file_name() == "veshchi" || imya == "plitka.jpg";
            if !mini && (imya.ends_with(".png") || imya.ends_with(".jpg")) {
                fayly.insert(format!("{}/{imya}", papka.file_name().to_string_lossy()));
            }
        }
    }
    assert_eq!(fayly, spisok, "в папке и в списке разные файлы");
    // Герои и все их позы нарисованы, и ни одно движение позы не забыто.
    let geroi: BTreeSet<&str> = vstretilos.dvizheniya.iter().map(|d| d.0.as_str()).collect();
    assert_eq!(geroi, resursy::kukly().into_iter().collect());
    for (dvizhenie, kukla) in POZY {
        let para = (kukla.to_string(), dvizhenie.to_string());
        assert!(vstretilos.dvizheniya.contains(&para), "{para:?} не встретилось");
    }
}

/// Позы лежат в папке целиком: каждая часть есть, её размер тот, что в описании,
/// лишних файлов и движений нет, а герой позы это герой аркады.
#[test]
fn pozy_lezhat_v_papke_tselikom() {
    let papka = assets().join("arcades/pozy");
    let papki: BTreeSet<String> = std::fs::read_dir(&papka)
        .unwrap()
        .map(|p| format!("pozy/{}", p.unwrap().file_name().to_string_lossy()))
        .collect();
    let spisok: BTreeSet<String> = POZY.iter().map(|(_, k)| k.to_string()).collect();
    assert_eq!(papki, spisok);
    for imya in &spisok {
        let kukla = kukly()[imya.as_str()].data();
        assert!(
            GEROI.iter().any(|g| imya.starts_with(&format!("pozy/{g}-"))),
            "{imya}"
        );
        let gde = assets().join("arcades").join(imya);
        let mut fayly: BTreeSet<String> = std::fs::read_dir(&gde)
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        assert!(fayly.remove("kukla.json"));
        for p in &kukla.parts {
            let (w, h) = image::image_dimensions(gde.join(&p.file)).unwrap();
            assert_eq!((w as f32, h as f32), (p.w, p.h), "{imya}/{}", p.file);
        }
        assert_eq!(fayly, kukla.parts.iter().map(|p| p.file.clone()).collect());
        let est: BTreeSet<&str> = kukla.animations.keys().map(String::as_str).collect();
        let nado = POZY.iter().filter(|(_, k)| k == imya).map(|(d, _)| *d).collect();
        assert_eq!(est, nado, "{imya}");
    }
}

/// Лапы, лейка и пальцы там, где их видит ребёнок: пальцы дракончика на краю
/// корзины и поверх него, вода течёт из носика лейки на куст.
#[test]
fn pozy_shodyatsya_s_predmetami() {
    // Край корзины под каждой рукой: самая верхняя видимая точка борта.
    let mut z = Zapis::default();
    let geroy = obshchee::Geroy::novyy("drakonchik");
    for kadr in 0..48 {
        let geroy = geroy.v_dvizhenii(shar::DERZHITSYA, kadr as f32 / 24.0);
        z = Zapis::default();
        shar::shar_s_drakonchikom(&mut z, 900.0, 500.0, &geroy);
        let mut t = Tselikom::default();
        shar::shar_s_drakonchikom(&mut t, 900.0, 500.0, &geroy);
        let bort = t.0.iter().find(|k| k.kod == "shar/shar-pered.png").unwrap();
        let bort = vidimye_tochki(bort);
        let paltsy = z.geroi.last().unwrap();
        assert_eq!(paltsy.chasti.len(), 3, "две кисти и пустая голова");
        for kist in ["palcy_l", "palcy_r"] {
            let (x, y) = paltsy.tochka(kist, 0.5, 0.5).unwrap();
            let kray = bort
                .iter()
                .filter(|b| (b.0 - x).abs() < 3.0)
                .map(|b| b.1)
                .fold(f32::MAX, f32::min);
            assert!((y - kray).abs() < 14.0, "{kist}: {y}, край {kray}");
        }
    }
    assert_eq!(z.geroi.len(), 2);
    assert_eq!(z.geroi[0].posle_kartinok, 1, "дракончик за передним краем");
    assert_eq!(z.geroi[1].posle_kartinok, 2, "пальцы поверх края");

    for zerno in 1..=6u32 {
        let mut rng = Xorshift32::new(zerno);
        let mut g = PoleySad::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        let mut stsena = sad::Stsena::default();
        let mut lil = 0;
        while g.status() == Status::Running {
            if let (Some(id), 0) = (g.hint(), rng.below(30)) {
                g.act(Action::Target(id), &mut rng);
            }
            g.step(&mut rng);
            stsena.obnovit(g.view(), 1.0 / 60.0);
            if g.status() != Status::Running {
                break;
            }
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, g.view(), 0.0);
            // Лейка всегда в лапах, второй такой же рядом нет.
            let enot = &z.geroi[0];
            assert_eq!(z.geroi.len(), 1);
            assert_eq!(z.s_kodom("sad/leyka.png").count(), 0);
            let nosik = enot.tochka("leyka", 0.963, 0.663).expect("лейка в лапах");
            let asd::Faza::Polivaet { kust, .. } = g.view().faza else {
                continue;
            };
            let kaplya = z.s_kodom("sad/kaplya.png").find(|k| k.tsvet.a > 0.9);
            if let Some(kaplya) = kaplya {
                lil += 1;
                let daleko = (kaplya.x - nosik.0).hypot(kaplya.y - nosik.1);
                assert!(daleko < 24.0, "вода в {daleko} точках от носика");
                let (kx, ky) = asd::mesta(g.view().kustov)[usize::from(kust)];
                let r = (nosik.0 - kx as f32).hypot(nosik.1 - ky as f32);
                assert!(r < asd::KUST_R as f32, "носик не над кустом: {r}");
            }
        }
        assert!(lil > 100, "енот лил воду");
        // Все кусты расцвели: лейка стоит на траве, лапы свободны.
        for _ in 0..30 {
            stsena.obnovit(g.view(), 1.0 / 60.0);
        }
        let mut z = Zapis::default();
        stsena.narisovat(&mut z, g.view(), 0.0);
        assert!(z.geroi[0].tochka("leyka", 0.5, 0.5).is_none());
        let leyka = z.s_kodom("sad/leyka.png").next().expect("лейка на траве");
        let enot = &z.geroi[0];
        assert!((leyka.x - enot.x).abs() < 130.0 && (leyka.y - enot.y).abs() < 20.0);
    }
}

/// Остывший пирожок забирает кот: сам пирожок едет вместе с его лапой, кот не
/// прыгает и возвращается на место.
#[test]
fn ostyvshiy_pirozhok_zabiraet_kot() {
    let mut mesta = BTreeSet::new();
    for zerno in 1..=12u32 {
        let mut rng = Xorshift32::new(zerno);
        let mut g = Pirozhki::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        let mut stsena = pirozhki::Stsena::default();
        let mut bylo: Option<(f32, f32)> = None;
        let mut nyos = 0;
        for shag in 0..4000 {
            // Иногда ребёнок успевает в последний миг, когда кот уже крадётся.
            if let ap::Faza::Gotov { ostalos: 40, .. } = g.view().faza {
                if let (0, Some(id)) = (rng.below(2), g.hint()) {
                    g.act(Action::Target(id), &mut rng);
                }
            }
            g.step(&mut rng);
            stsena.obnovit(g.view(), 1.0 / 60.0);
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, g.view(), 0.0);
            let kot = &z.geroi[0];
            if let Some(b) = bylo {
                let proshyol = (kot.x - b.0).hypot(kot.y - b.1);
                assert!(
                    proshyol < 16.0,
                    "зерно {zerno}, шаг {shag}: кот прыгнул на {proshyol}"
                );
            }
            bylo = Some((kot.x, kot.y));
            let ap::Faza::Ubiraet { mesto, ostalos } = g.view().faza else {
                continue;
            };
            let proshlo = g.view().faza_vsego - ostalos;
            // Взял пирожок и донёс его до самой корзины.
            let dolya = proshlo as f32 / g.view().faza_vsego as f32;
            if (0.2..0.84).contains(&dolya) {
                let pirozhok = z
                    .kartinki
                    .iter()
                    .rfind(|r| r.kod == pirozhki::RUMYANYY)
                    .expect("пирожок в лапе");
                let (x, y) = kot.tochka("ruka_tyanetsya", 0.84, 0.75).expect("лапа видна");
                let daleko = (pirozhok.x - x).hypot(pirozhok.y - y);
                assert!(daleko < 115.0, "место {mesto}, шаг {proshlo}: лапа в {daleko}");
                if dolya > 0.82 {
                    let do_korziny = (pirozhok.x - pirozhki::KORZINA_X).abs();
                    assert!(do_korziny < 10.0, "до корзины ещё {do_korziny}");
                }
                mesta.insert(mesto);
                nyos += 1;
            }
        }
        assert!(nyos > 0 || zerno % 2 == 0);
    }
    assert_eq!(mesta.len(), 3, "кот дотянулся до каждого места");
}

fn proverit_ramki(z: &Zapis, gde: &str) {
    assert!(z.kartinki.len() > 3, "{gde}: сцена почти пуста");
    for r in &z.kartinki {
        // Улететь далеко за холст нельзя: хотя бы рядом с ним картинка остаётся.
        let (x0, y0, x1, y1) = r.ramka;
        assert!(
            x1 >= -200.0 && x0 <= 2120.0 && y1 >= -200.0 && y0 <= 1280.0,
            "{gde}: {} далеко за холстом: {:?}",
            r.kod,
            r.ramka
        );
    }
    for g in &z.geroi {
        assert!(
            (100.0..=1820.0).contains(&g.x) && (200.0..=1100.0).contains(&g.y),
            "{gde}: {g:?}"
        );
        assert!((0.0..=1.0).contains(&g.vidimost), "{gde}: {g:?}");
    }
}

#[test]
fn schyot_i_knopka_nazad_v_bezopasnoy_oblasti_i_ne_meshayut_tselyam() {
    // Счёт справа от кнопки «назад» и выше всех целей.
    let nizhe_vseh = 200;
    for vsego in 1..=10u32 {
        let mut z = Zapis::default();
        obshchee::schyot(&mut z, vsego / 2, vsego, 92.0, BELYY, 9.0, |_| {
            "obshchee/zvezda.png"
        });
        for r in &z.kartinki {
            let (x0, y0, x1, y1) = r.ramka;
            assert!(
                x0 >= obshchee::NAZAD_X + obshchee::NAZAD_R && x1 <= (SAFE_X + SAFE_W) as f32,
                "счёт из {vsego}: {:?}",
                r.ramka
            );
            assert!(y0 >= 0.0 && y1 < nizhe_vseh as f32);
        }
    }
    // Кнопка «назад»: круг 160 px в безопасной области, от целей игры не ближе 40 px.
    let (x, y, r) = (obshchee::NAZAD_X, obshchee::NAZAD_Y, obshchee::NAZAD_R);
    assert!(r * 2.0 >= MIN_TARGET as f32);
    assert!(x - r >= SAFE_X as f32 && y - r >= 0.0);
    let verh = y + r + MIN_GAP as f32;
    assert!(verh <= nizhe_vseh as f32);
    for nabor in vse_tseli() {
        for t in nabor {
            let (tx, ty, tw, th) = t.bounds();
            assert!(verh <= ty as f32, "{t:?}");
            assert!(ty >= nizhe_vseh, "{t:?} под счётом");
            assert!(
                ty + th <= CANVAS_H && tx >= SAFE_X && tx + tw <= SAFE_X + SAFE_W,
                "{t:?}"
            );
        }
    }
}

/// Цели каждой игры, которые бывают на экране одновременно.
fn vse_tseli() -> Vec<Vec<Shape>> {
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
    let mut rng = Xorshift32::new(1);
    let mut g = Orehopad::new();
    g.start(1, "", &mut rng);
    nabory.push(g.targets().iter().map(|t| t.shape).collect());
    let mut g = ZavediKarusel::new();
    g.start(1, "", &mut rng);
    nabory.push(g.targets().iter().map(|t| t.shape).collect());
    let mut g = PoPodushkam::new();
    g.start(1, "", &mut rng);
    nabory.push(g.targets().iter().map(|t| t.shape).collect());
    for x in [ash::POLE_X0, 960, ash::POLE_X1] {
        for y in [ash::POLE_Y0, 539, 540, ash::POLE_Y1] {
            nabory.push(vec![krug(x, y, ash::ISKRA_R)]);
        }
    }
    nabory
}

/// Рука подсказки не ложится на кнопку «назад», на счёт и на соседние цели и
/// помещается на холсте.
#[test]
fn ruka_podskazki_nikomu_ne_meshaet() {
    for nabor in vse_tseli() {
        for (i, tsel) in nabor.iter().enumerate() {
            for vremya in [0.0, 0.3, 0.6, 0.9, 1.2] {
                let mut z = Zapis::default();
                obshchee::podskazka(&mut z, tsel, vremya);
                let ruka = z.s_kodom("obshchee/ruka.png").next().expect("рука нарисована");
                let (x0, y0, x1, y1) = ruka.ramka;
                assert!(y0 > 160.0 && y1 < 1080.0, "{tsel:?}: рука от {y0} до {y1}");
                // Палец указывает внутрь своей цели.
                assert!(
                    tsel.contains(ruka.x, ruka.y, 0.0) || dyshit(tsel, ruka),
                    "{tsel:?}"
                );
                // Край соседа рука может закрыть не больше чем на 20 точек.
                let ruka = Shape::Rect {
                    x: x0 as i32 + 20,
                    y: y0 as i32 + 20,
                    w: (x1 - x0) as i32 - 40,
                    h: (y1 - y0) as i32 - 40,
                };
                for (j, sosed) in nabor.iter().enumerate() {
                    assert!(
                        i == j
                            || gap(&ruka, sosed) > 0.0
                            || matches!(tsel, Shape::Rect { h, .. } if *h >= 400),
                        "рука к {tsel:?} задевает {sosed:?}"
                    );
                }
            }
        }
    }
}

/// Отведённый палец не дальше 30 точек от края цели.
fn dyshit(tsel: &Shape, ruka: &Ris) -> bool {
    let palets = Shape::Circle {
        cx: ruka.x as i32,
        cy: ruka.y as i32,
        r: 1,
    };
    gap(tsel, &palets) <= 30.0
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
    let (mut poymano, mut mimo) = (0, 0);
    for zerno in 1..=60u32 {
        let mut rng = Xorshift32::new(zerno);
        let mut sluchay = Xorshift32::new(zerno + 1000);
        let mut g = Orehopad::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        let mut stsena = orehopad::Stsena::default();
        let mut davno = 0;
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
            assert_eq!(stsena.poymany.len(), v.poymano as usize);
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
            // Значок выскакивает, когда орех пойман, и больше не меняется:
            // промах уже собранного не отнимает.
            davno = if v.poymano == bylo.poymano { davno + 1 } else { 0 };
            if davno > 60 {
                let mut z = Zapis::default();
                stsena.narisovat(&mut z, v, 0.0);
                let v_schyote: Vec<f32> = z
                    .kartinki
                    .iter()
                    .filter(|r| r.y == obshchee::SCHYOT_Y && orehopad::OREHI.contains(&r.kod.as_str()))
                    .map(|r| r.k.0)
                    .collect();
                assert_eq!(v_schyote, vec![1.0; v.tsel as usize], "зерно {zerno}");
            }
            let Some(i) = v
                .posledniy
                .filter(|_| matches!(v.faza, Faza::Pauza(_) | Faza::Konets))
            else {
                continue;
            };
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, v, 0.0);
            let korzinka = z.s_kodom(orehopad::KORZINKA).next().expect("корзинка").x;
            assert!((korzinka - stsena.korzinka_x).abs() < 10.0);
            // Орехи ниже счёта: значки счёта наверху, у самого края.
            let orehi: Vec<&Ris> = z
                .kartinki
                .iter()
                .filter(|r| r.y > 200.0 && orehopad::OREHI.contains(&r.kod.as_str()))
                .collect();
            // Упущенный орех нарисован последним, все до него лежат в корзинке.
            let lezhit = v.poymano as usize;
            assert!(orehi.len() >= lezhit);
            for o in &orehi[..lezhit] {
                assert!(
                    (o.x - korzinka).abs() < 80.0 && o.y < orehopad::KORZINKA_Y + 20.0,
                    "зерно {zerno}: орех не в корзинке"
                );
            }
            if i.poyman {
                assert_eq!(z.geroi[0].dvizhenie, obshchee::Geroy::RAD, "белка рада");
                assert_eq!(
                    orehi.len(),
                    lezhit,
                    "зерно {zerno}: пойманный орех нарисован дважды"
                );
                poymano += 1;
            } else {
                let o = orehi.last().expect("упущенный орех нарисован");
                assert_eq!(z.geroi[0].dvizhenie, "oy", "белка огорчилась");
                let kolonka = orehopad::seredina_kolonki(i.kolonka);
                // Он падает в своей колонке и откатывается недалеко.
                assert!((0.0..=100.0).contains(&(o.x - kolonka)), "зерно {zerno}");
                assert_eq!(orehi.len(), lezhit + 1);
                if doletel {
                    assert!(
                        (korzinka - o.x).abs() > 100.0,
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

/// Рисунок не спорит с правилами: румяный нарисован ровно тот пирожок, который
/// можно взять, остальные на столе сырые, на доске их столько, сколько собрано.
#[test]
fn pirozhki_narisovany_tam_gde_po_pravilam() {
    let (mut rumyanyh, mut na_doske) = (0, 0);
    for zerno in 1..=40u32 {
        let mut rng = Xorshift32::new(zerno);
        let mut sluchay = Xorshift32::new(zerno + 1000);
        let mut g = Pirozhki::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        let mut stsena = pirozhki::Stsena::default();
        while matches!(g.status(), Status::Running) {
            if sluchay.below(150) == 0 {
                g.act(Action::Target(TargetId(sluchay.below(3))), &mut rng);
            }
            g.step(&mut rng);
            let v = g.view();
            stsena.obnovit(v, 1.0 / 60.0);
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, v, 0.0);
            for m in 0..ap::MEST {
                let x = ap::MESTO_X[usize::from(m)] as f32;
                let vidno = |nachalo: &str| {
                    z.kartinki
                        .iter()
                        .filter(|r| r.kod.starts_with(nachalo) && (r.x - x).abs() < 25.0)
                        .filter(|r| (r.y - ap::MESTO_Y as f32).abs() < 130.0)
                        .map(|r| r.tsvet.a)
                        .fold(0.0, f32::max)
                };
                let (syroy, rumyanyy) = (vidno("pirozhki/syroy"), vidno("pirozhki/rumyanyy"));
                match v.faza {
                    ap::Faza::Gotov { mesto, ostalos, .. } if mesto == m => {
                        // Через четверть секунды румянец полный.
                        if v.faza_vsego - ostalos >= 15 {
                            assert_eq!((syroy, rumyanyy), (0.0, 1.0), "зерно {zerno}, место {m}");
                            rumyanyh += 1;
                        }
                    }
                    ap::Faza::NaTarelku { mesto, ostalos } | ap::Faza::Ubiraet { mesto, ostalos }
                        if mesto == m =>
                    {
                        // Пирожок едет или уже уехал, нового на его месте нет. Если
                        // его коснулись сразу, он дорумянивается по дороге.
                        if v.faza_vsego - ostalos >= 15 {
                            assert_eq!(syroy, 0.0, "зерно {zerno}: место {m}, осталось {ostalos}");
                        }
                    }
                    // Последний пирожок на доске, на его место новый не кладут.
                    _ if !v.na_stole(m) => assert_eq!((syroy, rumyanyy), (0.0, 0.0)),
                    // Чужой пирожок летит мимо к доске или в корзину.
                    ap::Faza::NaTarelku { .. } | ap::Faza::Ubiraet { .. } => assert_eq!(syroy, 1.0),
                    // Пирожок сырой; перед самой готовностью он лишь чуть румянее.
                    _ => {
                        assert_eq!(syroy, 1.0, "зерно {zerno}, место {m}");
                        assert!(rumyanyy <= 0.4, "зерно {zerno}, место {m}: {rumyanyy}");
                    }
                }
            }
            for i in 0..v.tsel {
                let (x, y) = pirozhki::mesto_na_doske(i, v.tsel);
                let lezhit = z
                    .s_kodom(pirozhki::RUMYANYY)
                    .any(|r| (r.x - x).abs() < 0.1 && (r.y - y).abs() < 0.1 && r.tsvet.a == 1.0);
                assert_eq!(lezhit, i < v.sobrano, "зерно {zerno}: место {i} на доске");
                na_doske += u32::from(lezhit);
            }
        }
    }
    assert!(rumyanyh > 1000 && na_doske > 1000, "{rumyanyh} и {na_doske}");
}

/// Доска и корзина кота видны на любом экране, даже на самом узком.
#[test]
fn doska_i_korzina_v_bezopasnoy_oblasti() {
    let (levo, pravo) = (SAFE_X as f32, (SAFE_X + SAFE_W) as f32);
    let polovina = pirozhki::NA_DOSKE / 2.0;
    for vsego in 1..=5 {
        for i in 0..vsego {
            let (x, y) = pirozhki::mesto_na_doske(i, vsego);
            assert!(x - polovina >= levo && x + polovina <= pravo && y + 40.0 <= 1080.0);
            // Пирожки на доске не лежат под пирожками на столе.
            assert!(y - 40.0 >= (ap::MESTO_Y + ap::MESTO_R) as f32 - 20.0, "{y}");
        }
    }
    assert!(pirozhki::KORZINA_X - 100.0 >= levo && pirozhki::KORZINA_X + 100.0 <= pravo);
}

/// Точки холста, где картинка видна (не прозрачна).
fn vidimye_tochki(k: &Kartinka) -> Vec<(f32, f32)> {
    let im = image::open(assets().join("arcades").join(k.kod))
        .unwrap()
        .to_rgba8();
    let ugly = k.ugly(im.height() as f32 / im.width() as f32);
    let [o, a, _, b] = ugly;
    let mut tochki = Vec::new();
    for (px, py, t) in im.enumerate_pixels() {
        if t.0[3] > 128 && (px + py).is_multiple_of(3) {
            let (u, v) = (
                (px as f32 + 0.5) / im.width() as f32,
                (py as f32 + 0.5) / im.height() as f32,
            );
            tochki.push((
                o.0 + (a.0 - o.0) * u + (b.0 - o.0) * v,
                o.1 + (a.1 - o.1) * u + (b.1 - o.1) * v,
            ));
        }
    }
    tochki
}

/// Холст, который запоминает картинки целиком.
#[derive(Default)]
struct Tselikom(Vec<Kartinka<'static>>);

impl Holst for Tselikom {
    fn pryamougolnik(&mut self, _: f32, _: f32, _: f32, _: f32, _: Tsvet) {}
    fn kartinka(&mut self, k: &Kartinka) {
        let kod = KARTINKI
            .iter()
            .find(|x| **x == k.kod)
            .expect("картинка из списка");
        self.0.push(Kartinka { kod, ..*k });
    }
    fn kartinka_po_uglam(&mut self, k: &Kartinka, _: &[Tsvet; 4]) {
        self.kartinka(k);
    }
    fn kukla(&mut self, _: &Kukla) {}
}

/// Точнее этого палец и мышь не попадают.
const DOPUSK: f32 = 3.0;

/// Куда ни коснись нарисованного предмета, касание попадает в его зону.
#[test]
fn predmety_narisovany_vnutri_svoih_zon() {
    // Кусты: в любом виде и при самом сильном наклоне. Поникший не качается.
    for (vyalost, tsvetenie) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 0.5), (0.0, 1.0)] {
        for naklon in [-17.0, 0.0, 17.0] {
            let naklon = naklon * (1.0 - vyalost);
            let mut t = Tselikom::default();
            sad::kust(&mut t, 0.0, sad::ZEMLYA, vyalost, tsvetenie, naklon, 0);
            assert!(!t.0.is_empty());
            for k in &t.0 {
                for (x, y) in vidimye_tochki(k) {
                    assert!(
                        x.hypot(y) <= asd::KUST_R as f32 + DOPUSK,
                        "{} наклон {naklon}: точка ({x}, {y})",
                        k.kod
                    );
                }
            }
        }
    }
    // Ключ с шестерёнкой и подушки, пока их не трогают.
    let mut rng = Xorshift32::new(1);
    let mut g = ZavediKarusel::new();
    g.start(1, "", &mut rng);
    let mut t = Tselikom::default();
    karusel::Stsena::default().narisovat(&mut t, g.view(), 0.4);
    let zona = g.targets()[0].shape;
    let k = t.0.iter().find(|k| k.kod == "karusel/shesterenka.png").unwrap();
    for (x, y) in vidimye_tochki(k) {
        assert!(zona.contains(x, y, DOPUSK), "шестерёнка: точка ({x}, {y})");
    }
    let mut z = Zapis::default();
    karusel::Stsena::default().narisovat(&mut z, g.view(), 0.4);
    for chast in ["klyuch_ruchka", "klyuch_sterzhen"] {
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let (x, y) = z.geroi[0].tochka(chast, u, v).expect("ключ в лапах");
            assert!(zona.contains(x, y, DOPUSK), "{chast}: точка ({x}, {y})");
        }
    }
    let mut g = PoPodushkam::new();
    g.start(1, "", &mut rng);
    let mut t = Tselikom::default();
    podushki::Stsena::default().narisovat(&mut t, g.view(), 0.4);
    let podushki: Vec<_> =
        t.0.iter()
            .filter(|k| k.kod == podushki::PODUSHKA_KOD && k.y > 300.0)
            .collect();
    assert_eq!(podushki.len(), 5);
    for k in podushki {
        let zona = g
            .targets()
            .into_iter()
            .find(|t| t.shape.contains(k.x, k.y, 0.0))
            .expect("у подушки есть зона")
            .shape;
        for (x, y) in vidimye_tochki(k) {
            assert!(zona.contains(x, y, DOPUSK), "подушка: точка ({x}, {y})");
        }
    }
}

/// Искорка нарисована посреди своей зоны, шар с дракончиком там, где он по
/// правилам; со старта он только поднимается, в конце только опускается.
#[test]
fn iskra_i_shar_narisovany_tam_gde_po_pravilam() {
    let mut iskr = 0;
    for zerno in 1..=20u32 {
        let mut rng = Xorshift32::new(zerno);
        let mut g = PoletNaShare::new();
        g.start((zerno % 3 + 1) as u8, "", &mut rng);
        let mut stsena = shar::Stsena::default();
        let (mut y_do, mut ugol_do) = (None::<f32>, None::<f32>);
        let mut posle = 0;
        while posle < 30 {
            posle += u32::from(g.status() != Status::Running);
            if rng.below(90) == 0 {
                g.act(Action::Target(ash::ISKRA_ID), &mut Xorshift32::new(1));
            }
            g.step(&mut rng);
            let v = g.view();
            stsena.obnovit(v, 1.0 / 60.0);
            let mut t = Tselikom::default();
            // В это мгновение шар не качается.
            stsena.narisovat(&mut t, v, 0.0);
            let y_shara = v.shar_y as f32 / ash::DOLEY as f32;
            let shar = t.0.iter().find(|k| k.kod == "shar/shar.png").expect("шар");
            assert!((shar.x - v.shar_x as f32 / ash::DOLEY as f32).abs() < 0.01);
            match v.faza {
                ash::Faza::Vzlet(_) => assert!(y_do.is_none_or(|y| shar.y <= y + 0.01), "зерно {zerno}"),
                // С нижнего края поля шар заодно чуть всплывает к середине.
                ash::Faza::Posadka(_) => assert!(y_do.is_none_or(|y| shar.y >= y - 3.0), "зерно {zerno}"),
                ash::Faza::Konets => assert!(shar.y > y_shara + 200.0, "стоит на земле"),
                _ => assert!(
                    (shar.y - y_shara).abs() < 0.01,
                    "зерно {zerno}: {} и {y_shara}",
                    shar.y
                ),
            }
            assert!(
                y_do.is_none_or(|y| (shar.y - y).abs() < 25.0),
                "зерно {zerno}: прыжок"
            );
            y_do = Some(shar.y);
            let iskra = t.0.iter().find(|k| k.kod == shar::ISKRA_KOD && k.y > 200.0);
            if let Some(tsel) = g.targets().first() {
                let (x, y, w, h) = tsel.shape.bounds();
                let i = iskra.expect("искорка нарисована");
                let (sx, sy) = ((x + w / 2) as f32, (y + h / 2) as f32);
                assert!(
                    (i.x - sx).abs() <= 1.0 && (i.y - sy).abs() <= 1.0,
                    "зерно {zerno}"
                );
                iskr += 1;
            }
            if let (Some(i), Some(u)) = (iskra, ugol_do) {
                assert!((i.ugol - u).abs() < 0.05, "зерно {zerno}: искорка дёрнулась");
            }
            ugol_do = iskra.map(|i| i.ugol);
        }
    }
    assert!(iskr > 1000, "{iskr}");
}

/// Между двумя кадрами ничего не прыгает: ни енот между кустами, ни румяный
/// пирожок, когда его коснулись на лету, ни подушка в кувырке.
#[test]
fn nichego_ne_prygaet_ryvkom() {
    for zerno in 1..=30u32 {
        let mut rng = Xorshift32::new(zerno);
        let stupen = (zerno % 3 + 1) as u8;

        let mut g = PoleySad::new();
        g.start(stupen, "", &mut rng);
        let mut stsena = sad::Stsena::default();
        let mut bylo: Option<(f32, f32)> = None;
        while g.status() == Status::Running {
            if rng.below(100) == 0 {
                g.act(Action::Target(TargetId(rng.below(5))), &mut Xorshift32::new(1));
            }
            g.step(&mut rng);
            stsena.obnovit(g.view(), 1.0 / 60.0);
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, g.view(), 0.0);
            let e = &z.geroi[0];
            let shag = bylo.map_or(0.0, |b| (e.x - b.0).hypot(e.y - b.1));
            assert!(shag < 60.0, "зерно {zerno}: енот прыгнул на {shag}");
            bylo = Some((e.x, e.y));
        }

        let mut g = Pirozhki::new();
        g.start(stupen, "", &mut rng);
        let mut stsena = pirozhki::Stsena::default();
        let mut bylo: Option<(f32, f32)> = None;
        while g.status() == Status::Running {
            // Касается через случайное время после готовности, чаще сразу.
            if let (ap::Faza::Gotov { .. }, 0) = (g.view().faza, rng.below(25)) {
                let id = g.hint().expect("готовый пирожок");
                g.act(Action::Target(id), &mut Xorshift32::new(1));
            }
            g.step(&mut rng);
            stsena.obnovit(g.view(), 1.0 / 60.0);
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, g.view(), 0.0);
            let v_puti = match g.view().faza {
                ap::Faza::Gotov { .. } | ap::Faza::NaTarelku { .. } | ap::Faza::Ubiraet { .. } => z
                    .kartinki
                    .iter()
                    .rfind(|r| r.kod.starts_with("pirozhki/rumyanyy"))
                    .map(|r| (r.x, r.y)),
                _ => None,
            };
            if let (Some(a), Some(b)) = (bylo, v_puti) {
                let shag = (a.0 - b.0).hypot(a.1 - b.1);
                assert!(shag < 45.0, "зерно {zerno}: пирожок прыгнул на {shag}");
            }
            bylo = v_puti;
        }

        let mut g = PoPodushkam::new();
        g.start(stupen, "", &mut rng);
        let mut stsena = podushki::Stsena::default();
        let mut bylo = [None::<f32>; 5];
        let mut posle = 0;
        while posle < 60 {
            posle += u32::from(g.status() != Status::Running);
            if rng.below(15) == 0 {
                g.act(Action::Target(TargetId(rng.below(5))), &mut Xorshift32::new(1));
            }
            g.step(&mut rng);
            stsena.obnovit(g.view(), 1.0 / 60.0);
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, g.view(), 0.0);
            for (k, bylo) in bylo.iter_mut().enumerate() {
                let (x, _) = apo::MESTA[k];
                let p = z
                    .kartinki
                    .iter()
                    .find(|r| r.kod.starts_with("podushki/podushka") && r.y > 300.0 && r.x == x as f32)
                    .expect("подушка на месте");
                let shag = bylo.map_or(0.0, |y| (p.y - y).abs());
                assert!(shag < 45.0, "зерно {zerno}: подушка {k} прыгнула на {shag}");
                *bylo = Some(p.y);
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

/// Лошадки едут по кругу вперёд головой: сбоку их видно, когда они едут вбок,
/// спереди, когда подъезжают, со спины, когда удаляются. Дальних закрывает
/// колонна, ближние перед ней.
#[test]
fn loshadki_edut_vperyod_golovoy() {
    let kadr = |krugov: f32| {
        let mut z = Zapis::default();
        karusel::karusel(&mut z, 0.0, 0.0, krugov, 1.0);
        z
    };
    let loshadki = |z: &Zapis| -> Vec<(usize, Ris)> {
        z.kartinki
            .iter()
            .enumerate()
            .filter(|(_, r)| r.kod.starts_with("karusel/loshadka"))
            .map(|(i, r)| (i, r.clone()))
            .collect()
    };
    let mut vidy = BTreeSet::new();
    for i in 0..1000 {
        let krugov = i as f32 / 1000.0;
        let (z, potom) = (kadr(krugov), kadr(krugov + 0.0004));
        let kolonna = z
            .kartinki
            .iter()
            .position(|r| r.kod == "karusel/kolonna.png")
            .unwrap();
        let krysha = z
            .kartinki
            .iter()
            .position(|r| r.kod == "karusel/krysha.png")
            .unwrap();
        let shesty: Vec<&Ris> = z.s_kodom("karusel/shest.png").collect();
        let (seychas, dalshe) = (loshadki(&z), loshadki(&potom));
        assert_eq!((seychas.len(), shesty.len()), (4, 4));
        for ((n, l), shest) in seychas.iter().zip(shesty) {
            assert!(*n < krysha, "крыша поверх лошадок");
            assert_eq!(l.x, shest.x, "лошадка на своём шесте");
            let (_, d) = dalshe
                .iter()
                .min_by(|a, b| {
                    let r = |p: &Ris| (p.x - l.x).hypot(p.y - l.y);
                    r(&a.1).total_cmp(&r(&b.1))
                })
                .unwrap();
            let dx = d.x - l.x;
            match l.kod.as_str() {
                "karusel/loshadka-bok.png" => {
                    assert!(dx * l.k.0 > 0.0, "круг {krugov}: едет хвостом вперёд");
                    // Ближние едут вправо и нарисованы после колонны.
                    assert_eq!(dx > 0.0, *n > kolonna, "круг {krugov}");
                }
                "karusel/loshadka-pered.png" => assert!(l.x < -200.0, "круг {krugov}: {}", l.x),
                "karusel/loshadka-szadi.png" => assert!(l.x > 200.0, "круг {krugov}: {}", l.x),
                drugoy => panic!("{drugoy}"),
            }
            vidy.insert(l.kod.clone());
        }
    }
    assert_eq!(vidy.len(), 3);
}

/// Ёж поворачивает ключ столько раз, сколько велят правила, и держит его обеими
/// лапами; шестерёнка никогда не крутится назад. После конца игры карусель
/// докатывается, а ключ остаётся в шестерёнке.
#[test]
fn yozh_krutit_klyuch_stolko_raz_skolko_nado() {
    let mut rng = Xorshift32::new(3);
    let mut g = ZavediKarusel::new();
    g.start(1, "krugov = 3", &mut rng);
    let mut stsena = karusel::Stsena::default();
    let mut shesterenka = 0.0;
    let mut povorotov = 0;
    // Ключ виден ребром: это середина поворота.
    let mut rebrom = false;
    let mut pomogal = false;
    let mut posle = 0;
    let mut shag = 0;
    while posle < 600 {
        shag += 1;
        if shag % 100 == 50 && shag < 300 {
            g.act(Action::Target(ak::KLYUCH), &mut rng);
        }
        g.step(&mut rng);
        stsena.obnovit(g.view(), 1.0 / 60.0);
        let mut t = Tselikom::default();
        stsena.narisovat(&mut t, g.view(), 0.0);
        let k = t.0.iter().find(|k| k.kod == "karusel/shesterenka.png").unwrap();
        assert!(
            -k.ugol >= shesterenka - 0.001,
            "шаг {shag}: шестерёнка пошла назад"
        );
        if posle == 20 {
            assert!(-k.ugol > shesterenka, "после конца карусель ещё катится");
        }
        shesterenka = -k.ugol;
        let os = (k.x, k.y);

        let mut z = Zapis::default();
        stsena.narisovat(&mut z, g.view(), 0.0);
        let klyuchi: Vec<_> = z
            .geroi
            .iter()
            .filter(|g| g.tochka("klyuch_ruchka", 0.5, 0.5).is_some())
            .collect();
        assert_eq!(klyuchi.len(), 1, "шаг {shag}: ключ ровно один");
        let klyuch = klyuchi[0];
        let t = |u, v| klyuch.tochka("klyuch_ruchka", u, v).unwrap();
        let vysota = t(0.5, 1.0).1 - t(0.5, 0.0).1;
        if (vysota < 90.0) != rebrom {
            rebrom = !rebrom;
            povorotov += u32::from(rebrom);
        }
        // Стержень доходит до середины шестерёнки.
        let konets = klyuch.tochka("klyuch_sterzhen", 1.0, 0.5).unwrap();
        assert!(
            (konets.0 - os.0).hypot(konets.1 - os.1) < 12.0,
            "{konets:?} {os:?}"
        );
        if shag % 100 == 49 && g.view().bez_nazhatiy > 40 {
            assert_eq!(povorotov, g.view().povorotov, "шаг {shag}");
        }
        if klyuch.dvizhenie == "krutit-klyuch" {
            // Кулаки на ушках ключа всё время, пока ключ не ребром.
            let (levyy, pravyy) = (
                klyuch.tochka("ruka_blizhnyaya", 0.87, 0.5).unwrap(),
                klyuch.tochka("ruka_dalnyaya", 0.81, 0.78).unwrap(),
            );
            let (x, _) = t(0.5, 0.5);
            assert!((levyy.0 - x).abs() < 60.0 && (pravyy.0 - x).abs() < 60.0);
            pomogal |= g.view().yozh;
        }
        if g.status() != Status::Running {
            posle += 1;
        }
    }
    assert!(pomogal, "ёж сам взялся за ключ");
    let mut z = Zapis::default();
    stsena.narisovat(&mut z, g.view(), 0.0);
    assert_eq!(z.geroi[0].dvizhenie, obshchee::Geroy::RAD);
    assert_eq!(z.geroi[1].dvizhenie, "krutit-klyuch-odin");
}

/// Частые удары не теряются: ёж показывает каждый поворот и не отстаёт.
#[test]
fn yozh_dogonyaet_chastye_nazhatiya() {
    let mut rng = Xorshift32::new(3);
    let mut g = ZavediKarusel::new();
    g.start(1, "", &mut rng);
    let mut stsena = karusel::Stsena::default();
    let (mut povorotov, mut rebrom) = (0, false);
    for shag in 0..400 {
        if shag < 300 && shag % 12 == 0 {
            g.act(Action::Target(ak::KLYUCH), &mut rng);
        }
        g.step(&mut rng);
        stsena.obnovit(g.view(), 1.0 / 60.0);
        let mut z = Zapis::default();
        stsena.narisovat(&mut z, g.view(), 0.0);
        let t = |v| z.geroi.last().unwrap().tochka("klyuch_ruchka", 0.5, v).unwrap().1;
        if (t(1.0) - t(0.0) < 90.0) != rebrom {
            rebrom = !rebrom;
            povorotov += u32::from(rebrom);
        }
        assert!(povorotov + 4 >= g.view().povorotov, "шаг {shag}: ёж отстал");
    }
    assert!(povorotov >= 20);
    assert_eq!(povorotov, g.view().povorotov);
}

/// Часы устройства могут перевести назад: сцена от этого не падает и не едет назад.
#[test]
fn vremya_nazad_stsenu_ne_lomaet() {
    macro_rules! proverit {
        ($igra:expr, $stsena:ty) => {{
            let mut rng = Xorshift32::new(5);
            let mut g = $igra;
            g.start(2, "", &mut rng);
            let mut stsena = <$stsena>::default();
            for shag in 0..3000 {
                if let (0, Some(id)) = (shag % 200, g.hint()) {
                    g.act(Action::Target(id), &mut rng);
                }
                g.step(&mut rng);
                let do_etogo = stsena.clone();
                stsena.obnovit(g.view(), -0.5);
                stsena.narisovat(&mut Zapis::default(), g.view(), 0.0);
                stsena = do_etogo;
                stsena.obnovit(g.view(), 1.0 / 60.0);
            }
        }};
    }
    proverit!(Orehopad::new(), orehopad::Stsena);
    proverit!(PoletNaShare::new(), shar::Stsena);
    proverit!(Pirozhki::new(), pirozhki::Stsena);
    proverit!(PoleySad::new(), sad::Stsena);
    proverit!(ZavediKarusel::new(), karusel::Stsena);
    proverit!(PoPodushkam::new(), podushki::Stsena);
}

/// Светится ровно та подушка, которой ждут правила; ленивец стоит там, где по
/// правилам, и идёт без прыжков; в конце он спит в кровати.
#[test]
fn lenivets_i_podushki_narisovany_tam_gde_po_pravilam() {
    use arcades::podushki::Faza;
    for zerno in 1..=20u32 {
        let mut rng = Xorshift32::new(zerno);
        let mut g = PoPodushkam::new();
        g.start((zerno % 3 + 1) as u8, "sam_cherez = 200", &mut rng);
        let mut stsena = podushki::Stsena::default();
        let mut bylo: Option<(f32, f32)> = None;
        let mut davno = 0;
        let mut posle = 0;
        while posle < 60 {
            let faza_do = std::mem::discriminant(&g.view().faza);
            if rng.below(40) == 0 {
                let id = TargetId(rng.below(5));
                g.act(Action::Target(id), &mut Xorshift32::new(1));
            }
            g.step(&mut rng);
            let v = g.view();
            davno = if std::mem::discriminant(&v.faza) == faza_do {
                davno + 1
            } else {
                0
            };
            stsena.obnovit(v, 1.0 / 60.0);
            let mut z = Zapis::default();
            stsena.narisovat(&mut z, v, 0.0);
            let mesto = |k: usize| (apo::MESTA[k].0 as f32, apo::MESTA[k].1 as f32);
            if let Some(l) = z.geroi.first() {
                if let Some(b) = bylo {
                    let shag = (l.x - b.0).hypot(l.y - b.1);
                    assert!(shag < 25.0, "зерно {zerno}: прыжок на {shag}");
                }
                bylo = Some((l.x, l.y));
                // Он поверх подушки, на которой стоит, с которой уходит и на
                // которую идёт.
                let mut ego: Vec<usize> = (v.sobrano as usize).checked_sub(1).into_iter().collect();
                if let Faza::Idyot { podushka, .. } = v.faza {
                    ego.push(usize::from(podushka));
                }
                for k in ego {
                    let sloy = z
                        .kartinki
                        .iter()
                        .rposition(|r| r.kod.starts_with("podushki/podushka") && r.x == mesto(k).0)
                        .unwrap();
                    assert!(
                        sloy < l.posle_kartinok,
                        "зерно {zerno}: подушка {k} поверх ленивца"
                    );
                }
                if let Faza::Zhdyot { .. } = v.faza {
                    let zhdyom = if v.sobrano == 0 {
                        podushki::U_OKNA
                    } else {
                        mesto(v.sobrano as usize - 1)
                    };
                    assert!((l.x - zhdyom.0).abs() < 1.0 && (l.y - zhdyom.1).abs() < 20.0);
                }
            }
            for k in 0..5 {
                let (x, y) = mesto(k);
                let svet = z
                    .s_kodom("obshchee/svet.png")
                    .filter(|r| (r.x, r.y) == (x, y))
                    .map(|r| r.tsvet.a)
                    .fold(0.0, f32::max);
                if davno > 35 {
                    let nado = match v.faza {
                        Faza::Zhdyot { podushka, .. } => usize::from(podushka) == k,
                        _ => false,
                    };
                    assert_eq!(svet > 0.9, nado, "зерно {zerno}, подушка {k}: {svet}");
                    assert!(nado || svet == 0.0);
                }
                // Подушка под ленивцем продавлена, остальные пышные.
                let prodavlena = z.s_kodom(podushki::PRODAVLENA).any(|r| r.x == x);
                if let Faza::Zhdyot { .. } = v.faza {
                    assert_eq!(prodavlena, k + 1 == v.sobrano as usize, "зерно {zerno}");
                }
            }
            if v.faza == Faza::Konets {
                posle += 1;
                if posle > 40 {
                    let spit = z.s_kodom("podushki/spit.png").next().expect("ленивец спит");
                    assert_eq!(spit.tsvet.a, 1.0);
                    assert!((spit.x - podushki::V_KROVATI.0).abs() < 30.0);
                    assert!(z.geroi.is_empty(), "стоячего ленивца уже нет");
                }
            }
        }
    }
}

/// Сцену можно оставить на вторую игру: она сама начинает сначала.
#[test]
fn vtoraya_igra_v_toy_zhe_stsene() {
    let mut rng = Xorshift32::new(1);
    let mut g = ZavediKarusel::new();
    let mut stsena = karusel::Stsena::default();
    for _ in 0..2 {
        g.start(1, "krugov = 1", &mut rng);
        stsena.obnovit(g.view(), 0.0);
        assert_eq!(stsena, karusel::Stsena::default());
        g.act(Action::Target(ak::KLYUCH), &mut rng);
        while g.status() == Status::Running {
            g.step(&mut rng);
            stsena.obnovit(g.view(), 1.0 / 60.0);
        }
    }
    let mut g = PoleySad::new();
    let mut stsena = sad::Stsena::default();
    for _ in 0..2 {
        g.start(1, "kustov = 2", &mut rng);
        stsena.obnovit(g.view(), 0.0);
        assert_eq!(stsena, sad::Stsena::default());
        while g.status() == Status::Running {
            g.step(&mut rng);
            stsena.obnovit(g.view(), 1.0 / 60.0);
        }
    }
}

#[test]
fn chast_holsta_sdvigaet_i_umenshaet_vsyo() {
    let mut z = Zapis::default();
    let mut c = Chast {
        h: &mut z,
        x: 100.0,
        y: 200.0,
        k: 0.5,
    };
    c.pryamougolnik(-10.0, -20.0, 20.0, 40.0, Tsvet::rgb(1, 2, 3));
    c.kartinka(&Kartinka::nova("obshchee/svet.png", 10.0, 20.0, 60.0));
    c.kukla(&Kukla {
        geroy: "kot",
        dvizhenie: "mashet",
        vremya: 0.0,
        x: 40.0,
        y: -40.0,
        k: 1.0,
        zerkalno: false,
        vidimost: 1.0,
    });
    assert_eq!(z.pryamougolniki, [(95.0, 190.0, 10.0, 20.0)]);
    // Картинка света квадратная.
    assert_eq!(z.kartinki[0].ramka, (90.0, 195.0, 120.0, 225.0));
    assert_eq!((z.geroi[0].x, z.geroi[0].y), (120.0, 180.0));
}

/// Поворот и зеркало идут вокруг точки опоры, высота берётся из картинки.
#[test]
fn ugly_kartinki() {
    let k = Kartinka::nova("obshchee/svet.png", 100.0, 100.0, 40.0).opora(0.0, 0.0);
    assert_eq!(
        k.ugly(0.5),
        [(100.0, 100.0), (140.0, 100.0), (140.0, 120.0), (100.0, 120.0)]
    );
    assert_eq!(k.k(-1.0, 1.0).ugly(0.5)[1], (60.0, 100.0));
    let (x, y) = k.ugol(std::f32::consts::FRAC_PI_2).ugly(0.5)[1];
    assert!(
        (x - 100.0).abs() < 0.001 && (y - 140.0).abs() < 0.001,
        "по часовой стрелке"
    );
    let polovina = k.kusok([0.5, 0.0, 0.5, 1.0]).ugly(0.5);
    assert_eq!(polovina[1], (120.0, 100.0));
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
        "shesterenka-2",
        "okoshko-5",
        "zevok-lenivca",
    ] {
        assert!(kody.iter().any(|k| k == nuzhen), "{nuzhen}");
    }
}
