#!/usr/bin/env bash
# Создаёт постоянный ключ подписи игры: один раз.
#
#   scripts/klyuch.sh <папка ключа>
#
# Android ставит новую версию поверх прежней, только если обе подписаны одним ключом.
# Потерян файл ключа или пароль: игру придётся ставить заново, марки пропадут. Поэтому
# файл хранится в двух местах, а пароль записан у владельца. Папка ключа лежит вне
# репозитория. Пароль вводит владелец, на экране его не видно.
set -euo pipefail

if [ "${1:-}" = --vnutri ]; then
    # Эта часть идёт внутри образа.
    read -rsp 'Придумайте пароль ключа (латинские буквы и цифры, не меньше 12 знаков): ' PAROL; echo
    if [[ ! "$PAROL" =~ ^[A-Za-z0-9._-]{12,}$ ]]; then
        echo 'Не подходит: нужны латинские буквы и цифры, не меньше 12 знаков. Ключ не создан.'
        exit 1
    fi
    read -rsp 'Повторите пароль: ' VTOROY; echo
    if [ "$PAROL" != "$VTOROY" ]; then
        echo 'Пароли разные. Ключ не создан.'
        exit 1
    fi
    export PAROL
    keytool -genkeypair -keystore /keys/gorodok.jks -storetype PKCS12 -alias gorodok \
        -keyalg RSA -keysize 4096 -sigalg SHA256withRSA -validity 36500 \
        -dname 'CN=Gorodok s pochtoy' -storepass:env PAROL 2> /dev/null
    keytool -list -keystore /keys/gorodok.jks -storepass:env PAROL 2> /dev/null | grep 'SHA-256'
    echo 'Ключ создан: gorodok.jks. Скопируйте этот файл ещё в одно место, например на флешку.'
    exit 0
fi

mkdir -p "${1:?Укажите папку ключа подписи}"
keys="$(cd "$1" && pwd)"
cd "$(dirname "$0")/.."
case "$keys/" in
    "$PWD"/*) echo "Папка ключа не должна лежать внутри репозитория: $keys"; exit 1 ;;
esac
if [ -e "$keys/gorodok.jks" ]; then
    echo "Ключ уже есть: $keys/gorodok.jks. Новый не создаётся."
    exit 1
fi
docker run --rm -it --network none -v "$PWD":/src:ro -v "$keys":/keys gorodok-apk \
    bash /src/scripts/klyuch.sh --vnutri
