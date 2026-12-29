# End-to-end smoke test: real Bevy client autoplays all three chapters on standard.
# Usage: powershell -ExecutionPolicy Bypass -File tools/autoplay_smoke.ps1 [-Exe <path>] [-Chapters "emerald_cove,crimson_atoll,frostveil_isle"]
param(
    [string]$Exe = "",
    [string]$Chapters = "emerald_cove,crimson_atoll,frostveil_isle",
    [string]$Difficulty = "standard"
)
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
if ($Exe -eq "") {
    $candidate = Join-Path $root "dist\TinyIsle\tiny_isle.exe"
    $Exe = if (Test-Path $candidate) { $candidate } else { Join-Path $root "target\release\tiny_isle.exe" }
}
$dataDir = Join-Path $env:TEMP "tiny_isle_autoplay_smoke"
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
$env:TINY_ISLE_DATA_DIR = $dataDir
$failed = 0
foreach ($ch in $Chapters.Split(",")) {
    $log = Join-Path $dataDir "autoplay_$ch.log"
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $Exe --seed 101 --autoplay $ch.Trim() $Difficulty *> $log
    $code = $LASTEXITCODE
    $result = Select-String -Path $log -Pattern "AUTOPLAY_RESULT" | Select-Object -First 1
    $line = if ($result) { $result.Line } else { "(no result line, exit=$code)" }
    $ok = ($code -eq 0) -and ($line -match "outcome=Victory")
    if (-not $ok) { $failed++ }
    Write-Host ("[{0}] {1} ({2:n1}s) {3}" -f ($(if ($ok) { "PASS" } else { "FAIL" })), $ch.Trim(), $sw.Elapsed.TotalSeconds, $line)
}
if ($failed -gt 0) { exit 1 }
Write-Host "autoplay smoke OK" -ForegroundColor Green
exit 0
