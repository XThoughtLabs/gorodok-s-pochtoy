//! Снимки мини-игр без окна и видеокарты: робот играет, кадры ложатся в файлы.
//!
//! `cargo run -p arcades-view --example snimki -- ПАПКА [игра ...]`: по листу из шести
//! кадров на игру. Со словом `--plitki` вместо папки рисует плитки для полки в
//! `assets/arcades/<игра>/plitka.jpg`.

use arcades::mini::robot::Robot;
use arcades::mini::{Faza, Mini, IGRY};
use arcades_view::holst::{Holst, Kartinka, Kukla, Tsvet};
use arcades_view::{mini, resursy};
use contract::rng::Xorshift32;
use contract::{Action, Game, Status};
use image::imageops::FilterType;
use image::{Rgba, RgbaImage};
use kit::puppet::{Placement, Puppet};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Картинка и её уменьшенные вдвое копии: мелкое берётся из мелкой.
type Kopii = Rc<Vec<RgbaImage>>;

#[derive(Default)]
struct Sklad {
    kartinki: HashMap<String, Kopii>,
    kukly: HashMap<String, Rc<Puppet>>,
}

impl Sklad {
    fn kartinka(&mut self, put: &str) -> Kopii {
        let chitat = || {
            let fayl = assets().join(put);
            let mut kopii = vec![image::open(&fayl)
                .unwrap_or_else(|e| panic!("{put}: {e}"))
                .to_rgba8()];
            while let Some(p) = kopii.last().filter(|p| p.width().min(p.height()) > 16) {
                let (w, h) = (p.width() / 2, p.height() / 2);
                let menshe = image::imageops::resize(p, w, h, FilterType::Triangle);
                kopii.push(menshe);
            }
            Rc::new(kopii)
        };
        self.kartinki
            .entry(put.to_string())
            .or_insert_with(chitat)
            .clone()
    }

    fn kukla(&mut self, imya: &str) -> Rc<Puppet> {
        let chitat = || {
            let json = std::fs::read_to_string(assets().join(resursy::fayl_kukly(imya))).expect(imya);
            Rc::new(Puppet::new(serde_json::from_str(&json).expect(imya)).expect(imya))
        };
        self.kukly.entry(imya.to_string()).or_insert_with(chitat).clone()
    }
}

/// Холст, который рисует в память: `k` точек кадра на точку холста.
struct Kadr<'a> {
    kadr: RgbaImage,
    k: f32,
    sklad: &'a mut Sklad,
}

impl Kadr<'_> {
    /// Четырёхугольник по углам с часовой стрелки от левого верхнего. Он всегда
    /// параллелограмм, поэтому точка картинки находится прямым счётом.
    fn uglami(&mut self, t: &Kopii, ugly: [(f32, f32); 4], kusok: [f32; 4], tsveta: [[f32; 4]; 4]) {
        let k = self.k;
        let [a, b, _, d] = ugly.map(|(x, y)| (x * k, y * k));
        let (ux, uy, vx, vy) = (b.0 - a.0, b.1 - a.1, d.0 - a.0, d.1 - a.1);
        let det = ux * vy - uy * vx;
        if det.abs() < 1e-3 {
            return;
        }
        // Насколько картинка мельче на экране, чем в файле.
        let v_fayle = t[0].width() as f32 * kusok[2] / ux.hypot(uy).max(0.5);
        let uroven = (v_fayle.log2().round().max(0.0) as usize).min(t.len() - 1);
        let t = &t[uroven];
        let po = |f: fn(f32, f32) -> f32, i: usize| {
            let v = ugly.map(|u| if i == 0 { u.0 * k } else { u.1 * k });
            v.into_iter().reduce(f).unwrap_or(0.0)
        };
        let (w, h) = (self.kadr.width() as f32, self.kadr.height() as f32);
        let (x0, x1) = (po(f32::min, 0).floor().max(0.0), po(f32::max, 0).ceil().min(w));
        let (y0, y1) = (po(f32::min, 1).floor().max(0.0), po(f32::max, 1).ceil().min(h));
        for py in y0 as u32..y1.max(0.0) as u32 {
            for px in x0 as u32..x1.max(0.0) as u32 {
                let (dx, dy) = (px as f32 + 0.5 - a.0, py as f32 + 0.5 - a.1);
                let (u, v) = ((dx * vy - dy * vx) / det, (dy * ux - dx * uy) / det);
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let tochka = vzyat(t, kusok[0] + kusok[2] * u, kusok[1] + kusok[3] * v);
                let ton = |i: usize| {
                    let verh = tsveta[0][i] + (tsveta[1][i] - tsveta[0][i]) * u;
                    let niz = tsveta[3][i] + (tsveta[2][i] - tsveta[3][i]) * u;
                    verh + (niz - verh) * v
                };
                let al = tochka[3] / 255.0 * ton(3);
                let est = self.kadr.get_pixel_mut(px, py);
                for i in 0..3 {
                    est.0[i] = (f32::from(est.0[i]) * (1.0 - al) + tochka[i] * ton(i) * al) as u8;
                }
            }
        }
    }
}

