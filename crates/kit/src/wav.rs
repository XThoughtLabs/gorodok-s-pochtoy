//! Простые звуки, посчитанные в памяти, в виде файла WAV (16 бит, моно).
//!
//! Пробной сборке нужны звуки, чтобы проверить вывод звука на Windows и Android,
//! а настоящих звуков игры ещё нет. Эти звуки не скачаны и ничьих прав не задевают.

use std::f32::consts::TAU;

pub const SAMPLE_RATE: u32 = 44_100;

/// Упаковывает отсчёты от −1 до 1 в файл WAV.
pub fn wav_bytes(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // моно
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn seconds(n: f32) -> usize {
    (n * SAMPLE_RATE as f32) as usize
}

/// Короткий мягкий стук: отклик на касание.
pub fn tap() -> Vec<f32> {
    let n = seconds(0.09);
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let freq = 520.0 - 1800.0 * t;
            (TAU * freq * t).sin() * (-t * 45.0).exp() * 0.6
        })
        .collect()
}

/// Колокольчик из нескольких нот подряд: герой радуется.
pub fn chime(notes: &[f32]) -> Vec<f32> {
    let step = seconds(0.11);
    let tail = seconds(0.45);
    let mut out = vec![0.0f32; step * notes.len() + tail];
    for (k, &freq) in notes.iter().enumerate() {
        for i in 0..(step + tail) {
            let idx = k * step + i;
            if idx >= out.len() {
                break;
            }
            let t = i as f32 / SAMPLE_RATE as f32;
            let attack = (t * 200.0).min(1.0);
            let body = (TAU * freq * t).sin() + 0.35 * (TAU * freq * 2.0 * t).sin();
            out[idx] += body * attack * (-t * 7.0).exp() * 0.28;
        }
    }
    out
}

/// Тихий ровный фон на четыре секунды, который повторяется без щелчка: все частоты
/// укладываются в отрезок целое число раз.
pub fn ambience() -> Vec<f32> {
    let len = 4.0f32;
    let n = seconds(len);
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let swell = 0.75 + 0.25 * (TAU * t / len).sin();
            let a = (TAU * 220.0 * t).sin();
            let b = (TAU * 277.25 * t).sin();
            let c = (TAU * 329.75 * t).sin();
            (a + 0.7 * b + 0.6 * c) * swell * 0.06
        })
        .collect()
}

/// Негромкий перестук колёс тележки, повторяется без щелчка.
pub fn wheels() -> Vec<f32> {
    let n = seconds(0.5);
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let beat = (t * 4.0).fract();
            let knock = (TAU * 140.0 * beat / 4.0).sin() * (-beat * 9.0).exp();
            let edge = (t * 2.0 * std::f32::consts::PI).sin().abs().min(1.0);
            knock * 0.35 * edge.max(0.2)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_well_formed() {
        let w = wav_bytes(&[0.0, 1.0, -1.0, 2.0]);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(
            u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize,
            w.len() - 8
        );
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 8);
        assert_eq!(i16::from_le_bytes(w[46..48].try_into().unwrap()), 32767);
        assert_eq!(i16::from_le_bytes(w[48..50].try_into().unwrap()), -32767);
        // Значение вне пределов обрезается, а не переполняется.
        assert_eq!(i16::from_le_bytes(w[50..52].try_into().unwrap()), 32767);
    }

    #[test]
    fn sounds_are_not_silent_and_do_not_clip() {
        for (name, s) in [
            ("tap", tap()),
            ("chime", chime(&[523.25, 659.25, 783.99])),
            ("ambience", ambience()),
            ("wheels", wheels()),
        ] {
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.02, "{name} молчит");
            assert!(peak <= 1.0, "{name} перегружен: {peak}");
            assert!(s.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn ambience_loops_without_a_jump() {
        let s = ambience();
        // Первый отсчёт и тот, что шёл бы после последнего, совпадают.
        let step = (s[1] - s[0]).abs();
        assert!((s[0] - s[s.len() - 1]).abs() < step * 3.0 + 1e-3);
    }
}
