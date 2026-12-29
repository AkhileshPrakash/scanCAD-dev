#!/usr/bin/env bash
set -euo pipefail
echo "Installing Ubuntu native build prerequisites for scanCAD by Nexvora..."
sudo apt-get update
sudo apt-get install -y build-essential curl git pkg-config dpkg-deb python3 python3-venv \
  libgl1-mesa-dev libx11-dev libxkbcommon-dev libwayland-dev libv4l-dev nsis
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1 --component rustfmt,clippy
source "$HOME/.cargo/env"
rustup target add x86_64-pc-windows-gnullvm
rustc --version && cargo --version && makensis -VERSION
echo "OK: Ubuntu native toolchain ready."
