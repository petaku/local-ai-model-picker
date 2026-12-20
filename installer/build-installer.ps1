# Builds the release exe and packs it into dist\ModelPicker-Setup-<version>.exe with Inno Setup 6.
# Usage (from anywhere):  powershell -File installer\build-installer.ps1 [-SkipBuild]
param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# Version comes from Cargo.toml (single source of truth).
$m = Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $m) { throw 'version not found in Cargo.toml' }
$version = $m.Matches[0].Groups[1].Value

if (-not $SkipBuild) {
    $env:Path += ";$env:USERPROFILE\.cargo\bin"
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
}
if (-not (Test-Path target\release\model-picker.exe)) { throw 'target\release\model-picker.exe missing' }

$iscc = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 not found (winget install JRSoftware.InnoSetup)' }

& $iscc "/DAppVersion=$version" installer\model-picker.iss
if ($LASTEXITCODE -ne 0) { throw 'ISCC failed' }
"Installer: $root\dist\ModelPicker-Setup-$version.exe"
