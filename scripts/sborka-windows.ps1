# Сборка игры для Windows в папку dist\windows: программа и папка assets рядом.
# Запуск из корня репозитория: powershell -ExecutionPolicy Bypass -File scripts\sborka-windows.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $env:PATH = (Join-Path $env:USERPROFILE '.cargo\bin') + ';' + $env:PATH
}

cargo build --release -p gorodok
if ($LASTEXITCODE -ne 0) { throw 'Сборка не прошла' }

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
