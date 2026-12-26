# Сценарий проверок для Windows. Те же шаги, что в proverka.sh.
# Запуск из корня репозитория: powershell -ExecutionPolicy Bypass -File scripts\proverka.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

# Rust может быть не добавлен в PATH: тогда берём его из папки пользователя.
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $env:PATH = (Join-Path $env:USERPROFILE '.cargo\bin') + ';' + $env:PATH
}

function Step($name, [scriptblock]$body) {
    Write-Host "== $name"
    & $body
    if ($LASTEXITCODE -ne 0) { throw "Шаг не прошёл: $name" }
}

Step '1. Оформление кода' { cargo fmt --all -- --check }
Step '2. Замечания компилятора (clippy)' { cargo clippy --workspace --all-targets -- -D warnings }
Step '3. Тесты' { cargo test --workspace }

Write-Host '== 4. Запретные файлы'
$bad = git ls-files | Select-String -Pattern '\.(jks|keystore|p12|pem|key|apk|aab)$|(^|/)\.env|(sostoyanie|save-[ab]).*\.json$|zhurnal.*\.txt$'
if ($bad) { Write-Host $bad; throw 'В репозитории лежат запретные файлы' }

Write-Host 'Все проверки прошли.'
