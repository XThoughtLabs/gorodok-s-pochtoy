//! Настройки взрослого. Замок и сами кнопки ведёт оболочка, сюда приходит уже решение.

use super::*;
use crate::day::{Channel, LOUDEST};

/// Что взрослый сделал в настройках.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parent {
    /// Писем в день.
    Letters(u8),
    Volume(Channel, u8),
    /// Разбудить городок сейчас, не дожидаясь новой даты.
    Wake,
    /// Начать сегодняшний день заново. Марки, подарки и ступени остаются.
    ResetDay,
    /// Стереть всё.
    ResetGame,
    /// Засчитать нынешний круг мини-игр и открыть следующий.
    NextCircle,
    /// Открыты ли все мини-игры сразу.
    AllGames(bool),
}

impl Game {
    pub(super) fn parent(&mut self, act: Parent, out: &mut Vec<Command>) {
        match act {
            Parent::Letters(n) => {
                let n = n.clamp(1, 3);
                self.more_letters |= n > self.life.settings.letters;
                self.life.settings.letters = n;
            }
            Parent::Volume(c, n) => *self.life.settings.volume_mut(c) = n.min(LOUDEST),
            Parent::Wake => {
                if self.life.day.phase != Phase::Night {
                    return;
                }
                self.life.morning(self.today);
                self.new_day(out);
            }
            Parent::ResetDay => {
                self.life.start_day(self.today);
                self.life.keep.circles.morning();
                self.wipe = true;
                self.new_day(out);
            }
            Parent::NextCircle => self.life.keep.circles.open_next(),
            Parent::AllGames(open) => self.life.keep.circles.open_all = open,
            Parent::ResetGame => {
                let seed = self.life.keep.rng;
                self.life = Life::default().tidy(seed);
                self.life.day.date = self.today;
                self.cart = Cart {
                    at: town::START,
                    left: false,
                };
                self.said.clear();
                self.greeted = false;
                self.continued = false;
                self.first_run = true;
                self.wipe = true;
                self.prank = None;
                self.open(Scene::Title, out);
                // Едущая тележка не должна вернуть себя на прежнее место.
                self.cart.at = town::START;
            }
        }
        self.save(out);
    }

    /// Утро наступило не само: на заставке кнопка снова зовёт, из любой другой сцены
    /// игра идёт на площадь.
    fn new_day(&mut self, out: &mut Vec<Command>) {
        self.prank = None;
        if self.scene == Scene::Title && self.opening.is_none() {
            self.awake();
            out.push(self.music());
        } else {
            self.open(Scene::Square, out);
        }
    }
}
