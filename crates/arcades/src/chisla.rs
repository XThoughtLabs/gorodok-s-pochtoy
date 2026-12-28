//! Числа настройки: текст из строк `имя = целое`.
//!
//! Пустые строки пропускаются, всё после `#` считается пояснением. Метка
//! порядка байтов в начале файла (её ставят редакторы Windows) отбрасывается.
//! Неизвестное имя или не число это ошибка: опечатка в файле не должна
//! остаться незамеченной. Верные строки при этом всё равно принимаются, чтобы
//! одна опечатка не выключила, например, мёртвую зону экрана.

#[derive(Debug, PartialEq, Eq)]
pub struct Oshibka {
    pub stroka: usize,
    pub tekst: String,
}

/// Разбирает текст и для каждой пары вызывает `prinyat(имя, значение)`.
/// `prinyat` возвращает `false`, если имя ей не знакомо.
///
/// Разбор не останавливается на плохой строке: все верные строки приняты,
/// а возвращается первая найденная ошибка.
pub fn razobrat(tekst: &str, mut prinyat: impl FnMut(&str, i32) -> bool) -> Result<(), Oshibka> {
    let mut pervaya: Option<Oshibka> = None;
    let tekst = tekst.strip_prefix('\u{feff}').unwrap_or(tekst);
    for (i, syraya) in tekst.lines().enumerate() {
        let stroka = syraya.split('#').next().unwrap_or("").trim();
        if stroka.is_empty() {
            continue;
        }
        let pochemu = match stroka.split_once('=') {
            None => Some("нет знака ="),
            Some((imya, znachenie)) => match znachenie.trim().parse::<i32>() {
                Err(_) => Some("значение не целое число"),
                Ok(chislo) if !prinyat(imya.trim(), chislo) => Some("неизвестное имя"),
                Ok(_) => None,
            },
        };
        if let (Some(pochemu), None) = (pochemu, &pervaya) {
            pervaya = Some(Oshibka {
                stroka: i + 1,
                tekst: format!("{pochemu}: {stroka}"),
            });
        }
    }
    match pervaya {
        Some(o) => Err(o),
        None => Ok(()),
    }
}

/// Значение в пределах; число вне пределов считается ошибкой настройки и
/// заменяется ближайшим допустимым, чтобы игра не могла зависнуть.
pub fn v_predelah(znachenie: i32, min: i32, max: i32) -> i32 {
    znachenie.clamp(min, max)
}
