//! Общие проверки для всех аркад.
#![allow(dead_code)]

use arcades::progon::{nomer_shaga, proigrat, vesti_po_kadram, Zapis};
use contract::rng::Xorshift32;
use contract::*;

/// Правило Д2 для набора одновременно активных целей (проверяет общий код
/// договора) и то, что цели аркад срабатывают при касании.
pub fn proverit_tseli(tseli: &[Target], gde: &str) {
    assert_eq!(check_targets(tseli), Ok(()), "{gde}");
    for (i, a) in tseli.iter().enumerate() {
        assert_eq!(a.trigger, Trigger::OnTouch, "{gde}: {:?}", a.id);
        for b in &tseli[i + 1..] {
            assert_ne!(a.id, b.id, "{gde}: два одинаковых номера цели");
        }
    }
}

/// Касание цели с этим номером.
pub fn kasanie(id: u32) -> Action {
    Action::Target(TargetId(id))
}

/// Случайный ряд действий: в среднем одно действие в `redkost` шагов,
/// номера целей от 0 до `tseley` (включая один несуществующий).
pub fn sluchaynye_zapisi(zerno: u32, shagov: u32, redkost: u32, tseley: u32) -> Vec<Zapis> {
    let mut rng = Xorshift32::new(zerno);
    let mut zapisi = Vec::new();
    for shag in 0..shagov {
        if rng.next_u32().is_multiple_of(redkost) {
            let id = rng.next_u32() % (tseley + 1);
            zapisi.push(Zapis {
                shag,
                deystvie: kasanie(id),
            });
        }
    }
    zapisi
}

/// Проигрывает игру и возвращает состояние после каждого шага и все события.
pub fn sledy<G: Game + Clone>(
    igra: &G,
    zerno: u32,
    zapisi: &[Zapis],
    kadry: &[u32],
    predel: u32,
) -> (Vec<G>, Vec<(u32, Event)>, G) {
    let mut g = igra.clone();
    let mut rng = Xorshift32::new(zerno);
    let mut sostoyaniya = Vec::new();
    let (sobytiya, _) = proigrat(&mut g, &mut rng, zapisi, kadry, predel, |_, s| {
        sostoyaniya.push(s.clone())
    });
    (sostoyaniya, sobytiya, g)
}

pub fn skolko(sobytiya: &[(u32, Event)], kod: &str) -> usize {
    sobytiya.iter().filter(|(_, e)| e.code == kod).count()
}

/// Честная проверка «одинаково при любой частоте кадров».
///
/// Касания заданы моментами времени. Игру ведёт прогон по кадрам при разных
/// частотах: он сам раздаёт касаниям номера шагов, в том числе в кадрах без
/// шагов (144 кадра) и при пределе шести шагов (5 кадров). Потом та же запись
/// проигрывается при других раскладках кадров. События и конечное состояние
/// обязаны совпасть.
pub fn proverit_chastoty<G: Game + Clone + PartialEq + std::fmt::Debug>(
    igra: &G,
    zerno: u32,
    predel: u32,
    tseley: u32,
) {
    let mut sluchay = Xorshift32::new(zerno.wrapping_mul(2_654_435_761).max(1));
    let mut kasaniya = Vec::new();
    let mut moment = 0u64;
    let konets_mks = u64::from(predel) * 1_000_000 / 60;
    loop {
        moment += u64::from(sluchay.next_u32() % 900_000) + 1;
        if moment > konets_mks {
            break;
        }
        let id = sluchay.next_u32() % (tseley + 1);
        kasaniya.push((moment, kasanie(id)));
    }
    for chastota in [60u64, 30, 144, 20, 5] {
        let mut vedomaya = igra.clone();
        let mut rng = Xorshift32::new(zerno);
        let (zapisi, sobytiya, shagov) =
            vesti_po_kadram(&mut vedomaya, &mut rng, &kasaniya, chastota, predel);
        assert!(
            matches!(vedomaya.status(), Status::Finished { .. }),
            "зерно {zerno}, {chastota} кадров: игра не пройдена"
        );
        // От 10 кадров в секунду номера шагов совпадают с формулой.
        if chastota >= 10 {
            for (z, k) in zapisi.iter().zip(&kasaniya) {
                assert_eq!(
                    z.shag,
                    nomer_shaga(k.0, chastota),
                    "зерно {zerno}, {chastota} кадров"
                );
            }
        }
        for kadry in [&[1u32][..], &[2], &[6], &[1, 6, 0, 3, 2, 0, 0, 5, 4]] {
            let mut povtor = igra.clone();
            let mut rng = Xorshift32::new(zerno);
            let (sobytiya_povtora, shagov_povtora) =
                proigrat(&mut povtor, &mut rng, &zapisi, kadry, predel, |_, _| {});
            assert_eq!(
                sobytiya, sobytiya_povtora,
                "зерно {zerno}, {chastota} кадров, раскладка {kadry:?}"
            );
            assert_eq!(shagov, shagov_povtora);
            assert_eq!(
                vedomaya, povtor,
                "зерно {zerno}, {chastota} кадров, раскладка {kadry:?}"
            );
        }
    }
}

/// Коды событий одной аркады, по которым проверяется музыка.
pub struct KodyMuzyki {
    /// Появился обычный предмет и облегчённый.
    pub predmet: &'static str,
    pub legkiy: &'static str,
    pub uspeh: &'static str,
    pub promah: &'static str,
}

/// Ведёт уровень музыки по событиям игры отдельно от её кода и сверяет:
/// уровень в состоянии верен после каждого шага, а событие `muzyka` приходит
/// на каждую смену и только на неё.
pub fn proverit_muzyku<G: Game>(
    sostoyaniya: &[G],
    sobytiya: &[(u32, Event)],
    tsel: u32,
    kody: &KodyMuzyki,
    uroven_igry: impl Fn(&G) -> i32,
    gde: &str,
) {
    use arcades::muzyka::*;
    let (mut uroven, mut podryad, mut ostalos) = (OSNOVA, 0u32, tsel);
    let mut legkiy = false;
    for (i, s) in sostoyaniya.iter().enumerate() {
        let do_shaga = uroven;
        let mut smena = None;
        for (_, e) in sobytiya.iter().filter(|(sh, _)| *sh == i as u32) {
            if e.code == kody.legkiy {
                legkiy = true;
            } else if e.code == kody.predmet {
                legkiy = false;
            } else if e.code == kody.uspeh {
                podryad = if legkiy { 0 } else { podryad + 1 };
                ostalos -= 1;
                if ostalos == 1 {
                    uroven = POCHTI;
                } else if ostalos > 1 && podryad >= 2 {
                    uroven = POLUCHAETSYA;
                }
            } else if e.code == kody.promah {
                podryad = 0;
                if uroven == POLUCHAETSYA {
                    uroven = OSNOVA;
                }
            } else if e.code == EV_MUZYKA {
                smena = Some(e.value);
            }
        }
        assert_eq!(uroven_igry(s), uroven, "{gde}, шаг {i}");
        let zhdyom = (uroven != do_shaga).then_some(uroven);
        assert_eq!(smena, zhdyom, "{gde}, шаг {i}: событие музыки");
    }
    assert_eq!(ostalos, 0, "{gde}: собрано не всё");
    assert_eq!(uroven, POCHTI, "{gde}: к концу звучит «почти готово»");
}
