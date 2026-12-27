//! Тридцать мини-игр: каждую можно пройти, проиграть нельзя, цели по размеру для ребёнка.

use arcades::mini::nabor::{nayti, po_kodu};
use arcades::mini::*;
use contract::rng::Xorshift32;
use contract::*;

/// Дольше этого ни одна игра не длится, если играть без остановки.
const PREDEL: u32 = 60 * 60 * 6;

struct Robot {
    igra: Mini,
    rng: Xorshift32,
    shag: u32,
    sobytiya: Vec<Event>,
    /// Дорога пальца, который сейчас на экране, и место на ней.
    doroga: Vec<(i32, i32)>,
    palets: Option<(i32, i32)>,
}

impl Robot {
    fn novyy(igra: &'static Igra, zerno: u32) -> Self {
        let mut rng = Xorshift32::new(zerno);
        let mut igra = Mini::new(igra);
        let sobytiya = igra.start(1, "", &mut rng);
        Robot {
            igra,
            rng,
            shag: 0,
            sobytiya,
            doroga: Vec::new(),
            palets: None,
        }
    }

    fn idyot(&self) -> bool {
        self.igra.status() == Status::Running
    }

    fn kosnutsya(&mut self, id: TargetId) {
        let e = self.igra.act(Action::Target(id), &mut self.rng);
        self.sobytiya.extend(e);
    }

    fn step(&mut self) {
        // Палец идёт по своей дороге по двадцать точек за шаг.
        if let (Some((x, y)), Some(&(kx, ky))) = (self.palets, self.doroga.first()) {
            let hod = |a: i32, b: i32| a + (b - a).clamp(-20, 20);
            let novyy = (hod(x, kx), hod(y, ky));
            self.palets = Some(novyy);
            if novyy == (kx, ky) {
                self.doroga.remove(0);
            }
        } else if self.palets.is_some() {
            self.palets = None;
        }
        let e = self.igra.palets(self.palets, &mut self.rng);
        self.sobytiya.extend(e);
        let e = self.igra.step(&mut self.rng);
        self.sobytiya.extend(e);
        self.shag += 1;
        assert!(self.shag < PREDEL, "{} не кончается", self.igra.igra.kod);
    }

    fn provesti(&mut self, doroga: Vec<(i32, i32)>) {
        self.palets = doroga.first().copied();
        self.doroga = doroga;
    }

    fn skolko(&self, kod: &str) -> usize {
        self.sobytiya.iter().filter(|e| e.code == kod).count()
    }
}

fn proverit_tseli(igra: &Mini) {
    let kod = igra.igra.kod;
    // Кнопка «назад» стоит первой, как в самой игре: она лежит поверх поляны.
    let mut tseli = vec![Target {
        id: TargetId(1000),
        shape: Shape::Circle {
            cx: 340,
            cy: 80,
            r: 80,
        },
        trigger: Trigger::OnRelease,
    }];
    tseli.extend(igra.targets());
    assert_eq!(check_targets(&tseli), Ok(()), "{kod}");
    if let Some(id) = igra.hint() {
        assert!(tseli.iter().any(|t| t.id == id), "{kod}: подсказка мимо");
        assert!(!igra.ruka().is_empty(), "{kod}: рука не знает, куда");
    }
}

/// Играет по подсказкам: нажимает, а где надо вести, ведёт.
fn sygrat(igra: &'static Igra, zerno: u32, nesti: bool) -> Robot {
    let mut r = Robot::novyy(igra, zerno);
    while r.idyot() {
        if r.shag.is_multiple_of(11) {
            proverit_tseli(&r.igra);
        }
        if r.shag.is_multiple_of(20) && r.palets.is_none() {
            let ruka = r.igra.ruka();
            match r.igra.hint() {
                Some(id) if id == POLYANA || (nesti && ruka.len() > 1) => r.provesti(ruka),
                Some(id) => r.kosnutsya(id),
                None => {}
            }
        }
        r.step();
    }
    r
}

