#!/usr/bin/env bash
# Сборка APK в образе Docker. Запускается в Linux (на компьютере сборки это
# отдельная среда WSL), из корня репозитория:
#
#   scripts/sborka-apk.sh <папка ключа>
#
# Папка ключа лежит вне репозитория. В ней хранится ключ подписи пробных сборок
# (debug.keystore); если его нет, он создаётся при первой сборке. Пока ключ тот же,
# новая сборка ставится поверх прежней без удаления.
set -euo pipefail
cd "$(dirname "$0")/.."

keys="${1:?Укажите папку ключа подписи}"
mkdir -p "$keys" dist/android

docker build -t gorodok-apk docker/

# Папки target и registry свои у образа, чтобы не мешать сборке для Windows и не
# качать зависимости каждый раз.
docker run --rm \
    -v "$PWD":/src \
    -v "$keys":/root/.android \
    -v gorodok-apk-target:/target \
    -v gorodok-apk-registry:/opt/cargo/registry \
    -e CARGO_TARGET_DIR=/target \
    gorodok-apk \
    bash -c 'cd crates/app && cargo quad-apk build --release && cp /target/android-artifacts/release/apk/gorodok.apk /src/dist/android/gorodok-proba.apk'

apk=dist/android/gorodok-proba.apk
echo "== Что внутри APK"
docker run --rm -v "$PWD":/src gorodok-apk bash -c "
    set -e
    aapt2 dump badging $apk | grep -E \"package:|sdkVersion|targetSdkVersion|application-label:|native-code\"
    echo '-- библиотеки:'; unzip -l $apk | grep -E 'lib/.*\.so' 
    echo '-- файлов игры:'; unzip -l $apk | grep -c 'assets/'
    echo '-- подпись:'; apksigner verify --print-certs $apk | head -3
"
sha256sum "$apk"
ls -la "$apk"
