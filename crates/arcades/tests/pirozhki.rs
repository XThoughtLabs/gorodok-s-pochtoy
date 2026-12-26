//! Проверки «Пирожки готовы».

mod obshchee;

use arcades::muzyka::*;
use arcades::pirozhki::*;
use contract::rng::Xorshift32;
use contract::*;
use obshchee::*;

fn nachataya(stupen: u8, zerno: u32, chisla: &str) -> (Pirozhki, Xorshift32) {
    let mut g = Pirozhki::new();
    let mut rng = Xorshift32::new(zerno);
    let s = g.start(stupen, chisla, &mut rng);
    let uroven = if g.view().tsel == 1 { POCHTI } else { OSNOVA };
    assert_eq!(s, [Event::new(EV_START), Event::with(EV_MUZYKA, uroven)]);
    (g, rng)
}

/// Шаги без касаний, пока не наступит нужная фаза. Возвращает события.
fn do_fazy(g: &mut Pirozhki, rng: &mut Xorshift32, nuzhna: impl Fn(&Faza) -> bool) -> Vec<Event> {
    let mut sobytiya = Vec::new();
    for _ in 0..g.predel_shagov() {
        if nuzhna(&g.view().faza) {
            return sobytiya;
        }
        sobytiya.extend(g.step(rng));
    }
    panic!("нужная фаза не наступила");
}

/// Место румяного пирожка и облегчённый ли он.
fn gotov(g: &Pirozhki) -> Option<(u8, bool)> {
    match g.view().faza {
        Faza::Gotov { mesto, sam, .. } => Some((mesto, sam)),
        _ => None,
    }
}

fn do_gotovogo(g: &mut Pirozhki, rng: &mut Xorshift32) -> (u8, bool) {
    do_fazy(g, rng, |f| matches!(f, Faza::Gotov { .. }));
    gotov(g).unwrap()
}

#[test]
fn bez_edinogo_kasaniya_igra_konchaetsya_pyatyu_pirozhkami() {
    for stupen in 1..=3u8 {
        for zerno in 1..=50 {
            let (g, _) = nachataya(stupen, zerno, "");
            let (_, sobytiya, konets) = sledy(&g, zerno, &[], &[1], g.predel_shagov());
            assert_eq!(
                konets.status(),
                Status::Finished {
                    hints_after_misses: 5
                },
                "ступень {stupen}, зерно {zerno}: каждый пирожок с помощью"
            );
            assert_eq!(konets.view().sobrano, 5);
            assert_eq!(skolko(&sobytiya, EV_UBRAN), 15, "по три убранных на каждый");
            assert_eq!(skolko(&sobytiya, EV_KONETS), 1);
            assert_eq!(sobytiya.last().unwrap().1.code, codes::FINISHED);
        }
    }
}

#[test]
fn pri_lyubyh_kasaniyah_igra_konchaetsya_v_predel() {
    for zerno in 1..=2000u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno ^ 0x5151, predel, 1 + zerno % 300, 3);
        let (_, sobytiya, konets) = sledy(&g, zerno, &zapisi, &[1], predel);
        assert!(
            matches!(konets.status(), Status::Finished { .. }),
            "зерно {zerno}: игра не кончилась"
        );
        let schet: Vec<i32> = sobytiya
            .iter()
            .filter(|(_, e)| e.code == EV_SCHET)
            .map(|(_, e)| e.value)
            .collect();
        assert_eq!(schet, [1, 2, 3, 4, 5], "зерно {zerno}");
        // Каждый румяный пирожок либо на тарелке, либо в корзине.
        let gotovyh = skolko(&sobytiya, EV_GOTOV) + skolko(&sobytiya, EV_GOTOV_LEGKIY);
        assert_eq!(gotovyh, 5 + skolko(&sobytiya, EV_UBRAN));
        assert_eq!(skolko(&sobytiya, EV_VZYAT), 5);
    }
}

