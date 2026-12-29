# Release frame-time benchmark: runs a fixed busy scene with VSync off and reports avg/p95/p99 ms.
# Usage: powershell -File tools/perf_smoke.ps1 [-Exe <path>] [-Scene boss|low|endless] [-Frames 300] [-Runs 3] [-Size 1600x900]
param(
    [string]$Exe = "",
    [string]$Scene = "boss",
    [int]$Frames = 300,
    [int]$Runs = 3,
    [string]$Size = "1600x900"
)
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
if ($Exe -eq "") {
    $candidate = Join-Path $root "dist\TinyIsle\tiny_isle.exe"
    $Exe = if (Test-Path $candidate) { $candidate } else { Join-Path $root "target\release\tiny_isle.exe" }
}
if (-not (Test-Path $Exe)) { Write-Host "executable not found: $Exe" -ForegroundColor Red; exit 2 }
$tmp = Join-Path $env:TEMP "tiny_isle_perf"
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$env:TINY_ISLE_DATA_DIR = Join-Path $tmp "data"
New-Item -ItemType Directory -Force -Path $env:TINY_ISLE_DATA_DIR | Out-Null
$rows = @()
for ($i = 1; $i -le $Runs; $i++) {
    $json = Join-Path $tmp ("run_{0}_{1}.json" -f $Scene, $i)
    $log = Join-Path $tmp ("run_{0}_{1}.log" -f $Scene, $i)
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $Exe --size $Size --bench $Scene $Frames $json *> $log
    $code = $LASTEXITCODE
    $line = Select-String -Path $log -Pattern "BENCH_RESULT" | Select-Object -First 1
    if ($code -ne 0 -or -not $line -or -not (Test-Path $json)) {
        Write-Host ("[FAIL] run {0} exit={1} log={2}" -f $i, $code, $log) -ForegroundColor Red
        exit 1
    }
    $r = Get-Content $json -Raw | ConvertFrom-Json
    $rows += $r
    Write-Host ("[RUN {0}] avg={1:n2}ms p50={2:n2}ms p95={3:n2}ms p99={4:n2}ms max={5:n2}ms frames={6} ({7:n1}s)" -f $i, $r.avg_ms, $r.p50_ms, $r.p95_ms, $r.p99_ms, $r.max_ms, $r.frames, $sw.Elapsed.TotalSeconds)
}
$avg = ($rows | Measure-Object -Property avg_ms -Average).Average
$p95 = ($rows | Measure-Object -Property p95_ms -Average).Average
$p99 = ($rows | Measure-Object -Property p99_ms -Average).Average
Write-Host ("BENCH_SUMMARY scene={0} size={1} runs={2} avg={3:n2}ms p95={4:n2}ms p99={5:n2}ms (60fps budget 16.67ms)" -f $Scene, $Size, $Runs, $avg, $p95, $p99) -ForegroundColor Green
$summary = [pscustomobject]@{ exe = $Exe; scene = $Scene; size = $Size; runs = $Runs; frames = $Frames; avg_ms = [math]::Round($avg, 3); p95_ms = [math]::Round($p95, 3); p99_ms = [math]::Round($p99, 3); samples = $rows }
$summary | ConvertTo-Json -Depth 5 | Set-Content -Path (Join-Path $tmp "summary_${Scene}.json") -Encoding UTF8
exit 0
