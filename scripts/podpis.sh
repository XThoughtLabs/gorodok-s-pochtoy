#!/usr/bin/env bash
# Подписывает собранные APK постоянным ключом и готовит их к выкладке.
#
#   scripts/podpis.sh <папка ключа> dist/android/gorodok-1.0-bez-podpisi.apk ...
#
# Для каждой версии появляется папка dist/vykladka/v<версия>: файл игры
# gorodok-android.apk и описание update.json, по которому игра узнаёт о новой версии.
# Пароль вводит владелец, один раз на все файлы, на экране его не видно.
set -euo pipefail

if [ "${1:-}" = --vnutri ]; then
    # Эта часть идёт внутри образа, из папки репозитория.
    shift
    read -rsp 'Пароль ключа: ' PAROL; echo
    export PAROL
    for apk in "$@"; do
        versiya="$(aapt2 dump badging "$apk" | sed -n "s/^package:.* versionName='\([0-9]*\.[0-9]*\)'.*/\1/p")"
        [ -n "$versiya" ] || { echo "Не видно версии: $apk"; exit 1; }
        papka="dist/vykladka/v$versiya"
        gotovo="$papka/gorodok-android.apk"
        mkdir -p "$papka"
        apksigner sign --ks "${KEYS:-/keys}/gorodok.jks" --ks-key-alias gorodok --ks-pass env:PAROL \
            --v4-signing-enabled false --out "$gotovo" "$apk"
        echo "== Версия $versiya: $gotovo"
        apksigner verify --print-certs "$gotovo" | grep 'SHA-256'
        summa="$(sha256sum "$gotovo" | cut -d' ' -f1)"
        printf '{"version":"%s","size":%s,"sha256":"%s"}\n' \
            "$versiya" "$(stat -c %s "$gotovo")" "$summa" | tee "$papka/update.json"
    done
    exit 0
fi

keys="$(cd "${1:?Укажите папку ключа подписи}" && pwd)"
shift
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || { echo 'Укажите файлы APK без подписи (от корня репозитория).'; exit 1; }
[ -f "$keys/gorodok.jks" ] || { echo "Нет ключа $keys/gorodok.jks, его создаёт scripts/klyuch.sh"; exit 1; }
docker run --rm -it --network none -v "$PWD":/src -v "$keys":/keys:ro gorodok-apk \
    bash scripts/podpis.sh --vnutri "$@"
