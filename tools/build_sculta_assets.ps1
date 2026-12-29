param(
    [switch]$Render,
    [string]$Only = ""
)

$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
$prelude = Join-Path $root "sculta\lib\prelude.sculta"
$srcRoot = Join-Path $root "sculta\assets"
$modelRoot = Join-Path $root "assets\models"
$renderRoot = Join-Path $root "docs\renders"
$tmpRoot = Join-Path $env:TEMP "tiny_isle_sculta_eval"
New-Item -ItemType Directory -Force -Path $modelRoot, $renderRoot, $tmpRoot | Out-Null

$preludeText = Get-Content -Raw -Encoding UTF8 $prelude
$files = Get-ChildItem -Path $srcRoot -Recurse -Filter "*.sculta" | Sort-Object FullName
$ok = 0
$failed = @()
$manifest = @()

foreach ($f in $files) {
    $name = [System.IO.Path]::GetFileNameWithoutExtension($f.Name)
    if ($Only -ne "" -and ($name -notlike "*$Only*")) { continue }
    $category = $f.Directory.Name
    $outDir = Join-Path $modelRoot $category
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $glb = Join-Path $outDir "$name.glb"
    $tmp = Join-Path $tmpRoot "$name.sculta"
    $body = Get-Content -Raw -Encoding UTF8 $f.FullName
    Set-Content -Path $tmp -Value ($preludeText + "`n" + $body) -Encoding UTF8 -NoNewline

    $args = @("eval", "--strict", "--critique", "--profile", "visual", "--scene", "--out", $glb)
    if ($Render) {
        $png = Join-Path $renderRoot "$name.png"
        $args += @("--render", $png, "--view", "quad", "--size", "640")
    }
    $args += $tmp
    $output = & sculta @args 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) {
        $failed += $name
        Write-Host "[FAIL] $name" -ForegroundColor Red
        Write-Host ($output -split "`n" | Select-Object -Last 6 | Out-String).Trim()
        continue
    }
    $warns = ($output -split "`n" | Where-Object { $_ -match '^lint\[' }).Count
    $ok++
    $rel = "assets/models/$category/$name.glb"
    $size = (Get-Item $glb).Length
    $manifest += [pscustomobject]@{ name = $name; category = $category; file = $rel; bytes = $size; critique_warnings = $warns }
    $color = "Green"; if ($warns -gt 0) { $color = "Yellow" }
    Write-Host ("[OK] {0,-28} {1,7} bytes  warnings={2}" -f $name, $size, $warns) -ForegroundColor $color
}

$manifest | ConvertTo-Json -Depth 4 | Set-Content -Path (Join-Path $modelRoot "asset_manifest.json") -Encoding UTF8

# Render-only showcases (e.g. complete Tide Mill body + attached wheel) for docs/renders.
$previewRoot = Join-Path $root "sculta\previews"
if ($Render -and $Only -eq "" -and (Test-Path $previewRoot)) {
    foreach ($pf in (Get-ChildItem -Path $previewRoot -Filter "*.sculta" | Sort-Object FullName)) {
        $pname = [System.IO.Path]::GetFileNameWithoutExtension($pf.Name)
        $ptmp = Join-Path $tmpRoot "preview_$pname.sculta"
        $pbody = Get-Content -Raw -Encoding UTF8 $pf.FullName
        Set-Content -Path $ptmp -Value ($preludeText + "`n" + $pbody) -Encoding UTF8 -NoNewline
        $ppng = Join-Path $renderRoot "$pname.png"
        $out = & sculta eval --critique --profile visual --scene --render $ppng --view quad --size 640 $ptmp 2>&1 | Out-String
        if ($LASTEXITCODE -ne 0) {
            $failed += "preview:$pname"
            Write-Host "[FAIL preview] $pname" -ForegroundColor Red
            Write-Host ($out -split "`n" | Select-Object -Last 6 | Out-String).Trim()
        } else {
            Write-Host ("[OK preview] {0,-28} -> docs/renders/{0}.png" -f $pname) -ForegroundColor Green
        }
    }
}

Write-Host "Sculta assets built: $ok ok, $($failed.Count) failed" -ForegroundColor Cyan
if ($failed.Count -gt 0) {
    Write-Host ("Failed: " + ($failed -join ", ")) -ForegroundColor Red
    exit 1
}
