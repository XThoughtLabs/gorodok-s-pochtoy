//! Заставка «Письма в тележку»: пока игра загружается, голубь ввозит тележку, дома
//! вырастают один за другим, жители бросают письма, и из писем складывается название.
//!
//! Время считается в долях музыки: 128 долей в минуту, 16 долей вступления (7,5 с), потом
//! песенка. [`Show`] ведёт это время и решает, когда что начинается; [`draw`] рисует один
//! кадр и ничего не меняет. Файлы читает и звук включает оболочка.
//!
//! Движения и числа утверждены по видео. Если картинка дома или жителя опаздывает, тележка
//! ждёт, а всё следующее сдвигается на целое число долей, чтобы остаться в ритме.

use gorodok_core::town;
use kit::gfx::{colors, Painter, PuppetSprite, WHOLE};
use kit::puppet::{Affine, Pose};
use macroquad::color::Color;
use macroquad::texture::Texture2D;
use std::f32::consts::{PI, TAU};

const BEATS_PER_SECOND: f64 = 128.0 / 60.0;
/// Жителей шесть, в порядке `Resident::ALL`.
pub const HOMES: usize = 6;

// Расписание в долях.
/// Тележка въезжает и останавливается под погрузку.
const CART_IN: f32 = 6.5;
/// Первый житель бросает письмо; остальные следом, по одному на долю.
const FIRST_THROW: f32 = 4.0;
/// Письмо летит одну долю.
const FLIGHT: f32 = 1.0;
/// За сколько долей до броска вырастает дом: раньше картинки дома и жителя не нужны.
const HOUSE_LEAD: f32 = 0.95;
/// Полная тележка трогается.
const CART_GO: f32 = 10.6;
/// Камешек: тележка подпрыгивает, письма взлетают.
const BUMP: f32 = 12.0;
/// Название готово, начинается песенка.
const FINALE: f32 = 16.0;
/// Появляется кнопка «играть».
const BUTTON: f32 = 16.5;
/// Через столько долей после названия на экране уже ничего не движется.
const STILL: f32 = 8.0;
/// Во сколько раз быстрее идёт пропущенная заставка.
const HURRY: f64 = 8.0;

/// Картинки заставки. После ухода на площадь их можно убрать из памяти.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pic {
    Sky,
    Hills,
    HillsMask,
    Meadow,
    MeadowMask,
    Glow,
    Ray,
    Sun,
    CloudShade,
    Cloud,
    Shadow,
    Disc,
    Confetti,
    Stone,
    CartEmpty,
    CartThird,
    CartTwoThirds,
    CartFull,
    Wheel,
    Hub,
    Envelope,
    Star,
    Stamps,
    Button,
}

impl Pic {
    const ALL: [Pic; 24] = [
        Pic::Sky,
        Pic::Hills,
        Pic::HillsMask,
        Pic::Meadow,
        Pic::MeadowMask,
        Pic::Glow,
        Pic::Ray,
        Pic::Sun,
        Pic::CloudShade,
        Pic::Cloud,
        Pic::Shadow,
        Pic::Disc,
        Pic::Confetti,
        Pic::Stone,
        Pic::CartEmpty,
        Pic::CartThird,
        Pic::CartTwoThirds,
        Pic::CartFull,
        Pic::Wheel,
        Pic::Hub,
        Pic::Envelope,
        Pic::Star,
        Pic::Stamps,
        Pic::Button,
    ];

    /// Код в списке файлов игры.
    fn code(self) -> &'static str {
        match self {
            Pic::Sky => "zst-nebo",
            Pic::Hills => "zst-holmy",
            Pic::HillsMask => "zst-holmy-maska",
            Pic::Meadow => "zst-lug",
            Pic::MeadowMask => "zst-lug-maska",
            Pic::Glow => "zst-siyanie",
            Pic::Ray => "zst-luch",
            Pic::Sun => "zst-solntse",
            Pic::CloudShade => "zst-oblako-ten",
            Pic::Cloud => "zst-oblako",
            Pic::Shadow => "zst-ten",
            Pic::Disc => "zst-krug",
            Pic::Confetti => "zst-konfetti",
            Pic::Stone => "zst-kamen",
            Pic::CartEmpty => "zst-telezhka-pusto",
            Pic::CartThird => "zst-telezhka-tret",
            Pic::CartTwoThirds => "zst-telezhka-dve-treti",
            Pic::CartFull => "zst-telezhka-polno",
            Pic::Wheel => "zst-koleso",
            Pic::Hub => "zst-stupitsa",
            Pic::Envelope => "zst-konvert",
            Pic::Star => "zst-zvezda",
            Pic::Stamps => "zst-marki",
            Pic::Button => "zst-knopka",
        }
    }
}

/// Загруженные картинки заставки, в порядке `Pic::ALL`.
pub struct Pictures(Vec<Texture2D>);

impl Pictures {
    /// Собирает картинки по одной. `get` читает картинку по коду и между ними может
    /// показать кадр.
    pub async fn load(
        mut get: impl AsyncFnMut(&'static str) -> Result<Texture2D, String>,
    ) -> Result<Pictures, String> {
        let mut all = Vec::with_capacity(Pic::ALL.len());
        for pic in Pic::ALL {
            all.push(get(pic.code()).await?);
        }
        Ok(Pictures(all))
    }
}

/// Дом и его житель. Пока хоть одной их картинки нет, дом не вырастает.
#[derive(Clone, Copy)]
pub struct Home<'a> {
    pub house: &'a Texture2D,
    pub who: &'a PuppetSprite,
}

/// Кто участвует в заставке. Голубь нужен с первого кадра, жители появляются по мере
/// загрузки, в порядке `Resident::ALL`.
pub struct Cast<'a> {
    pub pigeon: &'a PuppetSprite,
    pub homes: [Option<Home<'a>>; HOMES],
}

impl Cast<'_> {
    pub fn ready(&self) -> [bool; HOMES] {
        self.homes.map(|h| h.is_some())
    }
}

/// Ход заставки.
pub struct Show {
    /// Доли музыки от начала.
    beat: f64,
    /// На какой доле житель бросает письмо. `None`: его картинок ещё нет.
    throws: [Option<f32>; HOMES],
    /// Когда появляется кнопка, в долях [`Show::story`].
    button: Option<f32>,
    loaded: bool,
    hurry: bool,
    /// Сколько долей уже звучит песенка.
    song: Option<f64>,
}

impl Show {
    /// Заставка с начала. Мелодия начала включается в тот же миг.
    pub fn new() -> Show {
        Show {
            beat: 0.0,
            throws: [None; HOMES],
            button: None,
            loaded: false,
            hurry: false,
            song: None,
        }
    }