/// Предел шагов точен: его достигает самая долгая из возможных игр.
#[test]
fn predel_shagov_dostizhim() {
    // Ожидание всегда самое долгое, поэтому случай ни на что не влияет.
    let chisla = "vypechka_ot_3 = 240\nvypechka_do_3 = 240\n";
    let (mut g, mut rng) = nachataya(3, 9, chisla);
    let predel = g.predel_shagov();
    let mut shagov = 0;
    while g.status() == Status::Running {
        // Три промаха, потом касание облегчённого ничего не ускоряет: он едет
        // через `sam_cherez`, а предел считает и более долгое ожидание.
        g.step(&mut rng);
        shagov += 1;
    }
    let c = g.chisla();
    let zapas = 5 * (c.zhdyot[2] - c.sam_cherez);
    assert_eq!(shagov + zapas, predel);
}

/// При крайних числах и любом игроке игра всё равно кончается в предел.
#[test]
fn predel_veren_pri_kraynih_chislah() {
    let nabory = [
        "tsel = 5\nvypechka_ot_1 = 1200\nvypechka_ot_2 = 1200\nvypechka_ot_3 = 1200\nzhdyot_1 = 3600\nzhdyot_2 = 3600\nzhdyot_3 = 3600\nsam_cherez = 600\npolet = 600\nuborka = 600\nnachalo = 600\npromahov_do_pomoshchi = 10",
        "tsel = 1\nvypechka_ot_1 = 1\nvypechka_ot_2 = 1\nvypechka_ot_3 = 1\nvypechka_do_1 = 1\nvypechka_do_2 = 1\nvypechka_do_3 = 1\nzhdyot_1 = 60\nzhdyot_2 = 60\nzhdyot_3 = 60\nsam_cherez = 1\npolet = 1\nuborka = 60\nnachalo = 0\npromahov_do_pomoshchi = 1",
        // Помощь идёт дольше, чем ждёт обычный пирожок.
        "zhdyot_1 = 60\nzhdyot_2 = 60\nzhdyot_3 = 60\nsam_cherez = 600\npromahov_do_pomoshchi = 1",
    ];
    for chisla in nabory {
        for stupen in 1..=3u8 {
            for (zerno, redkost) in [(1, 0), (2, 1), (3, 40), (4, 900)] {
                let (g, _) = nachataya(stupen, zerno, chisla);
                let predel = g.predel_shagov();
                let zapisi = match redkost {
                    0 => Vec::new(),
                    r => sluchaynye_zapisi(zerno, predel, r, 3),
                };
                let (_, _, konets) = sledy(&g, zerno, &zapisi, &[1], predel);
                assert!(
                    matches!(konets.status(), Status::Finished { .. }),
                    "{chisla:?}: игра длиннее предела {predel}"
                );
            }
        }
    }
}

/// В конце игры ничего не остаётся наклонённым, а место последнего пирожка пусто.
#[test]
fn v_kontse_stol_spokoen() {
    let (mut g, mut rng) = nachataya(1, 4, "tsel = 2");
    let mut posledniy = 0;
    while g.status() == Status::Running {
        for m in 0..3 {
            g.act(kasanie(m), &mut rng);
        }
        if let Faza::NaTarelku { mesto, .. } = g.view().faza {
            posledniy = mesto;
        }
        g.step(&mut rng);
    }
    assert_eq!(g.view().kachaetsya, [0; 3]);
    for m in 0..3 {
        assert_eq!(g.view().na_stole(m), m != posledniy, "место {m}");
    }
}

#[test]
fn odinakovo_pri_lyuboy_chastote_kadrov() {
    for zerno in 1..=60u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        proverit_chastoty(&g, zerno, 60_000, 3);
    }
}

