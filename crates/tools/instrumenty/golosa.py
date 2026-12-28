#!/usr/bin/env python3
"""Готовит записи голоса для игры: MP3 в Ogg Vorbis, 44 100 Гц, моно.

Запуск: golosa.py <папка с записями> <папка для готовых> [код ...]

Тишина в начале и в конце обрезается, громкость речи у всех записей одна и та же, самый
громкий миг не доходит до предела. Имя файла это код реплики, оно не меняется. Коды в
конце команды ограничивают работу этими репликами. Нужны ffmpeg и numpy.
"""

import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

RATE = 44_100
# Громкость речи и предел самого громкого мига, в децибелах от полной шкалы.
SPEECH_DB = -19.0
PEAK_DB = -1.5
# Тише этого, считая от громкости самой речи, уже тишина.
SILENCE_DB = -38.0
# Сколько тишины остаётся по краям, секунды.
BEFORE, AFTER = 0.03, 0.08
WINDOW = RATE // 50


def decibels(x):
    return 20 * np.log10(np.maximum(x, 1e-9))


def loudness(sound):
    """Громкость каждого отрезка в 20 мс."""
    n = len(sound) // WINDOW
    parts = sound[: n * WINDOW].reshape(n, WINDOW)
    return decibels(np.sqrt((parts**2).mean(axis=1)))


def prepare(sound):
    levels = loudness(sound)
    top = np.percentile(levels, 90)
    loud = np.flatnonzero(levels > top + SILENCE_DB)
    if not len(loud) or top < -60:
        raise ValueError("запись пустая")
    start = max(0, loud[0] * WINDOW - int(BEFORE * RATE))
    end = min(len(sound), (loud[-1] + 1) * WINDOW + int(AFTER * RATE))
    sound = sound[start:end]
    # Громкость меряется только там, где говорят: паузы между словами её не занижают.
    speech = levels[levels > top - 20]
    gain = SPEECH_DB - 10 * np.log10(np.mean(10 ** (speech / 10)))
    gain = min(gain, PEAK_DB - decibels(np.abs(sound).max()))
    sound = sound * 10 ** (gain / 20)
    # Края без щелчка.
    fade = np.linspace(0, 1, int(0.005 * RATE), dtype=np.float32)
    sound[: len(fade)] *= fade
    sound[-len(fade) :] *= fade[::-1]
    return sound.astype(np.float32)


def convert(source, out):
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(source), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"],
        check=True,
        capture_output=True,
    ).stdout
    sound = prepare(np.frombuffer(raw, dtype=np.float32))
    target = out / f"{source.stem}.ogg"
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-"]
        + ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact"]
        + ["-c:a", "libvorbis", "-q:a", "5", str(target)],
        input=sound.tobytes(),
        check=True,
    )
    speech = loudness(sound)
    return source.stem, len(raw) / 4 / RATE, len(sound) / RATE, float(np.percentile(speech, 90))


def main():
    source, out, only = Path(sys.argv[1]), Path(sys.argv[2]), set(sys.argv[3:])
    out.mkdir(parents=True, exist_ok=True)
    files = sorted(f for f in source.glob("*.mp3") if not only or f.stem in only)
    with ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(lambda f: convert(f, out), files))
    for code, before, after, level in rows:
        print(f"{code}\t{before:.2f}\t{after:.2f}\t{level:.1f}")
    print(f"готово {len(rows)}, секунд {sum(r[2] for r in rows):.0f}")


if __name__ == "__main__":
    main()