    /// Готовое название с кнопкой: для возвращения на заставку с площади.
    pub fn finished() -> Show {
        Show {
            beat: FINALE as f64,
            throws: std::array::from_fn(|i| Some(FIRST_THROW + i as f32)),
            button: Some(BUTTON),
            loaded: true,
            hurry: false,
            song: None,
        }
    }

    /// То же, когда всё уже улеглось: блёстки погасли, кнопка выросла.
    pub fn still() -> Show {
        Show {
            beat: (FINALE + STILL) as f64,
            ..Show::finished()
        }
    }

    /// Прошло `seconds` секунд. Время здесь настоящее, не обрезанное: иначе после долгого
    /// кадра загрузки движения отстанут от музыки. `ready` говорит, чьи дом и кукла
    /// загружены, `loaded`: загружено всё, что нужно площади.
    pub fn tick(&mut self, seconds: f32, ready: [bool; HOMES], loaded: bool) {
        let mut step = seconds.max(0.0) as f64 * BEATS_PER_SECOND;
        if let Some(song) = &mut self.song {
            *song += step;
        }
        if self.hurry {
            // Спешка кончается на готовом названии. Если песенка уже звучит, то на той же
            // части доли, что и у неё: иначе танец пойдёт не в такт.
            let left = (FINALE - self.story()) as f64;
            self.hurry = step * HURRY < left;
            step = if self.hurry {
                step * HURRY
            } else {
                left + self.song.map_or(0.0, f64::fract)
            };
        }
        self.beat += step.max(0.0);
        self.loaded = loaded;

        let now = self.beat();
        let mut earliest = FIRST_THROW;
        for (throw, ready) in self.throws.iter_mut().zip(ready) {
            if throw.is_none() {
                if !ready {
                    break;
                }
                let soonest = now + HOUSE_LEAD;
                *throw = Some(if soonest <= earliest {
                    earliest
                } else {
                    soonest.ceil()
                });
            }
            earliest = throw.map_or(earliest, |t| t + 1.0);
        }
        if loaded && self.button.is_none() && self.throws[HOMES - 1].is_some() {
            self.button = Some(self.story().max(BUTTON));
        }
    }

    /// Пропускает заставку: остаток проходит меньше чем за секунду. Пока игра не
    /// загрузилась, пропускать нечего. Возвращает, принят ли пропуск.
    pub fn skip(&mut self) -> bool {
        let may = self.loaded && self.throws[HOMES - 1].is_some() && self.story() < FINALE;
        self.hurry |= may;
        may
    }

    /// Заставка идёт к концу ускоренно: мелодия начала больше не нужна.
    pub fn hurrying(&self) -> bool {
        self.hurry
    }

    /// Пора включать песенку: вступление сыграно или пропущено.
    pub fn song_due(&self) -> bool {
        !self.hurry && self.beat() >= FINALE
    }

    /// Песенка включена.
    pub fn song_started(&mut self) {
        self.song = Some(0.0);
    }

    /// После паузы песенка началась заново: движения переходят к ближайшей целой доле,
    /// чтобы снова попадать в такт.
    pub fn song_restarted(&mut self) {
        self.song = Some(0.0);
        self.beat = self.beat.ceil();
    }

    /// Кнопка «играть» выросла, её можно нажимать.
    pub fn button_shown(&self) -> bool {
        self.button.is_some_and(|b| self.story() >= b + 0.4)
    }

    /// Доли от начала мелодии.
    fn beat(&self) -> f32 {
        self.beat as f32
    }

    /// Доли по расписанию для всего, что идёт после последнего письма: если жители
    /// опоздали, отстаёт от музыки на целое число долей.
    fn story(&self) -> f32 {
        let last = FIRST_THROW + (HOMES - 1) as f32;
        match self.throws[HOMES - 1] {
            Some(t) => self.beat() - (t - last),
            None => self.beat().min(last - 1.0),
        }
    }

    /// Тележка на доле `beat`; `story` нужна для всего после погрузки.
    fn cart(&self, beat: f32, story: f32) -> Cart {
        const FROM: f32 = -457.0;
        const LOADING: f32 = 633.0;
        const STONE: f32 = 715.0;
        let come = part(beat / CART_IN);
        let go = part((story - CART_GO) / (BUMP - CART_GO));
        let x = mix(FROM, LOADING, ease_out(come, 2.2))
            + (STONE - LOADING) * go * go * (1.6 - 0.6 * go);
        let way = x - FROM;
        let rolling = if come < 1.0 {
            1.0 - smooth((come - 0.8) / 0.2)
        } else if go < 1.0 {
            smooth(go / 0.3)
        } else {
            0.0
        };
        let mut cart = Cart {
            x,
            y: ROAD - (way / 52.0).sin().abs() * 3.4 * rolling,
            turn: CART_TURN + (way / 61.0).sin() * 0.010 * rolling,
            squash: 0.0,
            way,
        };
        let jump = (story - BUMP) / 0.85;
        if jump > 0.0 && jump < 1.0 {
            cart.y -= 62.0 * 4.0 * jump * (1.0 - jump);
            cart.turn -= 0.13 * (PI * jump).sin();
        }
        if jump >= 1.0 {
            let q = (jump - 1.0) * 3.0;
            cart.squash = -0.13 * (-q * 1.7).exp() * (q * 5.2).sin();
        }
        for throw in self.throws.iter().flatten() {
            let q = beat - throw - FLIGHT;
            if q > 0.0 {
                cart.squash -= 0.075 * (-q * 6.0).exp() * (q * 14.0).sin();
            }
        }
        if story > FINALE {
            cart.squash += 0.012 * ((story - FINALE) * TAU / 2.0).sin();
        }
        cart
    }
}

// ---------- математика

