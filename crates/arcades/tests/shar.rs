//! Проверки «Полёта на шаре».

mod obshchee;

use arcades::dogovor::*;
use arcades::muzyka::*;
use arcades::progon::{proigrat, ProstoyRng, Zapis};

const ZONY: [[i32; 4]; 5] = [
    [1200, 0, 720, 500],
    [0, 0, 1920, 600],
    [0, 0, 700, 1080],
    [600, 400, 700, 500],
    [0, 560, 1920, 520],
];

fn tekst_zony(z: &[i32; 4]) -> String {
    format!(
        "mertvaya_zona_x = {}\nmertvaya_zona_y = {}\nmertvaya_zona_w = {}\nmertvaya_zona_h = {}\n",
        z[0], z[1], z[2], z[3]
    )
}

fn zadevaet(z: &[i32; 4], cx: i32, cy: i32, r: i32) -> bool {
    cx + r > z[0] && cx - r < z[0] + z[2] && cy + r > z[1] && cy - r < z[1] + z[3]
}
use arcades::shar::*;
use obshchee::*;

fn nachataya(stupen: u8, zerno: u32, chisla: &str) -> (PoletNaShare, ProstoyRng) {
    let mut g = PoletNaShare::new();
    let mut rng = ProstoyRng::new(zerno);
    let s = g.start(stupen, chisla, &mut rng);
    // Без ошибок в числах: старт и уровень музыки (сразу «почти готово», если искорка одна).
    assert_eq!(s.len(), 2);
    assert_eq!(s[0], Event::new(EV_START, 0));
    assert_eq!(s[1].code, EV_MUZYKA);
    (g, rng)
}

fn iskra(g: &PoletNaShare) -> Option<Iskra> {
    match g.view().faza {
        Faza::Iskra(s) => Some(s),
        _ => None,
    }
}

/// Никто не касается экрана, пока не появится облегчённая искорка.
fn do_legkoy_iskry(stupen: u8, zerno: u32) -> (PoletNaShare, ProstoyRng) {
    let (mut g, mut rng) = nachataya(stupen, zerno, "");
    for _ in 0..g.predel_shagov() {
        if let Some(Iskra {
            sostoyanie: SostoyanieIskry::LetitKSharu { .. },
            ..
        }) = iskra(&g)
        {
            return (g, rng);
        }
        g.step(&mut rng);
    }
    panic!("облегчённая искорка не появилась");
}

#[test]
fn bez_edinogo_kasaniya_igra_konchaetsya() {
    for stupen in 1..=3u8 {
        for zerno in 1..=50 {
            let (g, _) = nachataya(stupen, zerno, "");
            let predel = g.predel_shagov();
            let (_, sobytiya, konets) = sledy(&g, zerno, &[], &[1], predel);
            assert!(
                matches!(konets.status(), Status::Done { .. }),
                "ступень {stupen}, зерно {zerno}"
            );
            assert_eq!(konets.view().sobrano, u32::from(stupen) + 2, "3, 4 и 5 искорок");
            assert_eq!(skolko(&sobytiya, EV_KONETS), 1);
            // Шар вернулся на своё место.
            assert_eq!(
                (konets.view().shar_x, konets.view().shar_y),
                (SHAR_X * DOLEY, SHAR_Y * DOLEY)
            );
        }
    }
}

#[test]
fn pri_lyubyh_kasaniyah_igra_konchaetsya_v_predel() {
    for zerno in 1..=2000u32 {
        let stupen = (zerno % 3 + 1) as u8;
        let (g, _) = nachataya(stupen, zerno, "");
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno ^ 0x5151, predel, 1 + zerno % 300, 1);
        let (_, sobytiya, konets) = sledy(&g, zerno, &zapisi, &[1], predel);
        assert!(
            matches!(konets.status(), Status::Done { .. }),
            "зерно {zerno}: игра не кончилась"
        );
        let schet: Vec<u32> = sobytiya
            .iter()
            .filter(|(_, e)| e.code == EV_SCHET)
            .map(|(_, e)| e.n)
            .collect();
        let nuzhno: Vec<u32> = (1..=u32::from(stupen) + 2).collect();
        assert_eq!(schet, nuzhno);
    }
}

