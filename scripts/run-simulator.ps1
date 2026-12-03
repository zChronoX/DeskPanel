<#
.SYNOPSIS
  Avvia il simulatore LVGL 800x480 e il servizio nativo Rust Desk Panel (con apertura opzionale delle Impostazioni).

.EXAMPLE
  .\scripts\run-simulator.ps1
  .\scripts\run-simulator.ps1 -OpenSettings
#>
param(
    [switch]$OpenSettings
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$SimExe   = Join-Path $RepoRoot "firmware\build\desk_panel.exe"
$AgentExe = Join-Path $RepoRoot "pc-agent\target\release\desk_panel_agent.exe"

if (-not (Test-Path $SimExe)) {
    Write-Error "Simulatore non trovato in $SimExe. Esegui prima: .\scripts\build-all.ps1"
}
if (-not (Test-Path $AgentExe)) {
    Write-Error "Agent Rust non trovato in $AgentExe. Esegui prima: .\scripts\build-all.ps1"
}

Get-Process -Name "desk_panel" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 150
Remove-Item -Path (Join-Path $RepoRoot "firmware\build\desk_panel.old.exe") -Force -ErrorAction SilentlyContinue

Write-Host "[Desk Panel] Avvio simulatore LVGL 800x480 (TCP/UDP :7777)..." -ForegroundColor Cyan
$sim = Start-Process -FilePath $SimExe -WorkingDirectory $RepoRoot -NoNewWindow -PassThru

Start-Sleep -Milliseconds 350
Write-Host "[Desk Panel] Avvio Agent nativo Rust in System Tray..." -ForegroundColor Green
if ($OpenSettings) {
    Start-Process -FilePath $AgentExe -WorkingDirectory $RepoRoot -ArgumentList @("--settings") | Out-Null
} else {
    Start-Process -FilePath $AgentExe -WorkingDirectory $RepoRoot -ArgumentList @("--autostart") | Out-Null
    Write-Host "[Desk Panel] Clicca sull'icona nella System Tray per aprire il pannello Liquid Glass Desktop!" -ForegroundColor Yellow
}

$sim.WaitForExit()
