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
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item 'target\release\gorodok.exe' $out
Copy-Item -Recurse 'assets' (Join-Path $out 'assets')
Copy-Item 'LICENSE' $out

Get-ChildItem $out | Format-Table Name, Length
Write-Host "Готово: $out\gorodok.exe"
