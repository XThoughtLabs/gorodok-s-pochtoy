//! Игровой день и то, что остаётся навсегда (разделы 10 и 17 архитектуры).
//!
//! Здесь только правила: кому сегодня письма, сколько игр сыграно, что будет после
//! награды. Когда что произошло, решает [`crate::game`].

use crate::circles::{Circles, Mark};
use crate::content::Resident;
use crate::tasks::{self, ROUNDS};
use contract::rng::Xorshift32;
use contract::Rng;
use serde::{Deserialize, Serialize};

/// После стольких завершённых игр наступает вечер.
pub const GAMES_A_DAY: u8 = 3;
/// Конвертов на площади не больше.
pub const MAX_ENVELOPES: usize = 3;
/// Больше подарков от одного жителя на площадь не помещается.
pub const MAX_GIFTS: u8 = 2;

/// Чем занят день.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Голубь ещё не поздоровался и писем не показал.
    #[default]
    Morning,
    /// Конверты на площади, можно выбрать любой.
    Choosing,
    /// Письмо в тележке, едем к этому жителю.
    Road(Resident),
    /// Писем на сегодня больше нет.
    Free,
    Evening,
    Night,
}

/// Начатое задание. После перезапуска раунд начинается заново с теми же данными.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Started {
    pub who: Resident,
    pub letter: bool,
    pub round: u8,
    pub seed: u32,
}

/// Награда, которую ещё не показали на площади. Всё, что она даёт, уже начислено.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reward {
    pub who: Resident,
    pub letter: bool,
    /// На площади появится новый подарок.
    pub gift: bool,
    pub next: Phase,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    /// Дата этого дня: номер дня по местному времени. `None`, если часов ещё не видели.
    pub date: Option<i32>,
    pub phase: Phase,
    /// Показанные конверты.
    pub letters: Vec<Resident>,
    /// Кому сегодня письмо уже доставлено.
    pub delivered: Vec<Resident>,
    /// Завершённых за день игр.
    pub games: u8,
    pub task: Option<Started>,
    pub reward: Option<Reward>,
    /// Кому выпало сегодня шалить; `None`, когда проказа кончилась или не выпала.
    pub prank: Option<Resident>,
    /// Кто сегодня уже шалил: каждый раз это кто-то другой.
    pub pranksters: Vec<Resident>,
}

/// Ступень сложности одной игры.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Level {
    pub step: u8,
    /// Сколько заданий подряд пройдено без подсказок после промахов.
    pub clean: u8,
}

/// То, что остаётся навсегда. Списки идут по порядку жителей [`Resident::ALL`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keep {
    /// Состояние генератора жребия; ноль, пока игру не запускали.
    pub rng: u32,
    pub stamps: [u16; 6],
    pub gifts: [u8; 6],
    pub levels: [Level; 6],
    /// Сколько вещей Ёж уже починил: он чинит их по кругу.
    pub repairs: u8,
    /// Первый день позади: писем столько, сколько задал родитель, рука только подсказывает.
    pub first_day_over: bool,
    /// Кто шалил в последний раз.
    pub last_prank: Option<Resident>,
    /// Сколько дней уже сыграно: с этого варианта каждая фраза начинает новый запуск.
    pub days: u32,
    /// Пройденные мини-игры.
    pub circles: Circles,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Писем в день: от одного до трёх.
    pub letters: u8,
    /// Громкость от нуля до [`LOUDEST`].
    pub voice: u8,
    pub music: u8,
    pub effects: u8,
}

/// Громкость, с которой игра начинает.
pub const LOUDEST: u8 = 5;

/// Что звучит: каждому своя громкость.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Voice,
    Music,
    Effects,
}

impl Settings {
    pub fn volume(&self, c: Channel) -> u8 {
        match c {
            Channel::Voice => self.voice,
            Channel::Music => self.music,
            Channel::Effects => self.effects,
        }
    }

