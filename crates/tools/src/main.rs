//! Подготовка картинок игры.
//!
//! Берёт нарезку героев и картинки городка из папки исходников и пишет в папку
//! `assets` то, что читает игра: части героев в четверть размера, описания кукол с
//! анимациями, картинки городка, фоны, утверждённые звуки и список файлов по кодам.
//!
//! Запуск: `podgotovka <папка исходников> <папка assets>`.
//! Крупные исходники в репозиторий не кладутся, поэтому их папка задаётся при запуске.

mod gorodok;
mod kukla;
mod pixels;
mod repliki;

use kit::assets::Manifest;
use std::path::{Path, PathBuf};

/// Герои игры: имена папок в исходниках.
const HEROES: [&str; 7] = [
    "golub",
    "enot",
    "belka",
    "yozh",
    "kot",
    "drakonchik",
    "lenivets",
];
/// Во сколько раз уменьшаются части героев.
const SHRINK: u32 = 4;
/// Ширина полосы у края героя, где ищется отсвет пурпурного фона, в точках исходника.
const EDGE: u32 = 18;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("Запуск: podgotovka <папка исходников> <папка assets>");
        std::process::exit(2);
    }
    if let Err(e) = run(Path::new(&args[1]), Path::new(&args[2])) {
        eprintln!("Ошибка: {e}");
        std::process::exit(1);
    }
}

fn run(src: &Path, out: &Path) -> Result<(), String> {
    let mut manifest = Manifest::default();

    for hero in HEROES {
        let dir = src.join("geroi").join(hero);
        let rig = read_json(&dir.join("kukla").join(format!("{hero}-kukla.json")))?;
        let anims = read_json(&dir.join("animacii").join(format!("{hero}-animacii.json")))?;
        let out_dir = out.join("geroi").join(hero);
        make_dir(&out_dir)?;
        let data = kukla::convert(&rig, &anims, SHRINK, |file, x, y| {
            let img = pixels::clean_edge(&open_rgba(&dir.join("kukla").join(file))?, EDGE);
            let (small, ox, oy) = pixels::shrink(&img, x, y, SHRINK);
            let name = file
                .strip_prefix(&format!("{hero}-"))
                .unwrap_or(file)
                .to_string();
            save_png(&small, &out_dir.join(&name))?;
            Ok(kukla::Shrunk {
                file: name,
                x: ox,
                y: oy,
                w: small.width(),
                h: small.height(),
                bbox: pixels::opaque_box(&small),
            })
        })
        .map_err(|e| format!("{hero}: {e}"))?;
        // Проверка тем же кодом, каким куклу читает игра.
        kit::puppet::Puppet::new(data.clone()).map_err(|e| format!("{hero}: {e}"))?;
        write_json(&out_dir.join("kukla.json"), &data)?;
        manifest
            .puppets
            .insert(hero.to_string(), format!("geroi/{hero}/kukla.json"));
        println!(
            "{hero}: частей {}, анимаций {}",
            data.parts.len(),
            data.animations.len()
        );
    }

    make_dir(&out.join("fony"))?;
    gorodok::run(src, out, &mut manifest)?;
    repliki::run(src, out, &mut manifest)?;

    write_json(&out.join("manifest.json"), &manifest)?;
    println!("Готово: {}", out.display());
    Ok(())
}

fn read_json(path: &Path) -> Result<serde_json::Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|e| e.to_string())?;
    std::fs::write(path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))
}

fn make_dir(path: &PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn open_rgba(path: &Path) -> Result<image::RgbaImage, String> {
    Ok(image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_rgba8())
}

fn save_png(img: &image::RgbaImage, path: &Path) -> Result<(), String> {
    img.save(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}
