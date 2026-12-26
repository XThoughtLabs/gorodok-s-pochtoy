//! Картинки городка: дома, игрушки площади, тележка, фоны, заставка, и звуки.
//!
//! Каждая картинка обрезается по непрозрачным точкам и уменьшается. Точки, которые
//! нужны показу (откуда идёт дым, где сидит птичка, вокруг чего качается колокол),
//! пишутся в список файлов долями ширины и высоты готовой картинки.

use crate::pixels;
use crate::{make_dir, open_rgba, read_json, save_png};
use image::{imageops, RgbaImage};
use kit::assets::Manifest;
use std::path::Path;

/// Дома: код в игре и имя файла в папке `gorodok/doma-vyrezano`.
const HOUSES: [(&str, &str); 7] = [
    ("dom-enot", "dom-enota-sad"),
    ("dom-belka", "dom-belki-kladovaya"),
    ("dom-yozh", "dom-yozha-masterskaya"),
    ("dom-kot", "dom-kota-pekarnya"),
    ("dom-drakonchik", "dom-drakonchika-kotelnaya"),
    ("dom-lenivets", "dom-lenivtsa"),
    ("pochta", "pochta"),
];

/// Предметы площади: код, путь внутри `gorodok`, во сколько раз уменьшить.
const THINGS: [(&str, &str, u32); 7] = [
    ("ugol", "vyrezano/ugol-ugut.png", 3),
    ("taburetka", "vyrezano/taburetka.png", 6),
    ("tablichka", "tablichka-ugut-1024.png", 6),
    ("klumba", "vyrezano/klumba.png", 3),
    ("skameyka", "vyrezano/skameyka.png", 3),
    ("fonar", "vyrezano/fonar.png", 2),
    ("nazvanie", "zastavka/nazvanie.png", 2),
];

/// Фоны домов: код и имя файла в папке `fony`.
const ROOMS: [(&str, &str); 5] = [
    ("fon-belka", "kladovaya-1536x864.png"),
    ("fon-yozh", "masterskaya-1536x864.png"),
    ("fon-kot", "pekarnya-1536x864.png"),
    ("fon-enot", "sad-1536x864.png"),
    ("fon-drakonchik", "nebo-1536x864.png"),
];

/// Звуки этого этапа. В игру идут только звуки, которые утвердил владелец проекта:
/// список утверждённых лежит в `zvuki/spisok.json`, чужого имени инструмент не примет.
const SOUNDS: [&str; 37] = [
    "muzyka/muz-zastavka",
    "muzyka/muz-ploshchad",
    "muzyka/muz-dom-enot",
    "muzyka/muz-dom-belka",
    "muzyka/muz-dom-yozh",
    "muzyka/muz-dom-kot",
    "muzyka/muz-dom-drakonchik",
    "zvuki/kolokol-1",
    "zvuki/kolokol-2",
    "zvuki/kolokol-3",
    "zvuki/kolokol-4",
    "zvuki/kolokol-5",
    "zvuki/kolokol-6",
    "zvuki/kolokol-7",
    "zvuki/kolokol-8",
    "zvuki/lesenka-1",
    "zvuki/lesenka-2",
    "zvuki/lesenka-3",
    "zvuki/lesenka-4",
    "zvuki/lesenka-5",
    "zvuki/lesenka-6",
    "zvuki/lesenka-7",
    "zvuki/lesenka-8",
    "zvuki/pryzhok-pruzhinka",
    "zvuki/pryzhok-pruzhinka-2",
    "zvuki/pryzhok-pruzhinka-3",
    "zvuki/telezhka-din-din",
    "zvuki/telezhka-din-din-2",
    "zvuki/zevok-lenivca",
    "zvuki/nota-golub-fleyta",
    "zvuki/nota-enot-struna",
    "zvuki/nota-belka-ksilofon",
    "zvuki/nota-ezh-treshchotka",
    "zvuki/nota-kot-akkordeon",
    "zvuki/nota-drakonchik-tuba",
    "zvuki/nota-lenivec-chelesta",
    "zvuki/podskazka",
];

