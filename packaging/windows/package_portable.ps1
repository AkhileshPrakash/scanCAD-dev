# scanCAD by Nexvora — Windows x64 Portable ZIP Packager
# Run on a native Windows 10/11 runner AFTER building release CLI (and optional GUI).
# Excludes AI Studio Node.js container preview shim (`package.json`, `scripts/preview_status.mjs`).

param(
    [string]$Version = "0.1.0-alpha.0",
    [string]$TargetDir = "target\release",
    [string]$OutDir = "dist"
)

$ErrorActionPreference = "Stop"

$StageName = "scanCAD-$Version-windows-x64-portable"
$StagePath = Join-Path $OutDir $StageName
$ZipPath = "$StagePath.zip"

$DesktopExe = Join-Path $TargetDir "scancad-desktop.exe"
$CliExe = Join-Path $TargetDir "scancad.exe"

if (-not (Test-Path $CliExe)) {
    throw "Missing '$CliExe'. Build natively with 'cargo build --locked --release -p scancad-cli' first."
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
if (Test-Path $StagePath) { Remove-Item -Recurse -Force $StagePath }
New-Item -ItemType Directory -Force -Path $StagePath | Out-Null

Copy-Item $CliExe $StagePath
if (Test-Path $DesktopExe) {
    Copy-Item $DesktopExe $StagePath
}

# Include licence, attribution, and user-facing documentation only (never private repo history or secrets).
foreach ($DocFile in @("LICENSE", "NOTICE", "AUTHORS", "TRADEMARKS.md", "THIRD_PARTY_NOTICES.md", "INSTALL.md", "README.md", "BRANDING.md")) {
    if (Test-Path $DocFile) {
        Copy-Item $DocFile $StagePath
    }
}

$QaDir = Join-Path $StagePath "qa"
New-Item -ItemType Directory -Force -Path $QaDir | Out-Null
if (Test-Path "qa\manual\OPTITEX_PDS25_WORKSHEET.md") {
    Copy-Item "qa\manual\OPTITEX_PDS25_WORKSHEET.md" $QaDir
}

if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path (Join-Path $StagePath "*") -DestinationPath $ZipPath
Remove-Item -Recurse -Force $StagePath

$Hash = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
"$Hash  $(Split-Path -Leaf $ZipPath)" | Set-Content -Path "$ZipPath.sha256" -Encoding ASCII

Write-Host "OK: Packaged portable Windows archive at $ZipPath (sha256=$Hash)"
Write-Host "NOTICE: Release remains PREVIEW/DRAFT until native tests, physical metrology, and Optitex PDS 25 verification pass."