/// Цвет картинки между точками.
fn vzyat(t: &RgbaImage, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (t.width() as f32, t.height() as f32);
    let (x, y) = (
        (u * w - 0.5).clamp(0.0, w - 1.0),
        (v * h - 0.5).clamp(0.0, h - 1.0),
    );
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = ((x0 + 1).min(t.width() - 1), (y0 + 1).min(t.height() - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let mut itog = [0.0; 4];
    for (px, py, ves) in [
        (x0, y0, (1.0 - fx) * (1.0 - fy)),
        (x1, y0, fx * (1.0 - fy)),
        (x0, y1, (1.0 - fx) * fy),
        (x1, y1, fx * fy),
    ] {
        for (s, c) in itog.iter_mut().zip(t.get_pixel(px, py).0) {
            *s += f32::from(c) * ves;
        }
    }
    itog
}

fn doli(t: Tsvet) -> [f32; 4] {
    [
        f32::from(t.r) / 255.0,
        f32::from(t.g) / 255.0,
        f32::from(t.b) / 255.0,
        t.a,
    ]
}

impl Holst for Kadr<'_> {
    fn pryamougolnik(&mut self, x: f32, y: f32, w: f32, h: f32, t: Tsvet) {
        let belaya = Rc::new(vec![RgbaImage::from_pixel(4, 4, Rgba([255; 4]))]);
        let ugly = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        self.uglami(&belaya, ugly, [0.0, 0.0, 1.0, 1.0], [doli(t); 4]);
    }
    fn kartinka(&mut self, k: &Kartinka) {
        self.kartinka_po_uglam(k, &[k.tsvet; 4]);
    }
    fn kartinka_po_uglam(&mut self, k: &Kartinka, tsveta: &[Tsvet; 4]) {
        let t = self.sklad.kartinka(&format!("arcades/{}", k.kod));
        let ugly = k.ugly(t[0].height() as f32 / t[0].width() as f32);
        self.uglami(&t, ugly, k.kusok, tsveta.map(doli));
    }
    fn kukla(&mut self, k: &Kukla) {
        let kukla = self.sklad.kukla(k.geroy);
        let papka = resursy::fayl_kukly(k.geroy).replace("kukla.json", "");
        let mesto = Placement {
            x: k.x,
            y: k.y,
            scale: k.k,
            flip: k.zerkalno,
        };
        let mut chasti = Vec::new();
        kukla.quads(k.dvizhenie, k.vremya, &mesto, &mut chasti);
        for q in chasti {
            let t = self
                .sklad
                .kartinka(&format!("{papka}{}", kukla.data().parts[q.part].file));
            let ton = [1.0, 1.0, 1.0, k.vidimost];
            self.uglami(&t, q.corners.map(|[x, y]| (x, y)), [0.0, 0.0, 1.0, 1.0], [ton; 4]);
        }
    }
}

/// Игра, её сцена и робот, который в неё играет.
struct Partiya {
    g: Mini,
    rng: Xorshift32,
    stsena: mini::Stsena,
    shag: u32,
    robot: Robot,
}

impl Partiya {
    fn novaya(igra: &'static arcades::mini::Igra, zerno: u32) -> Self {
        let mut rng = Xorshift32::new(zerno);
        let mut g = Mini::new(igra);
        g.start(1, "", &mut rng);
        Partiya {
            stsena: mini::Stsena::novaya(igra),
            g,
            rng,
            shag: 0,
            robot: Robot::novyy(true),
        }
    }

    /// Шаг игры. Без робота экран никто не трогает.
    fn hod(&mut self, s_robotom: bool) {
        self.shag += 1;
        let zhest = if s_robotom {
            self.robot.hod(&self.g, &mut self.rng)
        } else {
            Default::default()
        };
        if let Some(id) = zhest.nazhal {
            self.g.act(Action::Target(id), &mut self.rng);
        }
        self.g.palets(zhest.palets, &mut self.rng);
        self.g.step(&mut self.rng);
        self.stsena.obnovit(&self.g, 1.0 / 60.0);
    }
}

fn snyat(r: &Partiya, sklad: &mut Sklad, k: f32) -> RgbaImage {
    let mut kadr = Kadr {
        kadr: RgbaImage::new((1920.0 * k) as u32, (1080.0 * k) as u32),
        k,
        sklad,
    };
    r.stsena.narisovat(&mut kadr, &r.g, r.shag as f32 / 60.0);
    kadr.kadr
}

fn main() {
    let slova: Vec<String> = std::env::args().skip(1).collect();
    let Some((papka, igry)) = slova.split_first() else {
        eprintln!("Нужна папка для снимков");
        return;
    };
    let nuzhna = |kod: &str| igry.is_empty() || igry.iter().any(|i| i == kod);
    let mut sklad = Sklad::default();
    for igra in IGRY.iter().filter(|i| nuzhna(i.kod)) {
        if papka == "--plitki" {
            plitka(igra, &mut sklad);
            continue;
        }
        // Шесть кадров: по два на кон, под конец кона и в разгаре.
        let mut r = Partiya::novaya(igra, 7);
        let mut kadry = Vec::new();
        let konov = r.g.hod.konov;
        let mut byl_kon = 255;
        let mut v_kone = 0;
        while r.g.status() == Status::Running && r.shag < 60 * 300 {
            r.hod(true);
            if r.g.hod.kon != byl_kon {
                byl_kon = r.g.hod.kon;
                v_kone = 0;
            }
            v_kone += 1;
            let nuzhen = [0, konov / 2, konov - 1].contains(&byl_kon);
            let v_razgare = v_kone == 110 + 50 * u32::from(byl_kon);
            let radost = matches!(r.g.hod.faza, Faza::Radost(85));
            if nuzhen && (v_razgare || radost) {
                kadry.push(snyat(&r, &mut sklad, 0.5));
            }
        }
        let mut list = RgbaImage::new(960 * 2, 540 * 3);
        for (i, kadr) in kadry.iter().take(6).enumerate() {
            image::imageops::replace(&mut list, kadr, 960 * (i as i64 % 2), 540 * (i as i64 / 2));
        }
        let imya = format!("{papka}/{}.jpg", igra.kod);
        image::DynamicImage::ImageRgba8(list)
            .to_rgb8()
            .save(&imya)
            .expect("снимок сохранён");
        println!("{imya}: шагов {}, кадров {}", r.shag, kadry.len());
    }
}

type Snimok = (&'static str, u32, u32, u32, u8, [u32; 2]);

/// Плитка для полки: левый край куска холста, его верх и ширина, который кон, сколько
/// шагов от его начала и сколько ещё робот стоит без дела.
/// Чего в списке нет, то снято как первая строка.
const PLITKI: &[Snimok] = &[
    ("", 235, 190, 1172, 1, [200, 0]),
    ("belka-listochki", 420, 190, 1172, 1, [330, 170]),
    ("enot-teplitsa", 235, 152, 1172, 1, [200, 0]),
    ("belka-kartinka", 250, 190, 1130, 1, [330, 0]),
    ("lenivets-svetlyachki", 560, 190, 1172, 1, [330, 0]),
    ("kot-orkestr", 235, 290, 1040, 1, [200, 0]),
    ("drakonchik-tuchi", 235, 190, 1172, 0, [420, 0]),
];

/// Кадр посреди игры, обрезанный до поля: хозяин и так стоит рядом с полкой.
fn plitka(igra: &'static arcades::mini::Igra, sklad: &mut Sklad) {
    let svoya = PLITKI.iter().find(|p| p.0 == igra.kod);
    let &(_, x, y, w, kon, shagov) = svoya.unwrap_or(&PLITKI[0]);
    let mut r = Partiya::novaya(igra, 7);
    while r.g.hod.kon < kon && r.shag < 60 * 200 {
        r.hod(true);
    }
    for _ in 0..shagov[0] {
        r.hod(true);
    }
    for _ in 0..shagov[1] {
        r.hod(false);
    }
    let (shirina, vysota) = (640, 486);
    let k = shirina as f32 / w as f32;
    let kadr = snyat(&r, sklad, k);
    let kusok = image::imageops::crop_imm(
        &kadr,
        (x as f32 * k) as u32,
        (y as f32 * k) as u32,
        shirina,
        vysota,
    );
    let imya = assets().join("arcades").join(resursy::plitka_mini(igra.kod));
    let mut fayl = std::io::BufWriter::new(std::fs::File::create(&imya).expect("папка игры есть"));
    let snimok = image::DynamicImage::ImageRgba8(kusok.to_image()).to_rgb8();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut fayl, 86)
        .encode_image(&snimok)
        .expect("плитка сохранена");
}
