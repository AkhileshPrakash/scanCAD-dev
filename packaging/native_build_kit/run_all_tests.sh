#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env" 2>/dev/null || true
cargo fmt --all --check
cargo check --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p scancad-desktop --features gui-eframe --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked -p scancad-desktop --features gui-eframe -- --test-threads=1 --nocapture
echo "ALL NATIVE CHECKS & TESTS PASSED"
