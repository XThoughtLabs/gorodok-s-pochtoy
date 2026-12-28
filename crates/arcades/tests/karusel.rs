//! Проверки «Заведи карусель».

mod obshchee;

use arcades::karusel::*;
use arcades::muzyka::*;
use arcades::progon::Zapis;
use contract::rng::Xorshift32;
use contract::*;
use obshchee::*;

const NAZHAT: Action = Action::Target(KLYUCH);

fn nachataya(stupen: u8, chisla: &str) -> (ZavediKarusel, Xorshift32) {
    let mut g = ZavediKarusel::new();
    let mut rng = Xorshift32::new(1);
    let s = g.start(stupen, chisla, &mut rng);
    assert_eq!(s.len(), 2, "ошибок в числах нет");
    assert_eq!(s[0], Event::new(EV_START));
    assert_eq!(s[1].code, EV_MUZYKA);
    (g, rng)
}

/// Касания ключа через равные промежутки.
fn ravnomerno(cherez: u32, predel: u32) -> Vec<Zapis> {
    (1..=predel / cherez)
        .map(|i| Zapis {
            shag: i * cherez - 1,
            deystvie: NAZHAT,
        })
        .collect()
}

#[test]
fn bez_edinogo_kasaniya_karusel_zavodit_yozh() {
    for stupen in 1..=3u8 {
        let (g, _) = nachataya(stupen, "");
        let (_, sobytiya, konets) = sledy(&g, 1, &[], &[1], g.predel_shagov());
        let pomog = skolko(&sobytiya, EV_YOZH);
        assert!(pomog > 2, "ёж крутил ключ {pomog} раз");
        assert_eq!(
            konets.status(),
            Status::Finished {
                hints_after_misses: pomog as u32
            }
        );
        assert_eq!(skolko(&sobytiya, EV_KLYUCH), 0);
        assert_eq!(skolko(&sobytiya, EV_KONETS), 1);
        assert_eq!(sobytiya.last().unwrap().1.code, codes::FINISHED);
        // Первый раз ровно через двенадцать секунд тишины: рука подсказки
        // появляется раньше, и ребёнок успевает ответить сам.
        let pervyy = sobytiya.iter().find(|(_, e)| e.code == EV_YOZH).unwrap().0;
        assert_eq!(pervyy, 719);
    }
}

#[test]
fn pri_lyubyh_kasaniyah_igra_konchaetsya_v_predel() {
    for zerno in 1..=600u32 {
        let krugov = zerno % 5 + 1;
        let (g, _) = nachataya((zerno % 3 + 1) as u8, &format!("krugov = {krugov}"));
        let predel = g.predel_shagov();
        let zapisi = sluchaynye_zapisi(zerno ^ 0x5151, predel, 1 + zerno, 1);
        let (sost, sobytiya, konets) = sledy(&g, zerno, &zapisi, &[1], predel);
        assert!(
            matches!(konets.status(), Status::Finished { .. }),
            "зерно {zerno}: игра не кончилась"
        );
        let schet: Vec<i32> = sobytiya
            .iter()
            .filter(|(_, e)| e.code == EV_SCHET)
            .map(|(_, e)| e.value)
            .collect();
        assert_eq!(schet, (1..=krugov as i32).collect::<Vec<_>>(), "зерно {zerno}");
        // Карусель едет только вперёд и не быстрее предела; круги считаются по пути.
        let mut put = 0;
        for s in &sost {
            let v = s.view();
            assert!(v.put >= put && v.put - put <= v.skorost_ne_bolshe);
            put = v.put;
            assert_eq!(v.put / KRUG, v.sobrano);
            assert!(v.uroven_skorosti() <= SKOROSTEY);
        }
    }
}

/// Самый неудобный игрок нажимает так редко, чтобы ёж не помог ни разу.
#[test]
fn predel_veren_dlya_samyh_redkih_kasaniy_i_kraynih_chisel() {
    let nabory = [
        "",
        "krugov = 5\ntolchok_1 = 300\ntolchok_2 = 300\ntolchok_3 = 300\ntolchok_yozha = 300\ntrenie = 10\nyozh_cherez = 3600",
        "tolchok_yozha = 300\nskorost_ne_bolshe = 300\ntrenie = 10\nyozh_cherez = 60",
        "krugov = 1\ntolchok_1 = 5000\ntolchok_2 = 5000\ntolchok_3 = 5000\ntrenie = 1\nyozh_cherez = 60",
    ];
    for chisla in nabory {
        for stupen in 1..=3u8 {
            let (g, _) = nachataya(stupen, chisla);
            let predel = g.predel_shagov();
            let cherez = g.chisla().yozh_cherez;
            for zapisi in [
                Vec::new(),
                ravnomerno(cherez - 1, predel),
                ravnomerno(cherez / 2, predel),
                ravnomerno(1, predel),
            ] {
                let mut g = g.clone();
                let mut rng = Xorshift32::new(1);
                let (_, shagov) =
                    arcades::progon::proigrat(&mut g, &mut rng, &zapisi, &[1], predel, |_, _| {});
                assert!(
                    matches!(g.status(), Status::Finished { .. }),
                    "{chisla:?}: игра длиннее предела {predel}, прошло {shagov}"
                );
            }
        }
    }
}

