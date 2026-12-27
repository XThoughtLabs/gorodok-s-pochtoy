//! Картинки городка: дома, игрушки площади, тележка, фоны, заставка, и звуки.
//!
//! Каждая картинка обрезается по непрозрачным точкам и уменьшается. Точки, которые
//! нужны показу (откуда идёт дым, где сидит птичка, вокруг чего качается колокол),
//! пишутся в список файлов долями ширины и высоты готовой картинки.

use crate::pixels;
use crate::{make_dir, open_rgba, read_json, save_png};
use arcades_view::resursy::{ARKADY, CHASTI_MUZYKI};
use image::{imageops, RgbaImage};
use kit::assets::Manifest;
use std::collections::{BTreeMap, BTreeSet};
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
const THINGS: [(&str, &str, u32); 6] = [
    ("ugol", "vyrezano/ugol-ugut.png", 3),
    ("taburetka", "vyrezano/taburetka.png", 6),
    ("tablichka", "tablichka-ugut-1024.png", 6),
    ("klumba", "vyrezano/klumba.png", 3),
    ("skameyka", "vyrezano/skameyka.png", 3),
    ("fonar", "vyrezano/fonar.png", 2),
];

/// Предметы заданий: код, путь внутри исходников, во сколько раз уменьшить.
const TASK_THINGS: [(&str, &str, u32); 29] = [
    (
        "kuznechik",
        "meshy/zadaniya-domov/kuznechik-vyrezano.png",
        4,
    ),
    ("kust", "geroi/enot/predmety/enot-kust.png", 1),
    ("oreh-1", "geroi/belka/predmety/belka-oreh-gretskiy.png", 2),
    ("oreh-2", "geroi/belka/predmety/belka-oreh-lesnoy.png", 2),
    ("oreh-3", "geroi/belka/predmety/belka-shishka.png", 2),
    ("oreh-4", "geroi/belka/predmety/belka-zhelud.png", 2),
    ("korzinka", "geroi/yozh/predmety/yozh-korzinka.png", 2),
    ("shesterenka", "geroi/yozh/predmety/yozh-shesterenka.png", 2),
    ("pirog", "geroi/kot/predmety/kot-pirog.png", 1),
    (
        "pirog-nadrezannyy",
        "geroi/kot/predmety/kot-pirog-nadrezannyy.png",
        1,
    ),
    ("kusochek", "geroi/kot/predmety/kot-kusok-piroga.png", 1),
    ("tarelka", "geroi/kot/predmety/kot-tarelka.png", 1),
    ("marka", "geroi/enot/predmety/enot-marka.png", 1),
    ("ruka", "gorodok/vyrezano/ruka-ukazatel.png", 2),
    ("zvezda", "gorodok/vyrezano/zvezda.png", 4),
    ("luna", "gorodok/vyrezano/luna.png", 1),
    ("albom", "predmety/vyrezano/albom.png", 3),
    ("karusel", "predmety/vyrezano/karusel.png", 2),
    ("chasy", "predmety/chasy-s-deleniyami-1024.png", 2),
    (
        "strelka-chasovaya",
        "predmety/chasy-strelka-chasovaya-1024.png",
        2,
    ),
    (
        "strelka-minutnaya",
        "predmety/chasy-strelka-minutnaya-1024.png",
        2,
    ),
    ("podarok-korobka", "predmety/vyrezano/podarok.png", 4),
    ("flazhki", "gorodok/vyrezano/flazhki.png", 1),
    // То, чем шалят на площади.
    ("koleso", "geroi/yozh/predmety/yozh-koleso.png", 3),
    (
        "konvert-v-sazhe",
        "geroi/drakonchik/predmety/drakonchik-konvert-v-sazhe.png",
        2,
    ),
    (
        "ogonyok",
        "geroi/drakonchik/predmety/drakonchik-ogonyok.png",
        3,
    ),
    (
        "podushka",
        "geroi/lenivets/predmety/lenivets-podushka.png",
        4,
    ),
    // Над домом: здесь ждёт новая мини-игра, а этот загорится завтра.
    (
        "fonarik-gorit",
        "meshy/mini-igry/vyrezano/fonar-gorit.png",
        2,
    ),
    ("fonarik", "meshy/mini-igry/vyrezano/fonar.png", 2),
];

/// Гнездо для шестерёнки: круглая выемка, вырезанная из картинки часов. Код, путь,
/// середина и радиус в точках исходника, во сколько раз уменьшить.
const SOCKET: (&str, &str, (f32, f32), f32, u32) = (
    "gnezdo",
    "predmety/chasy-s-deleniyami-1024.png",
    (512.5, 787.5),
    108.0,
    1,
);