#[test]
fn rumyanyy_beryotsya_na_lyubom_shage_ozhidaniya() {
    for zerno in 1..=20 {
        let (mut g, mut rng) = nachataya(3, zerno, "");
        let (mesto, sam) = do_gotovogo(&mut g, &mut rng);
        assert!(!sam);
        let zhdyot = g.chisla().zhdyot[2];
        for kogda in [0, 1, zhdyot / 2, zhdyot - 2, zhdyot - 1] {
            let (mut g, mut rng) = (g.clone(), rng.clone());
            for _ in 0..kogda {
                assert!(g.step(&mut rng).is_empty());
            }
            assert_eq!(g.hint(), Some(TargetId(u32::from(mesto))));
            assert_eq!(
                g.act(kasanie(u32::from(mesto)), &mut rng),
                [Event::with(EV_VZYAT, i32::from(mesto) + 1)],
                "шаг {kogda}"
            );
            assert!(!g.view().na_stole(mesto), "место опустело");
            assert!(
                g.act(kasanie(u32::from(mesto)), &mut rng).is_empty(),
                "второй раз не берётся"
            );
            let mut sobytiya = Vec::new();
            for _ in 0..g.chisla().polet {
                assert!(sobytiya.is_empty(), "пирожок приехал раньше времени");
                sobytiya = g.step(&mut rng);
            }
            assert_eq!(
                sobytiya,
                [
                    Event::with(EV_NA_TARELKE, i32::from(mesto) + 1),
                    Event::with(EV_SCHET, 1)
                ]
            );
            assert!(g.view().na_stole(mesto), "на место положен новый");
        }
        // Шагом позже кот уже уносит пирожок.
        let (mut g, mut rng) = (g.clone(), rng.clone());
        let mut sobytiya = Vec::new();
        for _ in 0..zhdyot {
            assert!(sobytiya.is_empty());
            sobytiya = g.step(&mut rng);
        }
        assert_eq!(sobytiya, [Event::with(EV_UBRAN, i32::from(mesto) + 1)]);
        assert!(g.act(kasanie(u32::from(mesto)), &mut rng).is_empty());
        assert_eq!(g.view().promahov_podryad, 1);
        assert_eq!(g.view().sobrano, 0, "промах ничего не отнял и не прибавил");
    }
}

/// Нажатия на сырые пирожки меняют только их качание: игра с такими
/// нажатиями и без них проходит одинаково.
#[test]
fn syroy_pirozhok_kachaetsya_i_nichego_ne_menyaet() {
    for zerno in 1..=100u32 {
        let (mut g, mut rng) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let (mut tihaya, mut rng_tihoy) = (g.clone(), rng.clone());
        let mut sluchay = Xorshift32::new(zerno + 77);
        let mut kachalis = 0;
        while g.status() == Status::Running {
            let m = sluchay.below(3) as u8;
            let syroy = g.view().na_stole(m) && gotov(&g).is_none_or(|(r, _)| r != m);
            if syroy && sluchay.below(4) == 0 {
                let kachalsya = g.view().kachaetsya[usize::from(m)] > 0;
                let s = g.act(kasanie(u32::from(m)), &mut rng);
                if kachalsya {
                    assert!(s.is_empty(), "пока качается, новые нажатия молчат");
                } else {
                    assert_eq!(s, [Event::with(EV_SYROY, i32::from(m) + 1)]);
                    assert_eq!(g.view().kachaetsya[usize::from(m)], KACHANIE);
                    kachalis += 1;
                }
            }
            assert_eq!(g.step(&mut rng), tihaya.step(&mut rng_tihoy), "зерно {zerno}");
            let mut bez_kachaniya = g.view().clone();
            bez_kachaniya.kachaetsya = [0; 3];
            assert_eq!(&bez_kachaniya, tihaya.view(), "зерно {zerno}");
        }
        assert!(kachalis > 20, "зерно {zerno}: проверено мало нажатий");
    }
}

#[test]
fn kachanie_konchaetsya_cherez_polsekundy_i_ne_u_rumyanogo() {
    let (mut g, mut rng) = nachataya(1, 3, "");
    g.act(kasanie(0), &mut rng);
    for ostalos in (0..KACHANIE).rev() {
        g.step(&mut rng);
        assert_eq!(g.view().kachaetsya[0], ostalos);
    }
    assert_eq!(g.act(kasanie(0), &mut rng).len(), 1, "снова отзывается");
    // Пирожок, который подрумянился, больше не качается.
    for zerno in 1..=30 {
        let (mut g, mut rng) = nachataya(1, zerno, "");
        while gotov(&g).is_none() {
            for m in 0..3 {
                g.act(kasanie(m), &mut rng);
            }
            g.step(&mut rng);
        }
        let (mesto, _) = gotov(&g).unwrap();
        assert_eq!(g.view().kachaetsya[usize::from(mesto)], 0);
    }
}

