$ErrorActionPreference = "Stop"

# Standard native build & verification script (Windows MSVC).
powershell -ExecutionPolicy Bypass -File scripts/check_branding.ps1
rustc --version
cargo --version
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
Write-Host "PASS: native build and unit tests completed on Windows"
