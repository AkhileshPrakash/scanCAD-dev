#!/usr/bin/env bash
set -euo pipefail

# Ubuntu local bootstrap check (read-only — never installs system packages without owner consent).
echo "=== scanCAD by Nexvora — Ubuntu Toolchain Check ==="
uname -a
command -v rustc >/dev/null && rustc --version || echo "MISSING: rustc (install stable via rustup)"
command -v cargo >/dev/null && cargo --version || echo "MISSING: cargo"
command -v clang >/dev/null && clang --version | head -n1 || echo "MISSING (for OpenCV P2+): clang libclang-dev"
command -v pkg-config >/dev/null && pkg-config --modversion opencv4 2>/dev/null || echo "INFO (for OpenCV P2+): opencv4 not found via pkg-config"
command -v v4l2-ctl >/dev/null && echo "OK: v4l2-ctl present" || echo "INFO (optional UVC diagnostics): v4l-utils"
command -v python3 >/dev/null && python3 --version || echo "INFO (QA-only ezdxf): python3"
echo ""
echo "Suggested Ubuntu 22.04/24.04 apt packages for P2+ (run manually after reviewing):"
echo "  sudo apt install build-essential pkg-config cmake clang libclang-dev libopencv-dev libgl1-mesa-dev libxkbcommon-dev"
