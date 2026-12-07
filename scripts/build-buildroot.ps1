<#
.SYNOPSIS
  Compila in WSL Ubuntu-24.04 l'immagine Linux minimale Buildroot per STM32MP157F-DK2
  con Desk Panel MP157 in avvio automatico (niente Weston, niente logo ST).
#>
param(
    [string]$WifiSsid = "",
    [string]$WifiPsk = "",
    [string]$SshPassword = "",
    [string]$WslDistro = "Ubuntu-24.04",
    [string]$Branch = "st/2025.02.12",
    [switch]$RebuildArmBinary
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

if ($RebuildArmBinary -or -not (Test-Path "$RepoRoot\firmware\dist\desk_panel")) {
    Write-Host "=== [1/3] Cross-compilazione binario ARM statico Desk Panel ===" -ForegroundColor Cyan
    $drive0 = $RepoRoot.Substring(0, 1).ToLower()
    $rest0 = ($RepoRoot.Substring(2) -replace '\\', '/')
    $wslRepo0 = "/mnt/$drive0$rest0"
    wsl -d $WslDistro -- bash -lc "cd '$wslRepo0/firmware' && mkdir -p dist && cmake -B /tmp/build-mp157 -S . -G Ninja -DCMAKE_TOOLCHAIN_FILE=cmake/toolchain-mp157.cmake -DCMAKE_BUILD_TYPE=Release -DDESK_PANEL_STATIC=ON && cmake --build /tmp/build-mp157 && arm-linux-gnueabihf-strip -s -o dist/desk_panel /tmp/build-mp157/desk_panel"
    if ($LASTEXITCODE -ne 0) { throw "Build ARM desk_panel fallita." }
}

Write-Host "=== [2/3] Sincronizzazione configurazione Buildroot e avvio build in WSL ===" -ForegroundColor Cyan
$drive = $RepoRoot.Substring(0, 1).ToLower()
$rest = ($RepoRoot.Substring(2) -replace '\\', '/')
$wslRepo = "/mnt/$drive$rest"

$runnerSh = "$env:TEMP\run_dp_buildroot.sh"
$scriptText = @'
#!/bin/bash
set -eu
REPO="__WSL_REPO__"
BRANCH="__BRANCH__"
WS="$HOME/buildroot-desk-panel"
mkdir -p "$WS"
cd "$WS"

if [ ! -d buildroot/.git ]; then
    git clone --depth 1 -b "$BRANCH" https://github.com/bootlin/buildroot.git
fi
if [ ! -d buildroot-external-st/.git ]; then
    git clone --depth 1 -b "$BRANCH" https://github.com/bootlin/buildroot-external-st.git
fi

rm -rf "$WS/external-desk-panel"
cp -a "$REPO/buildroot" "$WS/external-desk-panel"
find "$WS/external-desk-panel" -type f ! -path '*/dist/*' ! -name '*.bin' -exec sed -i 's/\r$//' {} +
chmod +x "$WS/external-desk-panel/board/stm32mp157f-dk2/post-build.sh" \
         "$WS/external-desk-panel/board/stm32mp157f-dk2/rootfs-overlay/etc/init.d/"*

mkdir -p "$WS/external-desk-panel/staged_payload"
cp -f "$REPO/firmware/dist/desk_panel" "$WS/external-desk-panel/staged_payload/desk_panel"
cp -f "$REPO/firmware/scripts/run_board.sh" "$WS/external-desk-panel/staged_payload/run_board.sh"
cp -f "$REPO/firmware/scripts/setup_wifi.sh" "$WS/external-desk-panel/staged_payload/setup_wifi.sh"
cp -f "$REPO/assets/fonts/GoogleSansFlex/OFL.txt" "$WS/external-desk-panel/staged_payload/GoogleSansFlex-OFL.txt"
sed -i 's/\r$//' "$WS/external-desk-panel/staged_payload/run_board.sh" \
                 "$WS/external-desk-panel/staged_payload/setup_wifi.sh"
chmod +x "$WS/external-desk-panel/staged_payload/"*

export PATH="/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
export DP_STAGE_DIR="$WS/external-desk-panel/staged_payload"
# SSID e password arrivano in base64: caratteri come $ " ` \ nella password non rompono lo script
if [ -n "__WIFI_SSID_B64__" ] && [ -n "__WIFI_PSK_B64__" ]; then
    export DP_WIFI_SSID="$(printf '%s' '__WIFI_SSID_B64__' | base64 -d)"
    export DP_WIFI_PSK="$(printf '%s' '__WIFI_PSK_B64__' | base64 -d)"
fi
if [ -n "__SSH_PASSWD_B64__" ]; then
    export DP_SSH_PASSWD="$(printf '%s' '__SSH_PASSWD_B64__' | base64 -d)"
fi

OUT="$WS/output-dk2"
# Se cambia busybox.fragment o il defconfig, forza la ricompilazione di BusyBox (udhcpd, chpasswd)
BB_FRAG="$WS/external-desk-panel/board/stm32mp157f-dk2/busybox.fragment"
BB_SUM_FILE="$OUT/.dp_busybox_fragment.sha256"
BB_SUM="$(cat "$BB_FRAG" "$WS/external-desk-panel/configs/desk_panel_stm32mp157f_dk2_defconfig" | sha256sum | cut -d' ' -f1)"
if [ -d "$OUT/build" ] && [ "$(cat "$BB_SUM_FILE" 2>/dev/null || true)" != "$BB_SUM" ]; then
    echo "[buildroot] busybox.fragment cambiato: ricompilo BusyBox (busybox-dirclean)"
    make -C "$OUT" busybox-dirclean 2>/dev/null || rm -rf "$OUT/build"/busybox-*
fi
# Se uboot-custom era configurato ma non ancora compilato, forza il ri-merge del fragment
if [ -d "$OUT/build/uboot-custom" ] && [ ! -f "$OUT/build/uboot-custom/.stamp_built" ]; then
    rm -f "$OUT/build/uboot-custom/.stamp_configured" "$OUT/build/uboot-custom/.stamp_kconfig_fixup_done"
fi
make -C "$WS/buildroot" O="$OUT" \
    BR2_EXTERNAL="$WS/buildroot-external-st:$WS/external-desk-panel" \
    desk_panel_stm32mp157f_dk2_defconfig

# Buildroot non ricompila il kernel quando cambiano linux.fragment o il device tree: se
# l'impronta di questi file (e del defconfig) e' diversa da quella dell'ultima build
# riuscita, il kernel riparte da zero.
FRAG="$WS/external-desk-panel/board/stm32mp157f-dk2/linux.fragment"
FRAG_SUM_FILE="$OUT/.dp_linux_fragment.sha256"
FRAG_SUM="$(cat "$FRAG" "$WS/external-desk-panel/board/stm32mp157f-dk2/dts/st/"*.dts \
    "$WS/external-desk-panel/configs/desk_panel_stm32mp157f_dk2_defconfig" | sha256sum | cut -d' ' -f1)"
LINUX_CFG="$OUT/build/linux-custom/.config"
# Kernel gia' configurato dopo l'ultima modifica del fragment (build precedente interrotta
# piu' avanti): non serve ricompilarlo di nuovo, basta registrarne l'impronta.
if [ ! -f "$FRAG_SUM_FILE" ] && [ -f "$LINUX_CFG" ] && [ "$LINUX_CFG" -nt "$FRAG" ]; then
    echo "$FRAG_SUM" > "$FRAG_SUM_FILE"
fi
if [ -d "$OUT/build" ] && [ "$(cat "$FRAG_SUM_FILE" 2>/dev/null || true)" != "$FRAG_SUM" ]; then
    echo "[buildroot] linux.fragment cambiato: ricompilo il kernel (linux-dirclean)"
    make -C "$OUT" linux-dirclean
fi

make -C "$OUT" -j"$(nproc)" linux
echo "$FRAG_SUM" > "$FRAG_SUM_FILE"
make -C "$OUT" -j"$(nproc)"
echo "$BB_SUM" > "$BB_SUM_FILE"
'@

$ssidB64 = if ($WifiSsid) { [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($WifiSsid)) } else { "" }
$pskB64 = if ($WifiPsk) { [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($WifiPsk)) } else { "" }
$sshB64 = if ($SshPassword) { [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($SshPassword)) } else { "" }
$scriptText = $scriptText.Replace("__WSL_REPO__", $wslRepo).Replace("__BRANCH__", $Branch).Replace("__WIFI_SSID_B64__", $ssidB64).Replace("__WIFI_PSK_B64__", $pskB64).Replace("__SSH_PASSWD_B64__", $sshB64)
[System.IO.File]::WriteAllText($runnerSh, ($scriptText -replace "`r`n", "`n"), [System.Text.UTF8Encoding]::new($false))

$rDrive = $runnerSh.Substring(0, 1).ToLower()
$rRest = ($runnerSh.Substring(2) -replace '\\', '/')
$wslRunner = "/mnt/$rDrive$rRest"

wsl -d $WslDistro -- bash $wslRunner
$rc = $LASTEXITCODE
Remove-Item $runnerSh -Force -ErrorAction SilentlyContinue
if ($rc -ne 0) { throw "Compilazione Buildroot fallita (exit $rc)." }

Write-Host "=== [3/3] Esportazione immagini flashabili in buildroot\dist\ ===" -ForegroundColor Cyan
$distDir = Join-Path $RepoRoot "buildroot\dist"
$flashDir = Join-Path $distDir "flashlayout"
New-Item -ItemType Directory -Force -Path $flashDir | Out-Null

$exportSh = "$env:TEMP\export_dp_buildroot.sh"
$exportText = @'
#!/bin/bash
set -eu
OUT="$HOME/buildroot-desk-panel/output-dk2/images"
DST="__DSL_FLASH__"
mkdir -p "$DST"
rm -f "$DST"/*
cp -f "$OUT/flash.tsv" "$OUT/sdcard.img" "$OUT/"tf-a-*.stm32 "$OUT/"fip*.bin "$DST/"
ls -lh "$DST"
'@
$fDrive = $flashDir.Substring(0, 1).ToLower()
$fRest = ($flashDir.Substring(2) -replace '\\', '/')
$wslFlash = "/mnt/$fDrive$fRest"
$exportText = $exportText.Replace("__DSL_FLASH__", $wslFlash)
[System.IO.File]::WriteAllText($exportSh, ($exportText -replace "`r`n", "`n"), [System.Text.UTF8Encoding]::new($false))

$eDrive = $exportSh.Substring(0, 1).ToLower()
$eRest = ($exportSh.Substring(2) -replace '\\', '/')
$wslExport = "/mnt/$eDrive$eRest"

wsl -d $WslDistro -- bash $wslExport
$erc = $LASTEXITCODE
Remove-Item $exportSh -Force -ErrorAction SilentlyContinue
if ($erc -ne 0) { throw "Esportazione immagini Buildroot fallita." }

# Con -WifiSsid/-WifiPsk o -SshPassword l'immagine contiene credenziali personali: lo zip prende
# un nome diverso, cosi' non si confonde con quello pubblico della release (compilato senza).
$withWifi = [bool]($WifiSsid -and $WifiPsk)
$withSsh  = [bool]$SshPassword
$privSuffix = if ($withWifi -and $withSsh) { "-PRIVATA-wifi-ssh" }
              elseif ($withWifi) { "-PRIVATA-wifi" }
              elseif ($withSsh)  { "-PRIVATA-ssh" }
              else { "" }
# Versione unica del progetto: quella del firmware (firmware/src/settings.h)
$verMatch = Select-String -Path (Join-Path $RepoRoot "firmware\src\settings.h") -Pattern 'DP_FW_VERSION "([^"]+)"'
if (-not $verMatch) { throw "DP_FW_VERSION non trovata in firmware\src\settings.h" }
$ver = $verMatch.Matches[0].Groups[1].Value
$zipName = "DeskPanel-MP157-Buildroot-v$ver$privSuffix.zip"
$zipPath = Join-Path $distDir $zipName
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
Compress-Archive -Path "$flashDir\*" -DestinationPath $zipPath -CompressionLevel Optimal
Get-ChildItem $distDir | Select-Object Name, Length, LastWriteTime
Write-Host "Immagine Buildroot pronta in buildroot\dist\flashlayout\ e $zipPath" -ForegroundColor Green
if ($privSuffix) {
    Write-Host "ATTENZIONE: questa immagine contiene credenziali private (Wi-Fi e/o SSH). NON pubblicarla: per la release ricompila senza -WifiSsid, -WifiPsk e -SshPassword." -ForegroundColor Yellow
}
