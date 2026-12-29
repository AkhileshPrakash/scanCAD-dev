$ErrorActionPreference = "Stop"

# Standard locked native build & verification script (Windows MSVC x64).
powershell -ExecutionPolicy Bypass -File scripts/check_branding.ps1
rustc --version
cargo --version
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p scancad-desktop --features gui-eframe --all-targets -- -D warnings
cargo check --locked -p scancad-calibration --features opencv-calib
cargo check --locked -p scancad-vision --features opencv-vision
cargo test --locked --release --workspace
cargo test --locked --release -p scancad-desktop --features gui-eframe
cargo build --locked --release -p scancad-cli
cargo build --locked --release -p scancad-desktop --features gui-eframe
Write-Host "PASS: native locked release build & tests (workspace + gui-eframe + OpenCV gates) completed on Windows"