#[test]
fn odinakovo_pri_30_i_60_kadrah() {
    for zerno in 1..=300u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno.wrapping_mul(13), predel, 120, 1);
        let (a, sa, _) = sledy(&g, zerno, &zapisi, &[1], predel);
        let (b, sb, _) = sledy(&g, zerno, &zapisi, &[2], predel);
        let (c, sc, _) = sledy(&g, zerno, &zapisi, &[1, 6, 0, 3, 2, 0, 0, 5, 4], predel);
        assert_eq!(a, b, "зерно {zerno}: состояния при 60 и 30 кадрах разошлись");
        assert_eq!(a, c, "зерно {zerno}: состояния при неровных кадрах разошлись");
        assert_eq!(sa, sb);
        assert_eq!(sa, sc);
    }
}

#[test]
fn sdvig_na_shag_ne_menyaet_prohozhdenie() {
    for zerno in 1..=300u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno.wrapping_mul(7), predel, 90, 1);
        let ranshe: Vec<Zapis> = zapisi
            .iter()
            .map(|z| Zapis {
                shag: z.shag.saturating_sub(1),
                ..*z
            })
            .collect();
        for ryad in [&zapisi, &ranshe] {
            let (_, _, konets) = sledy(&g, zerno, ryad, &[1], predel);
            assert!(matches!(konets.status(), Status::Done { .. }));
        }
    }
}

#[test]
fn nazhataya_iskra_sobiraetsya_vsegda_dazhe_na_poslednem_shage_zhizni() {
    for zerno in 1..=40 {
        let (mut g, mut rng) = nachataya(3, zerno, "");
        while iskra(&g).is_none() {
            g.step(&mut rng);
        }
        let zhizn = g.chisla().zhizn[2];
        // Нажатие на каждом шаге жизни, включая последний, когда искорка ещё жива.
        for kogda in [0, 1, zhizn / 2, zhizn - 2, zhizn - 1] {
            let (mut g, mut rng) = (g.clone(), rng.clone());
            for _ in 0..kogda {
                assert!(g.step(&mut rng).is_empty());
            }
            assert_eq!(g.targets().len(), 1, "шаг {kogda}: искорка ещё на экране");
            assert_eq!(
                g.act(Action::Select(ISKRA_ID), &mut rng),
                vec![Event::new(EV_LETIT, 0)]
            );
            assert!(g.targets().is_empty(), "нажатую искорку нельзя нажать второй раз");
            assert!(g.act(Action::Select(ISKRA_ID), &mut rng).is_empty());
            let mesto = iskra(&g).unwrap();
            let mut sobytiya = Vec::new();
            for _ in 0..g.chisla().polet {
                // Нажатая искорка стоит на месте, пока шар летит.
                if let Some(s) = iskra(&g) {
                    assert_eq!((s.x, s.y), (mesto.x, mesto.y));
                }
                sobytiya.extend(g.step(&mut rng));
            }
            assert_eq!(
                sobytiya[..2],
                [Event::new(EV_SOBRANA, 0), Event::new(EV_SCHET, 1)]
            );
            assert_eq!(
                (g.view().shar_x, g.view().shar_y),
                (mesto.x, mesto.y),
                "шар прилетел точно к искорке"
            );
        }
        // Шагом позже искорка уже погасла: это пропуск, а не сбор.
        let (mut g, mut rng) = (g.clone(), rng.clone());
        let mut sobytiya = Vec::new();
        for _ in 0..zhizn {
            sobytiya.extend(g.step(&mut rng));
        }
        assert_eq!(sobytiya, vec![Event::new(EV_GASNET, 0)]);
        assert!(g.act(Action::Select(ISKRA_ID), &mut rng).is_empty());
        assert_eq!(g.view().promahov_podryad, 1);
    }
}

#[test]
fn pomoshch_prihodit_posle_tryoh_pogasshih_podryad() {
    for zerno in 1..=100 {
        let (g, _) = do_legkoy_iskry(2, zerno);
        assert_eq!(g.view().promahov_podryad, 3);
        assert_eq!(g.view().pomoshchey, 1);
        assert_eq!(g.view().sobrano, 0);
        assert_eq!(g.hint(), None, "облегчённая искорка придёт сама");
        proverit_tseli(&g.targets(), "облегчённая искорка");
    }
}