#[test]
fn odinakovo_pri_lyuboy_chastote_kadrov() {
    for zerno in 1..=60u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, "");
        proverit_chastoty(&g, zerno, 60_000, 2);
    }
}

#[test]
fn s_kazhdym_nazhatiem_bystree_do_predela() {
    for stupen in 1..=3u8 {
        let (mut g, mut rng) = nachataya(stupen, "");
        let tolchok = g.chisla().tolchok[usize::from(stupen) - 1];
        let mut uroven = 0;
        for i in 1..=8u32 {
            let s = g.act(NAZHAT, &mut rng);
            assert_eq!(s[0], Event::new(EV_KLYUCH), "ключ отзывается на каждое нажатие");
            let v = g.view();
            assert_eq!(v.skorost, (tolchok * i).min(3300));
            assert_eq!(v.povorotov, i);
            let stalo = v.uroven_skorosti();
            // Нота звучит, только когда ступень скорости выросла.
            if stalo > uroven {
                assert_eq!(s[1..], [Event::with(EV_BYSTREE, stalo as i32)]);
            } else {
                assert_eq!(s.len(), 1);
            }
            uroven = stalo;
        }
        assert_eq!(uroven, SKOROSTEY);
    }
    // Круг на полной скорости длится не меньше трёх секунд при любых числах.
    let (g, _) = nachataya(1, "skorost_ne_bolshe = 99999");
    assert!(KRUG / g.view().skorost_ne_bolshe >= 180);
}

#[test]
fn bez_nazhatiy_karusel_medlenno_ostanavlivaetsya() {
    let (mut g, mut rng) = nachataya(1, "yozh_cherez = 3600");
    g.act(NAZHAT, &mut rng);
    let mut skorost = g.view().skorost;
    let mut vstala = Vec::new();
    for shag in 1..=600u32 {
        for e in g.step(&mut rng) {
            vstala.push((shag, e));
        }
        assert_eq!(g.view().skorost, skorost.saturating_sub(3));
        skorost = g.view().skorost;
    }
    assert_eq!(vstala, [(400, Event::new(EV_VSTALA))], "встала один раз");
    assert_eq!(g.view().uroven_skorosti(), 0);
    let put = g.view().put;
    g.step(&mut rng);
    assert_eq!(g.view().put, put, "стоит на месте");
}

#[test]
fn yozh_pomogaet_tolko_posle_dvenadtsati_sekund_tishiny() {
    let (mut g, mut rng) = nachataya(2, "");
    for _ in 0..719 {
        assert!(g.step(&mut rng).is_empty());
    }
    // Нажатие в последний миг начинает ожидание заново.
    g.act(NAZHAT, &mut rng);
    for _ in 0..719 {
        assert!(!g.step(&mut rng).iter().any(|e| e.code == EV_YOZH));
    }
    assert_eq!(g.view().pomoshchey, 0);
    let s = g.step(&mut rng);
    assert!(s.contains(&Event::new(EV_YOZH)), "{s:?}");
    assert!(g.view().yozh);
    assert_eq!(g.view().pomoshchey, 1);
    g.act(NAZHAT, &mut rng);
    assert!(!g.view().yozh);
}

/// Чем выше ступень, тем больше нажатий нужно на ту же дорогу.
#[test]
fn stupeni_otlichayutsya() {
    let shagov = [1u8, 2, 3].map(|stupen| {
        let (mut g, mut rng) = nachataya(stupen, "");
        let zapisi = ravnomerno(150, 60_000);
        arcades::progon::proigrat(&mut g, &mut rng, &zapisi, &[1], 60_000, |_, _| {}).1
    });
    assert!(shagov[0] < shagov[1] && shagov[1] < shagov[2], "{shagov:?}");
    // При спокойных нажатиях раз в две с половиной секунды игра идёт до двух минут.
    assert!(shagov[2] < 7200, "{shagov:?}");
}

#[test]
fn tsel_odna_i_vsegda_otzyvaetsya() {
    let (mut g, mut rng) = nachataya(1, "krugov = 1");
    while g.status() == Status::Running {
        let tseli = g.targets();
        proverit_tseli(&tseli, "карусель");
        assert_eq!(tseli.len(), 1);
        assert_eq!(g.hint(), Some(KLYUCH));
        assert_eq!(g.clone().act(NAZHAT, &mut Xorshift32::new(1))[0].code, EV_KLYUCH);
        g.step(&mut rng);
    }
    assert!(g.targets().is_empty());
    assert_eq!(g.hint(), None);
}