#[test]
fn pomoshch_prihodit_posle_tryoh_ubrannyh_i_uspeh_eyo_otmenyaet() {
    for zerno in 1..=60 {
        let (mut g, mut rng) = nachataya(2, zerno, "");
        for promahov in 0..3 {
            let (_, sam) = do_gotovogo(&mut g, &mut rng);
            assert!(!sam, "после {promahov} промахов помощи ещё нет");
            do_fazy(&mut g, &mut rng, |f| matches!(f, Faza::Pechyotsya { .. }));
        }
        let s = do_fazy(&mut g, &mut rng, |f| matches!(f, Faza::Gotov { .. }));
        let (mesto, sam) = gotov(&g).unwrap();
        assert!(sam);
        assert_eq!(s, [Event::with(EV_GOTOV_LEGKIY, i32::from(mesto) + 1)]);
        assert_eq!(g.hint(), None, "облегчённый поедет сам");
        assert_eq!(g.view().pomoshchey, 1);
        // Сам, через `sam_cherez` шагов.
        let (mut g2, mut rng2) = (g.clone(), rng.clone());
        for _ in 1..g.chisla().sam_cherez {
            assert!(g2.step(&mut rng2).is_empty());
        }
        assert_eq!(g2.step(&mut rng2), [Event::with(EV_VZYAT, i32::from(mesto) + 1)]);
        // Или раньше, если его коснуться.
        assert_eq!(g.act(kasanie(u32::from(mesto)), &mut rng).len(), 1);
        for g in [&mut g, &mut g2] {
            do_fazy(g, &mut rng, |f| matches!(f, Faza::Pechyotsya { .. }));
            assert_eq!(g.view().sobrano, 1);
            assert_eq!(g.view().promahov_podryad, 0);
            let (_, sam) = do_gotovogo(g, &mut rng);
            assert!(!sam, "после успеха снова обычный");
            assert_eq!(g.view().pomoshchey, 1);
        }
    }
}

#[test]
fn sleduyushchiy_vsegda_na_drugom_meste_i_ozhidanie_v_predelah() {
    let mut bylo = [[0u32; 3]; 3];
    for zerno in 1..=300u32 {
        let stupen = (zerno % 3 + 1) as u8;
        let (mut g, mut rng) = nachataya(stupen, zerno, "");
        let (ot, do_) = (
            g.chisla().vypechka_ot[usize::from(stupen) - 1],
            g.chisla().vypechka_do[usize::from(stupen) - 1],
        );
        let nachalo = g.chisla().nachalo;
        assert!((nachalo + ot..=nachalo + do_).contains(&g.view().faza_vsego));
        let mut prezhnee: Option<u8> = None;
        while g.status() == Status::Running {
            do_fazy(&mut g, &mut rng, |f| {
                matches!(f, Faza::Pechyotsya { .. } | Faza::Konets)
            });
            let Faza::Pechyotsya { mesto, .. } = g.view().faza else {
                break;
            };
            if let Some(p) = prezhnee {
                bylo[usize::from(p)][usize::from(mesto)] += 1;
                assert!((ot..=do_).contains(&g.view().faza_vsego));
            }
            prezhnee = Some(mesto);
            let (rumyanyy, _) = do_gotovogo(&mut g, &mut rng);
            assert_eq!(rumyanyy, mesto, "румяным становится тот, что румянился");
            g.act(kasanie(u32::from(mesto)), &mut rng);
            do_fazy(&mut g, &mut rng, |f| !matches!(f, Faza::NaTarelku { .. }));
        }
    }
    for (p, ryad) in bylo.iter().enumerate() {
        for (m, &raz) in ryad.iter().enumerate() {
            if p == m {
                assert_eq!(raz, 0, "два раза подряд на месте {m}");
            } else {
                assert!(raz > 100, "с места {p} на {m} всего {raz} раз");
            }
        }
    }
}

