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
# Папка ключа превращается в полный путь до перехода в репозиторий: иначе Docker
# принял бы короткое имя за свой том, и ключ оказался бы не там, где его ждут.
mkdir -p "${1:?Укажите папку ключа подписи}"
keys="$(cd "$1" && pwd)"
cd "$(dirname "$0")/.."
case "$keys/" in
    "$PWD"/*) echo "Папка ключа не должна лежать внутри репозитория: $keys"; exit 1 ;;
esac
mkdir -p dist/android

# Предел памяти и процессора: на компьютере сборки рядом работают другие проекты,
# а все среды WSL делят одну память. Предел можно задать снаружи.
pamyat="${SBORKA_PAMYAT:-6g}"
yadra="${SBORKA_YADRA:-4}"

# Сеть хоста: сборке не нужен сетевой мост Docker.
docker build --network host --memory "$pamyat" --memory-swap "$pamyat" -t gorodok-apk docker/

# Папки target и registry свои у образа, чтобы не мешать сборке для Windows и не
# качать зависимости каждый раз.
docker run --rm --network host \
    --memory "$pamyat" --memory-swap "$pamyat" --cpus "$yadra" \
    -e CARGO_BUILD_JOBS="$yadra" \
    -v "$PWD":/src \
    -v "$keys":/root/.android \
    -v gorodok-apk-target:/target \
    -v gorodok-apk-registry:/opt/cargo/registry \
    -e CARGO_TARGET_DIR=/target \
    gorodok-apk \
    bash -c 'cd crates/app && cargo quad-apk build --release && cp /target/android-artifacts/release/apk/gorodok.apk /src/dist/android/gorodok-proba.apk'

apk=dist/android/gorodok-proba.apk
echo "== Что внутри APK"
docker run --rm --network none -v "$PWD":/src gorodok-apk bash -c "
    set -e
    aapt2 dump badging $apk | grep -E \"package:|[sS]dkVersion|application-label:|native-code\"
    echo '-- библиотеки:'; unzip -l $apk | grep -E 'lib/.*\.so' 
    echo '-- файлов игры:'; unzip -l $apk | grep -c 'assets/'
    echo '-- манифест:'; aapt2 dump xmltree --file AndroidManifest.xml $apk | grep -E 'allowBackup|uses-permission|screenOrientation|configChanges|E: ' || true
    echo '-- подпись:'; apksigner verify --print-certs $apk | head -3
"
sha256sum "$apk"
ls -la "$apk"