/// Картинки заставки: файл в папке `zastavka/v-igru` и его точный размер. Они уже в размере
/// игры, их готовят сценарии из `zastavka/programma`, поэтому здесь только копируются. Код
/// в игре: `zst-` и имя файла.
const INTRO: [(&str, (u32, u32)); 24] = [
    ("nebo.jpg", (1536, 720)),
    ("holmy.png", (1536, 544)),
    ("holmy-maska.png", (768, 272)),
    ("lug.png", (1920, 440)),
    ("lug-maska.png", (960, 220)),
    ("siyanie.png", (256, 256)),
    ("luch.png", (150, 628)),
    ("solntse.png", (285, 285)),
    ("oblako-ten.png", (400, 205)),
    ("oblako.png", (400, 205)),
    ("ten.png", (64, 64)),
    ("krug.png", (64, 64)),
    ("konfetti.png", (42, 30)),
    ("kamen.png", (100, 50)),
    ("telezhka-pusto.png", (492, 346)),
    ("telezhka-tret.png", (492, 346)),
    ("telezhka-dve-treti.png", (492, 346)),
    ("telezhka-polno.png", (492, 346)),
    ("koleso.png", (135, 138)),
    ("stupitsa.png", (49, 54)),
    ("konvert.png", (150, 104)),
    ("zvezda.png", (66, 64)),
    ("marki.png", (1575, 520)),
    ("knopka.png", (255, 255)),
];

/// Мелодия начала: идёт 7,5 секунды перед песенкой `muz-zastavka`.
const INTRO_TUNE: &str = "muz-nachalo";
/// Частота звуков игры: другую движок пересчитывал бы на ходу.
const SOUND_RATE: u32 = 44_100;

/// Передняя часть тележки (стенки, колесо, ручка) на обрезанной картинке 450×273:
/// голубь рисуется между целой тележкой и этой частью и потому сидит внутри.
const CART_FRONT: [(f32, f32); 12] = [
    (-1.0, 34.0),
    (32.0, 34.0),
    (32.0, 45.0),
    (184.0, 93.0),
    (186.0, 90.0),
    (227.0, 90.0),
    (300.0, 55.0),
    (300.0, 44.0),
    (330.0, 44.0),
    (451.0, 44.0),
    (451.0, 274.0),
    (-1.0, 274.0),
];

/// Дверь с рамой на картинке дома белки (2048×2048): одна на все комнаты, чтобы
/// ребёнок узнавал выход.
const DOOR: [(f32, f32); 21] = [
    (1040.0, 1567.0),
    (1038.0, 1420.0),
    (1037.0, 1320.0),
    (1042.0, 1278.0),
    (1050.0, 1249.0),
    (1066.0, 1214.0),
    (1090.0, 1184.0),
    (1120.0, 1162.0),
    (1150.0, 1152.0),
    (1170.0, 1150.0),
    (1200.0, 1154.0),
    (1230.0, 1166.0),
    (1255.0, 1186.0),
    (1275.0, 1214.0),
    (1284.0, 1244.0),
    (1287.0, 1262.0),
    (1290.0, 1420.0),
    (1292.0, 1543.0),
    (1262.0, 1543.0),
    (1205.0, 1552.0),
    (1078.0, 1566.0),
];

