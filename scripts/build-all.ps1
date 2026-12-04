<#
.SYNOPSIS
  Compila l'intero progetto Desk Panel MP157:
  1. Firmware C11 + LVGL v9.2 per Simulatore Windows (MinGW-w64 + Ninja)
  2. Helper opzionale .NET 8 CPU Temp (LibreHardwareMonitor + PawnIO)
  3. Agent & UI Desktop nativa in Rust (Release LTO)
  4. Installer Windows DeskPanel_Setup.exe (Inno Setup 6)
  5. (Opzionale -BuildArm) Firmware statico Linux ARM Cortex-A7 tramite WSL
#>
param(
    [switch]$BuildArm
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

Stop-Process -Name desk_panel_agent -Force -ErrorAction SilentlyContinue

if ($BuildArm) {
    Write-Host "=== [Extra/1] Cross-compilazione ARM Cortex-A7 statica via WSL ===" -ForegroundColor Cyan
    $drive = $RepoRoot.Substring(0, 1).ToLower()
    $rest = ($RepoRoot.Substring(2) -replace '\\', '/')
    $wslPath = "/mnt/$drive$rest"
    wsl -d Ubuntu-24.04 -- bash -lc "cd '$wslPath/firmware' && mkdir -p dist && cmake -B /tmp/build-mp157 -S . -G Ninja -DCMAKE_TOOLCHAIN_FILE=cmake/toolchain-mp157.cmake -DCMAKE_BUILD_TYPE=Release -DDESK_PANEL_STATIC=ON && cmake --build /tmp/build-mp157 && arm-linux-gnueabihf-strip -s -o dist/desk_panel /tmp/build-mp157/desk_panel && ls -lh dist/desk_panel"
    if ($LASTEXITCODE -ne 0) { throw "Cross-compilazione ARM fallita (exit $LASTEXITCODE)." }
}

Write-Host "=== [1/4] Compilazione Simulatore Firmware LVGL (Win32) ===" -ForegroundColor Cyan
cmake -B "$RepoRoot\firmware\build" -S "$RepoRoot\firmware" -G Ninja -DCMAKE_BUILD_TYPE=Release
if ($LASTEXITCODE -ne 0) { throw "Configurazione CMake Win32 fallita." }
cmake --build "$RepoRoot\firmware\build"
if ($LASTEXITCODE -ne 0) { throw "Build Simulatore Win32 fallita." }

Write-Host "=== [2/4] Compilazione Helper opzionale PawnIO (.NET 8) ===" -ForegroundColor Cyan
dotnet build "$RepoRoot\pc-agent\pawnio-helper\cpu_temp_helper.csproj" -c Release --nologo
if ($LASTEXITCODE -ne 0) { throw "Build Helper .NET 8 fallita." }

Write-Host "=== [3/4] Compilazione Agent & UI Liquid Glass (Rust Release) ===" -ForegroundColor Cyan
cargo test --locked --manifest-path "$RepoRoot\pc-agent\Cargo.toml"
if ($LASTEXITCODE -ne 0) { throw "Test unitari Rust falliti." }
cargo build --release --locked --manifest-path "$RepoRoot\pc-agent\Cargo.toml"
if ($LASTEXITCODE -ne 0) { throw "Build Rust Release fallita." }

Write-Host "=== [4/4] Creazione Installer Windows (Inno Setup 6) ===" -ForegroundColor Cyan
if (-not (Test-Path "$RepoRoot\firmware\dist\desk_panel")) {
    throw "Binario ARM firmware\dist\desk_panel mancante: esegui .\scripts\build-all.ps1 -BuildArm per generarlo."
}
$iscc = Get-ChildItem "$env:LOCALAPPDATA\Programs\Inno Setup*\ISCC.exe", "C:\Program Files (x86)\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty FullName
if ($iscc) {
    & $iscc "$RepoRoot\installer\desk_panel.iss"
    if ($LASTEXITCODE -ne 0) { throw "Creazione installer Inno Setup fallita." }
} else {
    Write-Warning "Inno Setup (ISCC.exe) non trovato nel PATH: salto generazione DeskPanel_Setup.exe."
}

Write-Host "Build completata con successo!" -ForegroundColor Green
