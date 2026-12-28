//! Сцены мини-игр: робот проходит каждую и рисует в записывающий холст.

use arcades::mini::robot::Robot;
use arcades::mini::{Igra, Mini, IGRY};
use arcades_view::holst::{Chast, Holst, Kartinka, Kukla, Tsvet};
use arcades_view::mini::oblik::{kartinki, OBLIKI};
use arcades_view::mini::Stsena;
use arcades_view::veshchi::VESHCHI;
use arcades_view::{plitka, resursy};
use contract::rng::Xorshift32;
use contract::{Action, Game, Status};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/arcades")
}

/// Что нарисовано: картинки с наибольшей видимостью каждой и движения героев.
#[derive(Default)]
struct Zapis {
    kartinki: BTreeMap<String, f32>,
    geroi: BTreeSet<(String, String)>,
}

fn tsvet_v_poryadke(kod: &str, t: Tsvet) {
    assert!((0.0..=1.0).contains(&t.a), "{kod}: видимость {}", t.a);
}

impl Holst for Zapis {
    fn pryamougolnik(&mut self, _: f32, _: f32, _: f32, _: f32, t: Tsvet) {
        tsvet_v_poryadke("цвет", t);
    }
    fn kartinka(&mut self, k: &Kartinka) {
        self.kartinka_po_uglam(k, &[k.tsvet; 4]);
    }
    fn kartinka_po_uglam(&mut self, k: &Kartinka, tsveta: &[Tsvet; 4]) {
        let ugly = k.ugly(1.0);
        assert!(
            ugly.iter().all(|(x, y)| x.abs() < 6000.0 && y.abs() < 6000.0),
            "{}: {ugly:?}",
            k.kod
        );
        let [u, v, w, h] = k.kusok;
        assert!(
            u >= 0.0 && v >= 0.0 && w > 0.0 && h > 0.0 && u + w <= 1.001 && v + h <= 1.001,
            "{}: кусок {:?}",
            k.kod,
            k.kusok
        );
        let est = self.kartinki.entry(k.kod.to_string()).or_default();
        for &t in tsveta {
            tsvet_v_poryadke(k.kod, t);
            *est = est.max(t.a);
        }
    }
    fn kukla(&mut self, k: &Kukla) {
        assert!([k.x, k.y, k.k, k.vremya].iter().all(|v| v.is_finite()));
        self.geroi.insert((k.geroy.to_string(), k.dvizhenie.to_string()));
    }
}

/// Робот играет до конца; каждый пятый шаг рисуется.
fn sygrat(igra: &'static Igra, zerno: u32, oshibaetsya: bool, z: &mut Zapis) {
    let mut rng = Xorshift32::new(zerno);
    let mut g = Mini::new(igra);
    g.start(1, "", &mut rng);
    let mut stsena = Stsena::novaya(igra);
    let mut robot = Robot::novyy(oshibaetsya);
    let mut shag = 0u32;
    // После конца сцена ещё радуется, поэтому рисуется дальше.
    let mut posle = 0;
    while posle < 90 {
        let zhest = robot.hod(&g, &mut rng);
        if let Some(id) = zhest.nazhal {
            g.act(Action::Target(id), &mut rng);
        }
        g.palets(zhest.palets, &mut rng);
        g.step(&mut rng);
        stsena.obnovit(&g, 1.0 / 60.0);
        if shag.is_multiple_of(5) {
            stsena.narisovat(z, &g, shag as f32 / 60.0);
        }
        shag += 1;
        posle += u32::from(g.status() != Status::Running);
        assert!(shag < 60 * 60 * 8, "{}: робот застрял", igra.kod);
    }
}

