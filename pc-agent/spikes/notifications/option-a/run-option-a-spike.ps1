<#
.SYNOPSIS
    Requires Administrator privileges! Do NOT run without explicit user approval.
    Tests Option A (sparse / external-location MSIX identity package + self-signed cert)
    for Windows UserNotificationListener access, and provides -Uninstall to clean up.
#>
param(
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"
$PkgName = "DeskPanelMP157.NotifySpike"
$Subject = "CN=DeskPanelSpikeLocal"

if ($Uninstall) {
    Get-AppxPackage -Name $PkgName | Remove-AppxPackage
    Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object { $_.Subject -eq $Subject } | Remove-Item
    Write-Output "Option A spike package and certificate removed cleanly."
    exit 0
}

$kitRoot = "C:\Program Files (x86)\Windows Kits\10\bin"
$makeappx = Get-ChildItem $kitRoot -Filter "makeappx.exe" -Recurse | Select-Object -First 1 -ExpandProperty FullName
$signtool = Get-ChildItem $kitRoot -Filter "signtool.exe" -Recurse | Select-Object -First 1 -ExpandProperty FullName
if (-not $makeappx -or -not $signtool) {
    throw "Windows 10/11 SDK makeappx.exe or signtool.exe not found."
}

$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$msix = Join-Path $env:TEMP "DeskPanelNotifySpike.msix"
$cer  = Join-Path $env:TEMP "DeskPanelNotifySpike.cer"

$cert = New-SelfSignedCertificate -Type Custom -Subject $Subject -KeyUsage DigitalSignature `
    -FriendlyName "Desk Panel Spike Temp Cert" -CertStoreLocation "Cert:\CurrentUser\My" `
    -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")

try {
    & $makeappx pack /d $here /p $msix /nv /o | Out-Null
    & $signtool sign /fd SHA256 /sha1 $cert.Thumbprint $msix | Out-Null
    Export-Certificate -Cert $cert -FilePath $cer | Out-Null
    Import-Certificate -FilePath $cer -CertStoreLocation "Cert:\LocalMachine\TrustedPeople" | Out-Null
} finally {
    # Discard private key from Cert:\CurrentUser\My immediately after signing
    Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)" -ErrorAction SilentlyContinue
    Remove-Item $cer -ErrorAction SilentlyContinue
}

Add-AppxPackage -Path $msix -ExternalLocation $here
Write-Output "Installed sparse identity package $PkgName."
