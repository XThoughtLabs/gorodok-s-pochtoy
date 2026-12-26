//! Реплики: таблица слов для ядра и записи голосов.
//!
//! Слова берутся только из утверждённого списка `repliki/repliki-chernovik.json`,
//! руками их не набирают. Строка счёта («Раз! Два! Три!…») делится на слова: игра
//! говорит их по одному, и записаны они отдельными файлами.

use crate::{make_dir, read_json};
use kit::assets::Manifest;
use serde_json::{json, Value};
use std::path::Path;

/// Строки счёта: код кончается так, а слов в них пять.
const COUNT: &str = "-schet";
const COUNT_WORDS: usize = 5;
/// Папка готовых записей внутри `repliki`: имя файла это код реплики.
const VOICES: &str = "v-igru";
/// Частота звуков игры.
const RATE: u32 = 44_100;

pub fn run(src: &Path, out: &Path, manifest: &mut Manifest) -> Result<(), String> {
    let src = src.join("repliki");
    let table = table(&read_json(&src.join("repliki-chernovik.json"))?)?;
    make_dir(&out.join("data"))?;
    // По реплике на строку: так в истории видно, какая из них менялась.
    let rows: Vec<String> = table.iter().map(Value::to_string).collect();
    let text = format!("[\n{}\n]\n", rows.join(",\n"));
    std::fs::write(out.join("data/lines.json"), text).map_err(|e| format!("lines.json: {e}"))?;
    let codes: Vec<&str> = table.iter().filter_map(|l| l["code"].as_str()).collect();
    let recorded = voices(&src.join(VOICES), out, &codes, manifest)?;
    println!("реплик {}, записано {recorded}", codes.len());
    Ok(())
}

/// Плоская таблица: одна строка на одну запись голоса.
fn table(list: &Value) -> Result<Vec<Value>, String> {
    let array = |v: &Value, field: &str| -> Result<Vec<Value>, String> {
        v[field]
            .as_array()
            .cloned()
            .ok_or(format!("список реплик: нет поля {field}"))
    };
    let mut out = Vec::new();
    for hero in array(list, "heroes")? {
        for group in array(&hero, "groups")? {
            for line in array(&group, "lines")? {
                let field = |name: &str| {
                    line[name]
                        .as_str()
                        .map(str::to_string)
                        .ok_or(format!("реплика {}: нет поля {name}", line["n"]))
                };
                let (code, text) = (field("code")?, field("text")?);
                let role = match field("role")?.as_str() {
                    "обязательная" => "mandatory",
                    "инструкция" => "instruction",
                    "отзыв" => "feedback",
                    other => return Err(format!("{code}: неизвестная роль {other}")),
                };
                let mut put = |code: String, text: &str| -> Result<(), String> {
                    out.push(json!({
                        "code": code,
                        "who": hero["key"],
                        "text": text,
                        "role": role,
                        "mood": field("mood")?,
                        "when": field("when")?,
                        "n": line["n"],
                    }));
                    Ok(())
                };
                if code.ends_with(COUNT) {
                    let words: Vec<&str> = text.split_whitespace().collect();
                    if words.len() != COUNT_WORDS {
                        return Err(format!("{code}: слов {}, а нужно пять", words.len()));
                    }
                    for (i, word) in words.iter().enumerate() {
                        put(format!("{code}-{}", i + 1), word)?;
                    }
                } else {
                    put(code, &text)?;
                }
            }
        }
    }
    Ok(out)
}

/// Кладёт в игру готовые записи. Записи с незнакомым кодом нет места, это ошибка.
fn voices(
    src: &Path,
    out: &Path,
    codes: &[&str],
    manifest: &mut Manifest,
) -> Result<usize, String> {
    if !src.is_dir() {
        return Ok(0);
    }
    make_dir(&out.join("rech"))?;
    let mut count = 0;
    for entry in std::fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_none_or(|e| e != "ogg") {
            continue;
        }
        let code = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if !codes.contains(&code) {
            return Err(format!("{code}: такой реплики нет в списке"));
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{code}: {e}"))?;
        let info = kit::ogg::check(&bytes).map_err(|e| format!("{code}: {e}"))?;
        if info.rate != RATE {
            return Err(format!("{code}: частота {}", info.rate));
        }
        let rel = format!("rech/{code}.ogg");
        std::fs::write(out.join(&rel), &bytes).map_err(|e| format!("{rel}: {e}"))?;
        manifest.sounds.insert(code.to_string(), rel);
        count += 1;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(code: &str, text: &str, role: &str) -> Value {
        json!({"heroes": [{"key": "belka", "groups": [{"lines": [
            {"n": 7, "code": code, "text": text, "role": role, "mood": "весело", "when": "тут"}
        ]}]}]})
    }

    #[test]
    fn line_keeps_its_words_and_role() {
        let t = table(&list("belka-gosti", "Заходи скорее!", "отзыв")).unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(t[0]["code"], "belka-gosti");
        assert_eq!(t[0]["who"], "belka");
        assert_eq!(t[0]["text"], "Заходи скорее!");
        assert_eq!(t[0]["role"], "feedback");
    }

    #[test]
    fn counting_is_cut_into_words() {
        let t = table(&list(
            "belka-schet",
            "Раз! Два! Три! Четыре! Пять!",
            "отзыв",
        ))
        .unwrap();
        let words: Vec<_> = t.iter().map(|l| (&l["code"], &l["text"])).collect();
        assert_eq!(words[0], (&json!("belka-schet-1"), &json!("Раз!")));
        assert_eq!(words[4], (&json!("belka-schet-5"), &json!("Пять!")));
        assert!(table(&list("belka-schet", "Раз! Два!", "отзыв")).is_err());
    }

    #[test]
    fn unknown_role_is_an_error() {
        assert!(table(&list("belka-gosti", "Заходи!", "крик")).is_err());
    }
}
