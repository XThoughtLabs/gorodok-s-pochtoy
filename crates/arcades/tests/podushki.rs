//! Проверки «По подушкам в кровать».

mod obshchee;

use arcades::muzyka::*;
use arcades::podushki::*;
use contract::rng::Xorshift32;
use contract::*;
use obshchee::*;

fn nachataya(stupen: u8, chisla: &str) -> (PoPodushkam, Xorshift32) {
    let mut g = PoPodushkam::new();
    let mut rng = Xorshift32::new(1);
    let s = g.start(stupen, chisla, &mut rng);
    assert_eq!(s.len(), 2, "ошибок в числах нет");
    assert_eq!(s[0], Event::new(EV_START));
    assert_eq!(s[1].code, EV_MUZYKA);
    (g, rng)
}

#[test]
fn bez_edinogo_kasaniya_lenivets_dohodit_sam() {
    for stupen in 1..=3u8 {
        let (g, _) = nachataya(stupen, "");
        let (sost, sobytiya, konets) = sledy(&g, 1, &[], &[1], g.predel_shagov());
        assert_eq!(
            konets.status(),
            Status::Finished {
                hints_after_misses: 5
            }
        );
        assert_eq!(skolko(&sobytiya, EV_SAM), 5);
        assert_eq!(skolko(&sobytiya, EV_IDYOT), 0);
        assert_eq!(skolko(&sobytiya, EV_V_KROVAT), 1);
        assert_eq!(sobytiya.last().unwrap().1.code, codes::FINISHED);
        // Предел точен: дольше этой игры не бывает.
        assert_eq!(sost.len() as u32, g.predel_shagov());
        // Сам ленивец идёт только через шестнадцать секунд.
        assert_eq!(sobytiya[0], (959, Event::with(EV_SAM, 1)));
    }
}

#[test]
fn pri_lyubyh_kasaniyah_igra_konchaetsya_v_predel() {
    for zerno in 1..=1000u32 {
        let podushek = zerno % 5 + 1;
        let (g, _) = nachataya((zerno % 3 + 1) as u8, &format!("podushek = {podushek}"));
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno ^ 0x5151, predel, 1 + zerno % 400, 5);
        let (sost, sobytiya, konets) = sledy(&g, zerno, &zapisi, &[1], predel);
        assert!(
            matches!(konets.status(), Status::Finished { .. }),
            "зерно {zerno}: игра не кончилась"
        );
        // Подушки проходят строго по порядку, каждую один раз.
        for kod in [EV_SCHET, EV_NA_PODUSHKE] {
            let ryad: Vec<i32> = sobytiya
                .iter()
                .filter(|(_, e)| e.code == kod)
                .map(|(_, e)| e.value)
                .collect();
            assert_eq!(ryad, (1..=podushek as i32).collect::<Vec<_>>(), "зерно {zerno}");
        }
        let poshyol = skolko(&sobytiya, EV_IDYOT) + skolko(&sobytiya, EV_SAM);
        assert_eq!(poshyol, podushek as usize);
        for s in &sost {
            if let Faza::Zhdyot { podushka, .. } | Faza::Idyot { podushka, .. } = s.view().faza {
                assert_eq!(u32::from(podushka), s.view().sobrano, "светится следующая");
            }
        }
    }
}

#[test]
fn predel_veren_pri_kraynih_chislah() {
    for chisla in [
        "podushek = 5\nperehod_1 = 600\nperehod_2 = 600\nperehod_3 = 600\nsam_cherez = 3600\nv_krovat = 600",
        "podushek = 1\nperehod_1 = 1\nperehod_2 = 1\nperehod_3 = 1\nsam_cherez = 60\nv_krovat = 60",
    ] {
        for stupen in 1..=3u8 {
            for redkost in [1, 40, 900] {
                let (g, _) = nachataya(stupen, chisla);
                let predel = g.predel_shagov();
                let zapisi = sluchaynye_zapisi(redkost, predel, redkost, 5);
                let (_, _, konets) = sledy(&g, 1, &zapisi, &[1], predel);
                assert!(matches!(konets.status(), Status::Finished { .. }), "{chisla:?}");
            }
        }
    }
}

