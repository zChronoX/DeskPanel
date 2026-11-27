<#
.SYNOPSIS
  Invia il firmware ARM statico e gli script Wi-Fi / systemd sulla STM32MP157F-DK2 via SCP/SSH.

.EXAMPLE
  .\scripts\deploy-board.ps1 192.168.1.55 -InstallService -StartNow
#>
param(
    [Parameter(Mandatory=$true, Position=0)]
    [string]$BoardIp,

    [string]$User = "root",
    [string]$RemoteDir = "/home/root/desk_panel",
    [switch]$InstallService,
    [switch]$StartNow
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$Bin      = Join-Path $RepoRoot "firmware\dist\desk_panel"
$RunSh    = Join-Path $RepoRoot "firmware\scripts\run_board.sh"
$WifiSh   = Join-Path $RepoRoot "firmware\scripts\setup_wifi.sh"
$SvcFile  = Join-Path $RepoRoot "firmware\scripts\desk-panel.service"

if (-not (Test-Path $Bin)) {
    Write-Error "Binario ARM non trovato in $Bin. Compilalo prima con .\scripts\build-all.ps1 -BuildArm"
}

Write-Host "[Deploy] Creazione cartella $RemoteDir su $User@$BoardIp..." -ForegroundColor Cyan
ssh "$User@$BoardIp" "mkdir -p $RemoteDir"

Write-Host "[Deploy] Copia firmware e script di sistema..." -ForegroundColor Cyan
scp $Bin $RunSh $WifiSh $SvcFile "$User@${BoardIp}:$RemoteDir/"
ssh "$User@$BoardIp" "sed -i 's/\r$//' $RemoteDir/run_board.sh $RemoteDir/setup_wifi.sh $RemoteDir/desk-panel.service && chmod +x $RemoteDir/desk_panel $RemoteDir/run_board.sh $RemoteDir/setup_wifi.sh"

if ($InstallService) {
    Write-Host "[Deploy] Registrazione servizio systemd desk-panel.service..." -ForegroundColor Cyan
    ssh "$User@$BoardIp" "cp $RemoteDir/desk-panel.service /etc/systemd/system/desk-panel.service && systemctl daemon-reload && systemctl enable desk-panel.service"
}

Write-Host "[Deploy] Completato!" -ForegroundColor Green
Write-Host "  Configura Wi-Fi 2.4 GHz : ssh $User@$BoardIp '$RemoteDir/setup_wifi.sh \"SSID\" \"PASSWORD\"'" -ForegroundColor Yellow

if ($StartNow) {
    if ($InstallService) {
        ssh "$User@$BoardIp" "systemctl restart desk-panel.service"
    } else {
        ssh "$User@$BoardIp" "$RemoteDir/run_board.sh"
    }
}
