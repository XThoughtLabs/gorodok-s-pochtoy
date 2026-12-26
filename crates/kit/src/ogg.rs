//! Проверка звукового файла до того, как его отдать движку.
//!
//! Движок разбирает Ogg Vorbis с одним или двумя каналами. На испорченном файле и на
//! другом числе каналов он останавливает программу, поэтому такой файл отсеивается
//! здесь: у каждой страницы сверяются контрольная сумма и порядковый номер, у файла
//! один поток с началом и концом, у заголовка число каналов и частота.

/// Частота звуков игры. При другой частоте движок пересчитывает звук грубо, а на
/// длинном файле выходит за край массива.
pub const RATE: u32 = 44_100;

/// Что известно о звуке из заголовков.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OggInfo {
    pub channels: u8,
    pub rate: u32,
    pub seconds: f32,
}

/// Проверяет файл целиком. Ошибка означает: этот файл движку отдавать нельзя.
pub fn check(bytes: &[u8]) -> Result<OggInfo, String> {
    let mut at = 0;
    let mut pages = 0u32;
    let mut head: Option<(u8, u32)> = None;
    let mut samples = 0u64;
    let mut ended = false;
    let mut stream = 0;
    while at < bytes.len() {
        let page = Page::parse(&bytes[at..]).map_err(|e| format!("страница {pages}: {e}"))?;
        if ended {
            return Err("после последней страницы есть лишнее".into());
        }
        if page.first != (pages == 0) || page.number != pages {
            return Err(format!("страница {pages}: пропущена или не на месте"));
        }
        if pages == 0 {
            head = Some(vorbis_head(page.data)?);
            stream = page.stream;
        } else if page.stream != stream {
            return Err(format!("страница {pages}: из другого звука"));
        }
        // Место конца страницы в отсчётах; «минус один» означает «страница без конца кадра».
        if page.position != u64::MAX {
            samples = samples.max(page.position);
        }
        ended = page.last;
        pages += 1;
        at += page.length;
    }
    let (channels, rate) = head.ok_or("пустой файл")?;
    if !ended {
        return Err("файл обрезан: нет последней страницы".into());
    }
    if samples == 0 {
        return Err("в файле нет звука".into());
    }
    Ok(OggInfo {
        channels,
        rate,
        seconds: samples as f32 / rate as f32,
    })
}

struct Page<'a> {
    position: u64,
    stream: u32,
    number: u32,
    first: bool,
    last: bool,
    data: &'a [u8],
    length: usize,
}

impl Page<'_> {
    fn parse(b: &[u8]) -> Result<Page<'_>, String> {
        if b.len() < 27 || !b.starts_with(b"OggS") {
            return Err("нет заголовка Ogg".into());
        }
        let table = 27 + b[26] as usize;
        let sizes = b.get(27..table).ok_or("обрезана таблица")?;
        let length = table + sizes.iter().map(|&s| s as usize).sum::<usize>();
        let page = b.get(..length).ok_or("обрезаны данные")?;
        let word = |i: usize| u32::from_le_bytes([page[i], page[i + 1], page[i + 2], page[i + 3]]);
        if crc(page) != word(22) {
            return Err("не сходится контрольная сумма".into());
        }
        let mut position = [0u8; 8];
        position.copy_from_slice(&page[6..14]);
        Ok(Page {
            position: u64::from_le_bytes(position),
            stream: word(14),
            number: word(18),
            first: page[5] & 2 != 0,
            last: page[5] & 4 != 0,
            data: &page[table..],
            length,
        })
    }
}

/// Число каналов и частота из первого заголовка Vorbis.
fn vorbis_head(data: &[u8]) -> Result<(u8, u32), String> {
    if data.len() < 16 || &data[..7] != b"\x01vorbis" {
        return Err("это не Vorbis".into());
    }
    let channels = data[11];
    let rate = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
    if !matches!(channels, 1 | 2) {
        return Err(format!("каналов {channels}, движок умеет один или два"));
    }
    if rate != RATE {
        return Err(format!("частота {rate}, нужна {RATE}"));
    }
    Ok((channels, rate))
}