#[test]
fn odinakovo_pri_lyuboy_chastote_kadrov() {
    for zerno in 1..=60u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, "");
        proverit_chastoty(&g, zerno, 60_000, 5);
    }
}

#[test]
fn lenivets_idyot_na_svetyashchuyusya_podushku_s_lyubogo_shaga() {
    for kogda in [0, 1, 300, 958] {
        let (mut g, mut rng) = nachataya(2, "");
        for _ in 0..kogda {
            assert!(g.step(&mut rng).is_empty());
        }
        assert_eq!(g.hint(), Some(TargetId(0)));
        assert_eq!(g.act(kasanie(0), &mut rng), [Event::with(EV_IDYOT, 1)]);
        assert_eq!(g.hint(), None, "пока идёт, показывать нечего");
        assert!(g.act(kasanie(0), &mut rng).is_empty(), "он уже идёт");
        let mut sobytiya = Vec::new();
        for _ in 0..110 {
            assert!(sobytiya.is_empty(), "дошёл раньше времени");
            sobytiya = g.step(&mut rng);
        }
        assert_eq!(
            sobytiya,
            [
                Event::with(EV_NA_PODUSHKE, 1),
                Event::with(EV_SCHET, 1),
                Event::with(EV_SVETITSYA, 2)
            ]
        );
        assert_eq!(g.view().pomoshchey, 0);
        assert!(g.act(kasanie(0), &mut rng).is_empty(), "под ленивцем не вертится");
        assert_eq!(g.act(kasanie(1), &mut rng), [Event::with(EV_IDYOT, 2)]);
    }
}

/// Нажатия на другие подушки только переворачивают их: игра с такими
/// нажатиями и без них проходит одинаково.
#[test]
fn drugie_podushki_perevorachivayutsya_i_nichego_ne_menyayut() {
    let mut kuvyrkov = 0;
    for zerno in 1..=60u32 {
        let (mut g, mut rng) = nachataya((zerno % 3 + 1) as u8, "sam_cherez = 200");
        let mut tihaya = g.clone();
        let mut sluchay = Xorshift32::new(zerno + 77);
        while g.status() == Status::Running {
            let k = sluchay.below(5) as u8;
            let nuzhnaya = matches!(g.view().faza, Faza::Zhdyot { podushka, .. } if podushka == k);
            let zanyata = matches!(g.view().faza, Faza::Idyot { podushka, .. } if podushka == k)
                || u32::from(k) + 1 == g.view().sobrano;
            if !nuzhnaya && sluchay.below(4) == 0 {
                let krutilas = g.view().kuvyrok[usize::from(k)] > 0;
                let s = g.act(kasanie(u32::from(k)), &mut rng);
                if krutilas || zanyata {
                    assert!(s.is_empty());
                } else {
                    assert_eq!(s, [Event::with(EV_KUVYROK, i32::from(k) + 1)]);
                    kuvyrkov += 1;
                }
            }
            assert_eq!(g.step(&mut rng), tihaya.step(&mut rng), "зерно {zerno}");
            let mut spokoyno = g.view().clone();
            spokoyno.kuvyrok = [0; PODUSHEK];
            assert_eq!(&spokoyno, tihaya.view(), "зерно {zerno}");
        }
        assert_eq!(g.view().kuvyrok, [0; PODUSHEK], "в конце всё лежит ровно");
    }
    assert!(kuvyrkov > 1000, "{kuvyrkov}");
}

/// На подушку, которая ещё вертится, ленивец не встаёт: она сразу ложится.
#[test]
fn kuvyrok_konchaetsya_kogda_na_podushku_idut() {
    let (mut g, mut rng) = nachataya(1, "perehod_1 = 20");
    g.act(kasanie(0), &mut rng);
    for _ in 0..15 {
        g.step(&mut rng);
    }
    g.act(kasanie(1), &mut rng);
    assert_eq!(g.view().kuvyrok[1], KUVYROK);
    for _ in 0..5 {
        g.step(&mut rng);
    }
    assert_eq!(g.act(kasanie(1), &mut rng), [Event::with(EV_IDYOT, 2)]);
    assert_eq!(g.view().kuvyrok[1], 0);
}