    pub fn volume_mut(&mut self, c: Channel) -> &mut u8 {
        match c {
            Channel::Voice => &mut self.voice,
            Channel::Music => &mut self.music,
            Channel::Effects => &mut self.effects,
        }
    }
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            letters: 3,
            voice: LOUDEST,
            music: LOUDEST,
            effects: LOUDEST,
        }
    }
}

/// День, накопленное и настройки: всё, что решает, чем игра занята.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Life {
    pub day: Day,
    pub keep: Keep,
    pub settings: Settings,
}

/// Кому вообще бывают письма: все, кроме ленивца, он днём спит.
fn takes_letters(r: Resident) -> bool {
    r.at_home_by_day() && has_game(r)
}

/// Есть ли у жителя игра, которую можно пройти.
pub fn has_game(r: Resident) -> bool {
    tasks::steps_of(r) > 0
}

impl Life {
    /// Приводит прочитанное сохранение к виду, который могла записать сама игра.
    pub fn tidy(mut self, seed: u32) -> Life {
        if self.keep.rng == 0 {
            self.keep.rng = Xorshift32::new(seed).state();
        }
        self.settings.letters = self.settings.letters.clamp(1, 3);
        for c in [Channel::Voice, Channel::Music, Channel::Effects] {
            let v = self.settings.volume_mut(c);
            *v = (*v).min(LOUDEST);
        }
        for r in Resident::ALL {
            let i = r.index();
            self.keep.gifts[i] = self.keep.gifts[i].min(MAX_GIFTS);
            let level = &mut self.keep.levels[i];
            level.step = level.step.min(tasks::steps_of(r).saturating_sub(1));
            level.clean = level.clean.min(1);
        }
        self.keep.circles.tidy();
        let day = &mut self.day;
        let mut seen = Vec::new();
        for list in [&mut day.delivered, &mut day.letters] {
            list.retain(|r| {
                let fresh = takes_letters(*r) && !seen.contains(r);
                seen.push(*r);
                fresh
            });
        }
        day.letters.truncate(MAX_ENVELOPES);
        day.games = day.games.min(GAMES_A_DAY);
        let known = |r: Resident, letters: &[Resident]| letters.contains(&r);
        if let Phase::Road(r) = day.phase {
            if !known(r, &day.letters) {
                day.phase = Phase::Choosing;
            }
        }
        if day.phase == Phase::Choosing && day.letters.is_empty() {
            day.phase = Phase::Free;
        }
        day.task = day
            .task
            .filter(|t| has_game(t.who) && (!t.letter || day.phase == Phase::Road(t.who)));
        if let Some(t) = &mut day.task {
            t.round = t.round.min(ROUNDS - 1);
        }
        // Игру закрыли посреди проказы: житель уже дома и всё исправил.
        let (last, letters) = (self.keep.last_prank, &day.letters);
        day.prank
            .take_if(|r| last == Some(*r) || letters.contains(r));
        self
    }

    fn random(&mut self, below: usize) -> usize {
        let mut rng = Xorshift32::new(self.keep.rng);
        let n = rng.below(below as u32) as usize;
        self.keep.rng = rng.state();
        n
    }

    /// В игру ещё ни разу не играли: записаны разве что настройки взрослого.
    pub fn untouched(&self) -> bool {
        self.day.phase == Phase::Morning && self.day.games == 0 && self.keep.days == 0
    }

    /// Пришла ли дата позже сохранённой. Часы, переведённые назад, ничего не меняют.
    pub fn is_new_date(&self, today: Option<i32>) -> bool {
        match (today, self.day.date) {
            (Some(t), Some(d)) => t > d,
            (Some(_), None) => true,
            (None, _) => false,
        }
    }

    /// Городок спит: вечер кончился, а новая дата ещё не пришла.
    pub fn asleep(&self, today: Option<i32>) -> bool {
        self.day.phase == Phase::Night && !self.is_new_date(today)
    }

    /// Наступает утро: прежний день закрыт, всё начатое в нём отменено.
    pub fn morning(&mut self, today: Option<i32>) {
        if self.day.games > 0 {
            self.keep.first_day_over = true;
            self.keep.days = self.keep.days.saturating_add(1);
        }
        self.keep.circles.morning();
        self.start_day(today);
    }

