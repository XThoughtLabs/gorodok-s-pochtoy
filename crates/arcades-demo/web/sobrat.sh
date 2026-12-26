#!/bin/sh
# Собирает пробу аркад страницей для браузера.
# Запуск: web/sobrat.sh <папка со звуками> <куда положить>
set -eu
zvuki=$1
kuda=$2
cd "$(dirname "$0")/.."
# Функции звука движок берёт со страницы, поэтому при сборке их нет.
RUSTFLAGS="-C link-arg=--import-undefined" cargo build --release --target wasm32-unknown-unknown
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
for z in podskazka korzinka-edet oreh-v-korzinku-1 oreh-v-korzinku-2 oreh-v-korzinku-3 \
    oreh-v-travu-1 oreh-v-travu-2 shar-podnyalsya pyh-1 pyh-2 oblako-1 oblako-2 \
    lesenka-1 lesenka-2 lesenka-3 lesenka-4 lesenka-5 kolokol-1 kolokol-2 kolokol-3 kolokol-4 kolokol-5; do
    cp "$zvuki/zvuki/$z.ogg" "$kuda/resursy/zvuki/"
done
for a in orehopad shar; do
    for c in vstuplenie osnova poluchaetsya pochti final; do
        cp "$zvuki/muzyka/muz-$a-$c.ogg" "$kuda/resursy/muzyka/"
    done
done