#[test]
fn legkaya_iskra_sobiraetsya_pri_lyubom_kasanii() {
    for zerno in [1, 2, 3, 17, 99] {
        let (g0, rng0) = do_legkoy_iskry(1, zerno);
        let polet = g0.chisla().polet_legkoy;
        let dolgo = polet + g0.chisla().polet;
        // Без касаний: сама долетает до шара.
        let (mut g, mut rng) = (g0.clone(), rng0.clone());
        let mut sobytiya = Vec::new();
        for _ in 0..polet {
            sobytiya.extend(g.step(&mut rng));
        }
        assert_eq!(
            sobytiya[..2],
            [Event::new(EV_SOBRANA, 0), Event::new(EV_SCHET, 1)]
        );
        assert_eq!(g.view().promahov_podryad, 0);
        // Касание на любом шаге её полёта: шар летит навстречу, она собрана.
        for kogda in 0..polet {
            let (mut g, mut rng) = (g0.clone(), rng0.clone());
            let mut sobytiya = Vec::new();
            for s in 0..dolgo {
                if s == kogda {
                    assert_eq!(g.act(Action::Select(ISKRA_ID), &mut rng).len(), 1, "шаг {kogda}");
                }
                sobytiya.extend(g.step(&mut rng));
                if !sobytiya.is_empty() {
                    break;
                }
            }
            assert_eq!(sobytiya[0], Event::new(EV_SOBRANA, 0), "шаг {kogda}");
            assert!(!sobytiya.iter().any(|e| e.code == EV_GASNET));
        }
    }
}

#[test]
fn iskra_poyavlyaetsya_daleko_ot_shara_i_ne_vyhodit_iz_polya() {
    for zerno in 1..=200u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let zapisi = sluchaynye_zapisi(zerno, g.predel_shagov(), 200, 1);
        let (sost, _, _) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        let mut prezhnyaya = g.clone();
        for s in &sost {
            if let Some(i) = iskra(s) {
                let (x, y) = (i.x / DOLEY, i.y / DOLEY);
                assert!(
                    (POLE_X0..=POLE_X1).contains(&x) && (POLE_Y0..=POLE_Y1).contains(&y),
                    "зерно {zerno}"
                );
                if iskra(&prezhnyaya).is_none() {
                    if let SostoyanieIskry::Plyvet { .. } = i.sostoyanie {
                        let (bx, by) = (s.view().shar_x / DOLEY, s.view().shar_y / DOLEY);
                        let d2 = i64::from(x - bx).pow(2) + i64::from(y - by).pow(2);
                        assert!(
                            d2 >= 300 * 300,
                            "зерно {zerno}: искорка появилась вплотную к шару"
                        );
                    }
                }
                // Скорость не больше заданной для ступени.
                let v = s.chisla().skorost[(s.view().stupen - 1) as usize];
                assert!(i.vx.abs() <= v && i.vy.abs() <= v);
            }
            // Шар не покидает поля: он летает только к искоркам и домой.
            let (bx, by) = (s.view().shar_x / DOLEY, s.view().shar_y / DOLEY);
            assert!((POLE_X0..=POLE_X1).contains(&bx) && (POLE_Y0..=POLE_Y1).contains(&by));
            prezhnyaya = s.clone();
        }
    }
}

#[test]
fn mertvaya_zona_bez_iskorok() {
    // Правый верхний угол экрана не принимает касания.
    let chisla =
        "mertvaya_zona_x = 1200\nmertvaya_zona_y = 0\nmertvaya_zona_w = 720\nmertvaya_zona_h = 500\n";
    for zerno in 1..=200u32 {
        let (g, _) = nachataya(3, zerno, chisla);
        let (sost, _, konets) = sledy(&g, zerno, &[], &[1], g.predel_shagov());
        assert!(matches!(konets.status(), Status::Done { .. }));
        for s in &sost {
            for t in s.targets() {
                let Shape::Circle { cx, cy, r } = t.shape else {
                    panic!()
                };
                let zadevaet = cx + r > 1200 && cy - r < 500;
                assert!(!zadevaet, "зерно {zerno}: искорка в мёртвой зоне: {cx}, {cy}");
            }
        }
    }
}

#[test]
fn tseli_po_pravilu_d2_na_kazhdom_shage() {
    for zerno in 1..=100u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let zapisi = sluchaynye_zapisi(zerno, g.predel_shagov(), 150, 1);
        let (sost, _, konets) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        assert!(g.targets().is_empty(), "во время взлёта целей нет");
        for s in &sost {
            let tseli = s.targets();
            assert!(tseli.len() <= 1, "искорка одна за раз");
            proverit_tseli(&tseli, "шар");
            if let Some(id) = s.hint() {
                assert!(tseli.iter().any(|t| t.id == id));
            }
            // Верх круга не выше 200 px: под дверью в углу остаётся зазор.
            for t in &tseli {
                let Shape::Circle { cy, r, .. } = t.shape else {
                    panic!()
                };
                assert!(cy - r >= 200);
            }
        }
        assert!(konets.targets().is_empty());
    }
}

