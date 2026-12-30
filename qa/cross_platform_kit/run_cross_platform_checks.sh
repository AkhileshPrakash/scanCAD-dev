#!/usr/bin/env bash
set -euo pipefail
# scanCAD Cross-Platform Native Verification Script (Ubuntu X11 / Wayland + Android ARM64/ARMv7 API 28/29+)
# Run on an Ubuntu 22.04/24.04 host with Rust, Cargo, Android SDK/NDK, and optionally ADB.

echo "=== scanCAD Cross-Platform Verification (Ubuntu) ==="
echo "Display server: ${XDG_SESSION_TYPE:-unknown}"
command -v rustc >/dev/null || { echo "MISSING: rustc"; exit 1; }
command -v cargo >/dev/null || { echo "MISSING: cargo"; exit 1; }

echo "[1/6] Workspace tests (no GUI Wayland dependency)..."
cargo test -j2 --workspace --exclude scancad-desktop

echo "[2/6] Transfer protocol red-team & TLS tests..."
cargo test -j2 -p scancad-transfer-protocol --test security_hardening
cargo test -j2 -p scancad-transfer-protocol --test red_team_penetration
cargo test -j2 -p scancad-transfer-protocol --test end_to_end_tls_and_recovery
cargo test -j2 -p scancad-transfer-protocol --features tls-self-signed --test end_to_end_tls_and_recovery

echo "[3/6] Clippy (transfer-protocol + tls-self-signed)..."
cargo clippy -j2 -p scancad-transfer-protocol --features tls-self-signed --all-targets -- -D warnings

echo "[4/6] Desktop GUI + TLS check (${XDG_SESSION_TYPE:-headless})..."
cargo test -j2 -p scancad-desktop --features gui-eframe,tls-self-signed

echo "[5/6] Android unit tests & debug APK (API 28+ / ARM64 + ARMv7)..."
if [ -x apps/android/gradlew ]; then
  (cd apps/android && ./gradlew --no-daemon testDebugUnitTest assembleDebug)
else
  echo "NOT EXECUTED: apps/android/gradlew missing"
fi

echo "[6/6] Optional ADB emulator/physical check..."
if command -v adb >/dev/null && adb devices | grep -q 'device$'; then
  (cd apps/android && ./gradlew --no-daemon connectedDebugAndroidTest)
else
  echo "HARDWARE TEST REQUIRED: no connected Android device/emulator detected"
fi
