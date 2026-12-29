param(
    [switch]$SkipTests,
    [switch]$WithAssets
)
# Single local/CI quality gate: fmt, clippy, tests, asset validation.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$env:RUSTUP_HOME = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "D:\Environment\rustup" }
$env:CARGO_HOME = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "D:\Environment\cargo" }
$env:PATH = "D:\Environment\cargo\bin;$env:PATH"
Set-Location $root

function Invoke-Step([string]$name, [scriptblock]$cmd) {
    Write-Host "== $name ==" -ForegroundColor Cyan
    & $cmd
    if ($LASTEXITCODE -ne 0) { throw "$name failed (exit $LASTEXITCODE)" }
}

Invoke-Step "cargo fmt --check" { cargo fmt --all -- --check }
Invoke-Step "cargo clippy" { cargo clippy --workspace --all-targets -- -D warnings }
if (-not $SkipTests) {
    Invoke-Step "cargo test" { cargo test --workspace }
}
python -c "import fontTools" 2>$null
if ($LASTEXITCODE -eq 0) {
    Invoke-Step "font subset coverage" { python tools/subset_fonts.py --check }
} else {
    Write-Host "== font subset coverage (skipped: install fonttools to enable) ==" -ForegroundColor Yellow
}
Invoke-Step "asset validation" { python tools/check_assets.py }
if ($WithAssets) {
    Invoke-Step "rebuild Sculta assets" { powershell -NoProfile -ExecutionPolicy Bypass -File tools/build_sculta_assets.ps1 }
}
Write-Host "CI OK" -ForegroundColor Green
