#!/usr/bin/env bash
set -euo pipefail

# Emulator instrumentation test runner for scanCAD Capture by Nexvora.
# Requires Android SDK platform-tools (adb), emulator, and a running AVD (API 28+ / recommended API 34+).

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ANDROID_DIR="$ROOT_DIR/apps/android"

command -v adb >/dev/null || { echo "ERROR: adb not found in PATH"; exit 1; }
DEVICES="$(adb devices | awk 'NR>1 && $2=="device" {print $1}')"
if [[ -z "$DEVICES" ]]; then
  echo "ERROR: No connected Android device or running emulator found."
  echo "Start an emulator (e.g. emulator -avd Pixel_API_34) or plug in Samsung Galaxy M20 with USB debugging enabled."
  exit 1
fi

echo "==> Connected device(s):"
echo "$DEVICES"

cd "$ANDROID_DIR"
GRADLE_BIN="./gradlew"
if [[ ! -x "$GRADLE_BIN" ]]; then
  command -v gradle >/dev/null || { echo "ERROR: Neither ./gradlew nor gradle found in PATH"; exit 1; }
  GRADLE_BIN="gradle"
fi

echo "==> Running unit tests..."
"$GRADLE_BIN" testDebugUnitTest

echo "==> Running instrumentation smoke tests on connected device/emulator..."
"$GRADLE_BIN" connectedDebugAndroidTest

echo "==> Done. Check reports under $ANDROID_DIR/app/build/reports/."
