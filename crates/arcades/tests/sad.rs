//! Проверки «Полей сад».

mod obshchee;

use arcades::muzyka::*;
use arcades::sad::*;
use contract::rng::Xorshift32;
use contract::*;
use obshchee::*;

fn nachataya(stupen: u8, zerno: u32, chisla: &str) -> (PoleySad, Xorshift32) {
    let mut g = PoleySad::new();
    let mut rng = Xorshift32::new(zerno);
    let s = g.start(stupen, chisla, &mut rng);
    assert_eq!(s.len(), 2, "ошибок в числах нет");
    assert_eq!(s[0], Event::new(EV_START));
    assert_eq!(s[1].code, EV_MUZYKA);
    (g, rng)
}

/// Шаги без касаний, пока не наступит нужная фаза. Возвращает события.
fn do_fazy(g: &mut PoleySad, rng: &mut Xorshift32, nuzhna: impl Fn(&Faza) -> bool) -> Vec<Event> {
    let mut sobytiya = Vec::new();
    for _ in 0..g.predel_shagov() {
        if nuzhna(&g.view().faza) {
            return sobytiya;
        }
        sobytiya.extend(g.step(rng));
    }
    panic!("нужная фаза не наступила");
}

/// Поникший куст и облегчённый ли он.
fn ponik(g: &PoleySad) -> Option<(u8, bool)> {
    match g.view().faza {
        Faza::Ponik { kust, sam, .. } => Some((kust, sam)),
        _ => None,
    }
}

fn do_ponikshego(g: &mut PoleySad, rng: &mut Xorshift32) -> (u8, bool) {
    do_fazy(g, rng, |f| matches!(f, Faza::Ponik { .. }));
    ponik(g).unwrap()
}

#[test]
fn bez_edinogo_kasaniya_rastsvetayut_vse_kusty() {
    for stupen in 1..=3u8 {
        for zerno in 1..=50 {
            let (g, _) = nachataya(stupen, zerno, "");
            let (_, sobytiya, konets) = sledy(&g, zerno, &[], &[1], g.predel_shagov());
            assert_eq!(
                konets.status(),
                Status::Finished {
                    hints_after_misses: 5
                },
                "ступень {stupen}, зерно {zerno}"
            );
            assert_eq!(konets.view().rastsvel, [true; 5]);
            assert_eq!(skolko(&sobytiya, EV_DOZHDIK), 15, "по три дождика на каждый");
            assert_eq!(skolko(&sobytiya, EV_KONETS), 1);
            assert_eq!(sobytiya.last().unwrap().1.code, codes::FINISHED);
        }
    }
}

#[test]
fn pri_lyubyh_kasaniyah_igra_konchaetsya_v_predel() {
    for zerno in 1..=2000u32 {
        let kustov = zerno % 5 + 1;
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, &format!("kustov = {kustov}"));
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno ^ 0x5151, predel, 1 + zerno % 300, 5);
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
        assert_eq!(schet, (1..=kustov as i32).collect::<Vec<_>>(), "зерно {zerno}");
        // Каждый куст расцвёл ровно один раз.
        let mut rastsveli: Vec<i32> = sobytiya
            .iter()
            .filter(|(_, e)| e.code == EV_RASTSVEL)
            .map(|(_, e)| e.value)
            .collect();
        rastsveli.sort_unstable();
        assert_eq!(rastsveli, schet);
        // Каждый поникший куст полит енотом или дождиком.
        let ponikshih = skolko(&sobytiya, EV_PONIK) + skolko(&sobytiya, EV_PONIK_LEGKIY);
        assert_eq!(ponikshih, kustov as usize + skolko(&sobytiya, EV_DOZHDIK));
    }
}

/// Предел шагов точен: его достигает самая долгая из возможных игр.
#[test]
fn predel_shagov_dostizhim() {
    let (mut g, mut rng) = nachataya(3, 9, "pauza_ot = 120\npauza_do = 120\n");
    let predel = g.predel_shagov();
    let mut shagov = 0;
    while g.status() == Status::Running {
        g.step(&mut rng);
        shagov += 1;
    }
    // Облегчённый куст ждёт меньше, чем обычный, а предел считает обычный.
    let zapas = 5 * (g.chisla().zhdyot[2] - g.chisla().sam_cherez);
    assert_eq!(shagov + zapas, predel);
}