pub fn run(src: &Path, out: &Path, manifest: &mut Manifest) -> Result<(), String> {
    let town = src.join("gorodok");
    make_dir(&out.join("gorodok"))?;
    let mut put = Put { out, manifest };
    let marks = read_json(&town.join("vyrezano/razmetka-ozhivleniya.json"))?;
    let mark = |name: &str, field: &str| -> Result<Vec<f32>, String> {
        marks[name][field]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_f64())
                    .map(|v| v as f32)
                    .collect()
            })
            .ok_or(format!("разметка: нет {name}/{field}"))
    };

    for (code, file) in HOUSES {
        let img = open_rgba(&town.join("doma-vyrezano").join(format!("{file}.png")))?;
        let cut = Cut::by_opaque(&img, code)?;
        if marks[file]["dym_iz_tochki"].is_array() {
            let p = mark(file, "dym_iz_tochki")?;
            put.point(&format!("{code}/dym"), cut.fraction(p[0], p[1]));
        }
        put.picture(code, &cut.of(&img), 4)?;
    }

    for (code, file, k) in THINGS {
        let img = open_rgba(&town.join(file))?;
        put.picture(code, &Cut::by_opaque(&img, code)?.of(&img), k)?;
    }
    let button = open_rgba(&town.join("zastavka/knopka-igrat.png"))?;
    put.picture("knopka-igrat", &button, 2)?;

    // Кадры фонтана обрезаются одной рамкой, иначе он прыгал бы на месте.
    let frames = (1..=8)
        .map(|i| open_rgba(&town.join(format!("fontan-kadry/fontan-{i}.png"))))
        .collect::<Result<Vec<_>, _>>()?;
    let cut = Cut::by_opaque(&frames[0], "fontan-1")?;
    for (i, f) in frames.iter().enumerate() {
        put.picture(&format!("fontan-{}", i + 1), &cut.of(f), 3)?;
    }

    let tree = open_rgba(&town.join("derevo-bez-ptitsy-1024.png"))?;
    let cut = Cut::by_opaque(&tree, "derevo")?;
    let place = mark("ptichka", "mesto")?;
    let (bx, by) = ((place[0] + place[2]) / 2.0, place[3]);
    put.point("derevo/ptichka", cut.fraction(bx, by));
    put.picture("derevo", &cut.of(&tree), 3)?;
    put.picture(
        "ptichka",
        &open_rgba(&town.join("vyrezano/ptichka.png"))?,
        3,
    )?;

    let frame = open_rgba(&town.join("vyrezano/kolokol-rama.png"))?;
    let cut = Cut::by_opaque(&frame, "kolokol-rama")?;
    let axis = mark("kolokol", "os")?;
    put.point("kolokol/os", cut.fraction(axis[0], axis[1]));
    for layer in [
        "kolokol-rama",
        "kolokol-tolko-kolokol",
        "kolokol-veryovka-speredi",
    ] {
        let img = open_rgba(&town.join("vyrezano").join(format!("{layer}.png")))?;
        put.picture(layer, &cut.of(&img), 3)?;
    }

    let cart = pixels::remove_magenta(&open_rgba(&town.join("telezhka-2048.png"))?);
    let cut = Cut::by_opaque(&cart, "telezhka")?;
    let small = put.picture("telezhka", &cut.of(&cart), 4)?;
    put.save("telezhka-pered", &pixels::keep_polygon(&small, &CART_FRONT))?;

    let house = open_rgba(&town.join("doma-vyrezano/dom-belki-kladovaya.png"))?;
    let door = pixels::keep_polygon(&house, &DOOR);
    put.picture("dver", &Cut::by_opaque(&door, "dver")?.of(&door), 1)?;

    let square = open_rgba(&src.join("fony/ploshchad-1376x768.png"))?;
    put.background("fon-ploshchad", "ploshchad", &pixels::fit_square(&square))?;
    for (code, file) in ROOMS {
        let img = open_rgba(&src.join("fony").join(file))?;
        put.background(code, file.split('-').next().unwrap_or(file), &img)?;
    }

    sounds(&src.join("zvuki"), out, put.manifest)?;
    intro(&src.join("zastavka"), out, put.manifest)
}

/// Копирует картинки заставки и мелодию начала.
fn intro(src: &Path, out: &Path, manifest: &mut Manifest) -> Result<(), String> {
    make_dir(&out.join("zastavka"))?;
    for (file, size) in INTRO {
        let from = src.join("v-igru").join(file);
        let real = image::image_dimensions(&from).map_err(|e| format!("{file}: {e}"))?;
        if real != size {
            return Err(format!("{file}: размер {real:?}, а нужен {size:?}"));
        }
        let rel = format!("zastavka/{file}");
        std::fs::copy(&from, out.join(&rel)).map_err(|e| format!("{rel}: {e}"))?;
        let name = file.split('.').next().unwrap_or(file);
        manifest.images.insert(format!("zst-{name}"), rel);
    }
    let rel = format!("muzyka/{INTRO_TUNE}.ogg");
    let bytes = std::fs::read(src.join(format!("{INTRO_TUNE}.ogg")))
        .map_err(|e| format!("{INTRO_TUNE}: {e}"))?;
    let info = kit::ogg::check(&bytes).map_err(|e| format!("{INTRO_TUNE}: {e}"))?;
    if info.rate != SOUND_RATE {
        return Err(format!("{INTRO_TUNE}: частота {}", info.rate));
    }
    std::fs::write(out.join(&rel), &bytes).map_err(|e| format!("{rel}: {e}"))?;
    manifest.sounds.insert(INTRO_TUNE.to_string(), rel);
    println!("заставка: картинок {}, мелодия начала", INTRO.len());
    Ok(())
}

