//! Проверки «Орехопада».

mod obshchee;

use arcades::dogovor::*;
use arcades::muzyka::*;
use arcades::orehopad::*;
use arcades::progon::{nomer_shaga, proigrat, vesti_po_kadram, ProstoyRng, Zapis};
use obshchee::*;

fn nachataya(stupen: u8, zerno: u32) -> (Orehopad, ProstoyRng) {
    let mut g = Orehopad::new();
    let mut rng = ProstoyRng::new(zerno);
    let s = g.start(stupen, "", &mut rng);
    assert_eq!(s, vec![Event::new(EV_START, 0), Event::new(EV_MUZYKA, 0)]);
    (g, rng)
}

/// Игрок, который нарочно уводит корзинку от обычного ореха.
/// Возвращает игру в момент, когда только что появился облегчённый орех.
fn do_legkogo_oreha(stupen: u8, zerno: u32) -> (Orehopad, ProstoyRng) {
    let (mut g, mut rng) = nachataya(stupen, zerno);
    for _ in 0..g.predel_shagov() {
        if let Faza::Padaet(o) = g.view().faza {
            if o.legkiy {
                return (g, rng);
            }
            if o.kolonka == g.view().korzinka {
                let v_storonu = (o.kolonka + 1) % KOLONOK;
                g.act(Action::Select(TargetId::from(v_storonu)), &mut rng);
            }
        }
        g.step(&mut rng);
    }
    panic!("облегчённый орех не появился");
}

#[test]
fn bez_edinogo_kasaniya_igra_konchaetsya() {
    for stupen in 1..=3 {
        for zerno in 1..=50 {
            let (g, _) = nachataya(stupen, zerno);
            let predel = g.predel_shagov();
            let (_, sobytiya, konets) = sledy(&g, zerno, &[], &[1], predel);
            assert_eq!(konets.view().poymano, 5, "ступень {stupen}, зерно {zerno}");
            assert!(matches!(konets.status(), Status::Done { .. }));
            assert_eq!(skolko(&sobytiya, EV_KONETS), 1);
        }
    }
}

#[test]
fn pri_lyubyh_kasaniyah_igra_konchaetsya_v_predel() {
    for zerno in 1..=2000u32 {
        let stupen = (zerno % 3 + 1) as u8;
        let (g, _) = nachataya(stupen, zerno);
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno ^ 0xABCD, predel, 1 + zerno % 40, 3);
        let (_, sobytiya, konets) = sledy(&g, zerno, &zapisi, &[1], predel);
        assert!(
            matches!(konets.status(), Status::Done { .. }),
            "зерно {zerno}: игра не кончилась"
        );
        assert_eq!(konets.view().poymano, 5);
        // Счёт идёт подряд: 1, 2, 3, 4, 5.
        let schet: Vec<u32> = sobytiya
            .iter()
            .filter(|(_, e)| e.code == EV_SCHET)
            .map(|(_, e)| e.n)
            .collect();
        assert_eq!(schet, vec![1, 2, 3, 4, 5]);
    }
}

#[test]
fn odinakovo_pri_30_i_60_kadrah() {
    for zerno in 1..=300u32 {
        let stupen = (zerno % 3 + 1) as u8;
        let (g, _) = nachataya(stupen, zerno);
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno.wrapping_mul(77), predel, 25, 3);
        // 60 кадров: один шаг в кадре. 30 кадров: два. Неровные кадры: от 0 до 6.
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
fn kasanie_mezhdu_shagami_poluchaet_nomer_pervogo_shaga_kadra() {
    // Пример аудитора: шаги в 16,67 и 33,33 мс, действие на 20-й мс.
    assert_eq!(
        nomer_shaga(20_000, 60),
        1,
        "при 60 кадрах первый шаг уже выполнен"
    );
    assert_eq!(
        nomer_shaga(20_000, 30),
        0,
        "при 30 кадрах действие идёт перед обоими шагами кадра"
    );
    // Сдвиг между 30 и 60 кадрами никогда не больше одного шага.
    for moment in (0..2_000_000u64).step_by(997) {
        let (a, b) = (nomer_shaga(moment, 60), nomer_shaga(moment, 30));
        assert!(a >= b && a - b <= 1, "момент {moment}: шаги {a} и {b}");
    }
}

#[test]
fn sdvig_na_shag_ne_menyaet_prohozhdenie() {
    for zerno in 1..=300u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno);
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno.wrapping_mul(31), predel, 20, 3);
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
            assert_eq!(konets.view().poymano, 5);
        }
    }
}

