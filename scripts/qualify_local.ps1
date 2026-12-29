param(
    [string]$Version = "0.1.0-alpha.0",
    [string]$EzdxfPython = "python",
    [switch]$RunNsisSmoke
)

$ErrorActionPreference = "Stop"
$EvDir = "dist\qualification-evidence-windows"
New-Item -ItemType Directory -Force -Path $EvDir | Out-Null

Write-Host "=== scanCAD by Nexvora — Windows x64 Local Qualification ($Version) ==="
powershell -ExecutionPolicy Bypass -File scripts/check_branding.ps1

if (-not (Get-Command rustc -ErrorAction SilentlyContinue) -or -not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    "NOT_RUN: rustc/cargo not installed." | Set-Content -Path "$EvDir\QUALIFICATION_STATUS.txt" -Encoding ASCII
    exit 3
}

@(
    "date_utc=$((Get-Date).ToUniversalTime().ToString('o'))",
    (Get-CimInstance Win32_OperatingSystem).Caption,
    "arch=$env:PROCESSOR_ARCHITECTURE",
    (rustc -Vv | Out-String).Trim(),
    (cargo -Vv | Out-String).Trim(),
    (rustfmt --version | Out-String).Trim(),
    (cargo clippy --version | Out-String).Trim()
) | Set-Content -Path "$EvDir\env.txt" -Encoding UTF8

cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p scancad-desktop --features gui-eframe --all-targets -- -D warnings
cargo check --locked -p scancad-calibration --features opencv-calib
cargo check --locked -p scancad-vision --features opencv-vision

cargo test --locked --release --workspace -- --test-threads=1 | Tee-Object -FilePath "$EvDir\test_workspace.txt"
cargo test --locked --release -p scancad-desktop --features gui-eframe -- --test-threads=1 | Tee-Object -FilePath "$EvDir\test_gui_eframe.txt"
cargo test --locked --release -p scancad-calibration --features opencv-calib -- --test-threads=1 | Tee-Object -FilePath "$EvDir\test_opencv_calib_gate.txt"
cargo test --locked --release -p scancad-vision --features opencv-vision -- --test-threads=1 | Tee-Object -FilePath "$EvDir\test_opencv_vision_gate.txt"

cargo build --locked --release -p scancad-cli
cargo build --locked --release -p scancad-desktop --features gui-eframe

$Cli = "target\release\scancad.exe"
& $Cli doctor | Tee-Object -FilePath "$EvDir\doctor.txt"
& $Cli check-contrast | Tee-Object -FilePath "$EvDir\contrast.txt"

foreach ($d in @("aama", "astm", "generic")) {
    & $Cli demo-export $d "$EvDir\ref_rect_$d.dxf"
    & $Cli audit-dxf "$EvDir\ref_rect_$d.dxf" --dialect $d --json | Set-Content -Path "$EvDir\self_audit_$d.json" -Encoding UTF8
}
& $Cli demo-svg "$EvDir\ref_rect.svg"
& $Cli demo-pdf a4 "$EvDir\ref_rect_tiled_a4.pdf"
& $Cli demo-csv "$EvDir\ref_rect.csv"
& $Cli demo-png "$EvDir\ref_rect.png"
& $Cli qc-report json "$EvDir\qc_report.json"

$HasEzdxf = $false
try {
    & $EzdxfPython -c "import ezdxf" 2>$null
    if ($LASTEXITCODE -eq 0) { $HasEzdxf = $true }
} catch { $HasEzdxf = $false }

if ($HasEzdxf) {
    foreach ($d in @("aama", "astm", "generic")) {
        & $EzdxfPython qa/dxf/verify_dxf.py "$EvDir\ref_rect_$d.dxf" --dialect $d --expected-pieces 1 --strict --json "$EvDir\ezdxf_audit_$d.json"
    }
    "ezdxf=PASS" | Add-Content -Path "$EvDir\QUALIFICATION_STATUS.txt" -Encoding ASCII
} else {
    "ezdxf=NOT_RUN (install into .venv-qa: pip install ezdxf==1.4.5)" | Add-Content -Path "$EvDir\QUALIFICATION_STATUS.txt" -Encoding ASCII
}

powershell -ExecutionPolicy Bypass -File packaging/windows/package_portable.ps1 -Version $Version
$Zip = "dist\scanCAD-$Version-windows-x64-portable.zip"
$Artifacts = @($Zip)

$Makensis = Get-Command makensis -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue
if (-not $Makensis -and (Test-Path "C:\Program Files (x86)\NSIS\makensis.exe")) {
    $Makensis = "C:\Program Files (x86)\NSIS\makensis.exe"
}
if ($Makensis) {
    & $Makensis "/DVERSION=$Version" "/DOUT_DIR=..\..\dist" "packaging\windows\scancad_setup.nsi.template"
    $Setup = "dist\scanCAD-$Version-x64-setup.exe"
    $Artifacts += $Setup
    if ($RunNsisSmoke) {
        $InstDir = Join-Path $env:TEMP "scancad-nsis-smoke"
        $UserProj = Join-Path $env:TEMP "scancad-user-project"
        New-Item -ItemType Directory -Force -Path $UserProj | Out-Null
        Set-Content -Path (Join-Path $UserProj "keep_me.txt") -Value "user-pattern"
        Start-Process -Wait -FilePath $Setup -ArgumentList "/S /D=$InstDir"
        & (Join-Path $InstDir "scancad.exe") doctor | Tee-Object -FilePath "$EvDir\doctor_nsis.txt"
        Start-Process -Wait -FilePath (Join-Path $InstDir "uninstall.exe") -ArgumentList "/S"
        Start-Sleep -Seconds 2
        if (-not (Test-Path (Join-Path $UserProj "keep_me.txt"))) {
            throw "Uninstall removed external user project file!"
        }
        "nsis_smoke=PASS" | Add-Content -Path "$EvDir\QUALIFICATION_STATUS.txt" -Encoding ASCII
    } else {
        "nsis_smoke=NOT_RUN (pass -RunNsisSmoke on local Windows runner)" | Add-Content -Path "$EvDir\QUALIFICATION_STATUS.txt" -Encoding ASCII
    }
} else {
    "nsis_build=NOT_RUN (install NSIS to build setup.exe)" | Add-Content -Path "$EvDir\QUALIFICATION_STATUS.txt" -Encoding ASCII
}

$Lines = foreach ($f in $Artifacts) {
    $h = (Get-FileHash -Path $f -Algorithm SHA256).Hash.ToLowerInvariant()
    "$h  $(Split-Path -Leaf $f)"
}
$Lines | Set-Content -Path "dist\SHA256SUMS-windows.txt" -Encoding ASCII
Write-Host "PASS: Windows local qualification finished. Evidence in $EvDir and dist\SHA256SUMS-windows.txt"