    /// День с чистого листа. С утра кто-то уже задумал шалость, но не в самый первый день.
    pub fn start_day(&mut self, today: Option<i32>) {
        self.day = Day {
            date: today.or(self.day.date),
            ..Day::default()
        };
        if !self.first_day() {
            self.draw_prank();
        }
    }

    /// Сколько писем сегодня можно доставить.
    pub fn norm(&self) -> usize {
        if self.keep.first_day_over {
            self.settings.letters as usize
        } else {
            1
        }
    }

    /// Самый первый день: рука показывает, куда нажать.
    pub fn first_day(&self) -> bool {
        !self.keep.first_day_over
    }

    /// Кому письмо ещё можно привезти.
    fn waiting(&self) -> Vec<Resident> {
        let day = &self.day;
        Resident::ALL
            .into_iter()
            .filter(|r| takes_letters(*r) && !day.delivered.contains(r))
            .collect()
    }

    fn letters_left(&self) -> bool {
        self.day.delivered.len() < self.norm() && !self.waiting().is_empty()
    }

    /// Дополняет набор конвертов: прежние остаются, недостающие тянутся жребием. В первый
    /// день письмо одно.
    fn deal_letters(&mut self) {
        let most = if self.first_day() { 1 } else { MAX_ENVELOPES };
        loop {
            let mut others = self.waiting();
            // Кто шалит, тому письмо сейчас не привезти.
            others.retain(|r| !self.day.letters.contains(r) && self.day.prank != Some(*r));
            if self.day.letters.len() >= most || others.is_empty() {
                return;
            }
            // Сначала письма тем, у кого ждёт новая мини-игра: так круг не застрянет.
            let circles = &self.keep.circles;
            let first: Vec<_> = others
                .iter()
                .copied()
                .filter(|r| circles.new_game(*r).is_some())
                .collect();
            if !first.is_empty() {
                others = first;
            }
            let next = others[self.random(others.len())];
            self.day.letters.push(next);
        }
    }

    /// Голубь показывает письма.
    pub fn show_letters(&mut self) {
        self.deal_letters();
        self.day.phase = if self.day.letters.is_empty() {
            Phase::Free
        } else {
            Phase::Choosing
        };
    }

    /// Письма на сегодня кончились, но взрослый прибавил их: почта предлагает ещё. `true`,
    /// если конверты появились.
    pub fn offer_more(&mut self) -> bool {
        if self.day.phase == Phase::Free && self.letters_left() {
            self.show_letters();
            return self.day.phase == Phase::Choosing;
        }
        false
    }

    /// Выбран конверт. `false`, если такого нет или сейчас не время.
    pub fn choose(&mut self, r: Resident) -> bool {
        let ok = self.day.phase == Phase::Choosing && self.day.letters.contains(&r);
        if ok {
            self.day.phase = Phase::Road(r);
        }
        ok
    }

    /// Дом открыт: начинается задание, новое или прерванное. `None`, если у хозяина
    /// задания нет.
    pub fn enter(&mut self, r: Resident) -> Option<Started> {
        if let Some(t) = self.day.task.filter(|t| t.who == r) {
            return Some(t);
        }
        self.day.task = None;
        if has_game(r) {
            let mut rng = Xorshift32::new(self.keep.rng);
            let seed = rng.next_u32();
            self.keep.rng = rng.state();
            self.day.task = Some(Started {
                who: r,
                letter: self.day.phase == Phase::Road(r),
                round: 0,
                seed,
            });
        }
        self.day.task
    }

    /// Уехали до конца задания: день остаётся в том же состоянии.
    pub fn leave(&mut self) {
        self.day.task = None;
    }

