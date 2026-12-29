#!/usr/bin/env bash
set -euo pipefail

# Standard locked native build & verification script (Ubuntu 22.04/24.04).
# Tip: set CARGO_TARGET_DIR to a secondary/external SSD path or CARGO_BUILD_JOBS=1 on 8 GB hosts.

bash scripts/check_branding.sh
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
echo "PASS: native locked release build & tests (workspace + gui-eframe + OpenCV gates) completed on $(uname -s) $(uname -m)"
