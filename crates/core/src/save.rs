//! Сохранение: снимок состояния, его текст и выбор между двумя файлами.
//!
//! Файлов два (раздел 17 архитектуры): новый снимок всегда заменяет более старый,
//! последний записанный при этом не трогается. Читает и пишет файлы оболочка, здесь
//! только текст и решение, какой снимок взять.
//!
//! Файл это две строки: заголовок с версией, номером записи и контрольной суммой, и
//! сам снимок.

use crate::day::Life;
use serde::{Deserialize, Serialize};

/// Версия формата. Файл с большей версией игра не трогает. Первая версия хранила только
/// место тележки: она читается, день в ней начинается с утра.
pub const FORMAT: u32 = 2;
const OLDEST: u32 = 1;

/// Всё, что нужно, чтобы продолжить с того же места.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub cart_x: f32,
    pub cart_y: f32,
    /// Тележка смотрит влево.
    pub cart_left: bool,
    /// День, марки, подарки, ступени и настройки. В чьём доме идёт игра, говорит
    /// начатое задание.
    #[serde(default)]
    pub life: Life,
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: u32,
    record: u64,
    sum: String,
}

/// Текст файла с номером записи.
pub fn encode(record: u64, snapshot: &Snapshot) -> String {
    let body = serde_json::to_string(snapshot).unwrap_or_default();
    let header = Header {
        format: FORMAT,
        record,
        sum: sum(record, &body),
    };
    let header = serde_json::to_string(&header).unwrap_or_default();
    format!("{header}\n{body}\n")
}

/// Контрольная сумма FNV-1a по номеру записи и телу. От случайной порчи, не от подделки.
fn sum(record: u64, body: &str) -> String {
    let bytes = record
        .to_le_bytes()
        .into_iter()
        .chain(body.as_bytes().iter().copied());
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Что нашлось в одном файле.
// Их всего два, и живут они только при запуске: экономить на снимке незачем.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum Slot {
    /// Файла нет.
    Missing,
    /// Файл есть, но прочитать его не удалось. Писать в него нельзя.
    Unreadable,
    /// Содержимое испорчено.
    Damaged,
    /// Файл записала более новая версия игры.
    Newer,
    Good {
        record: u64,
        snapshot: Snapshot,
    },
}

/// Разбирает содержимое файла.
pub fn decode(bytes: &[u8]) -> Slot {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Slot::Damaged;
    };
    let Some((head, rest)) = text.split_once('\n') else {
        return Slot::Damaged;
    };
    // Версия читается отдельно: у более новой версии заголовок может быть другим.
    let version = serde_json::from_str::<serde_json::Value>(head)
        .ok()
        .and_then(|v| v["format"].as_u64());
    match version {
        Some(v) if v > FORMAT as u64 => return Slot::Newer,
        Some(v) if v >= OLDEST as u64 => {}
        _ => return Slot::Damaged,
    }
    let Ok(header) = serde_json::from_str::<Header>(head) else {
        return Slot::Damaged;
    };
    let Some(body) = rest.strip_suffix('\n') else {
        return Slot::Damaged;
    };
    if sum(header.record, body) != header.sum {
        return Slot::Damaged;
    }
    match serde_json::from_str(body) {
        Ok(snapshot) => Slot::Good {
            record: header.record,
            snapshot,
        },
        Err(_) => Slot::Damaged,
    }
}

/// Чем кончилось чтение сохранения.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadStatus {
    /// Файлов нет: первый запуск.
    NoFile,
    /// Взят самый новый снимок.
    Newest,
    /// Новейший файл испорчен, взят запасной.
    Spare,
    /// Целого снимка нет, игра начинается заново.
    Damaged,
    /// Один из файлов записан более новой версией игры.
    NewerVersion,
    /// Один из файлов не читается.
    ReadError,
}

/// Какой снимок взять из двух файлов и чем считать чтение.
pub fn choose(slots: &[Slot; 2]) -> (Option<Snapshot>, LoadStatus) {
    let mut best: Option<(u64, &Snapshot)> = None;
    for s in slots {
        if let Slot::Good { record, snapshot } = s {
            let record = *record;
            if best.is_none_or(|(r, _)| record > r) {
                best = Some((record, snapshot));
            }
        }
    }
    let has = |kind: Slot| slots.contains(&kind);
    let status = if has(Slot::Unreadable) {
        LoadStatus::ReadError
    } else if has(Slot::Newer) {
        LoadStatus::NewerVersion
    } else if has(Slot::Damaged) {
        match best {
            Some(_) => LoadStatus::Spare,
            None => LoadStatus::Damaged,
        }
    } else if best.is_some() {
        LoadStatus::Newest
    } else {
        LoadStatus::NoFile
    };
    (best.map(|(_, s)| s.clone()), status)
}