#[test]
fn vzlet_i_posadka_bez_tseley_i_v_svoyo_vremya() {
    let (mut g, mut rng) = nachataya(1, 4, "");
    let c = g.chisla().clone();
    for _ in 0..c.vzlet - 1 {
        assert!(g.step(&mut rng).is_empty());
        assert!(g.targets().is_empty());
        assert!(
            g.act(Action::Select(ISKRA_ID), &mut rng).is_empty(),
            "во взлёте нажимать нечего"
        );
    }
    assert_eq!(g.step(&mut rng), vec![Event::new(EV_VZLETEL, 0)]);
    let predel = g.predel_shagov();
    let (sobytiya, _) = proigrat(&mut g, &mut rng, &[], &[1], predel, |_, _| {});
    let saditsya = sobytiya.iter().find(|(_, e)| e.code == EV_SADITSYA).unwrap().0;
    let konets = sobytiya.iter().find(|(_, e)| e.code == EV_KONETS).unwrap().0;
    assert_eq!(konets - saditsya, c.posadka);
}

#[test]
fn deystviya_vne_igry_nichego_ne_menyayut() {
    let mut g = PoletNaShare::new();
    let mut rng = ProstoyRng::new(1);
    assert!(g.act(Action::Select(ISKRA_ID), &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    let (mut g, mut rng) = nachataya(1, 1, "");
    while iskra(&g).is_none() {
        g.step(&mut rng);
    }
    let do_ = g.clone();
    assert!(g.act(Action::Select(7), &mut rng).is_empty(), "чужая цель");
    assert_eq!(g, do_);
    let predel = g.predel_shagov();
    proigrat(&mut g, &mut rng, &[], &[1], predel, |_, _| {});
    let konets = g.clone();
    assert!(g.act(Action::Select(ISKRA_ID), &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    assert_eq!(g, konets);
}

#[test]
fn chisla_iz_teksta() {
    let c = Chisla::iz_teksta("iskorok_1 = 2\nzhizn_1 = 600\nskorost_3=0\n").unwrap();
    assert_eq!((c.iskorok[0], c.zhizn[0], c.skorost[2]), (2, 600, 0));
    assert_eq!(Chisla::iz_teksta("").unwrap(), Chisla::default());
    assert!(Chisla::iz_teksta("iskorok_4 = 2").is_err());
    let c = Chisla::default();
    assert_eq!(c.iskorok, [3, 4, 5]);
    assert_eq!(c.zhizn, [480, 420, 360], "8, 7 и 6 секунд");
    assert_eq!(c.skorost, [128, 192, 256], "30, 45 и 60 px в секунду");
    assert!(c.polet <= 90, "шар долетает не дольше полутора секунд");
    let mut g = PoletNaShare::new();
    let s = g.start(1, "erunda\niskorok_1 = 2", &mut ProstoyRng::new(1));
    assert_eq!(
        s,
        vec![
            Event::new(EV_CHISLA_OSHIBKA, 1),
            Event::new(EV_START, 0),
            Event::new(EV_MUZYKA, 0)
        ]
    );
    assert_eq!(g.chisla().iskorok[0], 2, "верная строка принята и после плохой");
    // Метка в начале файла и пояснения в конце строк.
    let c = Chisla::iz_teksta("\u{feff}iskorok_1 = 2 # мало\r\n").unwrap();
    assert_eq!(c.iskorok[0], 2);
    // Мёртвая зона сохраняется, даже если в файле есть плохая строка.
    let zona = "mertvaya_zona_x = 1200\nmertvaya_zona_y = 0\nmertvaya_zona_w = 720\nmertvaya_zona_h = 500\n";
    let (c, o) = Chisla::iz_teksta_s_oshibkoy(&format!("{zona}erunda = 1\n"));
    assert_eq!(o.unwrap().stroka, 5);
    assert_eq!(c.mertvaya_zona, [1200, 0, 720, 500]);
    // Зона задана не целиком (забыта высота): ошибка, зона выключена.
    let (c, o) = Chisla::iz_teksta_s_oshibkoy("mertvaya_zona_x = 1200\nmertvaya_zona_w = 720\n");
    assert_eq!(o.unwrap().stroka, 0);
    assert_eq!(c.mertvaya_zona, [0, 0, 0, 0]);
    // Зона закрывает всё поле: ошибка, зона выключена, игра идёт.
    let (c, o) = Chisla::iz_teksta_s_oshibkoy("mertvaya_zona_w = 1920\nmertvaya_zona_h = 1080\n");
    assert!(o.is_some());
    assert_eq!(c.mertvaya_zona, [0, 0, 0, 0]);
    // Облегчённая искорка летит к шару не быстрее, чем плывёт обычная.
    let c = Chisla::default();
    assert!(c.polet_legkoy as i32 * c.skorost[0] >= 250 * DOLEY);
    // Неподвижные искорки тоже работают.
    let (g, _) = nachataya(3, 9, "skorost_3 = 0");
    let (_, _, konets) = sledy(&g, 9, &[], &[1], g.predel_shagov());
    assert!(matches!(konets.status(), Status::Done { .. }));
}

#[test]
fn chastota_kadrov_ne_menyaet_igru() {
    for zerno in 1..=120u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        proverit_chastoty(&g, zerno, g.predel_shagov(), 1);
    }
}

/// Мёртвые зоны разного вида, с касаниями и без: искорка не появляется в зоне,
/// цель никогда не задевает зону, игра кончается.
#[test]
fn mertvye_zony_s_kasaniyami() {
    for zona in &ZONY {
        let chisla = tekst_zony(zona);
        for zerno in 1..=60u32 {
            let stupen = (zerno % 3 + 1) as u8;
            let (g, _) = nachataya(stupen, zerno, &chisla);
            assert_eq!(&g.chisla().mertvaya_zona, zona);
            let predel = g.predel_shagov();
            for zapisi in [
                Vec::new(),
                sluchaynye_zapisi(zerno.wrapping_mul(13), predel, 40, 0),
            ] {
                let (sost, sobytiya, konets) = sledy(&g, zerno, &zapisi, &[1], predel);
                assert!(
                    matches!(konets.status(), Status::Done { .. }),
                    "зона {zona:?}, зерно {zerno}"
                );
                for (i, s) in sost.iter().enumerate() {
                    for t in s.targets() {
                        let Shape::Circle { cx, cy, r } = t.shape else {
                            panic!()
                        };
                        assert!(
                            !zadevaet(zona, cx, cy, r),
                            "зона {zona:?}, зерно {zerno}: цель в зоне"
                        );
                    }
                    // Обычная искорка в первый свой шаг стоит вне зоны.
                    let poyavilas = sobytiya
                        .iter()
                        .any(|(sh, e)| *sh == i as u32 && e.code == EV_ISKRA);
                    if let (true, Some(isk)) = (poyavilas, iskra(s)) {
                        assert!(
                            !zadevaet(zona, isk.x / DOLEY, isk.y / DOLEY, ISKRA_R),
                            "зона {zona:?}, зерно {zerno}: искорка появилась в зоне"
                        );
                    }
                }
            }
        }
    }
}

/// Самые неудобные случаи при крайних числах: игра кончается в предел.
#[test]
fn predel_veren_pri_kraynih_chislah() {
    let nabory = [
        "iskorok_1 = 10\niskorok_2 = 10\niskorok_3 = 10\nzhizn_1 = 3600\nzhizn_2 = 3600\nzhizn_3 = 3600\npolet = 600\npolet_legkoy = 1200\npauza = 600\nvzlet = 600\nposadka = 600\npromahov_do_pomoshchi = 10\nskorost_1 = 1024\ndaleko_ot_shara = 600",
        "iskorok_1 = 1\niskorok_2 = 1\niskorok_3 = 1\nzhizn_1 = 60\nzhizn_2 = 60\nzhizn_3 = 60\npolet = 1\npolet_legkoy = 60\npauza = 1\nvzlet = 1\nposadka = 1\npromahov_do_pomoshchi = 1\nskorost_3 = 0\ndaleko_ot_shara = 0",
    ];
    for chisla in nabory {
        for stupen in 1..=3u8 {
            for zerno in 1..=4u32 {
                // Никто не касается; касание в последний шаг жизни каждой искорки.
                for v_posledniy_shag in [false, true] {
                    let (mut g, mut rng) = nachataya(stupen, zerno, chisla);
                    let predel = g.predel_shagov();
                    let mut shagov = 0u32;
                    while g.status() == Status::Running {
                        assert!(shagov < predel, "игра длиннее предела {predel}");
                        if v_posledniy_shag {
                            if let Some(Iskra {
                                sostoyanie: SostoyanieIskry::Plyvet { ostalos: 1 },
                                ..
                            }) = iskra(&g)
                            {
                                g.act(Action::Select(ISKRA_ID), &mut rng);
                            }
                        }
                        g.step(&mut rng);
                        shagov += 1;
                    }
                }
            }
        }
    }
}

#[test]
fn vid_hranit_dlinu_otrezka_i_sled_posledney_iskry() {
    let (g, _) = nachataya(2, 11, "");
    assert_eq!(g.view().faza_vsego, g.chisla().vzlet);
    assert_eq!(g.view().posledniy, None);
    let predel = g.predel_shagov();
    let zapisi = sluchaynye_zapisi(5, predel, 200, 0);
    let (sost, _, konets) = sledy(&g, 11, &zapisi, &[1], predel);
    for s in &sost {
        let v = s.view();
        let ostalos = match v.faza {
            Faza::Vzlet(n) | Faza::Pauza(n) | Faza::Posadka(n) => n,
            Faza::Iskra(i) => match i.sostoyanie {
                SostoyanieIskry::Plyvet { ostalos }
                | SostoyanieIskry::Nazhata { ostalos }
                | SostoyanieIskry::LetitKSharu { ostalos } => ostalos,
            },
            _ => 0,
        };
        assert!(ostalos <= v.faza_vsego, "осталось {ostalos} из {}", v.faza_vsego);
    }
    assert!(konets.view().posledniy.is_some());
}

/// Музыка по этапам: уровень в событиях всегда равен уровню в виде, слой
/// «получается» включается после двух успехов подряд без помощи и гаснет после
/// промаха, слой «почти готово» включается, когда остался один предмет.
#[test]
fn muzyka_po_etapam() {
    for zerno in 1..=150u32 {
        let stupen = (zerno % 3 + 1) as u8;
        let g = nachataya(stupen, zerno, "").0;
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno.wrapping_mul(19), predel, 300, 0);
        let (sost, sobytiya, _) = sledy(&g, zerno, &zapisi, &[1], predel);
        let (mut uroven, mut podryad, mut ostalos) = (0u32, 0u32, g.view().tsel);
        let mut legkiy = false;
        for (i, s) in sost.iter().enumerate() {
            let do_shaga = uroven;
            let mut smena = None;
            for (_, e) in sobytiya.iter().filter(|(sh, _)| *sh == i as u32) {
                match e.code {
                    c if c == EV_ISKRA_LEGKAYA => legkiy = true,
                    c if c == EV_ISKRA => legkiy = false,
                    c if c == EV_SOBRANA => {
                        podryad = if legkiy { 0 } else { podryad + 1 };
                        ostalos -= 1;
                        if ostalos == 1 {
                            uroven = POCHTI;
                        } else if ostalos > 1 && podryad >= 2 {
                            uroven = POLUCHAETSYA;
                        }
                    }
                    c if c == EV_GASNET => {
                        podryad = 0;
                        if uroven == POLUCHAETSYA {
                            uroven = OSNOVA;
                        }
                    }
                    c if c == EV_MUZYKA => smena = Some(e.n),
                    _ => {}
                }
            }
            assert_eq!(s.view().muzyka.uroven, uroven, "зерно {zerno}, шаг {i}");
            // Событие приходит на каждую смену уровня и только на неё.
            let zhdyom = (uroven != do_shaga).then_some(uroven);
            assert_eq!(smena, zhdyom, "зерно {zerno}, шаг {i}: событие музыки");
        }
        assert_eq!(
            uroven, POCHTI,
            "зерно {zerno}: к концу звучит слой «почти готово»"
        );
    }
}

/// Уровень музыки в самом начале: одна искорка это сразу «почти готово».
#[test]
fn muzyka_v_nachale() {
    for (tsel, uroven) in [(1u32, POCHTI), (2, OSNOVA), (4, OSNOVA)] {
        let mut g = PoletNaShare::new();
        let s = g.start(1, &format!("iskorok_1 = {tsel}"), &mut ProstoyRng::new(1));
        let muzyka: Vec<u32> = s.iter().filter(|e| e.code == EV_MUZYKA).map(|e| e.n).collect();
        assert_eq!(muzyka, vec![uroven], "искорок {tsel}");
        assert_eq!(g.view().muzyka.uroven, uroven);
    }
}
