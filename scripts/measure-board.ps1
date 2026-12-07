<#
.SYNOPSIS
  Misura CPU, RAM, temperatura SoC e metriche di rendering (DESK_PANEL_PERF=1) su STM32MP157F-DK2 via SSH.
  Richiede che l'accesso SSH sia attivo sulla board (su Buildroot si attiva in Sistema -> Accesso SSH).

.EXAMPLE
  .\scripts\measure-board.ps1 192.168.1.135 -AllScreens
  .\scripts\measure-board.ps1 192.168.1.135 -Screen home -DurationSec 30
  .\scripts\measure-board.ps1 192.168.1.135 -NoRestart
  .\scripts\measure-board.ps1 192.168.1.135 -Screen home -TestNoDirtyFb
#>
param(
    [Parameter(Mandatory=$true, Position=0)]
    [string]$BoardIp,

    [string]$User = "root",

    [ValidateRange(5, 300)]
    [int]$DurationSec = 30,

    [ValidateSet("current", "home", "music", "weather", "gaming", "ambient", "detail_cpu", "detail_gpu")]
    [string]$Screen = "current",

    [switch]$AllScreens,
    [switch]$NoRestart,
    [switch]$TestNoDirtyFb
)

$ErrorActionPreference = "Stop"

if ($AllScreens -and $NoRestart) {
    Write-Error "Le opzioni -AllScreens e -NoRestart sono mutuamente esclusive."
}

Write-Host "[Misura] Verifica connessione SSH verso $User@$BoardIp..." -ForegroundColor Cyan
# In PowerShell 5.1 lo stderr di ssh rediretto con 2>&1 diventa un errore che, con
# ErrorActionPreference = Stop, fermerebbe lo script prima del tentativo con password.
$prevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
$probeOut = (ssh -o BatchMode=yes -o ConnectTimeout=8 "$User@$BoardIp" "echo DP_SSH_OK" 2>&1 | Out-String)
$probeOk = ($LASTEXITCODE -eq 0 -and $probeOut -match "DP_SSH_OK")
if (-not $probeOk) {
    # Nessuna chiave SSH: riprova chiedendo la password (verra' chiesta anche per ogni schermata)
    Write-Host "[Misura] Nessuna chiave SSH accettata: inserisci la password di root." -ForegroundColor Yellow
    $probeInteractive = ssh -o ConnectTimeout=8 "$User@$BoardIp" "echo DP_SSH_OK"
    $probeOk = ($LASTEXITCODE -eq 0)
}
$ErrorActionPreference = $prevEap
if (-not $probeOk) {
    Write-Error "Connessione SSH a $User@$BoardIp non riuscita. Su Buildroot l'accesso SSH e' spento di default: attivalo dall'app Desk Panel (Sistema -> Accesso SSH)."
}

$screensToRun = if ($AllScreens) {
    @("home", "music", "weather", "gaming", "ambient")
} else {
    @($Screen)
}

$results = @()
$noRestartFlag = if ($NoRestart) { 1 } else { 0 }
$noDirtyFlag   = if ($TestNoDirtyFb) { 1 } else { 0 }

