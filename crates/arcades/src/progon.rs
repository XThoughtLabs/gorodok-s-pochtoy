//! Прогон игры по записанному ряду действий.
//!
//! Это образец того, как оболочка подаёт время и ввод (архитектура, раздел 6,
//! «Ввод и шаги времени»): кадр содержит от нуля до шести шагов, действие
//! применяется перед первым шагом кадра, а если шагов в кадре нет, перед
//! следующим шагом. Пробный запуск и тесты пользуются этим же кодом.

use crate::dogovor::{Action, Event, Game, Rng, Status};

/// Самый простой повторяемый генератор (xorshift32) для тестов и пробного
/// запуска. В игре генератор даёт ядро.
#[derive(Clone, Debug)]
pub struct ProstoyRng(pub u32);

impl ProstoyRng {
    pub fn new(zerno: u32) -> Self {
        // Нулевое состояние xorshift не покидает нуля.
        ProstoyRng(if zerno == 0 { 0x9E37_79B9 } else { zerno })
    }
}

impl Rng for ProstoyRng {
    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
}

/// Действие с номером шага, перед которым оно применяется.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zapis {
    pub shag: u32,
    pub deystvie: Action,
}

/// Номер шага, который получает действие, случившееся в момент `moment_mks`
/// (микросекунды активного времени), при частоте `kadrov_v_sekundu`.
///
/// Оболочка видит ввод только в начале кадра. Действие получает номер первого
/// шага того кадра, который его увидел.
///
/// Формула верна от 10 кадров в секунду. Ниже оболочка выполняет не больше
/// шести шагов за кадр и время игры идёт медленнее; тогда номера шагов даёт
/// только сам прогон по кадрам, [`vesti_po_kadram`].
pub fn nomer_shaga(moment_mks: u64, kadrov_v_sekundu: u64) -> u32 {
    // Считаем без округления длительностей: кадр длится 1/частота секунды,
    // шаг 1/60 секунды.
    // Первый кадр, начавшийся не раньше действия.
    let kadr = (moment_mks * kadrov_v_sekundu).div_ceil(1_000_000);
    // К началу предыдущего кадра было накоплено времени на столько шагов;
    // они выполнены в прежних кадрах.
    let vypolneno_do = kadr.saturating_sub(1) * 60 / kadrov_v_sekundu;
    vypolneno_do as u32
}

/// Проигрывает игру: `kadry` задаёт, сколько шагов в каждом кадре (ряд
/// повторяется по кругу). Возвращает все события с номерами шагов и число
/// выполненных шагов. Останавливается, когда игра пройдена или выполнено
/// `predel` шагов.
///
/// `posle_shaga` вызывается после каждого шага: тесты снимают там состояние.
pub fn proigrat<G: Game>(
    igra: &mut G,
    rng: &mut dyn Rng,
    zapisi: &[Zapis],
    kadry: &[u32],
    predel: u32,
    mut posle_shaga: impl FnMut(u32, &G),
) -> (Vec<(u32, Event)>, u32) {
    assert!(kadry.iter().any(|&k| k > 0), "в ряду кадров нет ни одного шага");
    let mut sobytiya = Vec::new();
    let mut shag = 0u32;
    let mut sleduyushchaya = 0usize;
    let mut kadr = 0usize;
    'igra: loop {
        let shagov = kadry[kadr % kadry.len()].min(6);
        kadr += 1;
        for _ in 0..shagov {
            if shag >= predel || igra.status() != Status::Running {
                break 'igra;
            }
            // Действия с этим номером шага идут перед шагом, в порядке записи.
            while sleduyushchaya < zapisi.len() && zapisi[sleduyushchaya].shag <= shag {
                for e in igra.act(zapisi[sleduyushchaya].deystvie, rng) {
                    sobytiya.push((shag, e));
                }
                sleduyushchaya += 1;
            }
            for e in igra.step(rng) {
                sobytiya.push((shag, e));
            }
            shag += 1;
            posle_shaga(shag, igra);
        }
        if shag >= predel || igra.status() != Status::Running {
            break;
        }
    }
    (sobytiya, shag)
}

/// Ведёт игру так, как это делает оболочка: кадр за кадром при заданной
/// частоте, сама решает, сколько шагов в кадре (от нуля до шести) и какой
/// номер шага получает каждое касание.
///
/// `kasaniya`: моменты касаний в микросекундах от начала игры, по возрастанию.
/// Возвращает запись действий с номерами шагов, все события и число шагов.
/// Запись потом можно проиграть через [`proigrat`] при любых кадрах: итог
/// обязан совпасть.
pub fn vesti_po_kadram<G: Game>(
    igra: &mut G,
    rng: &mut dyn Rng,
    kasaniya: &[(u64, Action)],
    kadrov_v_sekundu: u64,
    predel: u32,
) -> (Vec<Zapis>, Vec<(u32, Event)>, u32) {
    assert!(kadrov_v_sekundu > 0, "частота кадров не может быть нулевой");
    let mut zapisi = Vec::new();
    let mut sobytiya = Vec::new();
    let mut shag = 0u32;
    let mut uvideno = 0usize;
    let mut zhdut: Vec<Action> = Vec::new();
    let mut kadr = 0u64;
    while shag < predel && igra.status() == Status::Running {
        kadr += 1;
        // Кадр номер k начинается в момент k / частота секунд и видит всё,
        // что случилось до этого момента.
        while uvideno < kasaniya.len() && kasaniya[uvideno].0 * kadrov_v_sekundu <= kadr * 1_000_000 {
            zhdut.push(kasaniya[uvideno].1);
            uvideno += 1;
        }
        // Сколько шагов по 1/60 секунды накопилось за этот кадр; больше шести
        // оболочка не выполняет, лишнее время пропадает.
        let nakopleno = kadr * 60 / kadrov_v_sekundu - (kadr - 1) * 60 / kadrov_v_sekundu;
        for nomer in 0..nakopleno.min(6) {
            if shag >= predel || igra.status() != Status::Running {
                break;
            }
            if nomer == 0 {
                // Действия кадра идут перед его первым шагом. В кадре без
                // шагов они ждут следующего кадра.
                for deystvie in zhdut.drain(..) {
                    zapisi.push(Zapis { shag, deystvie });
                    for e in igra.act(deystvie, rng) {
                        sobytiya.push((shag, e));
                    }
                }
            }
            for e in igra.step(rng) {
                sobytiya.push((shag, e));
            }
            shag += 1;
        }
    }
    (zapisi, sobytiya, shag)
}