    /// Задание пройдено. Всё, что за него положено, начисляется здесь и один раз, потому
    /// и попадает в одну запись.
    pub fn finish(&mut self, hints_after_misses: u32) -> Option<Reward> {
        let task = self.day.task.take()?;
        let i = task.who.index();
        self.day.games = (self.day.games + 1).min(GAMES_A_DAY);
        self.grade(task.who, hints_after_misses);
        if task.who == Resident::Yozh {
            self.keep.repairs = self.keep.repairs.wrapping_add(1);
        }
        // Начатую шалость её хозяин исправил сам, пока ребёнок играл: дальше очередь другого.
        let last = self.keep.last_prank;
        self.day.prank.take_if(|r| last == Some(*r));
        let mut gift = false;
        if task.letter {
            self.day.letters.retain(|r| *r != task.who);
            self.day.delivered.push(task.who);
            self.keep.stamps[i] = self.keep.stamps[i].saturating_add(1);
            gift = self.keep.gifts[i] < MAX_GIFTS;
            self.keep.gifts[i] += gift as u8;
        }
        let next = if self.day.games >= GAMES_A_DAY {
            Phase::Evening
        } else if self.letters_left() {
            self.deal_letters();
            Phase::Choosing
        } else {
            Phase::Free
        };
        if next == Phase::Evening {
            self.day.prank = None;
        } else {
            self.draw_prank();
        }
        let reward = Reward {
            who: task.who,
            letter: task.letter,
            gift,
            next,
        };
        self.day.reward = Some(reward);
        self.evening_comes_early();
        self.day.reward
    }

    /// Кругу мини-игр остался один Ленивец, а он ждёт вечером: вечер приходит сразу после
    /// пройденного задания. Мини-игру проходят уже после награды, поэтому площадь перед
    /// открытием спрашивает ещё раз.
    pub fn evening_comes_early(&mut self) {
        let due = self.keep.circles.evening_for_lenivets();
        if let Some(reward) = self.day.reward.as_mut().filter(|_| due) {
            reward.next = Phase::Evening;
            self.day.prank = None;
        }
    }

    /// Что горит над домом. Фонарик горит, только если туда можно ехать прямо сейчас: к
    /// Ленивцу вечером, к остальным днём.
    pub fn mark(&self, r: Resident) -> Mark {
        let evening = self.day.phase == Phase::Evening;
        match self.keep.circles.mark(r) {
            Mark::Lantern if evening == r.at_home_by_day() => Mark::Tomorrow,
            mark => mark,
        }
    }

    /// Кто шалит следующим: утром и после каждой игры, кроме последней. Если до прежней
    /// шалости ещё не дошло, она остаётся. Шалит тот, кому сейчас нет письма, кто сегодня
    /// ещё не шалил и кто не был последним вчера.
    fn draw_prank(&mut self) {
        if self.day.prank.is_some() {
            return;
        }
        let (day, last) = (&self.day, self.keep.last_prank);
        // Кого одного ждёт круг мини-игр, тот нужен дома.
        let needed = self.keep.circles.last_one();
        let mut who = Resident::ALL.to_vec();
        who.retain(|r| {
            let free = !day.letters.contains(r) && !day.pranksters.contains(r);
            free && last != Some(*r) && needed != Some(*r)
        });
        if !who.is_empty() {
            self.day.prank = Some(who[self.random(who.len())]);
        }
    }

    /// Кому пора шалить: жребий выпал, а шалость ещё не началась.
    pub fn prank_due(&self) -> Option<Resident> {
        self.day.prank.filter(|r| self.keep.last_prank != Some(*r))
    }

    /// Проказа началась: сегодня этот житель больше не шалит, и завтра начнёт не он.
    pub fn prank_begins(&mut self) {
        self.day.pranksters.extend(self.day.prank);
        self.keep.last_prank = self.day.prank;
    }

    /// Ступень растёт после двух заданий подряд без подсказок после промахов и падает
    /// после двух таких подсказок в одном задании.
    fn grade(&mut self, who: Resident, hints: u32) {
        let top = tasks::steps_of(who).saturating_sub(1);
        let level = &mut self.keep.levels[who.index()];
        match hints {
            0 => level.clean += 1,
            1 => level.clean = 0,
            _ => {
                level.clean = 0;
                level.step = level.step.saturating_sub(1);
            }
        }
        if level.clean == 2 {
            level.clean = 0;
            level.step = (level.step + 1).min(top);
        }
    }

