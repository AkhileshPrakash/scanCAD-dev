#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env" 2>/dev/null || true
cargo build --locked --release -j2 -p scancad-cli -p scancad-desktop --features gui-eframe
ls -lh target/release/scancad target/release/scancad-desktop
ldd target/release/scancad
ldd target/release/scancad-desktop