#[test]
fn kazhduyu_igru_mozhno_proyti() {
    for igra in &IGRY {
        for zerno in 1..=6 {
            let r = sygrat(igra, zerno, zerno % 2 == 0);
            let kod = igra.kod;
            assert_eq!(r.skolko(EV_KON), usize::from(r.igra.hod.konov), "{kod}");
            assert_eq!(r.skolko(EV_KONETS), 1, "{kod}");
            assert_eq!(r.sobytiya.last(), Some(&Event::new(EV_KONETS)), "{kod}");
            assert_eq!(r.skolko(EV_MIMO), 0, "{kod}: робот не ошибается");
            assert_eq!(
                r.igra.status(),
                Status::Finished {
                    hints_after_misses: 0
                },
                "{kod}"
            );
            let minut = f64::from(r.shag) / 3600.0;
            assert!((0.15..4.0).contains(&minut), "{kod}: {minut:.1} минуты");
        }
    }
}

/// Музыка доходит до «почти готово» в последнем коне и не раньше.
#[test]
fn muzyka_rastyot_k_kontsu() {
    for igra in &IGRY {
        let r = sygrat(igra, 3, false);
        let pochti = |e: &Event| *e == Event::with(arcades::muzyka::EV_MUZYKA, 2);
        let gde = r.sobytiya.iter().position(pochti).expect(igra.kod);
        let konov = r.sobytiya[..gde].iter().filter(|e| e.code == EV_KON).count();
        assert_eq!(konov, usize::from(r.igra.hod.konov) - 1, "{}", igra.kod);
    }
}

/// Ребёнок нажимает куда попало и водит пальцем как попало: игра не ломается, цели всегда
/// по размеру, а по подсказкам её всё равно можно закончить.
#[test]
fn sluchaynye_nazhatiya_nichego_ne_lomayut() {
    for igra in &IGRY {
        for zerno in 1..=4 {
            let mut r = Robot::novyy(igra, zerno * 77);
            let mut sluchay = Xorshift32::new(zerno);
            while r.idyot() && r.shag < 60 * 90 {
                if r.shag.is_multiple_of(7) {
                    proverit_tseli(&r.igra);
                }
                if sluchay.below(12) == 0 {
                    let tseli = r.igra.targets();
                    match tseli.get(sluchay.below(tseli.len() as u32 + 1) as usize) {
                        Some(t) => r.kosnutsya(t.id),
                        None => r.kosnutsya(TargetId(sluchay.below(1200))),
                    }
                }
                if r.palets.is_none() && sluchay.below(30) == 0 {
                    let n = 1 + sluchay.below(4);
                    let tochka = |r: &mut Xorshift32| (r.below(1920) as i32, r.below(1080) as i32);
                    let doroga = (0..=n).map(|_| tochka(&mut sluchay)).collect();
                    r.provesti(doroga);
                }
                r.step();
            }
            r.palets = None;
            while r.idyot() {
                if r.shag.is_multiple_of(20) && r.palets.is_none() {
                    match r.igra.hint() {
                        Some(POLYANA) => r.provesti(r.igra.ruka()),
                        Some(id) => r.kosnutsya(id),
                        None => {}
                    }
                }
                r.step();
            }
        }
    }
}

/// Кто не трогает экран, у того игра ждёт и ничего не говорит о промахах.
#[test]
fn bez_rebyonka_igra_zhdyot() {
    for igra in &IGRY {
        let mut r = Robot::novyy(igra, 5);
        for _ in 0..60 * 60 {
            r.step();
        }
        assert!(r.idyot(), "{}", igra.kod);
        assert_eq!(r.skolko(EV_MIMO) + r.skolko(EV_KON), 0, "{}", igra.kod);
        assert!(r.igra.hint().is_some() || igra.kod.contains("listochki") || igra.kod.contains("puzyri"));
    }
}

