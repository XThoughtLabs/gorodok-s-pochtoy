# Сборка игры для Windows в папку dist\windows: программа и папка assets рядом.
# Запуск из корня репозитория: powershell -ExecutionPolicy Bypass -File scripts\sborka-windows.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $env:PATH = (Join-Path $env:USERPROFILE '.cargo\bin') + ';' + $env:PATH
}

# В программу попадают пути к файлам библиотек, а в них имя пользователя компьютера.
# Программу скачивают все, поэтому путь заменяется.
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$prezhnie = $env:RUSTFLAGS
$env:RUSTFLAGS = "$prezhnie --remap-path-prefix=$cargo=cargo".Trim()
cargo build --release -p gorodok
$itog = $LASTEXITCODE
$env:RUSTFLAGS = $prezhnie
if ($itog -ne 0) { throw 'Сборка не прошла' }

$out = 'dist\windows'
# Открытую игру не ломаем: Windows не даст заменить программу, а картинки уже пропали бы.
$exe = Join-Path (Get-Location) "$out\gorodok.exe"
if (Get-Process gorodok -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) {
    throw 'Игра из dist\windows открыта. Закройте её и запустите сборку снова.'
}
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item 'target\release\gorodok.exe' $out
Copy-Item -Recurse 'assets' (Join-Path $out 'assets')
Copy-Item 'LICENSE' $out

Get-ChildItem $out | Format-Table Name, Length
Write-Host "Готово: $out\gorodok.exe"
