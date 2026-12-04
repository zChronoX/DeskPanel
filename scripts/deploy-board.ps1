<#
.SYNOPSIS
  Invia il firmware ARM statico e gli script Wi-Fi / systemd sulla STM32MP157F-DK2 via SCP/SSH.

.EXAMPLE
  .\scripts\deploy-board.ps1 192.168.1.55 -InstallService -StartNow
  .\scripts\deploy-board.ps1 192.168.1.55 -InstallService -HideStSplash -StartNow
#>
param(
    [Parameter(Mandatory=$true, Position=0)]
    [string]$BoardIp,

    [string]$User = "root",
    [string]$RemoteDir = "/home/root/desk_panel",
    [switch]$InstallService,
    [switch]$HideStSplash,
    [switch]$StartNow
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$Bin      = Join-Path $RepoRoot "firmware\dist\desk_panel"
$RunSh    = Join-Path $RepoRoot "firmware\scripts\run_board.sh"
$WifiSh   = Join-Path $RepoRoot "firmware\scripts\setup_wifi.sh"
$SplashSh = Join-Path $RepoRoot "firmware\scripts\toggle_st_splash.sh"
$SvcFile  = Join-Path $RepoRoot "firmware\scripts\desk-panel.service"

if (-not (Test-Path $Bin)) {
    Write-Error "Binario ARM non trovato in $Bin. Compilalo prima con .\scripts\build-all.ps1 -BuildArm"
}

Write-Host "[Deploy] Creazione cartella $RemoteDir su $User@$BoardIp..." -ForegroundColor Cyan
ssh "$User@$BoardIp" "mkdir -p $RemoteDir"

# Il binario in esecuzione non si puo' sovrascrivere ("dest open ... Failure"): prima si ferma tutto
Write-Host "[Deploy] Arresto del Desk Panel in esecuzione..." -ForegroundColor Cyan
ssh "$User@$BoardIp" "systemctl stop desk-panel.service 2>/dev/null; killall desk_panel 2>/dev/null; sleep 1; true"

Write-Host "[Deploy] Copia firmware e script di sistema..." -ForegroundColor Cyan
scp $Bin $RunSh $WifiSh $SplashSh $SvcFile "$User@${BoardIp}:$RemoteDir/"
if ($LASTEXITCODE -ne 0) {
    Write-Error "Copia sulla board non riuscita: interrompo il deploy (il binario sulla board non e' stato aggiornato)."
}
ssh "$User@$BoardIp" "sed -i 's/\r$//' $RemoteDir/run_board.sh $RemoteDir/setup_wifi.sh $RemoteDir/toggle_st_splash.sh $RemoteDir/desk-panel.service && chmod +x $RemoteDir/desk_panel $RemoteDir/run_board.sh $RemoteDir/setup_wifi.sh $RemoteDir/toggle_st_splash.sh"

if ($InstallService) {
    Write-Host "[Deploy] Registrazione servizio systemd desk-panel.service..." -ForegroundColor Cyan
    ssh "$User@$BoardIp" "cp $RemoteDir/desk-panel.service /etc/systemd/system/desk-panel.service && systemctl daemon-reload && systemctl enable desk-panel.service"

    # Weston e il Desk Panel non possono usare lo schermo insieme: Weston non parte piu' all'avvio.
    # Per ripristinarlo: systemctl disable desk-panel.service && systemctl enable weston-graphical-session.service
    Write-Host "[Deploy] Disattivazione di Weston all'avvio (lo schermo resta al Desk Panel)..." -ForegroundColor Cyan
    ssh "$User@$BoardIp" "for u in weston-graphical-session.service weston.service; do systemctl disable `$u 2>/dev/null || true; done; systemctl list-unit-files | grep -i weston || true"
}

if ($HideStSplash) {
    Write-Host "[Deploy] Rimozione reversibile splash e logo ST (ripristinabile con $RemoteDir/toggle_st_splash.sh --restore)..." -ForegroundColor Cyan
    ssh "$User@$BoardIp" "$RemoteDir/toggle_st_splash.sh --hide"
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "Rimozione splash ST terminata con codice $LASTEXITCODE (controlla l'output sopra)."
    }
}

Write-Host "[Deploy] Completato!" -ForegroundColor Green
Write-Host "  Wi-Fi permanente (dalla console seriale, la rete si riavvia): $RemoteDir/setup_wifi.sh `"SSID`" `"PASSWORD`"" -ForegroundColor Yellow

if ($StartNow) {
    if ($InstallService) {
        ssh "$User@$BoardIp" "systemctl restart desk-panel.service"
    } else {
        ssh "$User@$BoardIp" "if [ -f /etc/systemd/system/desk-panel.service ]; then systemctl restart desk-panel.service; else $RemoteDir/run_board.sh; fi"
    }
}