fn part(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn smooth(x: f32) -> f32 {
    let x = part(x);
    x * x * (3.0 - 2.0 * x)
}

fn ease_out(x: f32, power: f32) -> f32 {
    1.0 - (1.0 - part(x)).powf(power)
}

/// Пружинка: вырастает с перелётом и успокаивается на единице.
fn spring(x: f32) -> f32 {
    if x <= 0.0 {
        0.0
    } else if x >= 1.0 {
        1.0
    } else {
        1.0 + (-9.0 * x).exp2() * ((x * 8.0 - 0.75) * TAU / 3.0).sin()
    }
}

/// Постоянное «случайное» число от 0 до 1 по номеру: разброс один и тот же в каждом
/// кадре. Считается в f64, потому что в f32 от такого множителя не остаётся точности.
fn scatter(n: usize) -> f32 {
    let s = (n as f64 * 127.1 + 311.7).sin() * 43758.5453;
    (s - s.floor()) as f32
}

/// Произведение матриц слева направо: последняя действует на картинку первой.
fn chain(steps: &[Affine]) -> Affine {
    steps.iter().fold(Affine::IDENTITY, |m, s| m.then_after(*s))
}

fn move_to(x: f32, y: f32) -> Affine {
    Affine::translate(x, y)
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::new(r / 255.0, g / 255.0, b / 255.0, a)
}

fn white(alpha: f32) -> Color {
    Color::new(1.0, 1.0, 1.0, alpha)
}

// ---------- места

/// Дорога, по которой едет тележка.
const ROAD: f32 = 868.0;

struct Place {
    /// Дом: сдвиг от середины холста, низ и размер.
    house: (f32, f32, f32),
    /// Житель: сдвиг от середины холста, низ и рост.
    who: (f32, f32, f32),
    /// Справа житель повёрнут к тележке зеркально.
    right: bool,
}

const fn place(dx: f32, y: f32, size: f32, who: (f32, f32, f32)) -> Place {
    Place {
        house: (dx, y, size),
        who,
        right: dx > 0.0,
    }
}

/// Слева направо, дальние ближе к середине.
const PLACES: [Place; HOMES] = [
    place(-745.0, 792.0, 335.0, (-712.0, 822.0, 258.0)),
    place(-575.0, 752.0, 290.0, (-545.0, 784.0, 224.0)),
    place(-418.0, 720.0, 244.0, (-388.0, 750.0, 192.0)),
    place(418.0, 720.0, 244.0, (388.0, 750.0, 192.0)),
    place(575.0, 752.0, 290.0, (545.0, 784.0, 224.0)),
    place(745.0, 792.0, 335.0, (712.0, 822.0, 258.0)),
];
/// Порядок рисования: дальние раньше.
const FAR_TO_NEAR: [usize; HOMES] = [2, 3, 1, 4, 0, 5];

/// Где тележка и как она наклонена.
#[derive(Clone, Copy)]
struct Cart {
    x: f32,
    y: f32,
    turn: f32,
    squash: f32,
    /// Сколько проехала: по этому крутится колесо и шагает голубь.
    way: f32,
}

// Точки на картинке тележки 615×432.
const CART_SCALE: f32 = 0.70;
/// Ручку держат на весу, подпорка не волочится.
const CART_TURN: f32 = -0.075;
const CART_REST: [f32; 2] = [124.0, 426.0];
const CART_HANDLE: [f32; 2] = [560.0, 312.0];
const CART_BODY: [f32; 2] = [215.0, 118.0];

impl Cart {
    fn matrix(&self) -> Affine {
        chain(&[
            move_to(self.x, self.y),
            Affine::rotate(self.turn),
            Affine::scale(
                CART_SCALE * (1.0 - self.squash * 0.6),
                CART_SCALE * (1.0 + self.squash),
            ),
            move_to(-CART_REST[0], -CART_REST[1]),
        ])
    }

    fn point(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        self.matrix().apply(x, y)
    }
}

const STAMPS: usize = 14;
/// Марка с полями под тень и такая же ячейка на общей картинке, 7 в ряду.
const STAMP_BOX: (f32, f32) = (180.0, 208.0);

/// Место марки в названии: середина и наклон.
fn stamp_place(i: usize) -> (f32, f32, f32) {
    let column = (i % 7) as f32;
    let (indent, y) = match i {
        0..=6 => (0.0, 152.0),
        // После «С» пробел: первая марка второй строки отодвинута от остальных.
        7 => (-26.0, 344.0),
        _ => (26.0, 344.0),
    };
    let x = 960.0 + (column - 3.0) * 162.0 + indent;
    let arc = 7.0 * ((x - 960.0) / 560.0 * 1.5).cos();
    (x, y - arc + 6.0, (scatter(i + 3) - 0.5) * 0.11)
}

/// Точка на дуге от `a` до `b` высотой `h`.
fn arc(a: [f32; 2], b: [f32; 2], h: f32, k: f32) -> [f32; 2] {
    [
        mix(a[0], b[0], k),
        mix(a[1], b[1], k) - h * 4.0 * k * (1.0 - k),
    ]
}

// ---------- рисование

/// Рисует кадр заставки. `pressed`: палец лежит на кнопке «играть».
pub fn draw(painter: &mut Painter, art: &Pictures, cast: &Cast, show: &Show, pressed: bool) {
    let visible = painter.view().visible().2;
    let beat = show.beat();
    // Камера чуть отъезжает.
    let zoom = 1.0 + 0.10 * (1.0 - smooth(beat / 11.0));
    let mut stage = Stage {
        painter,
        art,
        show,
        camera: chain(&[
            move_to(960.0, 540.0),
            Affine::scale(zoom, zoom),
            move_to(-960.0, -540.0 - 300.0 * (zoom - 1.0)),
        ]),
        narrow: ((visible / 2.0 - 55.0) / 809.0).min(1.0),
        beat,
        story: show.story(),
        seconds: (show.beat / BEATS_PER_SECOND) as f32,
        dawn: 1.0 - smooth((beat - 0.5) / 7.0),
    };
    stage.sky();
    stage.meadow();
    for i in FAR_TO_NEAR {
        if let Some(home) = cast.homes[i] {
            stage.home(i, home);
        }
    }
    stage.stone();
    let cart = show.cart(stage.beat, stage.story);
    stage.cart(&cart);
    stage.pigeon(cast.pigeon, &cart);
    stage.letters(cast, &cart);
    stage.confetti();
    stage.name();
    stage.button(pressed);
    // Из темноты.
    let dark = 1.0 - smooth(stage.seconds / 0.55);
    if dark > 0.0 {
        painter.cover(rgba(24.0, 16.0, 44.0, dark));
    }
}

/// Ночная заставка: городок спит, жителей и голубя не видно, ничего не движется и не
/// зовёт. `sky` рисует звёзды и луну за холмами.
pub fn draw_night(
    painter: &mut Painter,
    art: &Pictures,
    cast: &Cast,
    show: &Show,
    pressed: bool,
    sky: impl FnOnce(&mut Painter),
) {
    let visible = painter.view().visible().2;
    let mut stage = Stage {
        painter,
        art,
        show,
        camera: Affine::IDENTITY,
        narrow: ((visible / 2.0 - 55.0) / 809.0).min(1.0),
        beat: show.beat(),
        story: show.story(),
        seconds: 0.0,
        dawn: 0.0,
    };
    stage.painter.set_shade(crate::view::NIGHT);
    let still = Affine::IDENTITY;
    let area = [0.0, -230.0, 1920.0, 900.0];
    stage.put(Pic::Sky, still, area, rgba(150.0, 160.0, 215.0, 1.0));
    sky(stage.painter);
    let hills = [0.0, 170.0, 1920.0, 680.0];
    stage.put(Pic::Hills, still, hills, colors::WHITE);
    stage.meadow();
    for i in FAR_TO_NEAR {
        if let Some(home) = cast.homes[i] {
            stage.house(i, home.house);
        }
    }
    stage.stone();
    stage.cart(&show.cart(show.beat(), show.story()));
    // Название видно, но не светится. Светится одна кнопка: она начинает новый день.
    stage.painter.set_shade(rgba(168.0, 176.0, 222.0, 1.0));
    stage.name();
    stage.painter.set_shade(colors::WHITE);
    if cast.homes.iter().all(Option::is_some) {
        stage.button(pressed);
    }
}

struct Stage<'a> {
    painter: &'a mut Painter,
    art: &'a Pictures,
    show: &'a Show,
    camera: Affine,
    /// На экране 4:3 дома стоят теснее, чтобы крайние жители не уходили за край.
    narrow: f32,
    beat: f32,
    story: f32,
    seconds: f32,
    /// Рассвет: от 1 в начале до 0 днём.
    dawn: f32,
}