/// Чистый конверт на пурпурном фоне: код, путь, во сколько раз уменьшить.
const ENVELOPE: (&str, &str, u32) = ("konvert", "geroi/golub/golub-konvert-otdelno-2048.png", 4);

/// Фоны домов: код, путь внутри исходников, имя в игре.
const ROOMS: [(&str, &str, &str); 5] = [
    ("fon-belka", "fony/kladovaya-1536x864.png", "kladovaya"),
    ("fon-yozh", "fony/masterskaya-1536x864.png", "masterskaya"),
    ("fon-kot", "fony/pekarnya-1536x864.png", "pekarnya"),
    ("fon-enot", "fony/sad-1536x864.png", "sad"),
    (
        "fon-drakonchik",
        "meshy/zadaniya-domov/kotelnaya-vnutri.png",
        "kotelnaya",
    ),
];

/// Музыка: утверждённый список лежит в `zvuki/spisok.json`.
const MUSIC: [&str; 13] = [
    "muz-zastavka",
    "muz-ploshchad",
    "muz-ugol",
    "muz-dom-enot",
    "muz-dom-belka",
    "muz-dom-yozh",
    "muz-dom-kot",
    "muz-dom-drakonchik",
    "muz-dom-lenivets",
    "muz-vecher",
    "muz-albom",
    "muz-kolybelnaya",
    "muz-pismo-doshlo",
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
    let mut put = Put {
        out,
        manifest,
        folder: "gorodok",
    };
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
    for (code, file, name) in ROOMS {
        put.background(code, name, &open_rgba(&src.join(file))?)?;
    }

    // Спальня Ленивца это и есть место его игры, вторая копия не нужна.
    // И кнопка «назад» в альбоме та же, что в аркадах.
    for (code, file) in [
        ("fon-lenivets", "arcades/podushki/fon.jpg"),
        ("knopka-nazad", "arcades/obshchee/knopka-nazad.png"),
    ] {
        let images = &mut put.manifest.images;
        images.insert(code.to_string(), file.to_string());
    }
    make_dir(&out.join("shrift"))?;
    let font = src.join("shrift/nunito-800.ttf");
    std::fs::copy(&font, out.join("shrift/nunito-800.ttf"))
        .map_err(|e| format!("{}: {e}", font.display()))?;

    make_dir(&out.join("predmety"))?;
    put.folder = "predmety";
    for (code, file, k) in TASK_THINGS {
        let img = open_rgba(&src.join(file))?;
        put.picture(code, &Cut::by_opaque(&img, code)?.of(&img), k)?;
    }
    // Наказанный житель вместе с табуреткой.
    for r in gorodok_core::content::Resident::ALL {
        let who = r.code();
        let file = format!("geroi/{who}/{who}-sidit-ispravleno-1024.png");
        let (code, img) = (format!("sidit-{who}"), open_rgba(&src.join(file))?);
        put.picture(&code, &Cut::by_opaque(&img, &code)?.of(&img), 3)?;
    }
    let (code, file, middle, r, k) = SOCKET;
    let round: Vec<(f32, f32)> = (0..72)
        .map(|i| (i as f32 * std::f32::consts::TAU / 72.0).sin_cos())
        .map(|(s, c)| (middle.0 + r * c, middle.1 + r * s))
        .collect();
    let img = pixels::keep_polygon(&open_rgba(&src.join(file))?, &round);
    put.picture(code, &Cut::by_opaque(&img, code)?.of(&img), k)?;
    let (code, file, k) = ENVELOPE;
    let img = pixels::remove_magenta(&open_rgba(&src.join(file))?);
    put.picture(code, &Cut::by_opaque(&img, code)?.of(&img), k)?;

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

/// Копирует звуки, которые называет ядро, и музыку. В игру идут только звуки, которые
/// утвердил владелец проекта: чужого имени инструмент не примет.
fn sounds(src: &Path, out: &Path, manifest: &mut Manifest) -> Result<(), String> {
    // Имя файла и чужие записи, из которых он сделан.
    let mut approved = BTreeMap::new();
    for list in ["spisok.json", "spisok-gotovye.json"] {
        let list = read_json(&src.join(list))?;
        for v in list.as_array().ok_or("список звуков: нужен список")? {
            let from = v["zapisi"].as_array().map_or(Vec::new(), |z| {
                z.iter()
                    .filter_map(|z| z.as_str().map(str::to_string))
                    .collect()
            });
            if let Some(file) = v["file"].as_str() {
                approved.insert(file.to_string(), from);
            }
        }
    }
    let sources = read_json(&src.join("gotovye/istochniki.json"))?;
    let mut borrowed = String::new();
    let short = gorodok_core::content::effects();
    let arcades = ARKADY
        .iter()
        .flat_map(|a| CHASTI_MUZYKI.map(|part| format!("muz-{}-{part}", a.kod)));
    // Папка у художника звука, папка в игре и имя. Картинки фонов в игре уже заняли `fony`.
    let airs = gorodok_core::content::AIRS.map(|f| ("fony", "zvuki", f.to_string()));
    let names = MUSIC
        .iter()
        .map(|m| m.to_string())
        .chain(arcades)
        .map(|m| ("muzyka", "muzyka", m))
        .chain(short.iter().map(|z| ("zvuki", "zvuki", z.to_string())))
        .chain(airs);
    for folder in ["zvuki", "muzyka"] {
        make_dir(&out.join(folder))?;
    }
    let mut count = 0;
    for (theirs, ours, code) in names {
        let source = format!("{theirs}/{code}.ogg");
        let rel = format!("{ours}/{code}.ogg");
        let from = approved
            .get(&source)
            .ok_or_else(|| format!("{source}: звука нет в списке утверждённых"))?;
        if !from.is_empty() {
            let origin = origin(&sources, from).map_err(|e| format!("{rel}: {e}"))?;
            borrowed += &format!("| `assets/{rel}` | {origin} |\n");
        }
        let bytes = std::fs::read(src.join(&source)).map_err(|e| format!("{source}: {e}"))?;
        let info = kit::ogg::check(&bytes).map_err(|e| format!("{rel}: {e}"))?;
        if info.rate != SOUND_RATE {
            return Err(format!("{rel}: частота {}", info.rate));
        }
        std::fs::write(out.join(&rel), &bytes).map_err(|e| format!("{rel}: {e}"))?;
        manifest.sounds.insert(code, rel);
        count += 1;
    }
    let licence = out.join("../licenses/zvuki.md");
    let text = format!("{BORROWED}{borrowed}");
    std::fs::write(&licence, text).map_err(|e| format!("{}: {e}", licence.display()))?;
    println!("звуков {count}");
    Ok(())
}

/// Начало записи о чужих звуках. Саму таблицу пишет [`sounds`].
const BORROWED: &str = "# Звуки из чужих записей: кто автор и на каких условиях

Этот файл пишет инструмент `podgotovka`. Из каждой записи взят кусочек, он очищен, обрезан и
сведён с другими. Остальные короткие звуки посчитаны своей программой, о них сказано в
`gorodok.md`.

| Файл | Из чего сделан | Автор | Условия |
|---|---|---|---|
";

/// Откуда взяты записи: ссылки, авторы и лицензии, готовые колонки таблицы.
fn origin(sources: &serde_json::Value, from: &[String]) -> Result<String, String> {
    let empty = Vec::new();
    let list = |name: &str| sources[name].as_array().unwrap_or(&empty).iter();
    let mut found = BTreeSet::new();
    for z in from {
        // Набор Kenney лежит в папке `kenney/kenney_<набор>`, запись Викисклада это код.
        let mut parts = z.split('/').skip(1);
        let (folder, file) = (parts.next().unwrap_or(z), parts.next());
        let set = folder.trim_start_matches("kenney_");
        let source = if file.is_some() {
            list("kenney").find(|k| k["ssylka"].as_str().is_some_and(|s| s.ends_with(set)))
        } else {
            list("vikisklad").find(|v| v["kod"] == folder)
        };
        let source = source.ok_or_else(|| format!("нет источника {z}"))?;
        let field = |names: [&str; 2]| {
            names
                .iter()
                .find_map(|n| source[*n].as_str())
                .unwrap_or("не указан")
        };
        found.insert((
            format!(
                "[{}]({})",
                field(["nabor", "fayl"]),
                field(["ssylka", "pervoistochnik"])
            ),
            field(["avtor", "avtor"]).to_string(),
            field(["licenziya", "licenziya"]).to_string(),
        ));
    }
    let column = |pick: fn(&(String, String, String)) -> &String| {
        let all: BTreeSet<&String> = found.iter().map(pick).collect();
        all.into_iter().cloned().collect::<Vec<_>>().join(", ")
    };
    Ok(format!(
        "{} | {} | {}",
        column(|f| &f.0),
        column(|f| &f.1),
        column(|f| &f.2)
    ))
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
    /// Папка, куда идут картинки.
    folder: &'static str,
}

impl Put<'_> {
    fn picture(&mut self, code: &str, img: &RgbaImage, k: u32) -> Result<RgbaImage, String> {
        let (small, _, _) = pixels::shrink(img, 0, 0, k);
        self.save(code, &small)?;
        Ok(small)
    }

    fn save(&mut self, code: &str, img: &RgbaImage) -> Result<(), String> {
        let rel = format!("{}/{code}.png", self.folder);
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