#[test]
fn tseli_po_pravilu_d2_i_tolko_te_chto_otzyvayutsya() {
    for zerno in 1..=60u32 {
        let podushek = zerno % 5 + 1;
        let (g, _) = nachataya((zerno % 3 + 1) as u8, &format!("podushek = {podushek}"));
        let zapisi = sluchaynye_zapisi(zerno, g.predel_shagov(), 60, 5);
        let (sost, _, konets) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        for s in &sost {
            let tseli = s.targets();
            proverit_tseli(&tseli, "подушки");
            if let Some(id) = s.hint() {
                assert!(tseli.iter().any(|t| t.id == id));
            }
            for t in &tseli {
                if s.view().kuvyrok[t.id.0 as usize] == 0 {
                    let otvet = s.clone().act(Action::Target(t.id), &mut Xorshift32::new(1));
                    assert_eq!(otvet.len(), 1);
                }
            }
        }
        assert!(konets.targets().is_empty());
        assert_eq!(konets.hint(), None);
    }
}

#[test]
fn deystviya_vne_igry_nichego_ne_menyayut() {
    let mut rng = Xorshift32::new(1);
    let mut g = PoPodushkam::new();
    assert!(g.act(kasanie(0), &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    assert!(g.targets().is_empty());
    assert_eq!(g, PoPodushkam::new());
    let (mut g, mut rng) = nachataya(1, "podushek = 3");
    let do_ = g.clone();
    for a in [
        kasanie(3),
        kasanie(256),
        kasanie(u32::MAX),
        Action::Transfer {
            from: TargetId(0),
            to: TargetId(1),
        },
    ] {
        assert!(g.act(a, &mut rng).is_empty(), "подушки с таким номером нет");
        assert_eq!(g, do_);
    }
    while g.status() == Status::Running {
        g.step(&mut rng);
    }
    let konets = g.clone();
    for k in 0..5 {
        assert!(g.act(kasanie(k), &mut rng).is_empty());
    }
    assert!(g.step(&mut rng).is_empty());
    assert_eq!(g, konets);
    // Новый старт после конца начинает всё сначала.
    g.start(1, "podushek = 3", &mut Xorshift32::new(1));
    assert_eq!(g, do_);
}

#[test]
fn chisla_iz_teksta() {
    let c = Chisla::iz_teksta("podushek = 3\nperehod_2 = 100 # пояснение\n").unwrap();
    assert_eq!((c.podushek, c.perehod), (3, [130, 100, 90]));
    // Вне пределов: ближайшее допустимое.
    let c = Chisla::iz_teksta("podushek = 9\nsam_cherez = 0\nv_krovat = 0\n").unwrap();
    assert_eq!((c.podushek, c.sam_cherez, c.v_krovat), (5, 60, 60));
    // Опечатка: верные строки приняты, игра идёт, ядро получает номер строки.
    let mut g = PoPodushkam::new();
    let s = g.start(0, "podushek = 1\npodushki = 4\n", &mut Xorshift32::new(1));
    assert_eq!(
        s,
        [
            Event::with(EV_CHISLA_OSHIBKA, 2),
            Event::new(EV_START),
            Event::with(EV_MUZYKA, POCHTI),
        ]
    );
    assert_eq!((g.view().podushek, g.view().stupen), (1, 1));
}

#[test]
fn muzyka_idyot_za_igroy() {
    let kody = KodyMuzyki {
        predmet: EV_SVETITSYA,
        legkiy: EV_SAM,
        uspeh: EV_NA_PODUSHKE,
        promah: "промахов здесь нет",
    };
    let mut byl = [false; 3];
    for zerno in 1..=150u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, "");
        let zapisi = sluchaynye_zapisi(zerno.wrapping_mul(19), 60_000, 40 + zerno * 4, 4);
        let (sost, sobytiya, _) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        let gde = format!("зерно {zerno}");
        proverit_muzyku(&sost, &sobytiya, 5, &kody, |g| g.view().muzyka.uroven, &gde);
        for s in &sost {
            byl[s.view().muzyka.uroven as usize] = true;
        }
    }
    assert_eq!(byl, [true; 3], "встретились все три уровня");
}