    /// Награда показана на площади: день идёт дальше.
    pub fn reward_shown(&mut self) -> Option<Reward> {
        let reward = self.day.reward.take()?;
        self.day.phase = reward.next;
        Some(reward)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOBODY_LEFT: usize = 99;

    fn life(norm: u8) -> Life {
        let mut l = Life::default();
        l.keep.first_day_over = true;
        l.settings.letters = norm;
        l = l.tidy(20261226);
        l.show_letters();
        l
    }

    /// Проходит игру в доме и показывает награду.
    fn play(l: &mut Life, r: Resident, hints: u32) -> Reward {
        l.enter(r).expect("есть задание");
        l.finish(hints).expect("есть награда");
        l.reward_shown().expect("ещё не показана")
    }

    fn deliver(l: &mut Life) -> Reward {
        let to = l.day.letters[0];
        assert!(l.choose(to));
        play(l, to, 0)
    }

    #[test]
    fn letters_come_up_to_the_norm_then_free_play_then_evening() {
        for norm in 1..=3 {
            let mut l = life(norm);
            for n in 1..=3 {
                let r = if n <= norm {
                    assert_eq!(l.day.phase, Phase::Choosing, "норма {norm}, игра {n}");
                    assert_eq!(l.day.letters.len(), MAX_ENVELOPES);
                    deliver(&mut l)
                } else {
                    assert_eq!(l.day.phase, Phase::Free);
                    play(&mut l, Resident::Kot, 0)
                };
                assert_eq!(r.letter, n <= norm);
            }
            assert_eq!(l.day.phase, Phase::Evening);
            assert_eq!(l.day.delivered.len(), norm as usize);
        }
    }

    #[test]
    fn three_games_without_letters_bring_the_evening_too() {
        let mut l = life(3);
        let before = l.day.letters.clone();
        for n in 1..=3 {
            let r = play(&mut l, Resident::Yozh, 0);
            assert!(!r.letter && !r.gift);
            assert_eq!(l.day.letters, before, "конверты ждут");
            let want = if n < 3 {
                Phase::Choosing
            } else {
                Phase::Evening
            };
            assert_eq!(l.day.phase, want);
        }
        assert_eq!(l.keep.stamps, [0; 6]);
    }

    #[test]
    fn first_day_brings_one_letter() {
        let mut l = Life::default().tidy(5);
        l.show_letters();
        assert_eq!(l.day.letters.len(), 1);
        deliver(&mut l);
        assert_eq!(l.day.phase, Phase::Free);
        l.morning(Some(10));
        assert!(!l.first_day());
        assert_eq!(l.day.date, Some(10));
        l.show_letters();
        assert_eq!(l.day.letters.len(), MAX_ENVELOPES);
    }

    #[test]
    fn day_without_a_finished_game_is_still_the_first_one() {
        let mut l = Life::default().tidy(5);
        l.show_letters();
        l.enter(Resident::Kot);
        l.morning(Some(10));
        assert!(l.first_day());
        assert_eq!(l.day.task, None);
    }

    #[test]
    fn letters_never_go_twice_a_day_and_new_ones_join_the_old() {
        let mut l = life(3);
        let first = l.day.letters.clone();
        let done = first[0];
        deliver(&mut l);
        assert!(!l.day.letters.contains(&done));
        assert_eq!(l.day.letters[..2], first[1..]);
        deliver(&mut l);
        let mut all = [l.day.letters.clone(), l.day.delivered.clone()].concat();
        let count = all.len();
        all.sort_by_key(|r| r.index());
        all.dedup();
        assert_eq!(all.len(), count);
        assert!(!all.contains(&Resident::Lenivets));
    }

    #[test]
    fn stamp_and_gift_come_only_with_a_letter_and_gifts_end() {
        let mut l = life(3);
        for n in 1..=4u8 {
            l.day = Day {
                letters: vec![Resident::Enot],
                phase: Phase::Choosing,
                ..Day::default()
            };
            let r = deliver(&mut l);
            assert_eq!(l.keep.stamps[Resident::Enot.index()], n as u16);
            assert_eq!(r.gift, n <= MAX_GIFTS);
            assert_eq!(l.keep.gifts[Resident::Enot.index()], n.min(MAX_GIFTS));
        }
    }

    #[test]
    fn difficulty_grows_after_two_clean_games_and_falls_after_two_hints() {
        let mut l = life(1);
        let step = |l: &mut Life, hints| {
            l.day.phase = Phase::Free;
            play(l, Resident::Kot, hints);
            l.keep.levels[Resident::Kot.index()].step
        };
        assert_eq!([step(&mut l, 0), step(&mut l, 0)], [0, 1]);
        // Одна подсказка ступень не роняет, но счёт начинается заново.
        assert_eq!(
            [step(&mut l, 0), step(&mut l, 1), step(&mut l, 0)],
            [1, 1, 1]
        );
        assert_eq!(step(&mut l, 0), 2);
        assert_eq!(
            [step(&mut l, 2), step(&mut l, 5), step(&mut l, 9)],
            [1, 0, 0]
        );
        for _ in 0..20 {
            step(&mut l, 0);
        }
        assert_eq!(l.keep.levels[Resident::Kot.index()].step, 3, "выше нет");
    }

    /// Круг, в котором новая игра осталась только у этих жителей.
    fn circle_waits_for(l: &mut Life, left: &[Resident]) {
        for r in Resident::ALL {
            if !left.contains(&r) {
                assert!(l.keep.circles.pass(r, 1));
            }
        }
    }

    #[test]
    fn letters_go_first_to_those_the_circle_waits_for() {
        use Resident::*;
        for seed in 1..50 {
            let mut l = life(2);
            l.keep.rng = seed;
            circle_waits_for(&mut l, &[Belka, Kot, Lenivets]);
            l.morning(Some(1));
            l.show_letters();
            assert_eq!(l.day.letters.len(), MAX_ENVELOPES);
            // Тот, кто с утра шалит, письма не ждёт.
            for r in [Belka, Kot].into_iter().filter(|r| l.day.prank != Some(*r)) {
                assert!(l.day.letters.contains(&r), "{r:?} ждёт новой игры");
            }
            assert!(!l.day.letters.contains(&Lenivets), "он днём спит");
        }
    }

    #[test]
    fn evening_comes_after_one_task_when_the_circle_waits_only_for_the_sloth() {
        use Resident::*;
        // Так с самого утра.
        let mut l = life(3);
        circle_waits_for(&mut l, &[Lenivets]);
        l.morning(Some(1));
        l.show_letters();
        assert_eq!(l.day.phase, Phase::Choosing, "сначала одно задание");
        assert_eq!(deliver(&mut l).next, Phase::Evening);
        assert_eq!((l.day.phase, l.day.games), (Phase::Evening, 1));
        assert_eq!(l.day.prank, None, "вечером не шалят");
        // Предпоследнюю игру прошли уже после награды за задание.
        let mut l = life(3);
        circle_waits_for(&mut l, &[Kot, Lenivets]);
        l.morning(Some(1));
        l.show_letters();
        l.enter(Kot);
        assert_eq!(l.finish(0).unwrap().next, Phase::Choosing);
        assert!(l.keep.circles.pass(Kot, 1));
        l.evening_comes_early();
        assert_eq!(l.reward_shown().unwrap().next, Phase::Evening);
        // Игра у Ленивца сегодня уже была: день идёт как обычно.
        let mut l = life(3);
        circle_waits_for(&mut l, &[]);
        circle_waits_for_second(&mut l);
        assert_eq!(l.keep.circles.last_one(), Some(Lenivets));
        assert_eq!(play(&mut l, Kot, 0).next, Phase::Choosing);
    }

    /// Все, кроме Ленивца, прошли и вторую игру, а его первая была сегодня.
    fn circle_waits_for_second(l: &mut Life) {
        let mut before = l.keep.circles.clone();
        before.morning();
        for r in Resident::ALL.into_iter().filter(|r| r.at_home_by_day()) {
            assert!(before.pass(r, 2));
        }
        // Утро открыло бы день и Ленивцу, поэтому его игру отмечаем заново.
        let mut today = serde_json::to_value(&before).unwrap();
        today["today"] = serde_json::json!([true, true, true, true, true, true]);
        l.keep.circles = serde_json::from_value(today).unwrap();
    }

    #[test]
    fn the_last_one_of_the_circle_does_not_misbehave() {
        for seed in 1..100 {
            let mut l = life(1);
            l.keep.rng = seed;
            circle_waits_for(&mut l, &[Resident::Belka]);
            l.morning(Some(1));
            l.show_letters();
            while l.day.phase != Phase::Evening {
                assert_ne!(l.prank_due(), Some(Resident::Belka));
                l.prank_begins();
                play(&mut l, Resident::Kot, 0);
            }
        }
    }

    #[test]
    fn lantern_is_lit_only_where_one_can_go_now() {
        use Resident::*;
        let mut l = life(1);
        circle_waits_for(&mut l, &[Kot, Lenivets]);
        assert_eq!(l.mark(Yozh), Mark::Star);
        assert_eq!(
            [l.mark(Kot), l.mark(Lenivets)],
            [Mark::Lantern, Mark::Tomorrow]
        );
        l.day.phase = Phase::Evening;
        assert_eq!(
            [l.mark(Kot), l.mark(Lenivets)],
            [Mark::Tomorrow, Mark::Lantern]
        );
        l.day.phase = Phase::Free;
        l.keep.circles.pass(Kot, 1);
        assert!(Resident::ALL.iter().all(|r| l.mark(*r) != Mark::Lantern));
    }

    #[test]
    fn unfinished_task_returns_the_day_to_where_it_was() {
        let mut l = life(2);
        let to = l.day.letters[1];
        l.choose(to);
        let before = l.day.clone();
        let t = l.enter(to).unwrap();
        assert!(t.letter);
        assert_eq!(l.enter(to), Some(t), "повторный вход ничего не меняет");
        l.leave();
        assert_eq!(l.day, before);
    }

    #[test]
    fn clock_moved_back_does_not_change_the_day() {
        let mut l = life(1);
        l.morning(Some(100));
        assert!(!l.is_new_date(Some(100)));
        assert!(!l.is_new_date(Some(99)));
        assert!(!l.is_new_date(None));
        assert!(l.is_new_date(Some(101)));
    }

    #[test]
    fn broken_save_becomes_a_legal_day() {
        let l = Life {
            day: Day {
                phase: Phase::Road(Resident::Kot),
                letters: vec![Resident::Lenivets, Resident::Enot, Resident::Enot],
                delivered: vec![Resident::Yozh, Resident::Yozh],
                games: 200,
                task: Some(Started {
                    who: Resident::Kot,
                    letter: true,
                    round: 77,
                    seed: 0,
                }),
                ..Day::default()
            },
            keep: Keep {
                gifts: [9; 6],
                levels: [Level { step: 9, clean: 9 }; 6],
                ..Keep::default()
            },
            settings: Settings {
                letters: 0,
                voice: 77,
                ..Settings::default()
            },
        }
        .tidy(0);
        assert_eq!(l.day.letters, [Resident::Enot]);
        assert_eq!(l.day.delivered, [Resident::Yozh]);
        assert_eq!(l.day.phase, Phase::Choosing);
        assert_eq!(l.day.task, None);
        assert_eq!(l.settings.letters, 1);
        assert_ne!(l.keep.rng, 0);
        assert_eq!(l.clone().tidy(7), l, "второй раз править нечего");
        assert!(l.keep.gifts.iter().all(|g| *g <= MAX_GIFTS));
        assert!(l.waiting().len() < NOBODY_LEFT);
    }
}