/// Куда и с каким номером писать следующий снимок: (номер файла, номер записи).
///
/// Пишем туда, где терять нечего: в пустой или испорченный файл, иначе в более старый.
/// `None`, пока хоть один файл не читается: в нём может лежать более новый снимок.
pub fn next_write(slots: &[Slot; 2]) -> Option<(usize, u64)> {
    let record = |s: &Slot| match *s {
        Slot::Good { record, .. } => Some(record),
        _ => None,
    };
    if slots
        .iter()
        .any(|s| matches!(s, Slot::Unreadable | Slot::Newer))
    {
        return None;
    }
    let newest = slots.iter().filter_map(record).max().unwrap_or(0);
    let place = match (record(&slots[0]), record(&slots[1])) {
        (None, _) => 0,
        (_, None) => 1,
        (Some(a), Some(b)) => usize::from(b < a),
    };
    Some((place, newest + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Snapshot {
        let mut life = Life::default().tidy(9);
        life.morning(Some(20813));
        life.show_letters();
        let to = life.day.letters[0];
        life.choose(to);
        life.enter(to);
        Snapshot {
            cart_x: 505.0,
            cart_y: 745.5,
            cart_left: true,
            life,
        }
    }

    fn good(record: u64) -> Slot {
        Slot::Good {
            record,
            snapshot: Snapshot {
                cart_x: record as f32,
                ..sample()
            },
        }
    }

    #[test]
    fn text_is_read_back() {
        let text = encode(12, &sample());
        assert_eq!(
            decode(text.as_bytes()),
            Slot::Good {
                record: 12,
                snapshot: sample()
            }
        );
    }

    #[test]
    fn cut_or_changed_text_is_damaged_and_never_panics() {
        let text = encode(12, &sample());
        for n in 0..text.len() {
            assert_eq!(decode(&text.as_bytes()[..n]), Slot::Damaged, "длина {n}");
        }
        for i in 0..text.len() {
            let mut bad = text.clone().into_bytes();
            bad[i] ^= 1;
            assert!(!matches!(decode(&bad), Slot::Good { .. }), "байт {i}");
        }
        assert_eq!(decode(&[0xff, 0xfe, 0]), Slot::Damaged);
        assert_eq!(decode(b"{\"format\":0}\n{}\n"), Slot::Damaged);
    }

    #[test]
    fn newer_format_is_recognised_whatever_is_inside() {
        assert_eq!(
            decode(b"{\"format\":3,\"chto-to\":[1]}\n\xd0\x90\n"),
            Slot::Newer
        );
    }

    /// Такой файл записала сборка этапа 1.
    #[test]
    fn first_format_is_read_and_its_day_starts_from_the_morning() {
        let body = r#"{"house":"kot","cart_x":505.0,"cart_y":745.0,"cart_left":true}"#;
        let head = format!(r#"{{"format":1,"record":7,"sum":"{}"}}"#, sum(7, body));
        let Slot::Good { record, snapshot } = decode(format!("{head}\n{body}\n").as_bytes()) else {
            panic!("не читается")
        };
        assert_eq!((record, snapshot.cart_y), (7, 745.0));
        assert_eq!(snapshot.life, Life::default());
    }

    #[test]
    fn newest_whole_snapshot_wins() {
        let x = |slots: [Slot; 2]| {
            let (s, status) = choose(&slots);
            (s.map(|s| s.cart_x as u64), status)
        };
        use Slot::*;
        assert_eq!(x([Missing, Missing]), (None, LoadStatus::NoFile));
        assert_eq!(x([good(4), good(5)]), (Some(5), LoadStatus::Newest));
        assert_eq!(x([good(6), good(5)]), (Some(6), LoadStatus::Newest));
        assert_eq!(x([good(6), Missing]), (Some(6), LoadStatus::Newest));
        assert_eq!(x([Damaged, good(5)]), (Some(5), LoadStatus::Spare));
        assert_eq!(x([Damaged, Damaged]), (None, LoadStatus::Damaged));
        assert_eq!(x([Damaged, Missing]), (None, LoadStatus::Damaged));
        assert_eq!(x([Newer, good(5)]), (Some(5), LoadStatus::NewerVersion));
        assert_eq!(x([good(5), Unreadable]), (Some(5), LoadStatus::ReadError));
    }

    #[test]
    fn next_write_never_goes_over_the_last_good_snapshot() {
        use Slot::*;
        assert_eq!(next_write(&[Missing, Missing]), Some((0, 1)));
        assert_eq!(next_write(&[good(1), Missing]), Some((1, 2)));
        assert_eq!(next_write(&[good(1), good(2)]), Some((0, 3)));
        assert_eq!(next_write(&[good(3), good(2)]), Some((1, 4)));
        assert_eq!(next_write(&[good(3), Damaged]), Some((1, 4)));
        assert_eq!(next_write(&[Damaged, good(3)]), Some((0, 4)));
        // Непонятный файл не трогаем.
        assert_eq!(next_write(&[good(3), Unreadable]), None);
        assert_eq!(next_write(&[Newer, good(3)]), None);
    }
}