foreach ($scr in $screensToRun) {
    Write-Host ""
    Write-Host "[Misura] Schermata '$scr' (durata misura ${DurationSec}s)..." -ForegroundColor Cyan

    $remoteScript = @'
set -u
DUR="__DUR__"
SCR="__SCR__"
NO_RESTART="__NO_RESTART__"
NO_DIRTYFB="__NO_DIRTYFB__"
LOG_TMP="/tmp/dp_perf_measure.log"
TMP_PID=""
STOPPED_SVC=0

cleanup() {
    if [ -n "$TMP_PID" ]; then
        kill "$TMP_PID" 2>/dev/null || true
        sleep 1
        kill -9 "$TMP_PID" 2>/dev/null || true
    fi
    rm -f "$LOG_TMP"
    if [ "$STOPPED_SVC" -eq 1 ]; then
        if command -v systemctl >/dev/null 2>&1 && [ -f /etc/systemd/system/desk-panel.service ]; then
            systemctl start desk-panel.service 2>/dev/null || true
        elif [ -x /etc/init.d/S20desk-panel ]; then
            /etc/init.d/S20desk-panel start 2>/dev/null || true
        fi
    fi
}
trap cleanup EXIT INT TERM

if [ "$NO_RESTART" -eq 1 ]; then
    PID=$(pidof desk_panel 2>/dev/null | awk '{print $1}')
    if [ -z "$PID" ]; then
        echo "ERRORE: desk_panel non e' in esecuzione." >&2
        exit 1
    fi
else
    if command -v systemctl >/dev/null 2>&1 && systemctl is-active --quiet desk-panel.service 2>/dev/null; then
        systemctl stop desk-panel.service 2>/dev/null || true
        STOPPED_SVC=1
    elif [ -x /etc/init.d/S20desk-panel ]; then
        /etc/init.d/S20desk-panel stop 2>/dev/null || true
        STOPPED_SVC=1
    fi
    killall desk_panel 2>/dev/null || true
    sleep 1

    cd /home/root/desk_panel || exit 1
    SCREEN_ARG=""
    if [ "$SCR" != "current" ]; then
        SCREEN_ARG="--screen $SCR"
    fi
    rm -f "$LOG_TMP"
    if [ "$NO_DIRTYFB" -eq 1 ]; then
        DESK_PANEL_PERF=1 DESK_PANEL_NO_DIRTYFB=1 ./desk_panel $SCREEN_ARG >"$LOG_TMP" 2>&1 &
    else
        DESK_PANEL_PERF=1 ./desk_panel $SCREEN_ARG >"$LOG_TMP" 2>&1 &
    fi
    TMP_PID=$!
    sleep 5
    if ! kill -0 "$TMP_PID" 2>/dev/null; then
        echo "ERRORE: desk_panel avviato per misura e' terminato prematuramente." >&2
        cat "$LOG_TMP" 2>/dev/null || true
        exit 1
    fi
    PID="$TMP_PID"
fi

CLK=$(getconf CLK_TCK 2>/dev/null || echo 100)
[ -n "$CLK" ] || CLK=100

read -r UP0 _ < /proc/uptime
STAT0=$(cat "/proc/$PID/stat")
sleep "$DUR"
if ! [ -r "/proc/$PID/stat" ]; then
    echo "ERRORE: processo $PID terminato durante la misura." >&2
    [ -f "$LOG_TMP" ] && cat "$LOG_TMP"
    exit 1
fi
read -r UP1 _ < /proc/uptime
STAT1=$(cat "/proc/$PID/stat")

CPU_STATS=$(awk -v s0="$STAT0" -v s1="$STAT1" -v u0="$UP0" -v u1="$UP1" -v clk="$CLK" '
BEGIN {
    sub(/^.*\) /, "", s0); split(s0, a, " ");
    sub(/^.*\) /, "", s1); split(s1, b, " ");
    du = b[12] - a[12];
    ds = b[13] - a[13];
    dt = u1 - u0;
    if (dt <= 0) dt = 1;
    tot = ((du + ds) / clk) / dt * 100.0;
    usr = (du / clk) / dt * 100.0;
    sys = (ds / clk) / dt * 100.0;
    printf "%.2f %.2f %.2f %.2f", tot, usr, sys, dt;
}')

TOT_PCT=$(echo "$CPU_STATS" | awk '{print $1}')
USR_PCT=$(echo "$CPU_STATS" | awk '{print $2}')
SYS_PCT=$(echo "$CPU_STATS" | awk '{print $3}')
DT_REAL=$(echo "$CPU_STATS" | awk '{print $4}')

VMRSS_MB=$(awk '/^VmRSS:/ {printf "%.1f", $2/1024.0}' "/proc/$PID/status" 2>/dev/null || echo "0.0")
SOC_TEMP=$(awk '{printf "%.1f", $1/1000.0}' /sys/class/thermal/thermal_zone0/temp 2>/dev/null || echo "N/A")
FREE_LINE=$(free -m | awk 'NR==2 {printf "used=%sMB avail=%sMB", $3, ($7!="" ? $7 : $4)}')

echo "RESULT_SCREEN=$SCR CPU_PCT=$TOT_PCT USER_PCT=$USR_PCT SYS_PCT=$SYS_PCT DT_S=$DT_REAL VMRSS_MB=$VMRSS_MB SOC_C=$SOC_TEMP MEM=\"$FREE_LINE\""
echo "--- free -m ---"
free -m
if [ -f "$LOG_TMP" ]; then
    echo "--- perf ---"
    grep '^\[perf\]' "$LOG_TMP" || true
elif [ -r /var/log/messages ]; then
    echo "--- perf (syslog) ---"
    grep '\[perf\]' /var/log/messages | tail -n 10 || true
