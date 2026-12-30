# scanCAD Cross-Platform Native Verification Script (Windows 10 / 11 x64)
# Run in PowerShell on a Windows 10 or Windows 11 x64 host with Rust MSVC toolchain.
$ErrorActionPreference = "Stop"

Write-Host "=== scanCAD Windows Verification ==="
Write-Host "OS: $([System.Environment]::OSVersion.VersionString)"
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "MISSING: cargo (install rustup-init.exe first)"
}

Write-Host "[1/4] Core workspace tests..."
cargo test -j2 --workspace --exclude scancad-desktop

Write-Host "[2/4] Transfer protocol red-team & TLS tests..."
cargo test -j2 -p scancad-transfer-protocol --test security_hardening
cargo test -j2 -p scancad-transfer-protocol --test red_team_penetration
cargo test -j2 -p scancad-transfer-protocol --features tls-self-signed --test end_to_end_tls_and_recovery

Write-Host "[3/4] Desktop GUI + TLS build & tests..."
cargo test -j2 -p scancad-desktop --features gui-eframe,tls-self-signed

Write-Host "[4/4] Verify Windows installer artifacts (if built)..."
if (Test-Path "dist/scanCAD-Windows-x64-Setup.exe") {
    Get-FileHash -Algorithm SHA256 "dist/scanCAD-Windows-x64-Setup.exe"
} else {
    Write-Host "MISSING: dist/scanCAD-Windows-x64-Setup.exe"
}
