#!/usr/bin/env bash
set -euo pipefail

# Build script for scanCAD Capture by Nexvora (Android 0.2.0-alpha.0)
# Requires on local machine:
#   - Rust + cargo-ndk + targets: aarch64-linux-android, armv7-linux-androideabi, x86_64-linux-android
#   - Android SDK (API 35) + NDK (r27+) + CMake 3.22.1+
#   - JDK 17+
#   - Gradle 8.9+ (or generated ./gradlew wrapper)

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ANDROID_DIR="$ROOT_DIR/apps/android"
BRIDGE_DIR="$ANDROID_DIR/rust-bridge"
JNILIBS_DIR="$ANDROID_DIR/app/src/main/jniLibs"

command -v cargo >/dev/null || { echo "ERROR: cargo not found"; exit 1; }
command -v cargo-ndk >/dev/null || { echo "ERROR: cargo-ndk not found (install via: cargo install cargo-ndk)"; exit 1; }
: "${ANDROID_NDK_HOME:?ERROR: Set ANDROID_NDK_HOME to your Android NDK directory}"

echo "==> Step 1/3: Building Rust bridge cdylib for arm64-v8a, armeabi-v7a, x86_64..."
mkdir -p "$JNILIBS_DIR"
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

cargo ndk \
  -t arm64-v8a \
  -t armeabi-v7a \
  -t x86_64 \
  -o "$JNILIBS_DIR" \
  build --release --manifest-path "$BRIDGE_DIR/Cargo.toml" --features android-jni

echo "==> Step 2/3: Running pure-Rust bridge tests..."
cargo test --manifest-path "$ROOT_DIR/Cargo.toml" \
  -p scancad-camera-quality \
  -p scancad-transfer-protocol \
  -p scancad-mobile-core \
  -p scancad-android-bridge

echo "==> Step 3/3: Building Android APK (debug + unsigned release if keystore unset)..."
cd "$ANDROID_DIR"
GRADLE_BIN="./gradlew"
if [[ ! -x "$GRADLE_BIN" ]]; then
  command -v gradle >/dev/null || { echo "ERROR: Neither ./gradlew nor gradle found in PATH"; exit 1; }
  GRADLE_BIN="gradle"
fi

"$GRADLE_BIN" testDebugUnitTest assembleDebug

if [[ -n "${SCANCAD_KEYSTORE_PATH:-}" ]]; then
  "$GRADLE_BIN" assembleRelease
  echo "Release APK output: $ANDROID_DIR/app/build/outputs/apk/release/"
else
  echo "Debug APK output: $ANDROID_DIR/app/build/outputs/apk/debug/"
  echo "NOTE: Set SCANCAD_KEYSTORE_PATH (and Gradle signing config) to build a signed release APK."
fi
