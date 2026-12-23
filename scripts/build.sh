#!/usr/bin/env bash
set -euo pipefail

# Standard native build & verification script (Ubuntu).
# Tip: set CARGO_TARGET_DIR to a secondary/external SSD path if desired.

bash scripts/check_branding.sh
rustc --version
cargo --version
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
echo "PASS: native build and unit tests completed on $(uname -s) $(uname -m)"