/// Контрольная сумма страницы Ogg: многочлен 0x04c11db7, поле суммы считается нулём.
fn crc(page: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut r = (i as u32) << 24;
            let mut k = 0;
            while k < 8 {
                r = if r & 0x8000_0000 != 0 {
                    (r << 1) ^ 0x04c1_1db7
                } else {
                    r << 1
                };
                k += 1;
            }
            t[i] = r;
            i += 1;
        }
        t
    };
    page.iter().enumerate().fold(0u32, |sum, (i, &b)| {
        let b = if (22..26).contains(&i) { 0 } else { b };
        (sum << 8) ^ TABLE[((sum >> 24) as u8 ^ b) as usize]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(number: u32, position: u64, flags: u8, data: &[u8]) -> Vec<u8> {
        let mut p = b"OggS\0".to_vec();
        p.push(flags);
        p.extend(position.to_le_bytes());
        p.extend(7u32.to_le_bytes());
        p.extend(number.to_le_bytes());
        p.extend([0; 4]);
        p.push(1);
        p.push(data.len() as u8);
        p.extend(data);
        let sum = crc(&p);
        p[22..26].copy_from_slice(&sum.to_le_bytes());
        p
    }

    fn head(channels: u8, rate: u32) -> Vec<u8> {
        let mut d = b"\x01vorbis\0\0\0\0".to_vec();
        d.push(channels);
        d.extend(rate.to_le_bytes());
        d.extend([0; 14]);
        page(0, 0, 2, &d)
    }

    fn pages() -> [Vec<u8>; 4] {
        [
            head(2, RATE),
            page(1, 0, 0, b"abc"),
            page(2, 44_100, 0, b"def"),
            page(3, 88_200, 4, b"ghi"),
        ]
    }

    fn whole() -> Vec<u8> {
        pages().concat()
    }

    #[test]
    fn whole_file_gives_channels_rate_and_length() {
        assert_eq!(
            check(&whole()),
            Ok(OggInfo {
                channels: 2,
                rate: RATE,
                seconds: 2.0
            })
        );
    }

    #[test]
    fn any_single_broken_byte_is_noticed() {
        let good = whole();
        for i in 0..good.len() {
            let mut bad = good.clone();
            bad[i] ^= 0x10;
            assert!(check(&bad).is_err(), "байт {i}");
        }
    }

    #[test]
    fn file_cut_at_any_place_is_refused() {
        let good = whole();
        for n in 0..good.len() {
            assert!(check(&good[..n]).is_err(), "длина {n}");
        }
    }

    #[test]
    fn more_than_two_channels_and_other_formats_are_refused() {
        let mut six = head(6, RATE);
        six.extend(page(1, 1000, 4, b"x"));
        assert!(check(&six).is_err());
        assert!(check(b"RIFF....WAVEfmt ").is_err());
        assert!(check(&page(0, 100, 6, b"OpusHead\x01\x02........")).is_err());
        let mut slow = head(1, 22_050);
        slow.extend(page(1, 1000, 4, b"x"));
        assert!(check(&slow).is_err());
    }

    #[test]
    fn lost_repeated_or_swapped_page_and_two_glued_files_are_refused() {
        let p = pages();
        for i in 0..p.len() {
            let mut lost = p.to_vec();
            lost.remove(i);
            assert!(check(&lost.concat()).is_err(), "без страницы {i}");
            let mut twice = p.to_vec();
            twice.insert(i, p[i].clone());
            assert!(check(&twice.concat()).is_err(), "страница {i} дважды");
        }
        let mut swapped = p.to_vec();
        swapped.swap(1, 2);
        assert!(check(&swapped.concat()).is_err());
        assert!(check(&[whole(), whole()].concat()).is_err());
    }
}
