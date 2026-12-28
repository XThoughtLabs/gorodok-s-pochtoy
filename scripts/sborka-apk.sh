#!/usr/bin/env bash
# Сборка APK в образе Docker, без подписи. Запускается в Linux (на компьютере сборки
# это отдельная среда WSL), из любой папки:
#
#   scripts/sborka-apk.sh
#
# Подписывает готовый файл scripts/podpis.sh: ключ сборке не нужен.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p dist/android

# Предел памяти и процессора: на компьютере сборки рядом работают другие проекты,
# а все среды WSL делят одну память. Предел можно задать снаружи.
pamyat="${SBORKA_PAMYAT:-6g}"
yadra="${SBORKA_YADRA:-4}"

# Сеть хоста: сборке не нужен сетевой мост Docker.
docker build --network host --memory "$pamyat" --memory-swap "$pamyat" -t gorodok-apk docker/

versiya="$(sed -n 's/^version_name = "\([0-9.]*\)"$/\1/p' crates/app/Cargo.toml)"
apk="dist/android/gorodok-${versiya:?нет версии в crates/app/Cargo.toml}-bez-podpisi.apk"

# Папки target и registry свои у образа, чтобы не мешать сборке для Windows и не
# качать зависимости каждый раз. Упаковщик кладёт в APK все классы Java, какие найдёт
# в своей папке, поэтому оставшиеся от прошлой сборки сначала убираются.
docker run --rm --network host \
    --memory "$pamyat" --memory-swap "$pamyat" --cpus "$yadra" \
    -e CARGO_BUILD_JOBS="$yadra" \
    -e APK="$apk" \
    -v "$PWD":/src \
    -v gorodok-apk-target:/target \
    -v gorodok-apk-registry:/opt/cargo/registry \
    -e CARGO_TARGET_DIR=/target \
    gorodok-apk \
    bash -c 'set -e
        mkdir -p /target/android-artifacts
        find /target/android-artifacts -name "*.class" -delete
        cd crates/app
        cargo quad-apk build --release --nosign
        cp /target/android-artifacts/release/apk/gorodok.apk "/src/$APK"'

echo "== Что внутри APK"
docker run --rm --network none -v "$PWD":/src gorodok-apk bash -c "
    set -e
    aapt2 dump badging $apk | grep -E \"package:|[sS]dkVersion|application-label:|native-code|uses-permission\"
    echo '-- библиотеки:'; unzip -l $apk | grep -E 'lib/.*\.so' 
    echo '-- файлов игры:'; unzip -l $apk | grep -c 'assets/'
    echo '-- манифест:'; aapt2 dump xmltree --file AndroidManifest.xml $apk | grep -E 'allowBackup|screenOrientation|launchMode|configChanges|E: ' || true
"
sha256sum "$apk"
ls -la "$apk"