#[test]
fn tseli_po_pravilu_d2_i_tolko_te_chto_otzyvayutsya() {
    for zerno in 1..=60u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let zapisi = sluchaynye_zapisi(zerno, g.predel_shagov(), 60, 3);
        let (sost, _, konets) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        for s in &sost {
            let tseli = s.targets();
            proverit_tseli(&tseli, "пирожки");
            if s.status() == Status::Running {
                let edet = matches!(s.view().faza, Faza::NaTarelku { .. } | Faza::Ubiraet { .. });
                assert_eq!(tseli.len(), if edet { 2 } else { 3 });
            }
            if let Some(id) = s.hint() {
                assert!(tseli.iter().any(|t| t.id == id));
            }
            // Под кнопкой «дверь» в углу остаётся зазор.
            for t in &tseli {
                assert!(t.shape.bounds().1 >= 200);
            }
            // Каждая цель на касание отзывается, если пирожок не качается.
            for t in &tseli {
                if s.view().kachaetsya[t.id.0 as usize] == 0 {
                    let mut proba = s.clone();
                    let otvet = proba.act(Action::Target(t.id), &mut Xorshift32::new(1));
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
    let mut g = Pirozhki::new();
    assert!(g.act(kasanie(0), &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    assert!(g.targets().is_empty());
    assert_eq!(g, Pirozhki::new());
    let (mut g, mut rng) = nachataya(1, 1, "");
    let do_ = g.clone();
    for a in [
        kasanie(3),
        kasanie(255),
        kasanie(256),
        kasanie(u32::MAX),
        Action::Transfer {
            from: TargetId(0),
            to: TargetId(1),
        },
    ] {
        assert!(g.act(a, &mut rng).is_empty());
        assert_eq!(g, do_);
    }
    while g.status() == Status::Running {
        g.step(&mut rng);
    }
    let konets = g.clone();
    for m in 0..3 {
        assert!(g.act(kasanie(m), &mut rng).is_empty());
    }
    assert!(g.step(&mut rng).is_empty());
    assert_eq!(g, konets);
    // Новый старт после конца начинает всё сначала.
    g.start(1, "", &mut Xorshift32::new(1));
    assert_eq!(g, do_);
}

#[test]
fn chisla_iz_teksta() {
    let c = Chisla::iz_teksta("tsel = 2\nzhdyot_2 = 100 # пояснение\n").unwrap();
    assert_eq!((c.tsel, c.zhdyot), (2, [480, 100, 360]));
    // Вне пределов: ближайшее допустимое.
    let c = Chisla::iz_teksta("tsel = 0\npolet = -5\npromahov_do_pomoshchi = 99\n").unwrap();
    assert_eq!((c.tsel, c.polet, c.promahov_do_pomoshchi), (1, 1, 10));
    let c = Chisla::iz_teksta("tsel = 6\nzhdyot_1 = 1\nzhdyot_2 = 1\nzhdyot_3 = 1\n").unwrap();
    assert_eq!((c.tsel, c.zhdyot), (arcades::NAIBOLSHIY_SCHYOT as u32, [60; 3]));
    // Перепутанные границы ожидания не ломают игру.
    let c = Chisla::iz_teksta("vypechka_ot_1 = 500\n").unwrap();
    assert_eq!((c.vypechka_ot[0], c.vypechka_do[0]), (500, 500));
    // Опечатка: верные строки приняты, игра идёт, ядро получает номер строки.
    let mut g = Pirozhki::new();
    let s = g.start(9, "tsel = 1\ntesl = 4\n", &mut Xorshift32::new(1));
    assert_eq!(
        s,
        [
            Event::with(EV_CHISLA_OSHIBKA, 2),
            Event::new(EV_START),
            Event::with(EV_MUZYKA, POCHTI),
        ]
    );
    assert_eq!((g.view().tsel, g.view().stupen), (1, 3));
}

#[test]
fn muzyka_idyot_za_igroy() {
    let kody = KodyMuzyki {
        predmet: EV_GOTOV,
        legkiy: EV_GOTOV_LEGKIY,
        uspeh: EV_NA_TARELKE,
        promah: EV_UBRAN,
    };
    let mut byl = [false; 3];
    for zerno in 1..=150u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        // Касания редкие и частые: встречаются и промахи, и успехи подряд.
        let zapisi = sluchaynye_zapisi(zerno.wrapping_mul(19), 60_000, 60 + zerno * 4, 2);
        let (sost, sobytiya, _) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        let gde = format!("зерно {zerno}");
        proverit_muzyku(&sost, &sobytiya, 5, &kody, |g| g.view().muzyka.uroven, &gde);
        for s in &sost {
            byl[s.view().muzyka.uroven as usize] = true;
        }
    }
    assert_eq!(byl, [true; 3], "встретились все три уровня");
}