#[test]
fn kasanie_pered_shagom_prilyota_lovit_a_shagom_pozzhe_net() {
    // Граница поимки: касание перед шагом прилёта ещё ловит орех, касание
    // шагом позже уже нет.
    let (g, _) = nachataya(2, 7);
    // Найдём шаг, на котором первый не совпавший с корзинкой орех долетает.
    let (sost, _, _) = sledy(&g, 7, &[], &[1], g.predel_shagov());
    let (shag_prileta, kolonka) = sost
        .windows(2)
        .enumerate()
        .find_map(|(i, w)| match (w[0].view().faza, w[1].view().faza) {
            (Faza::Padaet(o), Faza::Pauza(_)) if o.kolonka != w[0].view().korzinka => {
                Some((i as u32 + 1, o.kolonka))
            }
            _ => None,
        })
        .expect("в этой игре есть орех мимо корзинки");
    let kasanie = |shag| {
        [Zapis {
            shag,
            deystvie: Action::Select(TargetId::from(kolonka)),
        }]
    };
    // Касание перед шагом прилёта: пойман. На шаг позже: мимо.
    let (_, vovremya, _) = sledy(&g, 7, &kasanie(shag_prileta), &[1], shag_prileta + 1);
    let (_, pozdno, _) = sledy(&g, 7, &kasanie(shag_prileta + 1), &[1], shag_prileta + 1);
    assert_eq!(skolko(&vovremya, EV_MIMO), 0);
    assert_eq!(skolko(&pozdno, EV_MIMO), 1);
    assert_eq!(skolko(&vovremya, EV_POYMAN), skolko(&pozdno, EV_POYMAN) + 1);
}

#[test]
fn pomoshch_prihodit_posle_tryoh_propuskov_podryad() {
    for zerno in 1..=100 {
        let (g, _) = do_legkogo_oreha(3, zerno);
        assert_eq!(g.view().promahov_podryad, 3);
        assert_eq!(g.view().pomoshchey, 1);
        let Faza::Padaet(o) = g.view().faza else { panic!() };
        assert!(o.legkiy);
        assert_eq!(o.kolonka, g.view().korzinka);
        assert_eq!(o.vsego, g.chisla().padenie_legkoe);
        assert!(
            o.vsego > g.chisla().padenie[2],
            "облегчённый орех падает медленнее обычного"
        );
    }
}

#[test]
fn legkiy_oreh_lovitsya_pri_lyubom_dvizhenii_korzinki() {
    for zerno in [1, 2, 3, 17, 99] {
        let (g0, rng0) = do_legkogo_oreha(1, zerno);
        let vsego = g0.chisla().padenie_legkoe;
        // Одно движение корзинки на любом шаге падения в любую колонку.
        for shag in 0..vsego {
            for kolonka in 0..KOLONOK {
                let (mut g, mut rng) = (g0.clone(), rng0.clone());
                let mut sobytiya = Vec::new();
                for s in 0..vsego {
                    if s == shag {
                        g.act(Action::Select(TargetId::from(kolonka)), &mut rng);
                    }
                    sobytiya.extend(g.step(&mut rng));
                }
                assert!(
                    sobytiya.iter().any(|e| e.code == EV_POYMAN),
                    "шаг {shag}, колонка {kolonka}"
                );
                assert!(!sobytiya.iter().any(|e| e.code == EV_MIMO));
                assert_eq!(g.view().promahov_podryad, 0);
            }
        }
        // Корзинка мечется каждый шаг, в том числе на самом последнем.
        let (mut g, mut rng) = (g0.clone(), rng0.clone());
        let mut poyman = false;
        for s in 0..vsego {
            g.act(Action::Select(TargetId::from((s % 3) as u8)), &mut rng);
            poyman |= g.step(&mut rng).iter().any(|e| e.code == EV_POYMAN);
        }
        assert!(poyman);
    }
}

#[test]
fn pervyy_oreh_padaet_v_korzinku_dazhe_esli_eyo_peredvinuli() {
    for zerno in 1..=50 {
        for kolonka in 0..KOLONOK {
            let (mut g, mut rng) = nachataya(3, zerno);
            // Корзинку можно передвинуть ещё до первого ореха.
            g.act(Action::Select(TargetId::from(kolonka)), &mut rng);
            while !matches!(g.view().faza, Faza::Padaet(_)) {
                g.step(&mut rng);
            }
            let Faza::Padaet(o) = g.view().faza else {
                unreachable!()
            };
            assert_eq!(o.kolonka, kolonka);
            assert_eq!(g.hint(), None, "орех летит в корзинку, подсказка не нужна");
        }
    }
}

