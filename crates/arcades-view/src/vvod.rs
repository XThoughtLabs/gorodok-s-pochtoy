//! Ввод и время кадра: временная замена общему набору для сцен.

use arcades::dogovor::{Shape, Target, TargetId};

/// Какая цель лежит под точкой холста.
pub fn tsel_pod_tochkoy(tseli: &[Target], x: f32, y: f32) -> Option<TargetId> {
    tseli.iter().find(|t| v_figure(&t.shape, x, y)).map(|t| t.id)
}

pub fn v_figure(f: &Shape, x: f32, y: f32) -> bool {
    match *f {
        Shape::Rect { x: rx, y: ry, w, h } => {
            x >= rx as f32 && x < (rx + w) as f32 && y >= ry as f32 && y < (ry + h) as f32
        }
        Shape::Circle { cx, cy, r } => {
            let (dx, dy) = (x - cx as f32, y - cy as f32);
            dx * dx + dy * dy <= (r * r) as f32
        }
    }
}

/// Чьё касание главное. Пока палец, попавший в цель, лежит на экране, другие
/// пальцы не считаются. Палец мимо целей никому не мешает: ребёнок может
/// держать планшет за край.
#[derive(Clone, Copy, Debug, Default)]
pub struct Paltsy {
    vladelets: Option<u64>,
}

impl Paltsy {
    /// Палец коснулся экрана. Возвращает `true`, если касание считается.
    pub fn nachal(&mut self, palets: u64, popal_v_tsel: bool) -> bool {
        if self.vladelets.is_some_and(|v| v != palets) {
            return false;
        }
        self.vladelets = popal_v_tsel.then_some(palets);
        true
    }

    /// Палец поднят или касание отменено системой.
    pub fn podnyal(&mut self, palets: u64) {
        if self.vladelets == Some(palets) {
            self.vladelets = None;
        }
    }
}

/// Защита от дребезга: после принятого касания следующие 80 мс не считаются.
#[derive(Clone, Copy, Debug)]
pub struct Zashchita {
    ostalos: f32,
}

impl Default for Zashchita {
    fn default() -> Self {
        Zashchita { ostalos: 0.0 }
    }
}

impl Zashchita {
    pub const PAUZA: f32 = 0.080;

    /// Вызывается каждый кадр с его длительностью в секундах.
    pub fn kadr(&mut self, dt: f32) {
        self.ostalos = (self.ostalos - dt).max(0.0);
    }

    /// Принять ли касание. Принятое касание запускает защиту заново.
    pub fn prinyat(&mut self) -> bool {
        if self.ostalos > 0.0 {
            return false;
        }
        self.ostalos = Self::PAUZA;
        true
    }
}

/// Счёт шагов по 1/60 секунды: сколько шагов выполнить в этом кадре.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shagi {
    nakopleno: f64,
}

impl Shagi {
    pub const SHAG: f64 = 1.0 / 60.0;
    pub const NE_BOLSHE: u32 = 6;

    /// Не больше шести шагов за кадр; лишнее время пропадает.
    pub fn kadr(&mut self, dt: f32) -> u32 {
        self.nakopleno += f64::from(dt.max(0.0));
        let nado = (self.nakopleno / Self::SHAG).floor();
        self.nakopleno -= nado * Self::SHAG;
        (nado as u32).min(Self::NE_BOLSHE)
    }
}

/// Тишина перед подсказкой: 8 секунд без касаний.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tishina {
    sekund: f32,
}

impl Tishina {
    pub const DO_PODSKAZKI: f32 = 8.0;

    pub fn kadr(&mut self, dt: f32) {
        self.sekund += dt;
    }

    pub fn kasanie(&mut self) {
        self.sekund = 0.0;
    }

    pub fn pora_podskazat(&self) -> bool {
        self.sekund >= Self::DO_PODSKAZKI
    }
}