#[test]
fn deystviya_vne_igry_nichego_ne_menyayut() {
    let mut rng = Xorshift32::new(1);
    let mut g = ZavediKarusel::new();
    assert!(g.act(NAZHAT, &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    assert!(g.targets().is_empty());
    assert_eq!(g, ZavediKarusel::new());
    let (mut g, mut rng) = nachataya(1, "krugov = 2");
    let do_ = g.clone();
    for a in [
        kasanie(1),
        kasanie(u32::MAX),
        Action::Transfer {
            from: KLYUCH,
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
    assert!(g.act(NAZHAT, &mut rng).is_empty());
    assert!(g.step(&mut rng).is_empty());
    assert_eq!(g, konets);
    // Новый старт после конца начинает всё сначала.
    g.start(1, "krugov = 2", &mut Xorshift32::new(1));
    assert_eq!(g, do_);
}

#[test]
fn chisla_iz_teksta() {
    let c = Chisla::iz_teksta("krugov = 3\ntolchok_2 = 700 # пояснение\n").unwrap();
    assert_eq!((c.krugov, c.tolchok), (3, [1200, 700, 900]));
    // Вне пределов: ближайшее допустимое.
    let c = Chisla::iz_teksta("krugov = 9\ntrenie = 0\nskorost_ne_bolshe = 1\n").unwrap();
    assert_eq!((c.krugov, c.trenie, c.skorost_ne_bolshe), (5, 1, 300));
    // Опечатка: верные строки приняты, игра идёт, ядро получает номер строки.
    let mut g = ZavediKarusel::new();
    let s = g.start(0, "krugov = 1\nkrugof = 4\n", &mut Xorshift32::new(1));
    assert_eq!(
        s,
        [
            Event::with(EV_CHISLA_OSHIBKA, 2),
            Event::new(EV_START),
            Event::with(EV_MUZYKA, POCHTI),
        ]
    );
    assert_eq!((g.view().krugov, g.view().stupen), (1, 1));
}

/// Карусель встала, пока звучало «получается»: слой пропадает.
#[test]
fn muzyka_stihaet_kogda_karusel_vstala() {
    let mut raz = 0;
    for stupen in 1..=3u8 {
        // Нажимает редко, пока не заиграет «получается», потом отвлекается.
        let (mut g, mut rng) = nachataya(stupen, "");
        while g.view().muzyka.uroven != POLUCHAETSYA {
            if g.view().skorost < 100 {
                g.act(NAZHAT, &mut rng);
            }
            g.step(&mut rng);
        }
        while g.view().skorost > 0 && g.view().sobrano < 4 {
            let s = g.step(&mut rng);
            if s.contains(&Event::new(EV_VSTALA)) {
                assert!(s.contains(&Event::with(EV_MUZYKA, OSNOVA)), "{s:?}");
                assert_eq!(g.view().muzyka.uroven, OSNOVA);
                raz += 1;
            }
        }
    }
    assert_eq!(raz, 3);
}

/// «Получается» звучит после двух кругов подряд без ежа и пропадает, когда
/// карусель встала; на последнем круге звучат все слои.
#[test]
fn muzyka_idyot_za_igroy() {
    let mut byl = [false; 3];
    for zerno in 1..=200u32 {
        let (g, _) = nachataya((zerno % 3 + 1) as u8, "");
        let zapisi = sluchaynye_zapisi(zerno * 19, 60_000, 30 + zerno * 3, 1);
        let (sost, sobytiya, _) = sledy(&g, zerno, &zapisi, &[1], g.predel_shagov());
        let (mut uroven, mut podryad, mut proyehal, mut s_yozhom) = (OSNOVA, 0, 0, false);
        for (shag, s) in (0u32..).zip(&sost) {
            let bylo = uroven;
            let mut smena = None;
            for (_, e) in sobytiya.iter().filter(|(n, _)| *n == shag) {
                match e.code {
                    EV_YOZH => s_yozhom = true,
                    EV_VSTALA => {
                        podryad = 0;
                        if uroven == POLUCHAETSYA {
                            uroven = OSNOVA;
                        }
                    }
                    EV_SCHET => {
                        proyehal += 1;
                        podryad = if s_yozhom { 0 } else { podryad + 1 };
                        s_yozhom = false;
                        if proyehal == 4 {
                            uroven = POCHTI;
                        } else if proyehal < 4 && podryad >= 2 {
                            uroven = POLUCHAETSYA;
                        }
                    }
                    EV_MUZYKA => smena = Some(e.value),
                    _ => {}
                }
            }
            assert_eq!(s.view().muzyka.uroven, uroven, "зерно {zerno}, шаг {shag}");
            assert_eq!(smena, (uroven != bylo).then_some(uroven));
            byl[uroven as usize] = true;
        }
    }
    assert_eq!(byl, [true; 3], "встретились все три уровня");
}