#[test]
fn igra_risuet_rovno_svoi_kartinki() {
    for igra in &IGRY {
        let mut z = Zapis::default();
        for zerno in 1..=6 {
            sygrat(igra, zerno, zerno % 2 == 0, &mut z);
        }
        let zhdyom: BTreeSet<&str> = kartinki(igra.kod).into_iter().collect();
        assert_eq!(zhdyom.len(), kartinki(igra.kod).len(), "{}: повторы", igra.kod);
        let vidno: BTreeSet<&str> = z
            .kartinki
            .iter()
            .filter(|(_, a)| **a > 0.0)
            .map(|(k, _)| k.as_str())
            .filter(|k| !k.starts_with("obshchee/"))
            .collect();
        let lishnie: Vec<_> = vidno.symmetric_difference(&zhdyom).collect();
        assert!(lishnie.is_empty(), "{}: {lishnie:?}", igra.kod);
        for kod in z.kartinki.keys().filter(|k| k.starts_with("obshchee/")) {
            assert!(resursy::KARTINKI.contains(&kod.as_str()), "{kod}");
        }
        // Хозяин стоит, радуется и отвечает на промах.
        assert!(z.geroi.iter().all(|g| g.0 == igra.hozyain), "{:?}", z.geroi);
        assert!(z.geroi.len() >= 2, "{}: {:?}", igra.kod, z.geroi);
    }
}

#[test]
fn obliki_stoyat_v_poryadke_igr() {
    for (o, igra) in OBLIKI.iter().zip(&IGRY) {
        assert_eq!(o.kod, igra.kod);
        assert!(resursy::osnova_cherez(igra.kod) >= 1.8, "{}", igra.kod);
    }
    let kody: Vec<_> = resursy::kody_igr().collect();
    assert_eq!(kody.len(), 36);
    assert_eq!(kody.iter().collect::<BTreeSet<_>>().len(), 36);
}

#[test]
fn papka_kartinok_i_spiski_sovpadayut() {
    let nuzhny: BTreeSet<&str> = IGRY.iter().flat_map(|i| kartinki(i.kod)).collect();
    // Замок для закрытой игры рисует полка в домике.
    let nuzhny: BTreeSet<String> = nuzhny
        .into_iter()
        .chain([resursy::ZAMOK])
        .filter(|k| k.starts_with("veshchi/"))
        .map(str::to_string)
        .collect();
    let v_papke: BTreeSet<String> = std::fs::read_dir(assets().join("veshchi"))
        .unwrap()
        .map(|f| format!("veshchi/{}", f.unwrap().file_name().to_string_lossy()))
        .collect();
    let lishnie: Vec<_> = v_papke.symmetric_difference(&nuzhny).collect();
    assert!(lishnie.is_empty(), "лишние в папке или нет в папке: {lishnie:?}");
    for (kod, w, h) in VESHCHI {
        let razmer = image::image_dimensions(assets().join(kod)).unwrap();
        assert_eq!(razmer, (u32::from(*w), u32::from(*h)), "{kod}");
    }
    for kod in v_papke {
        assert!(VESHCHI.iter().any(|v| v.0 == kod), "{kod}");
    }
}

#[test]
fn u_kazhdoy_igry_est_plitka() {
    for kod in resursy::kody_igr() {
        let mut z = Zapis::default();
        plitka::narisovat(
            &mut Chast {
                h: &mut z,
                x: 960.0,
                y: 540.0,
                k: 1.0,
            },
            kod,
            1.0,
        );
        for k in z.kartinki.keys() {
            assert!(assets().join(k).is_file(), "{kod}: {k}");
        }
        assert!(z.kartinki.contains_key("obshchee/ramka.png"));
    }
    for igra in &IGRY {
        let (w, h) = image::image_dimensions(assets().join(resursy::plitka_mini(igra.kod))).unwrap();
        let ramka = (plitka::PLITKA_W - 24) as f32 / (plitka::PLITKA_H - 24) as f32;
        assert!(
            (w as f32 / h as f32 - ramka).abs() < 0.01,
            "{}: {w}×{h}",
            igra.kod
        );
    }
}