/// Две ошибки подряд (в узоре одна) дают помощь один раз.
#[test]
fn posle_dvuh_oshibok_prihodit_pomoshch() {
    for kod in [
        "yozh-gayki",
        "belka-busy",
        "kot-orkestr",
        "enot-urozhay",
        "belka-kartinka",
    ] {
        let mut r = Robot::novyy(po_kodu(kod).unwrap(), 9);
        let nado = if kod == "belka-busy" { 1 } else { 2 };
        while r.igra.hod.oshibok < nado {
            if let Some(verno) = r.igra.hint() {
                let tseli = r.igra.targets();
                let nado = match kod {
                    // Ошибка в счёте: сказать «готово» раньше времени.
                    "enot-urozhay" if tseli.iter().any(|t| t.id.0 == 30) => TargetId(30),
                    "enot-urozhay" => TargetId(1),
                    "belka-kartinka" if verno.0 < 10 => verno,
                    "belka-kartinka" => tseli.iter().find(|t| t.id != verno && t.id.0 >= 10).unwrap().id,
                    _ => tseli.iter().rfind(|t| t.id != verno).unwrap().id,
                };
                r.kosnutsya(nado);
            }
            r.step();
        }
        assert_eq!(r.skolko(EV_POMOSHCH), 1, "{kod}");
        assert!(r.igra.hod.pomoshch(), "{kod}");
        assert_eq!(r.igra.hod.pomoshchey, 1, "{kod}");
    }
}

#[test]
fn u_kazhdogo_pyat_novyh_igr_i_vse_raznye() {
    let hozyaeva = ["enot", "belka", "yozh", "kot", "drakonchik", "lenivets"];
    for h in hozyaeva {
        let ego: Vec<_> = (2..=6).filter_map(|m| nayti(h, m)).collect();
        assert_eq!(ego.len(), 5, "{h}");
        for (i, a) in ego.iter().enumerate() {
            assert!(a.kod.starts_with(h), "{}", a.kod);
            for b in &ego[i + 1..] {
                let vid = |i: &Igra| std::mem::discriminant(&i.nastroyka);
                assert_ne!(vid(a), vid(b), "{} и {}: одно и то же занятие", a.kod, b.kod);
            }
        }
        assert_eq!(nayti(h, 1), None);
        assert_eq!(nayti(h, 7), None);
    }
}

/// Одинаковое зерно и одинаковые действия дают одинаковую игру.
#[test]
fn igra_povtoryaetsya_toch_v_toch() {
    for igra in &IGRY {
        let (a, b) = (sygrat(igra, 12, true), sygrat(igra, 12, true));
        assert_eq!(a.sobytiya, b.sobytiya, "{}", igra.kod);
        assert_eq!(a.igra, b.igra);
    }
}

/// Если нести палец не туда, предмет возвращается, а не пропадает.
#[test]
fn predmet_kotoryy_nesli_ne_propadaet() {
    let mut r = Robot::novyy(po_kodu("lenivets-son").unwrap(), 4);
    while r.igra.targets().is_empty() {
        r.step();
    }
    let v_lotke = |r: &Robot| match &r.igra.pole {
        Pole::Kartinka(k) => k.lotok.iter().flatten().count(),
        _ => unreachable!(),
    };
    assert_eq!(v_lotke(&r), 3);
    let nachalo = r.igra.ruka()[0];
    r.provesti(vec![nachalo, (1500, 300)]);
    for _ in 0..120 {
        r.step();
    }
    assert_eq!(v_lotke(&r), 3);
    assert_eq!(r.skolko(EV_OTKAT), 1);
    assert_eq!(r.skolko(EV_MIMO), 0, "отпустил мимо доски: это не ошибка");
}

#[test]
fn volna_kachaetsya_v_svoih_predelah() {
    let vse: Vec<i32> = (0..1000).map(|t| volna(t, 200, 40)).collect();
    assert_eq!(vse.iter().max(), Some(&40));
    assert_eq!(vse.iter().min(), Some(&-40));
    assert_eq!(vse[..200], vse[200..400]);
    assert!(vse.windows(2).all(|w| (w[1] - w[0]).abs() <= 2));
}
