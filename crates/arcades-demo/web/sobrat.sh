#!/bin/sh
# Собирает пробу аркад страницей для браузера.
# Запуск: web/sobrat.sh <папка со звуками> <куда положить>
# Один раз до этого: rustup target add wasm32-unknown-unknown
set -eu
# Пути считаются от папки, где запустили, поэтому раскрываем их до перехода.
zvuki=$(realpath "$1")
kuda=$(realpath -m "$2")
cd "$(dirname "$0")/.."
# Функции звука движок берёт со страницы, поэтому при сборке их нет.
RUSTFLAGS="-C link-arg=--import-undefined" cargo build --release --target wasm32-unknown-unknown -p arcades-demo
cel=$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')
spisok=$(cargo metadata --format-version 1 --filter-platform wasm32-unknown-unknown)
papka() { dirname "$(echo "$spisok" | grep -o "[^\"]*/$1-[0-9.]*/Cargo.toml" | head -1)"; }
mkdir -p "$kuda/resursy/zvuki" "$kuda/resursy/muzyka"
cp web/index.html "$kuda/"
cp "$cel/wasm32-unknown-unknown/release/arcades-demo.wasm" "$kuda/"
# Из движка нужны только рисование с вводом и звук. Готовый общий файл macroquad
# не берём: его сетевая часть при загрузке даёт ошибку, а сети в игре нет.
{
    cat "$(papka miniquad)/js/gl.js"
    echo '(function () {'
    cat "$(papka quad-snd)/js/audio.js"
    echo '}());'
} > "$kuda/dvizhok.js"
# Какие звуки нужны, говорят таблицы самих аркад.
fayly=$(cargo run --quiet -p arcades-view --example spisok-zvukov)
for f in $fayly; do
    cp "$zvuki/$f" "$kuda/resursy/$f"
done