#[test]
fn na_pervoy_stupeni_oreh_ne_dalshe_sosedney_kolonki() {
    for zerno in 1..=300 {
        let (g, _) = nachataya(1, zerno);
        let zapisi = sluchaynye_zapisi(zerno + 5, g.predel_shagov(), 30, 3);
        let (sost, _, _) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        let mut prezhnyaya = g.clone();
        for s in &sost {
            if let (Faza::Pauza(_), Faza::Padaet(o)) = (prezhnyaya.view().faza, s.view().faza) {
                // Орех появился на этом шаге; корзинка могла сдвинуться только действием до шага.
                let d = (i32::from(o.kolonka) - i32::from(s.view().korzinka)).abs();
                assert!(d <= 1, "зерно {zerno}: орех через колонку от корзинки");
            }
            prezhnyaya = s.clone();
        }
    }
}

#[test]
fn skorost_rastyot_so_stupenyu_i_vidy_tolko_na_tretey() {
    let c = Chisla::default();
    assert!(c.padenie[0] > c.padenie[1] && c.padenie[1] > c.padenie[2]);
    assert_eq!(c.padenie, [240, 192, 156], "4,0 с, 3,2 с и 2,6 с");
    for stupen in 1..=3u8 {
        let (g, _) = nachataya(stupen, 11);
        let (sost, _, _) = sledy(&g, 11, &[], &[1], g.predel_shagov());
        let vidy: Vec<u8> = sost
            .iter()
            .filter_map(|s| match s.view().faza {
                Faza::Padaet(o) => Some(o.vid),
                _ => None,
            })
            .collect();
        assert!(vidy.iter().all(|&v| v < 4));
        if stupen < 3 {
            assert!(vidy.iter().all(|&v| v == 0));
        } else {
            assert!(vidy.iter().any(|&v| v != 0));
        }
    }
    // Ступень вне пределов приводится к допустимой.
    let (g, _) = nachataya(0, 1);
    assert_eq!(g.view().stupen, 1);
    let (g, _) = nachataya(9, 1);
    assert_eq!(g.view().stupen, 3);
}

#[test]
fn tseli_po_pravilu_d2_na_kazhdom_shage() {
    for zerno in 1..=100 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno);
        let zapisi = sluchaynye_zapisi(zerno, g.predel_shagov(), 15, 3);
        let (sost, _, konets) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        proverit_tseli(&g.targets(), "начало");
        for s in &sost {
            let tseli = s.targets();
            proverit_tseli(&tseli, "орехопад");
            if s.status() == Status::Running {
                assert_eq!(tseli.len(), 3);
            }
            if let Some(id) = s.hint() {
                assert!(
                    tseli.iter().any(|t| t.id == id),
                    "подсказка показывает на активную цель"
                );
            }
        }
        assert!(konets.targets().is_empty(), "после конца целей нет");
        assert_eq!(konets.hint(), None);
    }
    assert!(Orehopad::new().targets().is_empty(), "до начала целей нет");
}

#[test]
fn podskazka_pokazyvaet_kolonku_oreha() {
    let (mut g, mut rng) = nachataya(3, 5);
    let mut videli = false;
    for _ in 0..g.predel_shagov() {
        if let Faza::Padaet(o) = g.view().faza {
            if !o.legkiy && o.kolonka != g.view().korzinka {
                assert_eq!(g.hint(), Some(TargetId::from(o.kolonka)));
                videli = true;
                // Послушались подсказки: орех пойман.
                g.act(Action::Select(g.hint().unwrap()), &mut rng);
                assert_eq!(g.hint(), None);
            }
        }
        g.step(&mut rng);
    }
    assert!(videli);
    assert_eq!(
        g.view().pomoshchey,
        0,
        "кто слушает подсказку, тому помощь не нужна"
    );
    assert_eq!(g.status(), Status::Done { helps: 0 });
}

