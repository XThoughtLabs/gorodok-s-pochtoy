//! Общие проверки для всех аркад.
#![allow(dead_code)]

use arcades::dogovor::*;
use arcades::progon::{nomer_shaga, proigrat, vesti_po_kadram, ProstoyRng, Zapis};

/// Правило Д2 для набора одновременно активных целей: каждая цель внутри
/// безопасной области, не меньше 160 px, зазор между целями не меньше 40 px.
pub fn proverit_tseli(tseli: &[Target], gde: &str) {
    let ramka = |t: &Target| match t.shape {
        Shape::Rect { x, y, w, h } => (x, y, x + w, y + h),
        Shape::Circle { cx, cy, r } => (cx - r, cy - r, cx + r, cy + r),
    };
    for t in tseli {
        let (x0, y0, x1, y1) = ramka(t);
        assert!(
            x1 - x0 >= MIN_TARGET && y1 - y0 >= MIN_TARGET,
            "{gde}: цель {} меньше 160 px",
            t.id
        );
        assert!(
            x0 >= SAFE_X && y0 >= SAFE_Y && x1 <= SAFE_X + SAFE_W && y1 <= SAFE_Y + SAFE_H,
            "{gde}: цель {} выходит из безопасной области: {:?}",
            t.id,
            t.shape
        );
        assert!(t.on_touch, "{gde}: цель {} должна срабатывать при касании", t.id);
    }
    for (i, a) in tseli.iter().enumerate() {
        for b in &tseli[i + 1..] {
            assert_ne!(a.id, b.id, "{gde}: два одинаковых номера цели");
            let (ax0, ay0, ax1, ay1) = ramka(a);
            let (bx0, by0, bx1, by1) = ramka(b);
            // Зазор по рамкам: для кругов это оценка снизу, то есть строже правила.
            let dx = (bx0 - ax1).max(ax0 - bx1);
            let dy = (by0 - ay1).max(ay0 - by1);
            assert!(
                dx.max(dy) >= MIN_GAP,
                "{gde}: зазор между целями {} и {} меньше 40 px",
                a.id,
                b.id
            );
        }
    }
}

/// Случайный ряд действий: в среднем одно действие в `redkost` шагов,
/// номера целей от 0 до `tseley` (включая один несуществующий).
pub fn sluchaynye_zapisi(zerno: u32, shagov: u32, redkost: u32, tseley: u16) -> Vec<Zapis> {
    let mut rng = ProstoyRng::new(zerno);
    let mut zapisi = Vec::new();
    for shag in 0..shagov {
        if rng.next_u32().is_multiple_of(redkost) {
            let id = (rng.next_u32() % u32::from(tseley + 1)) as TargetId;
            zapisi.push(Zapis {
                shag,
                deystvie: Action::Select(id),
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
    let mut rng = ProstoyRng::new(zerno);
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
    tseley: u16,
) {
    let mut sluchay = ProstoyRng::new(zerno.wrapping_mul(2_654_435_761).max(1));
    let mut kasaniya = Vec::new();
    let mut moment = 0u64;
    let konets_mks = u64::from(predel) * 1_000_000 / 60;
    loop {
        moment += u64::from(sluchay.next_u32() % 900_000) + 1;
        if moment > konets_mks {
            break;
        }
        let id = (sluchay.next_u32() % u32::from(tseley + 1)) as TargetId;
        kasaniya.push((moment, Action::Select(id)));
    }
    for chastota in [60u64, 30, 144, 20, 5] {
        let mut vedomaya = igra.clone();
        let mut rng = ProstoyRng::new(zerno);
        let (zapisi, sobytiya, shagov) =
            vesti_po_kadram(&mut vedomaya, &mut rng, &kasaniya, chastota, predel);
        assert!(
            matches!(vedomaya.status(), Status::Done { .. }),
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
            let mut rng = ProstoyRng::new(zerno);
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