impl Stage<'_> {
    /// Картинка в прямоугольнике `[x, y, ширина, высота]` под матрицей `m`.
    fn put(&mut self, pic: Pic, m: Affine, area: [f32; 4], tint: Color) {
        let corners = corners(self.camera.then_after(m), area);
        let texture = &self.art.0[pic as usize];
        self.painter.quad(Some(texture), corners, WHOLE, [tint; 4]);
    }

    /// Картинка размером `w`×`h` серединой в начале координат матрицы `m`.
    fn put_centred(&mut self, pic: Pic, m: Affine, w: f32, h: f32, tint: Color) {
        self.put(pic, m, [-w / 2.0, -h / 2.0, w, h], tint);
    }

    fn shadow(&mut self, x: f32, y: f32, rx: f32, ry: f32, alpha: f32) {
        if alpha > 0.0 {
            let area = [x - rx, y - ry, 2.0 * rx, 2.0 * ry];
            let tint = rgba(50.0, 30.0, 20.0, alpha);
            self.put(Pic::Shadow, Affine::IDENTITY, area, tint);
        }
    }

    /// Заливка, которая меняется сверху вниз: `stops` это высота на холсте и цвет. Выше
    /// первой и ниже последней цвет постоянный. С картинкой красит только её форму.
    fn gradient(&mut self, form: Option<Pic>, [x, y, w, h]: [f32; 4], stops: &[(f32, Color)]) {
        let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
            return;
        };
        let edges = [&[(y, first.1)], stops, &[(y + h, last.1)]].concat();
        for pair in edges.windows(2) {
            let [(top, above), (bottom, below)] = [pair[0], pair[1]];
            if bottom <= top {
                continue;
            }
            self.painter.quad(
                form.map(|p| &self.art.0[p as usize]),
                corners(self.camera, [x, top, w, bottom - top]),
                [0.0, (top - y) / h, 1.0, (bottom - y) / h],
                [above, above, below, below],
            );
        }
    }

    // ---------- небо и луг

    fn sky(&mut self) {
        let still = Affine::IDENTITY;
        let u = self.dawn;
        self.put(Pic::Sky, still, [0.0, -230.0, 1920.0, 900.0], colors::WHITE);
        if u > 0.0 {
            let stops = [
                (0.0, rgba(62.0, 48.0, 128.0, 0.80 * u)),
                (379.5, rgba(196.0, 98.0, 150.0, 0.72 * u)),
                (690.0, rgba(255.0, 176.0, 104.0, 0.86 * u)),
            ];
            self.gradient(None, [0.0, 0.0, 1920.0, 700.0], &stops);
        }

        let sun = move_to(960.0, mix(800.0, 262.0, ease_out(self.beat / 13.0, 2.0)));
        self.put_centred(Pic::Glow, sun, 1280.0, 1280.0, colors::WHITE);
        let rays = 0.10 + 0.22 * smooth((self.beat - 9.0) / 7.0);
        for k in 1..=14 {
            let turn = Affine::rotate(self.seconds * 0.10 + TAU * k as f32 / 14.0);
            let area = [-150.0, -1253.0, 300.0, 1256.0];
            self.put(Pic::Ray, chain(&[sun, turn]), area, white(rays * 1.7));
        }
        self.put_centred(Pic::Sun, sun, 228.0, 228.0, colors::WHITE);

        for (x, y, size, speed) in [
            (300.0, 170.0, 1.05, 9.0),
            (1610.0, 250.0, 1.2, -7.0),
            (1330.0, 84.0, 0.62, 6.0),
            (560.0, 74.0, 0.55, -5.0),
        ] {
            // Уплывшее за край облако возвращается с другой стороны.
            let x: f32 = x + self.seconds * speed;
            self.cloud((x + 200.0).rem_euclid(2320.0) - 200.0, y, size);
        }

        let hills = [0.0, 170.0, 1920.0, 680.0];
        self.put(Pic::Hills, still, hills, colors::WHITE);
        if u > 0.0 {
            let stops = [
                (200.0, rgba(86.0, 52.0, 120.0, 0.46 * u)),
                (760.0, rgba(190.0, 96.0, 110.0, 0.34 * u)),
            ];
            self.gradient(Some(Pic::HillsMask), hills, &stops);
        }
    }

    fn cloud(&mut self, x: f32, y: f32, size: f32) {
        let u = self.dawn;
        let m = chain(&[move_to(x, y), Affine::scale(size, size)]);
        let area = [-160.0, -111.0, 320.0, 164.0];
        let shade = rgba(
            mix(205.0, 235.0, u),
            mix(228.0, 176.0, u),
            mix(248.0, 190.0, u),
            0.93,
        );
        let light = rgba(255.0, mix(255.0, 222.0, u), mix(255.0, 214.0, u), 0.93);
        self.put(Pic::CloudShade, m, area, shade);
        self.put(Pic::Cloud, m, area, light);
    }

    fn meadow(&mut self) {
        let area = [0.0, 640.0, 1920.0, 440.0];
        self.put(Pic::Meadow, Affine::IDENTITY, area, colors::WHITE);
        let u = self.dawn;
        if u > 0.0 {
            let stops = [
                (680.0, rgba(170.0, 84.0, 120.0, 0.32 * u)),
                (1080.0, rgba(40.0, 36.0, 112.0, 0.46 * u)),
            ];
            self.gradient(Some(Pic::MeadowMask), area, &stops);
        }
    }

    // ---------- дома и жители

    fn home(&mut self, i: usize, home: Home) {
        let Some(throw) = self.show.throws[i] else {
            return;
        };
        let beat = self.beat;
        self.house(i, home.house);

        let Some((pose, m, up)) = self.resident(i, home.who, throw, beat) else {
            return;
        };
        let (dx, y, tall) = PLACES[i].who;
        let x = 960.0 + dx * self.narrow;
        self.shadow(x, y, tall * 0.36, tall * 0.05, 0.34 * part(up));
        let m = self.camera.then_after(m);
        self.painter.posed(home.who, &pose, &m, colors::WHITE);
    }

    fn house(&mut self, i: usize, house: &Texture2D) {
        let Some(throw) = self.show.throws[i] else {
            return;
        };
        let beat = self.beat;
        let grown = (beat - throw + HOUSE_LEAD) / 1.5;
        if grown <= 0.0 {
            return;
        }
        let (dx, y, size) = PLACES[i].house;
        let x = 960.0 + dx * self.narrow;
        let dance = if self.story > FINALE {
            0.012 * ((self.story - FINALE) * TAU / 2.0 + i as f32).sin()
        } else {
            0.0
        };
        self.shadow(
            x,
            y - 6.0,
            size * 0.52,
            size * 0.07,
            0.30 * part(grown * 3.0),
        );
        let (w, h) = (house.width(), house.height());
        let (k, s) = (size / w.max(h), spring(grown));
        let m = chain(&[
            self.camera,
            move_to(x, y),
            Affine::scale(
                k * mix(1.25, 1.0, part(s)) * (1.0 - dance),
                k * s * (1.0 + dance),
            ),
        ]);
        self.painter.quad(
            Some(house),
            corners(m, [-w / 2.0, -h, w, h]),
            WHOLE,
            [colors::WHITE; 4],
        );
        self.dust(x, y, (beat - throw + 0.75) / 1.1, size * 0.5, i);
    }

    /// Поза жителя, его место на холсте и насколько он вырос. `None`: ещё не вышел.
    fn resident<'s>(
        &self,
        i: usize,
        who: &'s PuppetSprite,
        throw: f32,
        beat: f32,
    ) -> Option<(Pose<'s>, Affine, f32)> {
        let grown = (beat - throw + 0.55) / 1.2;
        if grown <= 0.0 {
            return None;
        }
        let puppet = &who.puppet;
        let since = beat - throw;
        let throwing = since < 1.4;
        let mut pose = if throwing {
            puppet.pose("mashet", since * 6.0 + 1.0)
        } else if self.story < BUMP {
            puppet.pose("dyshit-morgaet", since * 6.0 + i as f32 * 5.0)
        } else {
            puppet.pose("raduetsya", (self.story - BUMP) * 6.0)
        }?;
        if throwing {
            // Замах, бросок, рука возвращается.
            if let Some(arm) = puppet.slot_mut(&mut pose, "arm_l") {
                let swing = mix(0.0, arm.rot + 22.0, smooth((since + 0.5) / 0.45));
                let thrown = mix(swing, arm.rot - 34.0, smooth(since / 0.22));
                arm.rot = mix(thrown, 0.0, smooth((since - 0.7) / 0.7));
            }
            pose.face = "raduetsya";
        }
        if self.story > BUMP && self.story < FINALE {
            // Все смотрят вверх, на летящие письма.
            if let Some(head) = puppet.slot_mut(&mut pose, "head") {
                head.rot += 7.0;
            }
        }
        let (dx, y, tall) = PLACES[i].who;
        let k = tall / puppet.data().bounds[3];
        let up = spring(grown);
        let wide = k * mix(1.3, 1.0, part(up));
        let m = stand(
            who,
            960.0 + dx * self.narrow,
            y,
            if PLACES[i].right { -wide } else { wide },
            k * up,
        );
        Some((pose, m, up))
    }

    /// Где ладонь жителя.
    fn hand(&self, i: usize, who: &PuppetSprite, throw: f32, beat: f32) -> Option<[f32; 2]> {
        let (pose, m, _) = self.resident(i, who, throw, beat)?;
        who.puppet.point_of("arm_l", [0.8, 0.92], &pose, &m)
    }

    /// Облачко пыли под новым домом.
    fn dust(&mut self, x: f32, y: f32, u: f32, r: f32, seed: usize) {
        if u <= 0.0 || u >= 1.0 {
            return;
        }
        let far = ease_out(u, 3.0);
        for k in 0..9 {
            let a = (k as f32 / 8.0 - 0.5) * 2.0;
            let size = (10.0 + 13.0 * scatter(k + seed * 9)) * (1.0 - 0.5 * u);
            let at = move_to(
                x + a * r * (0.7 + 0.55 * far),
                y - 8.0 - 26.0 * far * (1.0 - a * a) * scatter(k + 40),
            );
            let alpha = 0.75 * (1.0 - u);
            let tint = if k % 2 == 1 {
                rgba(255.0, 246.0, 224.0, alpha)
            } else {
                rgba(241.0, 223.0, 187.0, alpha)
            };
            // На картинке круг радиусом 15 из 16.
            let box_size = 2.0 * size * 16.0 / 15.0;
            self.put_centred(Pic::Disc, at, box_size, box_size, tint);
        }
    }

    /// Звёздочки в стороны.
    fn sparks(&mut self, [x, y]: [f32; 2], u: f32, r: f32, count: usize, seed: usize) {
        if u <= 0.0 || u >= 1.0 {
            return;
        }
        let far = r * ease_out(u, 3.0);
        for k in 0..count {
            let a = TAU * (k as f32 + scatter(seed + k) * 0.7) / count as f32 - PI / 2.0;
            let size = (0.075 + 0.05 * scatter(seed + k + 9)) * (1.0 - u * u);
            let m = chain(&[
                move_to(x + a.cos() * far, y + a.sin() * far + 40.0 * u * u),
                Affine::rotate(u * 3.0 + k as f32),
            ]);
            self.put_centred(Pic::Star, m, 362.0 * size, 348.0 * size, colors::WHITE);
        }
    }

    // ---------- тележка и голубь

    fn stone(&mut self) {
        let (x, y) = (792.0, ROAD + 6.0);
        self.shadow(x + 4.0, y, 44.0, 8.0, 0.4);
        let area = [x - 40.0, y - 32.0, 80.0, 40.0];
        self.put(Pic::Stone, Affine::IDENTITY, area, colors::WHITE);
    }

    fn cart(&mut self, cart: &Cart) {
        let landed = |t: &&f32| self.beat >= **t + FLIGHT;
        let letters = self.show.throws.iter().flatten().filter(landed).count();
        let look = match letters {
            // Часть писем улетела и стала названием.
            _ if self.story >= BUMP + 0.12 => Pic::CartTwoThirds,
            0 => Pic::CartEmpty,
            1..=2 => Pic::CartThird,
            3..=5 => Pic::CartTwoThirds,
            _ => Pic::CartFull,
        };
        let low = 1.0 - part((ROAD - cart.y) / 130.0);
        self.shadow(cart.x + 69.0, ROAD + 2.0, 205.0, 17.0, 0.34 * low);
        let m = cart.matrix();
        self.put(look, m, [0.0, 0.0, 615.0, 432.0], colors::WHITE);
        // Колесо видно чуть сбоку: сначала поворот, потом сжатие в овал.
        let wheel = chain(&[
            m,
            move_to(123.8, 322.0),
            Affine::scale(79.9 / 112.0, 98.9 / 115.0),
            Affine::rotate(cart.way / 66.0),
        ]);
        self.put_centred(Pic::Wheel, wheel, 225.0, 230.0, colors::WHITE);
        let hub = chain(&[m, move_to(119.7, 324.4)]);
        self.put_centred(Pic::Hub, hub, 61.0, 68.0, colors::WHITE);
    }

    /// Голубь тянет тележку за ручку, потом машет.
    fn pigeon(&mut self, pigeon: &PuppetSprite, cart: &Cart) {
        const SCALE: f32 = 0.76;
        let (beat, story) = (self.beat, self.story);
        let puppet = &pigeon.puppet;
        // Ручка ровно едущей тележки: на кочке голубь подпрыгивает сам.
        let level = Cart {
            y: ROAD,
            turn: CART_TURN,
            squash: 0.0,
            ..*cart
        };
        let x = level.point(CART_HANDLE)[0] + 153.0 * SCALE;
        let mut y = ROAD + 6.0;

        let going = smooth((story - CART_GO) / 0.4);
        let pose = if story < BUMP {
            // Шаг и ожидание плавно переходят друг в друга.
            let walk = (1.0 - smooth((beat - CART_IN + 0.5) / 0.5) + going).min(1.0);
            let wait = puppet.pose("dyshit-morgaet", (beat - 6.0) * 6.0);
            let step = puppet.pose("idyot", cart.way / 21.0);
            wait.zip(step).map(|(a, b)| Pose::mix(&a, &b, walk))
        } else if story < FINALE {
            puppet.pose("dyshit-morgaet", (beat - 6.5) * 6.0)
        } else {
            puppet.pose("mashet", (story - FINALE) * 6.0)
        };
        let Some(mut pose) = pose else { return };
        let mut turn = |slot: &str, change: &dyn Fn(f32) -> f32| {
            if let Some(s) = puppet.slot_mut(&mut pose, slot) {
                s.rot = change(s.rot);
            }
        };
        let mut glad = false;
        if story < BUMP {
            turn("arm_r", &|_| -6.0);
            glad = story > 9.95;
            if beat >= CART_IN {
                // Ждёт и оглядывается на жителей.
                let look = 4.0 * ((beat - 6.5) * TAU / 4.0).sin() * (1.0 - going);
                turn("head", &|r| r + look);
            }
        } else if story < FINALE {
            // Ух ты: подпрыгнул и смотрит вверх, как летят письма.
            glad = true;
            let jump = part((story - BUMP - 0.1) / 0.8);
            y -= 46.0 * 4.0 * jump * (1.0 - jump);
            let up = smooth((story - 12.0) / 0.5) * (1.0 - smooth((story - 15.5) / 0.5));
            turn("head", &|r| r + 9.0 * up);
            turn("arm_l", &|r| r + 62.0 * up);
            turn("arm_r", &|_| -6.0 - 40.0 * up);
            turn("tail", &|r| r + 6.0 * up);
            // Рука уже идёт туда, откуда начнёт махать.
            let wave = smooth((story - 15.6) / 0.4);
            turn("arm_l", &|r| mix(r, 122.0, wave));
        }
        if glad {
            pose.face = "raduetsya";
        }
        let low = 1.0 - part((ROAD + 6.0 - y) / 130.0);
        self.shadow(x, ROAD + 6.0, 105.0, 13.0, 0.34 * low);
        let m = self.camera.then_after(stand(pigeon, x, y, SCALE, SCALE));
        self.painter.posed(pigeon, &pose, &m, colors::WHITE);
    }

    // ---------- письма и название

    fn envelope(&mut self, m: Affine, size: f32) {
        let (w, h) = (150.0 * size, 104.0 * size);
        self.put_centred(Pic::Envelope, m, w, h, colors::WHITE);
    }

    /// Письма в руках, в полёте и искры там, где письмо легло.
    fn letters(&mut self, cast: &Cast, cart: &Cart) {
        for (i, home) in cast.homes.iter().enumerate() {
            let (Some(home), Some(throw)) = (home, self.show.throws[i]) else {
                continue;
            };
            let u = (self.beat - throw) / FLIGHT;
            let lean = if PLACES[i].right { 0.3 } else { -0.3 };
            let size = 0.52 * PLACES[i].who.2 / 262.0;
            if u < 0.0 && self.beat > throw - 0.5 {
                if let Some([x, y]) = self.hand(i, home.who, throw, self.beat) {
                    let m = chain(&[move_to(x, y), Affine::rotate(lean)]);
                    self.envelope(m, size * smooth((self.beat - throw + 0.5) / 0.25));
                }
            }
            if (0.0..1.0).contains(&u) {
                if let Some(from) = self.hand(i, home.who, throw, throw) {
                    let to = self.show.cart(throw + FLIGHT, 0.0).point(CART_BODY);
                    let high = 120.0 + (from[0] - to[0]).abs() * 0.22;
                    let [x, y] = arc(from, [to[0], to[1] + 16.0], high, u);
                    let spin = if PLACES[i].right { -u } else { u } * TAU;
                    let m = chain(&[move_to(x, y), Affine::rotate(spin + lean)]);
                    self.envelope(m, mix(size, 0.56, u));
                }
            }
            let body = cart.point(CART_BODY);
            self.sparks(body, (u - 1.0) / 1.1, 105.0, 7, i * 13);
        }
    }

    /// Письма взлетают и становятся марками с буквами названия.
    fn name(&mut self) {
        let story = self.story;
        if story < BUMP {
            return;
        }
        let late = self.beat - story;
        let start = self
            .show
            .cart(BUMP + 0.15 + late, BUMP + 0.15)
            .point(CART_BODY);
        for i in 0..STAMPS {
            let lands = 12.5 + i as f32 * 0.25;
            let leaves = if i < 2 {
                12.05 + i as f32 * 0.06
            } else {
                lands - 0.95 + 0.1 * scatter(i)
            };
            let u = (story - leaves) / (lands - leaves);
            if u <= 0.0 {
                continue;
            }
            let (x, y, lean) = stamp_place(i);
            if u < 1.0 {
                let e = ease_out(u, 1.6);
                let from = [start[0] + (scatter(i + 50) - 0.5) * 150.0, start[1] - 28.0];
                let at = arc(from, [x, y], 40.0 + 70.0 * scatter(i + 8), e);
                // В конце полёта письмо переворачивается и оказывается маркой.
                let flip = part((u - 0.55) / 0.45);
                let side = (PI * flip).cos();
                let spin = if i % 2 == 1 { 4.0 } else { -4.0 } * (1.0 - e);
                let place = move_to(at[0], at[1]);
                if side > 0.0 {
                    let thin = Affine::scale(side.max(0.04), 1.0);
                    let m = chain(&[place, Affine::rotate(spin), thin]);
                    self.envelope(m, mix(0.5, 1.0, e));
                } else {
                    let grow = mix(0.7, 1.0, flip);
                    let thin = Affine::scale((-side).max(0.04) * grow, grow);
                    self.stamp(i, chain(&[place, Affine::rotate(spin + lean), thin]));
                }
                continue;
            }
            // Встала на место и пружинит.
            let q = story - lands;
            let size = 1.0 + 0.24 * (-q * 4.2).exp() * (q * 9.0).cos();
            let (mut top, mut lean) = (y, lean + 0.10 * (-q * 3.0).exp() * (q * 11.0).sin());
            // Волна по готовому названию.
            let row = if i > 6 { 0.15 } else { 0.0 };
            let v = story - FINALE - (i % 7) as f32 * 0.10 - row;
            if v > 0.0 {
                let j = part(v / 0.7);
                top += 4.0 * (v * TAU / 4.0).sin() * smooth(v - 0.7) - 34.0 * 4.0 * j * (1.0 - j);
                lean += 0.012 * (v * TAU / 4.0 + i as f32).sin();
            }
            self.sparks([x, y], q / 1.2, 125.0, 6, i * 7 + 100);
            let m = [
                move_to(x, top),
                Affine::rotate(lean),
                Affine::scale(size, size),
            ];
            self.stamp(i, chain(&m));
        }
    }

    fn stamp(&mut self, i: usize, m: Affine) {
        let (w, h) = STAMP_BOX;
        let (column, row) = ((i % 7) as f32, (i / 7) as f32);
        self.painter.quad(
            Some(&self.art.0[Pic::Stamps as usize]),
            corners(self.camera.then_after(m), [-w / 2.0, -h / 2.0, w, h]),
            [
                column / 7.0,
                row / 2.0,
                (column + 1.0) / 7.0,
                (row + 1.0) / 2.0,
            ],
            [colors::WHITE; 4],
        );
    }

    fn confetti(&mut self) {
        const PAINTS: [(f32, f32, f32); 5] = [
            (216.0, 64.0, 47.0),
            (233.0, 138.0, 21.0),
            (63.0, 154.0, 69.0),
            (47.0, 116.0, 201.0),
            (138.0, 79.0, 181.0),
        ];
        const LASTS: f32 = 3.6;
        let t = (self.story - FINALE) / BEATS_PER_SECOND as f32;
        if t <= 0.0 || t > LASTS {
            return;
        }
        let slow = 1.0 - (-t * 1.5).exp();
        for i in 0..84 {
            let n = i as f32;
            let side = if i % 2 == 1 { 1.0 } else { -1.0 };
            let a = scatter(i) * 0.75 + 0.22;
            let v = (720.0 + 620.0 * scatter(i + 200)) * slow;
            let m = chain(&[
                move_to(
                    960.0 + side * (905.0 - a.sin() * v * 0.62) + 24.0 * (t * 4.0 + n).sin(),
                    690.0 - a.cos() * v * 0.75 + 150.0 * t * t,
                ),
                Affine::rotate(t * 5.0 * (scatter(i + 5) - 0.5) + n),
                Affine::scale(1.0, (t * 7.0 + n).cos()),
            ]);
            let (r, g, b) = PAINTS[i % 5];
            let tint = rgba(r, g, b, part((LASTS - t) / 0.8));
            self.put_centred(Pic::Confetti, m, 21.0, 15.0, tint);
        }
    }

    fn button(&mut self, pressed: bool) {
        let Some(from) = self.show.button else {
            return;
        };
        let u = (self.story - from) / 1.6;
        if u <= 0.0 {
            return;
        }
        // Дышит в такт песенке, под пальцем уменьшается.
        let breath = if u > 1.0 {
            0.045 * ((self.story - FINALE) * TAU / 2.0).sin().max(0.0)
        } else {
            0.0
        };
        let size = spring(u) * (1.0 + breath) * if pressed { 0.93 } else { 1.0 };
        let (x, y, r) = town::PLAY_BUTTON;
        let (x, y, r) = (x as f32, y as f32, r as f32);
        self.shadow(x, y + 94.0, 112.0 * part(size), 15.0, 0.4);
        // На картинке вокруг круга радиусом 98 есть прозрачный край: всего 102.
        let side = 2.0 * r * 102.0 / 98.0 * size;
        self.put_centred(Pic::Button, move_to(x, y), side, side, colors::WHITE);
    }
}