/// При крайних числах и любом игроке игра всё равно кончается в предел.
#[test]
fn predel_veren_pri_kraynih_chislah() {
    let nabory = [
        "kustov = 5\npauza_ot = 1200\npauza_do = 1200\nzhdyot_1 = 3600\nzhdyot_2 = 3600\nzhdyot_3 = 3600\nsam_cherez = 600\npoliv = 600\ndozhd = 600\nnachalo = 600\npromahov_do_pomoshchi = 10",
        "kustov = 1\npauza_ot = 1\npauza_do = 1\nzhdyot_1 = 60\nzhdyot_2 = 60\nzhdyot_3 = 60\nsam_cherez = 1\npoliv = 1\ndozhd = 1\nnachalo = 0\npromahov_do_pomoshchi = 1",
        // Помощь идёт дольше, чем ждёт обычный куст.
        "zhdyot_1 = 60\nzhdyot_2 = 60\nzhdyot_3 = 60\nsam_cherez = 600\npauza_ot = 1\npauza_do = 1\npromahov_do_pomoshchi = 1",
    ];
    for chisla in nabory {
        for stupen in 1..=3u8 {
            for (zerno, redkost) in [(1, 0), (2, 1), (3, 40), (4, 900)] {
                let (g, _) = nachataya(stupen, zerno, chisla);
                let predel = g.predel_shagov();
                let zapisi = match redkost {
                    0 => Vec::new(),
                    r => sluchaynye_zapisi(zerno, predel, r, 5),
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

/// В конце игры ничего не остаётся наклонённым: шагов больше не будет.
#[test]
fn v_kontse_kusty_stoyat_pryamo() {
    let (mut g, mut rng) = nachataya(1, 4, "kustov = 2");
    while g.status() == Status::Running {
        for k in 0..2 {
            g.act(kasanie(k), &mut rng);
        }
        g.step(&mut rng);
    }
    assert_eq!(g.view().kachaetsya, [0; KUSTOV]);
}

#[test]
fn odinakovo_pri_lyuboy_chastote_kadrov() {
    for zerno in 1..=60u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        proverit_chastoty(&g, zerno, 60_000, 5);
    }
}

#[test]
fn ponikshiy_kust_polivaetsya_na_lyubom_shage_ozhidaniya() {
    for zerno in 1..=20 {
        let (mut g, mut rng) = nachataya(3, zerno, "");
        let (kust, sam) = do_ponikshego(&mut g, &mut rng);
        assert!(!sam);
        let n = i32::from(kust) + 1;
        let zhdyot = g.chisla().zhdyot[2];
        for kogda in [0, 1, zhdyot / 2, zhdyot - 2, zhdyot - 1] {
            let (mut g, mut rng) = (g.clone(), rng.clone());
            for _ in 0..kogda {
                assert!(g.step(&mut rng).is_empty());
            }
            assert_eq!(g.hint(), Some(TargetId(u32::from(kust))));
            assert_eq!(
                g.act(kasanie(u32::from(kust)), &mut rng),
                [Event::with(EV_POLIVAET, n)],
                "шаг {kogda}"
            );
            assert!(
                g.act(kasanie(u32::from(kust)), &mut rng).is_empty(),
                "его уже поливают"
            );
            let mut sobytiya = Vec::new();
            for _ in 0..g.chisla().poliv {
                assert!(sobytiya.is_empty(), "куст расцвёл раньше времени");
                assert!(!g.view().rastsvel[usize::from(kust)]);
                sobytiya = g.step(&mut rng);
            }
            assert_eq!(sobytiya, [Event::with(EV_RASTSVEL, n), Event::with(EV_SCHET, 1)]);
            assert!(g.view().rastsvel[usize::from(kust)]);
            assert_eq!(g.view().enot_u, Some(kust), "енот остался у этого куста");
        }
        // Шагом позже куст уже поливает дождик: он бодрый, но не цветёт.
        let (mut g, mut rng) = (g.clone(), rng.clone());
        let mut sobytiya = Vec::new();
        for _ in 0..zhdyot {
            assert!(sobytiya.is_empty());
            sobytiya = g.step(&mut rng);
        }
        assert_eq!(sobytiya, [Event::with(EV_DOZHDIK, n)]);
        assert!(g.act(kasanie(u32::from(kust)), &mut rng).is_empty());
        for _ in 0..g.chisla().dozhd {
            assert!(g.step(&mut rng).is_empty());
        }
        assert!(matches!(g.view().faza, Faza::Pauza { .. }));
        assert_eq!(g.view().promahov_podryad, 1);
        assert_eq!(g.view().rastsvel, [false; 5]);
        assert_eq!(g.view().enot_u, None, "енот никуда не ходил");
    }
}

/// Нажатия на бодрые и цветущие кусты меняют только их шелест: игра с такими
/// нажатиями и без них проходит одинаково.
#[test]
fn bodryy_i_tsvetushchiy_kust_shelestyat_i_nichego_ne_menyayut() {
    let (mut bodryh, mut tsvetushchih) = (0, 0);
    for zerno in 1..=100u32 {
        let (mut g, mut rng) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let (mut tihaya, mut rng_tihoy) = (g.clone(), rng.clone());
        let mut sluchay = Xorshift32::new(zerno + 77);
        while g.status() == Status::Running {
            let k = sluchay.below(5) as u8;
            let zanyat = match g.view().faza {
                Faza::Ponik { kust, .. } | Faza::Polivaet { kust, .. } | Faza::Dozhdik { kust, .. } => {
                    kust == k
                }
                _ => false,
            };
            if !zanyat && sluchay.below(4) == 0 {
                let shelestel = g.view().kachaetsya[usize::from(k)] > 0;
                let tsvetyot = g.view().rastsvel[usize::from(k)];
                let s = g.act(kasanie(u32::from(k)), &mut rng);
                if shelestel {
                    assert!(s.is_empty(), "пока шелестит, новые нажатия молчат");
                } else if tsvetyot {
                    assert_eq!(s, [Event::with(EV_TSVETYOT, i32::from(k) + 1)]);
                    tsvetushchih += 1;
                } else {
                    assert_eq!(s, [Event::with(EV_BODRYY, i32::from(k) + 1)]);
                    bodryh += 1;
                }
            }
            assert_eq!(g.step(&mut rng), tihaya.step(&mut rng_tihoy), "зерно {zerno}");
            let mut bez_shelesta = g.view().clone();
            bez_shelesta.kachaetsya = [0; 5];
            assert_eq!(&bez_shelesta, tihaya.view(), "зерно {zerno}");
        }
    }
    assert!(bodryh > 1000 && tsvetushchih > 1000, "{bodryh} и {tsvetushchih}");
}

#[test]
fn shelest_konchaetsya_cherez_polsekundy_i_ne_u_ponikshego() {
    let (mut g, mut rng) = nachataya(1, 3, "");
    g.act(kasanie(4), &mut rng);
    for ostalos in (0..KACHANIE).rev() {
        g.step(&mut rng);
        assert_eq!(g.view().kachaetsya[4], ostalos);
    }
    assert_eq!(g.act(kasanie(4), &mut rng).len(), 1, "снова отзывается");
    for zerno in 1..=30 {
        let (mut g, mut rng) = nachataya(1, zerno, "");
        while ponik(&g).is_none() {
            for k in 0..5 {
                g.act(kasanie(k), &mut rng);
            }
            g.step(&mut rng);
        }
        let (kust, _) = ponik(&g).unwrap();
        assert_eq!(g.view().kachaetsya[usize::from(kust)], 0);
    }
}

#[test]
fn pomoshch_prihodit_posle_tryoh_dozhdikov_i_uspeh_eyo_otmenyaet() {
    for zerno in 1..=60 {
        let (mut g, mut rng) = nachataya(2, zerno, "");
        for promahov in 0..3 {
            let (_, sam) = do_ponikshego(&mut g, &mut rng);
            assert!(!sam, "после {promahov} дождиков помощи ещё нет");
            do_fazy(&mut g, &mut rng, |f| matches!(f, Faza::Pauza { .. }));
        }
        let s = do_fazy(&mut g, &mut rng, |f| matches!(f, Faza::Ponik { .. }));
        let (kust, sam) = ponik(&g).unwrap();
        let n = i32::from(kust) + 1;
        assert!(sam);
        assert_eq!(s, [Event::with(EV_PONIK_LEGKIY, n)]);
        assert_eq!(g.hint(), None, "енот придёт сам");
        assert_eq!(g.view().pomoshchey, 1);
        // Сам, через `sam_cherez` шагов.
        let (mut g2, mut rng2) = (g.clone(), rng.clone());
        for _ in 1..g.chisla().sam_cherez {
            assert!(g2.step(&mut rng2).is_empty());
        }
        assert_eq!(g2.step(&mut rng2), [Event::with(EV_POLIVAET, n)]);
        // Или раньше, если куста коснуться.
        assert_eq!(g.act(kasanie(u32::from(kust)), &mut rng).len(), 1);
        for g in [&mut g, &mut g2] {
            do_fazy(g, &mut rng, |f| matches!(f, Faza::Pauza { .. }));
            assert_eq!(g.view().sobrano, 1);
            assert_eq!(g.view().promahov_podryad, 0);
            let (_, sam) = do_ponikshego(g, &mut rng);
            assert!(!sam, "после успеха снова обычный");
            assert_eq!(g.view().pomoshchey, 1);
        }
    }
}

/// Никнет любой из нерасцветших, но не тот, что только что был под дождиком,
/// кроме случая, когда он остался один.
#[test]
fn ochered_kustov() {
    let mut bylo = [0u32; 5];
    for zerno in 1..=300u32 {
        let (mut g, mut rng) = nachataya((zerno % 3 + 1) as u8, zerno, "");
        let mut sluchay = Xorshift32::new(zerno + 500);
        let mut posle_dozhdika: Option<u8> = None;
        assert!((120..=180).contains(&g.view().faza_vsego), "начало и пауза");
        while g.status() == Status::Running {
            let (kust, _) = do_ponikshego(&mut g, &mut rng);
            let v = g.view();
            assert!(!v.rastsvel[usize::from(kust)], "расцветший не никнет");
            if v.kustov - v.sobrano > 1 {
                assert_ne!(Some(kust), posle_dozhdika, "зерно {zerno}");
            } else if posle_dozhdika.is_some() {
                assert_eq!(Some(kust), posle_dozhdika, "остался один куст");
            }
            bylo[usize::from(kust)] += 1;
            posle_dozhdika = None;
            if sluchay.below(2) == 0 {
                g.act(kasanie(u32::from(kust)), &mut rng);
            } else if ponik(&g).is_some_and(|(_, sam)| !sam) {
                posle_dozhdika = Some(kust);
            }
            do_fazy(&mut g, &mut rng, |f| {
                matches!(f, Faza::Pauza { .. } | Faza::Konets)
            });
            assert_eq!(g.view().posledniy, Some(kust), "очередь пропускает только он");
            if g.status() == Status::Running {
                assert!((60..=120).contains(&g.view().faza_vsego), "пауза");
            }
        }
    }
    assert!(bylo.iter().all(|&b| b > 300), "{bylo:?}");
}

#[test]
fn tseli_po_pravilu_d2_i_tolko_te_chto_otzyvayutsya() {
    for zerno in 1..=60u32 {
        let kustov = zerno % 5 + 1;
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, &format!("kustov = {kustov}"));
        assert_eq!(mesta(kustov).len(), kustov as usize);
        let zapisi = sluchaynye_zapisi(zerno, g.predel_shagov(), 60, 5);
        let (sost, _, konets) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        for s in &sost {
            let tseli = s.targets();
            proverit_tseli(&tseli, "сад");
            if s.status() == Status::Running {
                let polivayut = matches!(s.view().faza, Faza::Polivaet { .. } | Faza::Dozhdik { .. });
                assert_eq!(tseli.len() as u32, kustov - u32::from(polivayut));
            }
            if let Some(id) = s.hint() {
                assert!(tseli.iter().any(|t| t.id == id));
            }
            for t in &tseli {
                // Под кнопкой «дверь» в углу остаётся зазор.
                assert!(t.shape.bounds().1 >= 200);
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
    let mut g = PoleySad::new();
    assert!(g.act(kasanie(0), &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    assert!(g.targets().is_empty());
    assert_eq!(g, PoleySad::new());
    let (mut g, mut rng) = nachataya(1, 1, "kustov = 3");
    let do_ = g.clone();
    for a in [
        kasanie(3),
        kasanie(4),
        kasanie(256),
        kasanie(u32::MAX),
        Action::Transfer {
            from: TargetId(0),
            to: TargetId(1),
        },
    ] {
        assert!(g.act(a, &mut rng).is_empty(), "куста с таким номером нет");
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
    g.start(1, "kustov = 3", &mut Xorshift32::new(1));
    assert_eq!(g, do_);
}

#[test]
fn chisla_iz_teksta() {
    let c = Chisla::iz_teksta("kustov = 3\nzhdyot_2 = 100 # пояснение\n").unwrap();
    assert_eq!((c.kustov, c.zhdyot), (3, [600, 100, 480]));
    // Вне пределов: ближайшее допустимое. Больше пяти кустов не помещается.
    let c = Chisla::iz_teksta("kustov = 9\npoliv = 0\nzhdyot_1 = 1\nzhdyot_2 = 1\nzhdyot_3 = 1\n").unwrap();
    assert_eq!((c.kustov, c.poliv, c.zhdyot), (5, 1, [60; 3]));
    // Перепутанные границы паузы не ломают игру.
    let c = Chisla::iz_teksta("pauza_ot = 500\n").unwrap();
    assert_eq!((c.pauza_ot, c.pauza_do), (500, 500));
    // Опечатка: верные строки приняты, игра идёт, ядро получает номер строки.
    let mut g = PoleySad::new();
    let s = g.start(0, "kustov = 1\nkustof = 4\n", &mut Xorshift32::new(1));
    assert_eq!(
        s,
        [
            Event::with(EV_CHISLA_OSHIBKA, 2),
            Event::new(EV_START),
            Event::with(EV_MUZYKA, POCHTI),
        ]
    );
    assert_eq!((g.view().kustov, g.view().stupen), (1, 1));
}

#[test]
fn muzyka_idyot_za_igroy() {
    let kody = KodyMuzyki {
        predmet: EV_PONIK,
        legkiy: EV_PONIK_LEGKIY,
        uspeh: EV_RASTSVEL,
        promah: EV_DOZHDIK,
    };
    let mut byl = [false; 3];
    for zerno in 1..=150u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno, "");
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