/// Копирует утверждённые звуки.
fn sounds(src: &Path, out: &Path, manifest: &mut Manifest) -> Result<(), String> {
    let list = read_json(&src.join("spisok.json"))?;
    let approved: Vec<&str> = list
        .as_array()
        .ok_or("spisok.json: нужен список")?
        .iter()
        .filter_map(|v| v["file"].as_str())
        .collect();
    make_dir(&out.join("zvuki"))?;
    make_dir(&out.join("muzyka"))?;
    for name in SOUNDS {
        let rel = format!("{name}.ogg");
        if !approved.contains(&rel.as_str()) {
            return Err(format!("{rel}: звука нет в списке утверждённых"));
        }
        let bytes = std::fs::read(src.join(&rel)).map_err(|e| format!("{rel}: {e}"))?;
        kit::ogg::check(&bytes).map_err(|e| format!("{rel}: {e}"))?;
        std::fs::write(out.join(&rel), &bytes).map_err(|e| format!("{rel}: {e}"))?;
        let code = name.rsplit('/').next().unwrap_or(name);
        manifest.sounds.insert(code.to_string(), rel);
    }
    println!("звуков {}", SOUNDS.len());
    Ok(())
}

/// Рамка обрезки на большой картинке.
struct Cut {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

impl Cut {
    fn by_opaque(img: &RgbaImage, what: &str) -> Result<Cut, String> {
        let (x, y, w, h) =
            pixels::opaque_box(img).ok_or_else(|| format!("{what}: пустая картинка"))?;
        Ok(Cut { x, y, w, h })
    }

    fn of(&self, img: &RgbaImage) -> RgbaImage {
        imageops::crop_imm(img, self.x, self.y, self.w, self.h).to_image()
    }

    /// Точка большой картинки долями ширины и высоты вырезанной.
    fn fraction(&self, x: f32, y: f32) -> [f32; 2] {
        let round = |v: f32| (v * 10_000.0).round() / 10_000.0;
        [
            round((x - self.x as f32) / self.w as f32),
            round((y - self.y as f32) / self.h as f32),
        ]
    }
}

struct Put<'a> {
    out: &'a Path,
    manifest: &'a mut Manifest,
}

impl Put<'_> {
    fn picture(&mut self, code: &str, img: &RgbaImage, k: u32) -> Result<RgbaImage, String> {
        let (small, _, _) = pixels::shrink(img, 0, 0, k);
        self.save(code, &small)?;
        Ok(small)
    }

    fn save(&mut self, code: &str, img: &RgbaImage) -> Result<(), String> {
        let rel = format!("gorodok/{code}.png");
        save_png(img, &self.out.join(&rel))?;
        println!("{code}: {}x{}", img.width(), img.height());
        self.manifest.images.insert(code.to_string(), rel);
        Ok(())
    }

    fn point(&mut self, name: &str, at: [f32; 2]) {
        self.manifest.points.insert(name.to_string(), at);
    }

    /// Фон без прозрачности: JPEG впятеро меньше PNG.
    fn background(&mut self, code: &str, name: &str, img: &RgbaImage) -> Result<(), String> {
        let rel = format!("fony/{name}.jpg");
        let path = self.out.join(&rel);
        let mut bytes = Vec::new();
        let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
            .encode_image(&rgb)
            .map_err(|e| format!("{rel}: {e}"))?;
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        self.manifest.images.insert(code.to_string(), rel);
        Ok(())
    }
}
