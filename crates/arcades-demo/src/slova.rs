//! Что хозяин говорит во время игры. Фразы и их коды берутся из ядра, а очередь здесь
//! проще, чем в городке: новая фраза обрывает прежнюю, кроме тех, что идут вслед.

use arcades::{karusel, mini, orehopad, pirozhki, podushki, sad, shar};
use contract::{codes, Event};
use gorodok_core::arcade::{Arcade, Play, Rules};
use gorodok_core::content::Resident;
use gorodok_core::lines;

/// Что сказать и ждать ли, пока договорят прежнее.
#[derive(Debug, PartialEq, Eq)]
pub enum Slovo {
    Srazu(String),
    Vsled(String),
}

/// Слова к событию игры.
pub fn slovo(p: Play, a: &Arcade, s: &Event) -> Option<Slovo> {
    let svoi = p.lines();
    let kto = p.who.code();
    let posledniy = |n: i32| matches!(a.rules(), Rules::Mini(m) if n >= i32::from(m.hod.konov));
    match s.code {
        orehopad::EV_START
        | karusel::EV_START
        | pirozhki::EV_START
        | shar::EV_START
        | podushki::EV_START
        | mini::EV_START
        | sad::EV_START => Some(Slovo::Vsled(format!("{svoi}-start"))),
        orehopad::EV_SCHET | mini::EV_SCHET if p != Play::first(Resident::Enot) => {
            Some(Slovo::Srazu(format!("{kto}-schet-{}", s.value)))
        }
        mini::EV_KON if !posledniy(s.value) => Some(Slovo::Srazu(format!("{kto}-horosho"))),
        mini::EV_POMOSHCH => Some(Slovo::Srazu(p.hint_words())),
        codes::FINISHED => Some(Slovo::Vsled(format!("{svoi}-konets"))),
        _ => None,
    }
}

/// Коды записей фразы: у многих их две или три.
pub fn varianty(fraza: &str) -> Vec<&'static str> {
    lines::variants(fraza).iter().map(|l| l.code.as_str()).collect()
}

/// Все записи, которые могут прозвучать в этой игре.
pub fn zapisi(p: Play) -> Vec<&'static str> {
    let kto = p.who.code();
    let mut frazy = vec![p.invites(), p.hint_words(), format!("{kto}-horosho")];
    frazy.extend(["start", "konets"].map(|k| format!("{}-{k}", p.lines())));
    frazy.extend((1..=5).map(|n| format!("{kto}-schet-{n}")));
    let mut kody: Vec<_> = frazy.iter().flat_map(|f| varianty(f)).collect();
    kody.sort_unstable();
    kody.dedup();
    kody
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::igra::tests::proyti;

    /// Всё, что хозяин говорит за игру, есть среди записей этой игры.
    #[test]
    fn vse_slova_igry_sredi_eyo_zapisey() {
        for p in Play::all() {
            let est = zapisi(p);
            assert!(est.len() >= 3, "{p:?}: {est:?}");
            let mut skazano = 0;
            proyti(p, |igra, sobytiya| {
                for s in sobytiya {
                    let Some(Slovo::Srazu(f) | Slovo::Vsled(f)) = slovo(p, &igra.pravila, s) else {
                        continue;
                    };
                    let kody = varianty(&f);
                    // Вслух считают до пяти.
                    assert!(!kody.is_empty() || f.contains("-schet-"), "{p:?}: {f}");
                    assert!(kody.iter().all(|k| est.contains(k)), "{p:?}: {f}");
                    skazano += kody.len();
                }
            });
            assert!(skazano >= 2, "{p:?}: начало и конец");
        }
    }
}