fi
'@

    $remoteScript = $remoteScript.Replace("__DUR__", [string]$DurationSec)
    $remoteScript = $remoteScript.Replace("__SCR__", $scr)
    $remoteScript = $remoteScript.Replace("__NO_RESTART__", [string]$noRestartFlag)
    $remoteScript = $remoteScript.Replace("__NO_DIRTYFB__", [string]$noDirtyFlag)
    $remoteUnix = $remoteScript -replace "`r`n", "`n"

    # PowerShell 5.1 aggiunge "\r\n" in fondo al testo passato a ssh: con "sh -s" l'ultima riga
    # diventava "fi\r" (syntax error). Lo script viene salvato sulla board senza "\r" ed eseguito
    # con stdin chiuso, cosi' nessun comando puo' consumarne il resto.
    $remoteCmd = 'tr -d ''\r'' > /tmp/dp_measure.sh && sh /tmp/dp_measure.sh </dev/null; rc=$?; rm -f /tmp/dp_measure.sh; exit $rc'
    $rawOut = $remoteUnix | ssh "$User@$BoardIp" $remoteCmd
    if ($LASTEXITCODE -ne 0) {
        Write-Error "Errore durante la misura sulla board per schermata '$scr'."
    }

    $rawOut | ForEach-Object { Write-Host $_ }

    $summaryLine = ($rawOut | Where-Object { $_ -match "^RESULT_SCREEN=" } | Select-Object -Last 1)
    $lastPerf    = ($rawOut | Where-Object { $_ -match "^\[perf\] " } | Select-Object -Last 1)

    $cpuTot = "?"
    $cpuUsr = "?"
    $cpuSys = "?"
    $vmRss  = "?"
    $socT   = "?"
    if ($summaryLine) {
        if ($summaryLine -match "CPU_PCT=([0-9.]+)")  { $cpuTot = $Matches[1] }
        if ($summaryLine -match "USER_PCT=([0-9.]+)") { $cpuUsr = $Matches[1] }
        if ($summaryLine -match "SYS_PCT=([0-9.]+)")  { $cpuSys = $Matches[1] }
        if ($summaryLine -match "VMRSS_MB=([0-9.]+)") { $vmRss  = $Matches[1] }
        if ($summaryLine -match "SOC_C=([0-9.]+|N/A)") { $socT = $Matches[1] }
    }

    $frames  = "-"
    $flushes = "-"
    $avgPx   = "-"
    $renMs   = "-"
    $dirtyMs = "-"
    if ($lastPerf) {
        if ($lastPerf -match "frames=(\d+)")           { $frames  = $Matches[1] }
        if ($lastPerf -match "flushes=(\d+)")          { $flushes = $Matches[1] }
        if ($lastPerf -match "avg_px=(\d+)")           { $avgPx   = $Matches[1] }
        if ($lastPerf -match "render_avg_ms=([0-9.]+)") { $renMs  = $Matches[1] }
        if ($lastPerf -match "dirtyfb_avg_ms=([0-9.]+)") { $dirtyMs = $Matches[1] }
    }

    $results += [PSCustomObject]@{
        Screen  = $scr
        CpuTot  = $cpuTot
        CpuUsr  = $cpuUsr
        CpuSys  = $cpuSys
        VmRssMb = $vmRss
        SocC    = $socT
        Frames  = $frames
        Flushes = $flushes
        AvgPx   = $avgPx
        RenMs   = $renMs
        DirtyMs = $dirtyMs
    }
}

Write-Host ""
Write-Host "=== Riepilogo misure board (pronto per Stato Lotto H) ===" -ForegroundColor Green
Write-Host "| Schermata | CPU % (usr/sys) | VmRSS (MB) | SoC (C) | Frame/5s | Flush/5s | Pixel medi/frame | Render medio (ms) | DIRTYFB medio (ms) |"
Write-Host "|---|---|---|---|---|---|---|---|---|"
foreach ($r in $results) {
    Write-Host ("| {0} | {1}% ({2}% / {3}%) | {4} | {5} | {6} | {7} | {8} | {9} | {10} |" -f `
        $r.Screen, $r.CpuTot, $r.CpuUsr, $r.CpuSys, $r.VmRssMb, $r.SocC, $r.Frames, $r.Flushes, $r.AvgPx, $r.RenMs, $r.DirtyMs)
}
