$ErrorActionPreference = "Stop"

Write-Output "=== Windows Version ==="
$cv = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion"
Write-Output ("ProductName={0} DisplayVersion={1} Build={2}.{3}" -f $cv.ProductName, $cv.DisplayVersion, $cv.CurrentBuild, $cv.UBR)

Write-Output "`n=== SDK Packaging Tools (Option A prereqs) ==="
$kitsRoot = "C:\Program Files (x86)\Windows Kits\10\bin"
if (Test-Path $kitsRoot) {
    $ma = Get-ChildItem $kitsRoot -Filter "makeappx.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
    $st = Get-ChildItem $kitsRoot -Filter "signtool.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
    Write-Output ("makeappx.exe: {0}" -f ($(if ($ma) { $ma } else { "NOT FOUND" })))
    Write-Output ("signtool.exe: {0}" -f ($(if ($st) { $st } else { "NOT FOUND" })))
} else {
    Write-Output "Windows Kits 10 bin folder NOT FOUND"
}

Write-Output "`n=== Option B: Windows Notification DB (wpndatabase.db) Probe ==="
$notifDir = Join-Path $env:LOCALAPPDATA "Microsoft\Windows\Notifications"
$dbPath = Join-Path $notifDir "wpndatabase.db"
$walPath = Join-Path $notifDir "wpndatabase.db-wal"

if (-not (Test-Path $dbPath)) {
    Write-Output "wpndatabase.db NOT FOUND at $dbPath"
    exit 0
}

$fi = Get-Item $dbPath
Write-Output ("db_size_bytes={0} wal_exists={1}" -f $fi.Length, (Test-Path $walPath))
if (Test-Path $walPath) {
    Write-Output ("wal_size_bytes={0}" -f (Get-Item $walPath).Length)
}

# Read-only shared open check
try {
    $fs = [System.IO.File]::Open($dbPath, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
    $hdr = New-Object byte[] 16
    $n = $fs.Read($hdr, 0, 16)
    $fs.Close()
    $sig = [System.Text.Encoding]::ASCII.GetString($hdr, 0, [Math]::Min(15, $n))
    Write-Output ("direct_shared_read_ok=True header='{0}'" -f $sig)
} catch {
    Write-Output ("direct_shared_read_ok=False err={0}" -f $_.Exception.Message)
}

# Safe temp copy test (to inspect schema without locking or mutating live DB)
$tmpDir = Join-Path $env:TEMP "dp_wpn_probe"
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
try {
    Copy-Item $dbPath (Join-Path $tmpDir "wpndatabase.db") -Force
    if (Test-Path $walPath) {
        Copy-Item $walPath (Join-Path $tmpDir "wpndatabase.db-wal") -Force
    }
    Write-Output "temp_copy_ok=True"

    $py = Get-Command python -ErrorAction SilentlyContinue
    if ($py) {
        $pyFile = Join-Path $tmpDir "inspect_wpn.py"
        $pyCode = @'
import sqlite3, os, xml.etree.ElementTree as ET
db = os.path.join(os.environ["TEMP"], "dp_wpn_probe", "wpndatabase.db")
con = sqlite3.connect(f"file:{db}?mode=ro", uri=True)
cur = con.cursor()
tables = [r[0] for r in cur.execute("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")]
print("tables=" + ",".join(tables))
if "Notification" in tables:
    cols = [r[1] for r in cur.execute("PRAGMA table_info(Notification)")]
    print("notification_cols=" + ",".join(cols))
    cnt = cur.execute("SELECT COUNT(*) FROM Notification").fetchone()[0]
    print(f"notification_row_count={cnt}")
    sample = cur.execute("SELECT Type, PayloadType, length(Payload), Payload FROM Notification WHERE Payload IS NOT NULL ORDER BY ArrivalTime DESC LIMIT 3").fetchall()
    for idx, (typ, ptype, plen, payload) in enumerate(sample):
        tags = []
        if payload:
            try:
                txt = payload.decode("utf-8", errors="ignore") if isinstance(payload, (bytes, bytearray)) else str(payload)
                root = ET.fromstring(txt)
                tags = sorted(set(el.tag for el in root.iter()))[:12]
            except Exception as ex:
                tags = [f"xml_err:{type(ex).__name__}"]
        print(f"sample[{idx}]: type={typ} payload_type={ptype} len={plen} xml_tags={tags}")
if "NotificationHandler" in tables:
    hcols = [r[1] for r in cur.execute("PRAGMA table_info(NotificationHandler)")]
    print("handler_cols=" + ",".join(hcols))
    hcnt = cur.execute("SELECT COUNT(*) FROM NotificationHandler").fetchone()[0]
    print(f"handler_count={hcnt}")
con.close()
'@
        Set-Content -Path $pyFile -Value $pyCode -Encoding UTF8
        $pyOut = & python $pyFile
        $pyOut | ForEach-Object { Write-Output $_ }
    } else {
        Write-Output "python not found; skipping SQLite schema inspect"
    }
} finally {
    Remove-Item -Recurse -Force $tmpDir -ErrorAction SilentlyContinue
}
