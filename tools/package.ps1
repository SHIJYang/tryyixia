# Packages dist/TinyIsle with the release binary, runtime assets and licenses.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$env:RUSTUP_HOME = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "D:\Environment\rustup" }
$env:CARGO_HOME = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "D:\Environment\cargo" }
$env:PATH = "D:\Environment\cargo\bin;$env:PATH"
Set-Location $root

cargo build --release -p tiny_isle_game
if ($LASTEXITCODE -ne 0) { throw "release build failed" }

$dist = Join-Path $root "dist\TinyIsle"
if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item "target\release\tiny_isle.exe" (Join-Path $dist "tiny_isle.exe")
Copy-Item -Recurse "assets" (Join-Path $dist "assets")
Copy-Item -Recurse "licenses" (Join-Path $dist "licenses")
Copy-Item "docs\CREDITS.md" (Join-Path $dist "CREDITS.md")
Copy-Item "README.md" (Join-Path $dist "README.md")
# Remove authoring-only preview dir and manifests from the runtime package to keep it lean.
Remove-Item -Recurse -Force (Join-Path $dist "assets\models\asset_manifest.json") -ErrorAction SilentlyContinue
Write-Host "Packaged dist/TinyIsle:" -ForegroundColor Green
Get-ChildItem $dist | Select-Object Name, Length
$size = (Get-ChildItem -Recurse $dist | Measure-Object Length -Sum).Sum
Write-Host ("Total size: {0:N1} MB" -f ($size / 1MB))
