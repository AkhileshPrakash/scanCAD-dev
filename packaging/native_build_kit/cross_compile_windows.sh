#!/usr/bin/env bash
set -euo pipefail
# Requires llvm-mingw (ucrt-ubuntu-x86_64) extracted and on PATH, plus nsis (makensis).
source "$HOME/.cargo/env" 2>/dev/null || true
export CC_x86_64_pc_windows_gnullvm="x86_64-w64-mingw32-clang"
export CXX_x86_64_pc_windows_gnullvm="x86_64-w64-mingw32-clang++"
export AR_x86_64_pc_windows_gnullvm="llvm-ar"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="x86_64-w64-mingw32-clang"
cargo build --locked --release -j2 --target x86_64-pc-windows-gnullvm -p scancad-cli -p scancad-desktop --features gui-eframe
ls -lh target/x86_64-pc-windows-gnullvm/release/scancad.exe target/x86_64-pc-windows-gnullvm/release/scancad-desktop.exe
llvm-objdump -p target/x86_64-pc-windows-gnullvm/release/scancad-desktop.exe | grep "DLL Name:"