/// Прямоугольник `[x, y, ширина, высота]` под матрицей: углы по часовой стрелке.
fn corners(m: Affine, [x, y, w, h]: [f32; 4]) -> [[f32; 2]; 4] {
    [
        m.apply(x, y),
        m.apply(x + w, y),
        m.apply(x + w, y + h),
        m.apply(x, y + h),
    ]
}

/// Ставит куклу ступнями в точку (x, y) с растяжением по каждой оси.
fn stand(who: &PuppetSprite, x: f32, y: f32, sx: f32, sy: f32) -> Affine {
    let [ax, ay] = who.puppet.data().anchor;
    chain(&[move_to(x, y), Affine::scale(sx, sy), move_to(-ax, -ay)])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [bool; HOMES] = [true; HOMES];
    const NONE: [bool; HOMES] = [false; HOMES];
    const FRAME: f32 = 1.0 / 60.0;

    fn throws(show: &Show) -> Vec<f32> {
        show.throws.iter().flatten().copied().collect()
    }

    #[test]
    fn quick_loading_keeps_the_approved_schedule() {
        let mut show = Show::new();
        show.tick(FRAME, ALL, true);
        assert_eq!(throws(&show), [4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        assert_eq!(show.button, Some(BUTTON));
        assert_eq!(show.story(), show.beat());
    }

    #[test]
    fn late_house_waits_for_its_picture_and_keeps_the_rhythm() {
        let mut show = Show::new();
        let two = [true, true, false, false, false, false];
        while show.beat() < 7.3 {
            show.tick(FRAME, two, false);
        }
        assert_eq!(throws(&show), [4.0, 5.0], "без картинки дом не вырастает");
        let loaded_at = show.beat();
        show.tick(0.0, ALL, false);
        assert_eq!(throws(&show), [4.0, 5.0, 9.0, 10.0, 11.0, 12.0]);
        assert!(show.throws[2].unwrap() - HOUSE_LEAD >= loaded_at);
        // Всё после писем сдвинулось на целые доли.
        assert_eq!(show.beat() - show.story(), 3.0);
        assert!(show.button.is_none(), "площадь ещё не загружена");
    }

    #[test]
    fn a_house_that_loads_out_of_turn_waits_for_the_previous_one() {
        let mut show = Show::new();
        show.tick(FRAME, [false, true, true, true, true, true], false);
        assert!(throws(&show).is_empty());
    }

    #[test]
    fn button_waits_until_everything_is_loaded() {
        let mut show = Show::new();
        for _ in 0..60 * 12 {
            show.tick(FRAME, ALL, false);
        }
        assert!(show.story() > BUTTON && !show.button_shown());
        let now = show.story();
        show.tick(0.0, ALL, true);
        assert_eq!(
            show.button,
            Some(now),
            "вырастает с этого мига, а не рывком"
        );
        show.tick(0.5, ALL, true);
        assert!(show.button_shown());
    }

    #[test]
    fn song_starts_seven_and_a_half_seconds_after_the_beginning() {
        let mut show = Show::new();
        show.tick(7.49, NONE, false);
        assert!(!show.song_due());
        show.tick(0.02, NONE, false);
        assert!(show.song_due(), "песенка не ждёт опоздавших");
    }

    #[test]
    fn skip_is_refused_while_loading_and_then_ends_on_the_ready_name() {
        let mut show = Show::new();
        show.tick(1.0, ALL, false);
        assert!(!show.skip());
        show.tick(FRAME, ALL, true);
        assert!(show.skip() && show.hurrying() && !show.song_due());
        let mut seconds = 0.0;
        while show.hurrying() {
            show.tick(FRAME, ALL, true);
            seconds += FRAME;
        }
        assert!(seconds < 1.0, "{seconds}");
        assert!((show.story() - FINALE).abs() < 1e-3);
        assert!(show.song_due());
        assert!(!show.skip(), "второй раз пропускать нечего");
        show.tick(0.5, ALL, true);
        assert!(show.button_shown());
        assert!(show.story() < FINALE + 1.1, "дальше обычный ход");
    }

    /// Насколько танец расходится с песенкой, в долях.
    fn out_of_step(show: &Show) -> f64 {
        let apart = (show.story() as f64 - show.song.unwrap()).fract().abs();
        apart.min(1.0 - apart)
    }

    #[test]
    fn dance_keeps_step_with_a_song_that_began_before_the_skip() {
        // Загрузка длилась 9,3 секунды: песенка звучит, а название ещё не готово.
        let mut show = Show::new();
        for i in 0..558 {
            show.tick(FRAME, [i > 400; HOMES], false);
            if show.song.is_none() && show.song_due() {
                show.song_started();
            }
        }
        show.tick(FRAME, ALL, true);
        assert!(show.story() < FINALE && show.song.is_some());
        assert!(out_of_step(&show) < 0.05);
        assert!(show.skip());
        while show.hurrying() {
            show.tick(FRAME, ALL, true);
        }
        assert!(show.story() >= FINALE && show.story() < FINALE + 1.0);
        assert!(out_of_step(&show) < 0.05, "{}", out_of_step(&show));
    }

    #[test]
    fn dance_keeps_step_with_a_song_that_began_again_after_a_pause() {
        let mut show = Show::finished();
        show.song_started();
        show.tick(1.0, ALL, true);
        let before = show.story();
        show.song_restarted();
        assert!(show.story() >= before && show.story() < before + 1.0);
        show.tick(0.7, ALL, true);
        assert!(out_of_step(&show) < 1e-3);
    }

    #[test]
    fn return_from_the_square_shows_the_ready_name() {
        let mut show = Show::finished();
        assert!(show.song_due() && !show.skip());
        show.tick(0.5, ALL, true);
        assert!(show.button_shown());
    }

    #[test]
    fn unloaded_residents_never_push_the_story_to_the_bump() {
        let mut show = Show::new();
        show.tick(60.0, NONE, false);
        assert!(show.story() < CART_GO);
        let cart = show.cart(show.beat(), show.story());
        assert!((cart.x - 633.0).abs() < 0.01, "тележка ждёт под погрузкой");
    }

    #[test]
    fn residents_and_stamps_stay_on_the_narrowest_screen() {
        // Экран 4:3 показывает холст от 240 до 1680.
        let narrow = (720.0 - 55.0) / 809.0;
        for p in &PLACES {
            let x = 960.0 + p.who.0 * narrow;
            assert!(x > 240.0 + 90.0 && x < 1680.0 - 90.0, "{x}");
        }
        for i in 0..STAMPS {
            let (x, y, _) = stamp_place(i);
            assert!(x - 75.0 > 240.0 && x + 75.0 < 1680.0 && y - 89.0 > 0.0);
        }
    }

    #[test]
    fn every_picture_is_in_the_list_of_files() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let manifest: kit::assets::Manifest =
            serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
        for (i, pic) in Pic::ALL.into_iter().enumerate() {
            assert_eq!(pic as usize, i, "{pic:?} не на своём месте в списке");
            let file = manifest
                .images
                .get(pic.code())
                .unwrap_or_else(|| panic!("нет картинки {}", pic.code()));
            assert!(root.join(file).is_file(), "нет {file}");
        }
    }
}
