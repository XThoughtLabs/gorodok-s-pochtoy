//! Складывает файлы пробы для браузера в пачки: у каждой игры своя, остальное общее.
//! Страница скачивает пачку, когда понадобился первый файл из неё, поэтому игру не ждут,
//! пока скачаются все тридцать шесть.
//!
//! Пачка это JSON: адрес, под которым игра просит файл, и сам файл строкой `data:`. Так на
//! странице видно, где картинка, а где звук; безымянный кусок байтов сайт не принимает.
//!
//! Запуск: `paki <папка assets> <папка страницы>`. Рядом с пачками ложится `paki.json`:
//! в какой пачке какой адрес.

use arcades_view::resursy::{kody_igr, CHASTI_MUZYKI, GEROI, KARTINKI};
use arcades_view::zvuki::kody_vseh_arkad;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

type Itog<T> = Result<T, Box<dyn std::error::Error>>;

/// Больше в одну пачку не кладём: длинные сайт не может проверить целиком.
const FAYLOV_V_PACHKE: usize = 100;

struct Paki {
    assets: PathBuf,
    kuda: PathBuf,
    /// Адрес файла и его пачка.
    spisok: BTreeMap<String, String>,
}

impl Paki {
    /// Пачка из файлов папки `assets`. `otkuda`: где файл лежит, `adres`: как его просят.
    /// Большая делится на несколько: `imya`, `imya-2` и дальше.
    fn pachka(&mut self, imya: &str, fayly: Vec<(String, String)>) -> Itog<()> {
        for (n, chast) in fayly.chunks(FAYLOV_V_PACHKE).enumerate() {
            let imya = match n {
                0 => imya.to_string(),
                _ => format!("{imya}-{}", n + 1),
            };
            let mut stroki = Vec::new();
            for (otkuda, adres) in chast {
                let bayty = fs::read(self.assets.join(otkuda)).map_err(|e| format!("{otkuda}: {e}"))?;
                if self.spisok.insert(adres.clone(), imya.clone()).is_some() {
                    return Err(format!("{adres} уже есть в другой пачке").into());
                }
                let vid = vid(otkuda)?;
                stroki.push(format!("{adres:?}:\"data:{vid};base64,{}\"", base64(&bayty)));
            }
            let vse = format!("{{\n{}\n}}\n", stroki.join(",\n"));
            println!("{imya}.json: {} КБ", vse.len() / 1024);
            fs::write(self.kuda.join(format!("{imya}.json")), vse)?;
        }
        Ok(())
    }
}

/// Что за файл, по окончанию имени.
fn vid(put: &str) -> Itog<&'static str> {
    Ok(match put.rsplit('.').next() {
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("ogg") => "audio/ogg",
        Some("json") => "application/json",
        _ => return Err(format!("{put}: неизвестный вид файла").into()),
    })
}

fn base64(bayty: &[u8]) -> String {
    const BUKVY: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut itog = String::with_capacity(bayty.len().div_ceil(3) * 4);
    for tri in bayty.chunks(3) {
        let bayt = |i: usize| u32::from(*tri.get(i).unwrap_or(&0));
        let vmeste = bayt(0) << 16 | bayt(1) << 8 | bayt(2);
        for i in 0..4 {
            let bukva = BUKVY[(vmeste >> (18 - 6 * i) & 63) as usize];
            itog.push(if i <= tri.len() { bukva.into() } else { '=' });
        }
    }
    itog
}

/// Картинки, куклы и таблицы игра просит из `assets`.
fn kartinka(put: String) -> (String, String) {
    let adres = format!("assets/{put}");
    (put, adres)
}

/// Звуки, музыку и голоса из `resursy`.
fn zvuk(put: String) -> (String, String) {
    let adres = format!("resursy/{put}");
    (put, adres)
}

/// Все файлы папки вместе с вложенными.
fn vse_v(assets: &Path, papka: &str) -> Itog<Vec<String>> {
    let mut fayly = Vec::new();
    for zapis in fs::read_dir(assets.join(papka))? {
        let zapis = zapis?;
        let imya = zapis.file_name().into_string().map_err(|_| "имя не читается")?;
        let put = format!("{papka}/{imya}");
        if zapis.file_type()?.is_dir() {
            fayly.extend(vse_v(assets, &put)?);
        } else {
            fayly.push(put);
        }
    }
    fayly.sort();
    Ok(fayly)
}

fn main() -> Itog<()> {
    let argumenty: Vec<String> = std::env::args().skip(1).collect();
    let [assets, kuda] = &argumenty[..] else {
        return Err("нужны две папки: assets и страница".into());
    };
    let (assets, kuda) = (PathBuf::from(assets), PathBuf::from(kuda));
    let mut paki = Paki {
        assets: assets.clone(),
        kuda,
        spisok: BTreeMap::new(),
    };

    // Нужно сразу: прежние аркады, герои и короткие звуки.
    let mut srazu: Vec<_> = KARTINKI.iter().map(|k| format!("arcades/{k}")).collect();
    srazu.extend(vse_v(&assets, "arcades/pozy")?);
    for geroy in GEROI {
        srazu.extend(vse_v(&assets, &format!("geroi/{geroy}"))?);
    }
    let mut srazu: Vec<_> = srazu.into_iter().map(kartinka).collect();
    let zvuki = kody_vseh_arkad()?
        .into_iter()
        .map(|k| zvuk(format!("zvuki/{k}.ogg")));
    srazu.extend(zvuki);
    paki.pachka("nachalo", srazu)?;

    let veshchi = vse_v(&assets, "arcades/veshchi")?;
    paki.pachka("veshchi", veshchi.into_iter().map(kartinka).collect())?;
    let plitki: Vec<_> = kody_igr()
        .map(|kod| format!("arcades/{kod}/plitka.jpg"))
        .filter(|p| assets.join(p).exists())
        .map(kartinka)
        .collect();
    paki.pachka("plitki", plitki)?;
    // Что герои говорят в самих играх. Остальное звучит только в городке.
    let v_igrah = ["poigraem", "start", "podskazka", "schet", "horosho", "konets"];
    let mut slova = vse_v(&assets, "rech")?;
    slova.retain(|g| v_igrah.iter().any(|k| g.contains(&format!("-{k}"))));
    for geroy in GEROI {
        let nachalo = format!("rech/{geroy}-");
        let svoi = slova.iter().filter(|g| g.starts_with(&nachalo));
        paki.pachka(&format!("slova-{geroy}"), svoi.cloned().map(zvuk).collect())?;
    }
    for kod in kody_igr() {
        let chasti = CHASTI_MUZYKI.map(|c| zvuk(format!("muzyka/muz-{kod}-{c}.ogg")));
        paki.pachka(&format!("igra-{kod}"), chasti.into())?;
    }
    let spisok = serde_json::to_string(&paki.spisok)?;
    fs::write(paki.kuda.join("paki.json"), spisok)?;
    Ok(())
}
