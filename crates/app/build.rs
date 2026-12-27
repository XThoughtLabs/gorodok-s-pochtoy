//! Вкладывает значок в программу для Windows: его видно в папке, на ярлыке и на панели задач.
//!
//! Компоновщик Microsoft принимает готовый файл ресурсов `.res`, поэтому ни отдельной
//! программы, ни библиотеки для этого не нужно. Файл собирается здесь из `gorodok.ico`.

use std::path::Path;
use std::{env, fs};

const ICO: &str = "znachok/gorodok.ico";
/// Виды ресурсов Windows: одна картинка значка и список всех размеров.
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICO}");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let ico = fs::read(ICO).expect("нет файла значка");
    let out = Path::new(&env::var("OUT_DIR").expect("папку даёт cargo")).join("znachok.res");
    fs::write(&out, resources(&ico)).expect("не записан файл ресурсов");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// Файл ресурсов из файла `.ico`.
fn resources(ico: &[u8]) -> Vec<u8> {
    let short = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let long = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]);
    // Файл начинается с пустой записи.
    let mut res = Vec::new();
    record(&mut res, 0, 0, 0, &[]);
    // Список размеров такой же, как в `.ico`, только вместо места в файле номер картинки.
    let mut list = ico[..6].to_vec();
    for n in 0..short(4) {
        let entry = 6 + 16 * usize::from(n);
        let (size, start) = (long(entry + 8) as usize, long(entry + 12) as usize);
        list.extend_from_slice(&ico[entry..entry + 12]);
        list.extend_from_slice(&(n + 1).to_le_bytes());
        record(&mut res, RT_ICON, n + 1, 0x1010, &ico[start..start + size]);
    }
    record(&mut res, RT_GROUP_ICON, 1, 0x1030, &list);
    res
}

fn record(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    const HEADER: u32 = 32;
    const NEUTRAL: u16 = 0;
    res.extend_from_slice(&(data.len() as u32).to_le_bytes());
    res.extend_from_slice(&HEADER.to_le_bytes());
    // 0xFFFF: дальше номер, а не слово.
    for id in [0xFFFF, kind, 0xFFFF, name] {
        res.extend_from_slice(&id.to_le_bytes());
    }
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&flags.to_le_bytes());
    res.extend_from_slice(&NEUTRAL.to_le_bytes());
    res.extend_from_slice(&[0; 8]);
    res.extend_from_slice(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
