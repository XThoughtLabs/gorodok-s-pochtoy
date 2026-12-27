//! Холст 1920×1080: картинки и герои в точках холста.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tsvet {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// Непрозрачность от 0 до 1.
    pub a: f32,
}

/// Этим оттенком картинка рисуется как есть.
pub const BELYY: Tsvet = Tsvet::rgb(255, 255, 255);

impl Tsvet {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Tsvet { r, g, b, a: 1.0 }
    }

    /// Тот же цвет с другой непрозрачностью.
    pub fn s_prozrachnostyu(self, a: f32) -> Self {
        Tsvet {
            a: a.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Смесь с другим цветом: 0 это этот цвет, 1 это другой.
    pub fn smes(self, drugoy: Tsvet, dolya: f32) -> Self {
        let d = dolya.clamp(0.0, 1.0);
        let kanal = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * d).round() as u8;
        Tsvet {
            r: kanal(self.r, drugoy.r),
            g: kanal(self.g, drugoy.g),
            b: kanal(self.b, drugoy.b),
            a: self.a + (drugoy.a - self.a) * d,
        }
    }
}

/// Картинка из `assets/arcades` и как её положить на холст. Высоту задаёт сама
/// картинка, поэтому случайно сплющить её нельзя: только нарочно, через `k`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kartinka<'a> {
    /// Путь к файлу от папки `assets/arcades`.
    pub kod: &'a str,
    /// Точка холста, куда ложится точка опоры картинки.
    pub x: f32,
    pub y: f32,
    /// Ширина целой картинки до растяжения.
    pub shirina: f32,
    /// Точка опоры в долях картинки: (0.5, 0.5) это середина, (0.5, 1) это низ.
    /// Вокруг неё картинка поворачивается и растягивается.
    pub opora: (f32, f32),
    /// Растяжение по ширине и по высоте. Меньше нуля: зеркально.
    pub k: (f32, f32),
    /// Поворот по часовой стрелке в радианах.
    pub ugol: f32,
    /// На этот цвет умножается цвет картинки, его `a` это непрозрачность.
    pub tsvet: Tsvet,
    /// Часть картинки в долях: левый край, верх, ширина, высота.
    pub kusok: [f32; 4],
}

impl<'a> Kartinka<'a> {
    /// Картинка как есть, серединой в точке.
    pub fn nova(kod: &'a str, x: f32, y: f32, shirina: f32) -> Self {
        Kartinka {
            kod,
            x,
            y,
            shirina,
            opora: (0.5, 0.5),
            k: (1.0, 1.0),
            ugol: 0.0,
            tsvet: BELYY,
            kusok: [0.0, 0.0, 1.0, 1.0],
        }
    }

    /// Фон на весь холст.
    pub fn fon(kod: &'a str) -> Self {
        Kartinka::nova(kod, 960.0, 540.0, 1920.0)
    }

    pub fn opora(self, x: f32, y: f32) -> Self {
        Kartinka {
            opora: (x, y),
            ..self
        }
    }

    pub fn k(self, x: f32, y: f32) -> Self {
        Kartinka { k: (x, y), ..self }
    }

    pub fn ugol(self, ugol: f32) -> Self {
        Kartinka { ugol, ..self }
    }

    pub fn vidimost(self, a: f32) -> Self {
        Kartinka {
            tsvet: self.tsvet.s_prozrachnostyu(a),
            ..self
        }
    }

    /// Цвет, на который умножается картинка; непрозрачность тоже из него.
    pub fn tsvet(self, tsvet: Tsvet) -> Self {
        Kartinka { tsvet, ..self }
    }

    pub fn kusok(self, kusok: [f32; 4]) -> Self {
        Kartinka { kusok, ..self }
    }

    /// Углы картинки на холсте по часовой стрелке с левого верхнего, если её
    /// высота относится к ширине как `vysota_k_shirine`.
    pub fn ugly(&self, vysota_k_shirine: f32) -> [(f32, f32); 4] {
        let (w, h) = (
            self.shirina * self.kusok[2] * self.k.0,
            self.shirina * vysota_k_shirine * self.kusok[3] * self.k.1,
        );
        let (s, c) = self.ugol.sin_cos();
        [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(u, v)| {
            let (dx, dy) = ((u - self.opora.0) * w, (v - self.opora.1) * h);
            (self.x + dx * c - dy * s, self.y + dx * s + dy * c)
        })
    }
}

/// Герой игры в одном из своих движений.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kukla<'a> {
    /// Герой или его поза: имя из `resursy::kukly`.
    pub geroy: &'a str,
    pub dvizhenie: &'a str,
    /// Сколько секунд идёт движение.
    pub vremya: f32,
    /// Точка холста между ступнями героя.
    pub x: f32,
    pub y: f32,
    /// Размер: при 1 герой ростом около 470 точек.
    pub k: f32,
    /// Смотрит в другую сторону.
    pub zerkalno: bool,
    pub vidimost: f32,
}

/// То, на чём рисует сцена. Порядок вызовов это порядок слоёв: позже значит выше.
pub trait Holst {
    /// Ровный цвет: темнота поверх сцены, пустой экран.
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, tsvet: Tsvet);
    fn kartinka(&mut self, k: &Kartinka);
    /// Та же картинка, но цвет в каждом углу свой и плавно меняется между ними: так
    /// нарисованы туман на стекле и налёт на меди. Углы по часовой стрелке с левого
    /// верхнего.
    fn kartinka_po_uglam(&mut self, k: &Kartinka, tsveta: &[Tsvet; 4]);
    fn kukla(&mut self, k: &Kukla);
}

/// Часть холста: точка (0, 0) рисунка ложится в (`x`, `y`), размеры умножаются
/// на `k`. Так один и тот же рисунок идёт и в сцену, и на плитку меню.
pub struct Chast<'a> {
    pub h: &'a mut dyn Holst,
    pub x: f32,
    pub y: f32,
    pub k: f32,
}

impl Chast<'_> {
    fn sdvinut<'k>(&self, k: &Kartinka<'k>) -> Kartinka<'k> {
        Kartinka {
            x: self.x + k.x * self.k,
            y: self.y + k.y * self.k,
            shirina: k.shirina * self.k,
            ..*k
        }
    }
}

impl Holst for Chast<'_> {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, tsvet: Tsvet) {
        let k = self.k;
        self.h
            .pryamougolnik(self.x + x * k, self.y + y * k, w * k, h * k, tsvet);
    }
    fn kartinka(&mut self, k: &Kartinka) {
        self.h.kartinka(&self.sdvinut(k));
    }
    fn kartinka_po_uglam(&mut self, k: &Kartinka, tsveta: &[Tsvet; 4]) {
        self.h.kartinka_po_uglam(&self.sdvinut(k), tsveta);
    }
    fn kukla(&mut self, k: &Kukla) {
        self.h.kukla(&Kukla {
            x: self.x + k.x * self.k,
            y: self.y + k.y * self.k,
            k: k.k * self.k,
            ..*k
        });
    }
}
