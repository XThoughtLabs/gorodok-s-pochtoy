//! Любая аркада вместе со своей сценой под одним именем: программе пробы всё
//! равно, какая из них запущена.

use arcades::orehopad::Orehopad;
use arcades::pirozhki::Pirozhki;
use arcades::sad::PoleySad;
use arcades::shar::PoletNaShare;
use arcades_view::holst::Holst;
use arcades_view::resursy::Arkada;
use arcades_view::{orehopad, pirozhki, sad, shar};
use contract::{Action, Event, Game, Rng, Status, Target, TargetId};

pub trait Zapushchennaya {
    fn act(&mut self, id: TargetId, rng: &mut dyn Rng) -> Vec<Event>;
    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event>;
    fn targets(&self) -> Vec<Target>;
    fn hint(&self) -> Option<TargetId>;
    fn proydena(&self) -> bool;
    /// `dt`: длительность кадра, `vremya`: секунд с начала игры.
    fn narisovat(&mut self, h: &mut dyn Holst, dt: f32, vremya: f32);
}

/// Правила и рисование по ним.
struct SoStsenoy<G, R> {
    pravila: G,
    risunok: R,
}

impl<G, R> Zapushchennaya for SoStsenoy<G, R>
where
    G: Game,
    R: FnMut(&mut dyn Holst, &G::View, f32, f32),
{
    fn act(&mut self, id: TargetId, rng: &mut dyn Rng) -> Vec<Event> {
        self.pravila.act(Action::Target(id), rng)
    }
    fn step(&mut self, rng: &mut dyn Rng) -> Vec<Event> {
        self.pravila.step(rng)
    }
    fn targets(&self) -> Vec<Target> {
        self.pravila.targets()
    }
    fn hint(&self) -> Option<TargetId> {
        self.pravila.hint()
    }
    fn proydena(&self) -> bool {
        matches!(self.pravila.status(), Status::Finished { .. })
    }
    fn narisovat(&mut self, h: &mut dyn Holst, dt: f32, vremya: f32) {
        (self.risunok)(h, self.pravila.view(), dt, vremya);
    }
}

fn nachat<G: Game + 'static>(
    mut pravila: G,
    risunok: impl FnMut(&mut dyn Holst, &G::View, f32, f32) + 'static,
    arkada: &Arkada,
    stupen: u8,
    rng: &mut dyn Rng,
) -> (Box<dyn Zapushchennaya>, Vec<Event>) {
    let sobytiya = pravila.start(stupen, arkada.chisla, rng);
    (Box::new(SoStsenoy { pravila, risunok }), sobytiya)
}

/// Начинает аркаду; вторым возвращаются события её старта.
pub fn zapustit(arkada: &Arkada, stupen: u8, rng: &mut dyn Rng) -> (Box<dyn Zapushchennaya>, Vec<Event>) {
    match arkada.kod {
        "orehopad" => {
            let mut stsena = orehopad::Stsena::default();
            let risunok = move |h: &mut dyn Holst, v: &_, dt: f32, vremya: f32| {
                stsena.obnovit(v, dt);
                stsena.narisovat(h, v, vremya);
            };
            nachat(Orehopad::new(), risunok, arkada, stupen, rng)
        }
        "shar" => {
            let risunok = |h: &mut dyn Holst, v: &_, _: f32, vremya: f32| shar::narisovat(h, v, vremya);
            nachat(PoletNaShare::new(), risunok, arkada, stupen, rng)
        }
        "pirozhki" => {
            let risunok = |h: &mut dyn Holst, v: &_, _: f32, vremya: f32| pirozhki::narisovat(h, v, vremya);
            nachat(Pirozhki::new(), risunok, arkada, stupen, rng)
        }
        "sad" => {
            let mut stsena = sad::Stsena::default();
            let risunok = move |h: &mut dyn Holst, v: &_, dt: f32, vremya: f32| {
                stsena.obnovit(v, dt);
                stsena.narisovat(h, v, vremya);
            };
            nachat(PoleySad::new(), risunok, arkada, stupen, rng)
        }
        drugoy => unreachable!("аркады «{drugoy}» нет в списке"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcades_view::resursy::ARKADY;
    use contract::rng::Xorshift32;

    #[test]
    fn kazhdaya_arkada_iz_spiska_zapuskaetsya_i_prohoditsya() {
        for a in &ARKADY {
            let mut rng = Xorshift32::new(5);
            let (mut igra, sobytiya) = zapustit(a, 2, &mut rng);
            assert_eq!(sobytiya.len(), 2, "{}: старт и музыка", a.kod);
            let mut shagov = 0;
            while !igra.proydena() {
                igra.step(&mut rng);
                shagov += 1;
                assert!(shagov < 60 * 60 * 10, "{}: игра не кончается", a.kod);
            }
        }
    }
}
