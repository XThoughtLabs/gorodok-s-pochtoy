#!/usr/bin/env bash
# Сценарий проверок: один и тот же в облаке и на компьютере сборки.
# Запуск из корня репозитория: scripts/proverka.sh
# На Linux для сборки нужны файлы разработки библиотеки звука (libasound2-dev).
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== 1. Оформление кода"
cargo fmt --all -- --check

echo "== 2. Замечания компилятора (clippy), предупреждения считаются ошибками"
cargo clippy --workspace --all-targets -- -D warnings

echo "== 3. Тесты"
cargo test --workspace

echo "== 4. Запретные файлы"
# Ключи подписи, пароли и сохранения в репозиторий не попадают.
bad=$(git ls-files | grep -E -i '\.(jks|keystore|p12|pem|key|apk|aab)$|(^|/)\.env|(sostoyanie|save-[ab]).*\.json$|zhurnal.*\.txt$' || true)
if [ -n "$bad" ]; then
    echo "В репозитории лежат запретные файлы:"; echo "$bad"; exit 1
fi

echo "Все проверки прошли."
