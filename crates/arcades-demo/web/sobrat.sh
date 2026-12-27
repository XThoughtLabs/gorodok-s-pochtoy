#!/bin/sh
# Собирает пробу мини-игр страницей для браузера.
# Запуск: web/sobrat.sh <куда положить>
# Один раз до этого: rustup target add wasm32-unknown-unknown
set -eu
# Путь считается от папки, где запустили, поэтому раскрываем его до перехода.
kuda=$(realpath -m "$1")
cd "$(dirname "$0")/.."
# Пачки на странице каждый раз создаются заново, поэтому не в папку игры.
if [ -e "$kuda/Cargo.toml" ] || [ -e "$kuda/.git" ]; then
    echo "Папка $kuda занята игрой, назовите другую" >&2
    exit 1
fi
# Функции звука движок берёт со страницы, поэтому при сборке их нет.
RUSTFLAGS="-C link-arg=--import-undefined" cargo build --release --target wasm32-unknown-unknown -p arcades-demo
cel=$(cargo metadata --format-version 1 --no-deps | sed 's/.*"target_directory":"\([^"]*\)".*/\1/')
spisok=$(cargo metadata --format-version 1 --filter-platform wasm32-unknown-unknown)
papka() { dirname "$(echo "$spisok" | grep -o "[^\"]*/$1-[0-9.]*/Cargo.toml" | head -1)"; }
mkdir -p "$kuda"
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
# Картинки, музыка и голоса лежат пачками: у каждой игры своя.
rm -f "$kuda"/*.json
cargo run --quiet -p arcades-view --example paki -- ../../assets "$kuda"