#[test]
fn deystviya_vne_igry_i_chuzhie_tseli_nichego_ne_menyayut() {
    let mut g = Orehopad::new();
    let mut rng = ProstoyRng::new(1);
    assert!(g.act(Action::Select(0), &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    let (mut g, mut rng) = nachataya(1, 1);
    let do_ = g.clone();
    assert!(g.act(Action::Select(3), &mut rng).is_empty());
    assert!(g.act(Action::Select(999), &mut rng).is_empty());
    assert!(
        g.act(Action::Select(1), &mut rng).is_empty(),
        "корзинка уже в колонке 1"
    );
    assert_eq!(g, do_);
    assert_eq!(
        g.act(Action::Select(2), &mut rng),
        vec![Event::new(EV_KORZINKA, 2)]
    );
    // После конца игра не отвечает.
    let predel = g.predel_shagov();
    proigrat(&mut g, &mut rng, &[], &[1], predel, |_, _| {});
    let konets = g.clone();
    assert!(g.act(Action::Select(0), &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    assert_eq!(g, konets);
}

#[test]
fn chisla_iz_teksta() {
    let c = Chisla::iz_teksta("# проба\n tsel = 3 \npadenie_1=300\n\npauza = 30\n").unwrap();
    assert_eq!((c.tsel, c.padenie[0], c.pauza), (3, 300, 30));
    assert_eq!(c.padenie[1], 192, "остальное по умолчанию");
    assert_eq!(Chisla::iz_teksta("").unwrap(), Chisla::default());
    assert_eq!(
        Chisla::iz_teksta("tsel = 3\nneznakomoe = 1").unwrap_err().stroka,
        2
    );
    assert!(Chisla::iz_teksta("tsel 3").is_err());
    assert!(Chisla::iz_teksta("tsel = много").is_err());
    // Числа вне пределов приводятся к допустимым, игра не может зависнуть.
    let c = Chisla::iz_teksta("tsel = 0\npauza = -5\npadenie_1 = 999999").unwrap();
    assert_eq!((c.tsel, c.pauza, c.padenie[0]), (1, 1, 1200));
    // Плохая строка: событие об ошибке, а верные строки всё равно приняты.
    let mut g = Orehopad::new();
    let s = g.start(1, "tsel = 2\nerunda\npauza = 30", &mut ProstoyRng::new(1));
    assert_eq!(
        s,
        vec![
            Event::new(EV_CHISLA_OSHIBKA, 2),
            Event::new(EV_START, 0),
            Event::new(EV_MUZYKA, 0)
        ]
    );
    assert_eq!((g.chisla().tsel, g.chisla().pauza), (2, 30));
    // Метка в начале файла (её ставит «Блокнот») и пояснение в конце строки.
    let c = Chisla::iz_teksta("\u{feff}tsel = 4 # сколько орехов\r\npauza = 20\r\n").unwrap();
    assert_eq!((c.tsel, c.pauza), (4, 20));
    // Облегчённый орех никогда не быстрее обычного.
    let c = Chisla::iz_teksta("padenie_legkoe = 30\npadenie_1 = 900").unwrap();
    assert!(c.padenie_legkoe >= 900);
    let c = Chisla::default();
    assert!(c.padenie_legkoe > *c.padenie.iter().max().unwrap());
    // Свои числа меняют игру.
    let mut g = Orehopad::new();
    let mut rng = ProstoyRng::new(1);
    g.start(1, "tsel = 2", &mut rng);
    let predel = g.predel_shagov();
    proigrat(&mut g, &mut rng, &[], &[1], predel, |_, _| {});
    assert_eq!(g.view().poymano, 2);
}

#[test]
fn povtornyy_start_nachinaet_zanovo() {
    let (mut g, mut rng) = nachataya(2, 3);
    for _ in 0..500 {
        g.step(&mut rng);
    }
    g.start(2, "", &mut rng);
    let (svezhaya, _) = nachataya(2, 3);
    assert_eq!(g, svezhaya);
}

#[test]
fn chastota_kadrov_ne_menyaet_igru() {
    for zerno in 1..=120u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, zerno);
        proverit_chastoty(&g, zerno, g.predel_shagov(), 3);
    }
}

#[test]
fn kadr_bez_shagov_i_predel_shesti_shagov() {
    let kasanie = [(1_000u64, Action::Select(2))];
    // 144 кадра: первые два кадра без шагов, касание ждёт первого шага.
    let (mut g, mut rng) = nachataya(1, 5);
    let (zapisi, _, _) = vesti_po_kadram(&mut g, &mut rng, &kasanie, 144, 10);
    assert_eq!(zapisi[0].shag, 0);
    // 5 кадров в секунду: накоплено 12 шагов, выполняется шесть за кадр.
    let (mut g, mut rng) = nachataya(1, 5);
    let (_, _, shagov) = vesti_po_kadram(&mut g, &mut rng, &[], 5, 600);
    assert_eq!(shagov, 600);
    let (mut g, mut rng) = nachataya(1, 5);
    let pozdnee = [(450_000u64, Action::Select(2))];
    let (zapisi, _, _) = vesti_po_kadram(&mut g, &mut rng, &pozdnee, 5, 600);
    assert_eq!(
        zapisi[0].shag, 12,
        "третий кадр: до него выполнено два кадра по шесть шагов"
    );
}

/// Самые неудобные игроки при крайних числах: игра всё равно кончается в предел.
#[test]
fn predel_veren_pri_kraynih_chislah() {
    let nabory = [
        "tsel = 10\npadenie_1 = 1200\npadenie_2 = 1200\npadenie_3 = 1200\npadenie_legkoe = 1200\npauza = 600\npromahov_do_pomoshchi = 10",
        "tsel = 1\npadenie_1 = 30\npadenie_2 = 30\npadenie_3 = 30\npadenie_legkoe = 30\npauza = 1\npromahov_do_pomoshchi = 1",
        "tsel = 10\npadenie_1 = 30\npadenie_legkoe = 1200\npauza = 1\npromahov_do_pomoshchi = 10",
    ];
    for chisla in nabory {
        for stupen in 1..=3u8 {
            for zerno in 1..=5u32 {
                for ubegaet in [false, true] {
                    let mut g = Orehopad::new();
                    let mut rng = ProstoyRng::new(zerno);
                    g.start(stupen, chisla, &mut rng);
                    let predel = g.predel_shagov();
                    let mut shagov = 0u32;
                    while g.status() == Status::Running {
                        assert!(shagov < predel, "{chisla:?}: игра длиннее предела {predel}");
                        if ubegaet {
                            if let Faza::Padaet(o) = g.view().faza {
                                if o.kolonka == g.view().korzinka {
                                    g.act(
                                        Action::Select(TargetId::from((o.kolonka + 1) % KOLONOK)),
                                        &mut rng,
                                    );
                                }
                            }
                        }
                        g.step(&mut rng);
                        shagov += 1;
                    }
                    assert_eq!(g.view().poymano, g.chisla().tsel);
                }
            }
        }
    }
}

#[test]
fn vid_hranit_posledniy_ishod_i_dlinu_pauzy() {
    let (g, _) = nachataya(2, 7);
    assert_eq!(g.view().posledniy, None);
    assert_eq!(g.view().pauza_vsego, g.chisla().pauza);
    let (sost, _, _) = sledy(&g, 7, &[], &[1], g.predel_shagov());
    for w in sost.windows(2) {
        if let (Faza::Padaet(o), Faza::Pauza(_) | Faza::Konets) = (w[0].view().faza, w[1].view().faza) {
            let i = w[1].view().posledniy.expect("после ореха исход записан");
            assert_eq!(i.kolonka, o.kolonka);
            assert_eq!(i.poyman, w[1].view().poymano > w[0].view().poymano);
        }
    }
}

/// Музыка по этапам: уровень в событиях всегда равен уровню в виде, слой
/// «получается» включается после двух успехов подряд без помощи и гаснет после
/// промаха, слой «почти готово» включается, когда остался один предмет.
#[test]
fn muzyka_po_etapam() {
    for zerno in 1..=150u32 {
        let stupen = (zerno % 3 + 1) as u8;
        let g = nachataya(stupen, zerno).0;
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno.wrapping_mul(19), predel, 25, 3);
        let (sost, sobytiya, _) = sledy(&g, zerno, &zapisi, &[1], predel);
        let (mut uroven, mut podryad, mut ostalos) = (0u32, 0u32, g.view().tsel);
        let mut legkiy = false;
        for (i, s) in sost.iter().enumerate() {
            let do_shaga = uroven;
            let mut smena = None;
            for (_, e) in sobytiya.iter().filter(|(sh, _)| *sh == i as u32) {
                match e.code {
                    c if c == EV_OREH_LEGKIY => legkiy = true,
                    c if c == EV_OREH => legkiy = false,
                    c if c == EV_POYMAN => {
                        podryad = if legkiy { 0 } else { podryad + 1 };
                        ostalos -= 1;
                        if ostalos == 1 {
                            uroven = POCHTI;
                        } else if ostalos > 1 && podryad >= 2 {
                            uroven = POLUCHAETSYA;
                        }
                    }
                    c if c == EV_MIMO => {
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

/// Уровень музыки в самом начале: один предмет это сразу «почти готово».
#[test]
fn muzyka_v_nachale() {
    for (tsel, uroven) in [(1u32, POCHTI), (2, OSNOVA), (5, OSNOVA)] {
        let mut g = Orehopad::new();
        let s = g.start(1, &format!("tsel = {tsel}"), &mut ProstoyRng::new(1));
        let muzyka: Vec<u32> = s.iter().filter(|e| e.code == EV_MUZYKA).map(|e| e.n).collect();
        assert_eq!(muzyka, vec![uroven], "цель {tsel}");
        assert_eq!(g.view().muzyka.uroven, uroven);
    }
}
