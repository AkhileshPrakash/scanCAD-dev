#!/usr/bin/env bash
# scanCAD by Nexvora — Resumable Native Build Kit (v0.2.0-alpha.0 Android + v0.1.0-alpha.0 Desktop)
# Target host: Ubuntu 22.04/24.04 x86_64 (tuned for Intel Core i3-10100 / 16 GB RAM)
# NO Docker required. Resumable via stamp files in SCANCAD_CACHE_DIR.
#
# Usage:
#   bash packaging/native_build_kit/build_all_v020.sh
#
# Useful environment overrides:
#   SCANCAD_CACHE_DIR=/mnt/ssd/scancad-cache   (caches Cargo, Gradle, stamps, downloads)
#   CARGO_BUILD_JOBS=2                          (conservative default for i3-10100 / 16 GB RAM)
#   DESKTOP_VERSION=0.1.0-alpha.0               (matches Cargo.toml [workspace.package].version)
#   ANDROID_VERSION=0.2.0-alpha.0               (matches apps/android/app/build.gradle.kts)
#   RUN_INSTALL_HINT=0                          (never runs sudo apt silently; prints exact command)
#   SKIP_ANDROID=0                              (set 1 to skip Android NDK / APK / JVM steps)
#   SKIP_EMULATOR=1                             (set 0 to run connectedDebugAndroidTest if KVM exists)
#   SKIP_WINDOWS=0                              (set 1 to skip Windows llvm-mingw cross-compile + NSIS)
#   SKIP_UBUNTU_DESKTOP=0                       (set 1 to skip native Ubuntu desktop build)
#   LLVM_MINGW_DIR=/opt/llvm-mingw              (path containing bin/x86_64-w64-mingw32-clang)
#   ANDROID_HOME=$HOME/Android/Sdk
#   ANDROID_NDK_HOME=$HOME/Android/Sdk/ndk/27.1.12297006
#   SCANCAD_KEYSTORE_PATH=""                    (optional release signing keystore)
#   RESET_STAMPS=0                              (set 1 to re-run all completed steps)

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT_DIR"

DESKTOP_VERSION="${DESKTOP_VERSION:-0.1.0-alpha.0}"
ANDROID_VERSION="${ANDROID_VERSION:-0.2.0-alpha.0}"
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
SCANCAD_CACHE_DIR="${SCANCAD_CACHE_DIR:-$HOME/.cache/scancad-build-v020}"
STAMP_DIR="$SCANCAD_CACHE_DIR/stamps"
LOG_DIR="$SCANCAD_CACHE_DIR/logs"
DIST_DIR="$ROOT_DIR/dist"
OUT_RELEASE="$DIST_DIR/release-v020"

SKIP_ANDROID="${SKIP_ANDROID:-0}"
SKIP_EMULATOR="${SKIP_EMULATOR:-1}"
SKIP_WINDOWS="${SKIP_WINDOWS:-0}"
SKIP_UBUNTU_DESKTOP="${SKIP_UBUNTU_DESKTOP:-0}"
RESET_STAMPS="${RESET_STAMPS:-0}"

export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export GRADLE_USER_HOME="${GRADLE_USER_HOME:-$SCANCAD_CACHE_DIR/gradle}"
export CARGO_BUILD_JOBS

mkdir -p "$STAMP_DIR" "$LOG_DIR" "$DIST_DIR" "$OUT_RELEASE"

if [[ "$RESET_STAMPS" == "1" ]]; then
  rm -f "$STAMP_DIR"/*.done
  echo "[reset] Cleared all step stamps in $STAMP_DIR"
fi

run_step() {
  local id="$1"
  local label="$2"
  shift 2
  local stamp="$STAMP_DIR/${id}.done"
  local log="$LOG_DIR/${id}.log"
  if [[ -f "$stamp" ]]; then
    echo "[SKIP] $id — $label (already done; stamp: $stamp)"
    return 0
  fi
  echo ""
  echo "=================================================================="
  echo "[STEP $id] $label"
  echo "Log: $log"
  echo "=================================================================="
  "$@" 2>&1 | tee "$log"
  date -u +"%Y-%m-%dT%H:%M:%SZ" > "$stamp"
  echo "[PASS] $id — $label"
}

step_01_env_check() {
  echo "Host: $(uname -a)"
  echo "CPUs: $(nproc) (using CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS)"
  free -h || true
  df -h "$ROOT_DIR" "$SCANCAD_CACHE_DIR" || true
  local avail_kb
  avail_kb="$(df -Pk "$ROOT_DIR" | awk 'NR==2 {print $4}')"
  if [[ "$avail_kb" -lt 15728640 ]]; then
    echo "WARNING: Less than 15 GiB free on $ROOT_DIR. Full Android + Desktop build recommends >= 25 GiB."
  fi
  echo "Required system packages (install manually with sudo if missing):"
  echo "  sudo apt-get update && sudo apt-get install -y \\"
  echo "    build-essential pkg-config cmake ninja-build clang lld python3 zip unzip tar dpkg-dev \\"
  echo "    libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libgtk-3-dev \\"
  echo "    libudev-dev libv4l-dev nsis openjdk-17-jdk curl git"
  test -f "$ROOT_DIR/Cargo.toml"
  test -d "$ROOT_DIR/apps/android"
}

step_02_rust_toolchain() {
  if [[ -f "$CARGO_HOME/env" ]]; then
    # shellcheck disable=SC1090
    source "$CARGO_HOME/env"
  fi
  if ! command -v rustc >/dev/null 2>&1 || ! command -v cargo >/dev/null 2>&1; then
    echo "Rust not found. Install via official rustup:"
    echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y"
    exit 1
  fi
  rustc --version
  cargo --version
  rustup component add rustfmt clippy || true
}

step_03_workspace_fmt_and_tests() {
  cargo fmt --all -- --check
  cargo clippy -j"$CARGO_BUILD_JOBS" --workspace --exclude scancad-desktop --all-targets -- -D warnings
  cargo test -j"$CARGO_BUILD_JOBS" --workspace --exclude scancad-desktop
  cargo test -j"$CARGO_BUILD_JOBS" -p scancad-transfer-protocol --test security_hardening
  cargo test -j"$CARGO_BUILD_JOBS" -p scancad-transfer-protocol --test end_to_end_tls_and_recovery
  if [[ "${ENABLE_RUSTLS_BUILD:-1}" == "1" ]]; then
    echo "Testing maintained Rust TLS backend (rustls 0.23 TLS 1.3/1.2 + self-signed ECDSA P-256)..."
    cargo test -j"$CARGO_BUILD_JOBS" -p scancad-transfer-protocol --features tls-self-signed --test end_to_end_tls_and_recovery
    cargo clippy -j"$CARGO_BUILD_JOBS" -p scancad-transfer-protocol --features tls-self-signed --all-targets -- -D warnings
  fi
  cargo test -j"$CARGO_BUILD_JOBS" -p scancad-geometry --test independent_garment_metrology
  cargo test -j"$CARGO_BUILD_JOBS" -p scancad-camera-quality
}

step_04_android_sdk_check() {
  if [[ "$SKIP_ANDROID" == "1" ]]; then
    echo "SKIP_ANDROID=1 — skipping Android SDK check."
    return 0
  fi
  command -v java >/dev/null 2>&1 || { echo "ERROR: JDK 17+ missing (install openjdk-17-jdk)."; exit 1; }
  java -version
  : "${ANDROID_HOME:?Set ANDROID_HOME (e.g. $HOME/Android/Sdk)}"
  : "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME (e.g. $HOME/Android/Sdk/ndk/27.1.12297006)}"
  test -d "$ANDROID_HOME"
  test -d "$ANDROID_NDK_HOME"
  echo "ANDROID_HOME=$ANDROID_HOME"
  echo "ANDROID_NDK_HOME=$ANDROID_NDK_HOME"
  echo "To install SDK components via cmdline-tools (if missing):"
  echo "  sdkmanager 'platform-tools' 'platforms;android-35' 'build-tools;35.0.0' 'ndk;27.1.12297006' 'cmake;3.22.1'"
}

step_05_android_rust_targets() {
  if [[ "$SKIP_ANDROID" == "1" ]]; then echo "SKIP_ANDROID=1"; return 0; fi
  rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
  if ! command -v cargo-ndk >/dev/null 2>&1; then
    cargo install cargo-ndk --locked -j"$CARGO_BUILD_JOBS"
  fi
  cargo-ndk --version
}

step_06_android_jni_build() {
  if [[ "$SKIP_ANDROID" == "1" ]]; then echo "SKIP_ANDROID=1"; return 0; fi
  local jni_dir="$ROOT_DIR/apps/android/app/src/main/jniLibs"
  mkdir -p "$jni_dir"
  cargo ndk \
    -t arm64-v8a \
    -t armeabi-v7a \
    -t x86_64 \
    -o "$jni_dir" \
    --platform 26 \
    build --release -j"$CARGO_BUILD_JOBS" \
    --manifest-path "$ROOT_DIR/apps/android/rust-bridge/Cargo.toml" \
    --features android-jni
  find "$jni_dir" -name "libscancad_android_bridge.so" -exec ls -lh {} +
  find "$jni_dir" -name "libscancad_android_bridge.so" -exec file {} +
}

step_07_android_gradle_and_apk() {
  if [[ "$SKIP_ANDROID" == "1" ]]; then echo "SKIP_ANDROID=1"; return 0; fi
  pushd "$ROOT_DIR/apps/android" >/dev/null
  if [[ ! -x ./gradlew ]]; then
    if command -v gradle >/dev/null 2>&1; then
      gradle wrapper --gradle-version 8.9
      chmod +x ./gradlew
    else
      echo "ERROR: Neither apps/android/gradlew nor system 'gradle' found."
      echo "Install Gradle 8.9+ (free official zip) or run once in Android Studio to generate gradlew."
      popd >/dev/null
      exit 1
    fi
  fi
  ./gradlew --no-daemon testDebugUnitTest assembleDebug assembleRelease
  popd >/dev/null

  local apk_out=""
  if compgen -G "$ROOT_DIR/apps/android/app/build/outputs/apk/release/*.apk" >/dev/null; then
    apk_out="$(ls -1 "$ROOT_DIR/apps/android/app/build/outputs/apk/release/"*.apk | head -n1)"
  elif compgen -G "$ROOT_DIR/apps/android/app/build/outputs/apk/debug/*.apk" >/dev/null; then
    apk_out="$(ls -1 "$ROOT_DIR/apps/android/app/build/outputs/apk/debug/"*.apk | head -n1)"
  fi
  if [[ -n "$apk_out" ]]; then
    cp "$apk_out" "$OUT_RELEASE/scanCAD-Capture-Android-Universal.apk"
    ls -lh "$OUT_RELEASE/scanCAD-Capture-Android-Universal.apk"
  fi
  if compgen -G "$ROOT_DIR/apps/android/app/build/outputs/apk/debug/*.apk" >/dev/null; then
    cp "$(ls -1 "$ROOT_DIR/apps/android/app/build/outputs/apk/debug/"*.apk | head -n1)" \
      "$OUT_RELEASE/scanCAD-Capture-Android-Debug.apk"
  fi
}

step_08_android_emulator_tests() {
  if [[ "$SKIP_ANDROID" == "1" || "$SKIP_EMULATOR" == "1" ]]; then
    echo "Skipping emulator tests (SKIP_ANDROID=$SKIP_ANDROID, SKIP_EMULATOR=$SKIP_EMULATOR)."
    return 0
  fi
  bash "$ROOT_DIR/scripts/run_android_emulator_tests.sh"
}

step_09_ubuntu_desktop_tests() {
  if [[ "$SKIP_UBUNTU_DESKTOP" == "1" ]]; then echo "SKIP_UBUNTU_DESKTOP=1"; return 0; fi
  local feats="gui-eframe"
  if [[ "${ENABLE_RUSTLS_BUILD:-1}" == "1" ]]; then feats="gui-eframe,tls-self-signed"; fi
  cargo clippy -j"$CARGO_BUILD_JOBS" -p scancad-desktop --features "$feats" --all-targets -- -D warnings
  cargo test -j"$CARGO_BUILD_JOBS" -p scancad-desktop --features "$feats"
}

step_10_ubuntu_desktop_build() {
  if [[ "$SKIP_UBUNTU_DESKTOP" == "1" ]]; then echo "SKIP_UBUNTU_DESKTOP=1"; return 0; fi
  local feats="gui-eframe"
  if [[ "${ENABLE_RUSTLS_BUILD:-1}" == "1" ]]; then feats="gui-eframe,tls-self-signed"; fi
  cargo build --release -j"$CARGO_BUILD_JOBS" -p scancad-cli -p scancad-desktop --features "$feats"
  ls -lh target/release/scancad target/release/scancad-desktop
  ldd target/release/scancad
  ldd target/release/scancad-desktop
}

step_11_ubuntu_packages() {
  if [[ "$SKIP_UBUNTU_DESKTOP" == "1" ]]; then echo "SKIP_UBUNTU_DESKTOP=1"; return 0; fi
  TARGET_DIR="target/release" OUT_DIR="$DIST_DIR" bash packaging/linux/build_deb.sh "$DESKTOP_VERSION"
  TARGET_DIR="target/release" OUT_DIR="$DIST_DIR" bash packaging/linux/build_portable_tarball.sh "$DESKTOP_VERSION"
  cp "$DIST_DIR/scancad_${DESKTOP_VERSION}_amd64.deb" "$OUT_RELEASE/scanCAD-Ubuntu-amd64.deb"
  cp "$DIST_DIR/scanCAD-${DESKTOP_VERSION}-linux-x86_64-portable.tar.gz" "$OUT_RELEASE/scanCAD-Ubuntu-x86_64-Portable.tar.gz"
}

step_12_windows_cross_compile() {
  if [[ "$SKIP_WINDOWS" == "1" ]]; then echo "SKIP_WINDOWS=1"; return 0; fi
  if [[ -n "${LLVM_MINGW_DIR:-}" && -d "${LLVM_MINGW_DIR}/bin" ]]; then
    export PATH="${LLVM_MINGW_DIR}/bin:$PATH"
  fi
  if ! command -v x86_64-w64-mingw32-clang >/dev/null 2>&1; then
    echo "ERROR: x86_64-w64-mingw32-clang not found."
    echo "Download free llvm-mingw ucrt-ubuntu-x86_64 release and export LLVM_MINGW_DIR=/path/to/llvm-mingw"
    exit 1
  fi
  rustup target add x86_64-pc-windows-gnullvm
  export CC_x86_64_pc_windows_gnullvm="x86_64-w64-mingw32-clang"
  export CXX_x86_64_pc_windows_gnullvm="x86_64-w64-mingw32-clang++"
  export AR_x86_64_pc_windows_gnullvm="llvm-ar"
  export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="x86_64-w64-mingw32-clang"
  local feats="gui-eframe"
  if [[ "${ENABLE_RUSTLS_BUILD:-1}" == "1" ]]; then feats="gui-eframe,tls-self-signed"; fi
  cargo build --release -j"$CARGO_BUILD_JOBS" --target x86_64-pc-windows-gnullvm \
    -p scancad-cli -p scancad-desktop --features "$feats"
  ls -lh target/x86_64-pc-windows-gnullvm/release/scancad.exe \
         target/x86_64-pc-windows-gnullvm/release/scancad-desktop.exe
  if command -v llvm-objdump >/dev/null 2>&1; then
    llvm-objdump -p target/x86_64-pc-windows-gnullvm/release/scancad-desktop.exe | grep "DLL Name:" || true
  fi
}

step_13_windows_packages() {
  if [[ "$SKIP_WINDOWS" == "1" ]]; then echo "SKIP_WINDOWS=1"; return 0; fi
  local win_stage="$SCANCAD_CACHE_DIR/win-portable"
  rm -rf "$win_stage"
  mkdir -p "$win_stage/qa" "$win_stage/docs"
  cp target/x86_64-pc-windows-gnullvm/release/scancad.exe "$win_stage/"
  cp target/x86_64-pc-windows-gnullvm/release/scancad-desktop.exe "$win_stage/"
  for f in LICENSE NOTICE AUTHORS TRADEMARKS.md THIRD_PARTY_NOTICES.md INSTALL.md README.md BRANDING.md; do
    [[ -f "$f" ]] && cp "$f" "$win_stage/"
  done
  [[ -d qa/calibration_targets ]] && cp -r qa/calibration_targets "$win_stage/qa/"
  [[ -d qa/optitex_acceptance_pack ]] && cp -r qa/optitex_acceptance_pack "$win_stage/qa/"
  (cd "$win_stage" && zip -r "$OUT_RELEASE/scanCAD-Windows-x64-Portable.zip" .)

  if command -v makensis >/dev/null 2>&1; then
    makensis \
      -DVERSION="$DESKTOP_VERSION" \
      -DOUT_DIR="$OUT_RELEASE" \
      -DTARGET_DIR="$ROOT_DIR/target/x86_64-pc-windows-gnullvm/release" \
      "$ROOT_DIR/packaging/native_build_kit/scancad_setup.nsi"
    cp "$OUT_RELEASE/scanCAD-${DESKTOP_VERSION}-x64-setup.exe" "$OUT_RELEASE/scanCAD-Windows-x64-Setup.exe"
  else
    echo "WARNING: makensis not installed — Windows Portable zip built, Setup.exe skipped."
  fi
}

step_14_source_and_qa_bundles() {
  python3 - <<'PY'
import os, pathlib, zipfile

root = pathlib.Path(".").resolve()
out = root / "dist" / "release-v020"
out.mkdir(parents=True, exist_ok=True)

EXCLUDE_DIRS = {".git", "target", "dist", "node_modules", "build", ".gradle", "__pycache__"}
EXCLUDE_FILES = {"package.json", "bun.lock", "bun.lockb", "metadata.json", "scripts/preview_status.mjs"}

def write_zip(name, entries):
    dest = out / name
    with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        for arc, src in sorted(entries):
            zf.write(src, arc)
    print(f"Wrote {dest.name} ({dest.stat().st_size:,} bytes, {len(entries)} entries)")

src_entries = []
for p in root.rglob("*"):
    if not p.is_file():
        continue
    rel = p.relative_to(root)
    if any(part in EXCLUDE_DIRS for part in rel.parts):
        continue
    if str(rel) in EXCLUDE_FILES or rel.name == "preview_status.mjs":
        continue
    src_entries.append((str(rel), p))
write_zip("scanCAD-v0.2.0-Complete-Source.zip", src_entries)

win_android = []
for fn in ["scanCAD-Capture-Android-Universal.apk", "scanCAD-Windows-x64-Setup.exe", "scanCAD-Windows-x64-Portable.zip"]:
    fp = out / fn
    if fp.is_file():
        win_android.append((fn, fp))
if win_android:
    write_zip("scanCAD-Windows-Android-Complete-Bundle.zip", win_android)

ubu_android = []
for fn in ["scanCAD-Capture-Android-Universal.apk", "scanCAD-Ubuntu-amd64.deb", "scanCAD-Ubuntu-x86_64-Portable.tar.gz"]:
    fp = out / fn
    if fp.is_file():
        ubu_android.append((fn, fp))
if ubu_android:
    write_zip("scanCAD-Ubuntu-Android-Complete-Bundle.zip", ubu_android)

complete = []
for fn in [
    "scanCAD-Capture-Android-Universal.apk",
    "scanCAD-Capture-Android-Debug.apk",
    "scanCAD-Windows-x64-Setup.exe",
    "scanCAD-Windows-x64-Portable.zip",
    "scanCAD-Ubuntu-amd64.deb",
    "scanCAD-Ubuntu-x86_64-Portable.tar.gz",
    "scanCAD-v0.2.0-Complete-Source.zip",
]:
    fp = out / fn
    if fp.is_file():
        complete.append((fn, fp))
if complete:
    write_zip("scanCAD-Complete-Release-Bundle.zip", complete)
PY
}

step_15_verify_and_checksums() {
  pushd "$OUT_RELEASE" >/dev/null
  ls -lh
  rm -f SHA256SUMS.txt
  for f in *; do
    [[ -f "$f" ]] || continue
    sha256sum "$f" >> SHA256SUMS.txt
  done
  echo ""
  echo "=== SHA256SUMS.txt ==="
  cat SHA256SUMS.txt
  sha256sum -c SHA256SUMS.txt
  popd >/dev/null
}

run_step "01_env_check"              "Verify host hardware, disk space, and prerequisites"   step_01_env_check
run_step "02_rust_toolchain"         "Verify Rust toolchain, rustfmt, and clippy"          step_02_rust_toolchain
run_step "03_workspace_tests"        "Run workspace fmt, clippy, unit, security, metrology" step_03_workspace_fmt_and_tests
run_step "04_android_sdk_check"      "Verify JDK 17, ANDROID_HOME, and ANDROID_NDK_HOME"   step_04_android_sdk_check
run_step "05_android_rust_targets"   "Install Android Rust targets and cargo-ndk"          step_05_android_rust_targets
run_step "06_android_jni_build"      "Build libscancad_android_bridge.so (3 ABIs)"         step_06_android_jni_build
run_step "07_android_gradle_apk"     "Run JVM unit tests and build Android APKs"           step_07_android_gradle_and_apk
run_step "08_android_emulator"       "Run Android emulator instrumentation tests"          step_08_android_emulator_tests
run_step "09_ubuntu_desktop_tests"   "Run desktop clippy and tests (--features gui-eframe)" step_09_ubuntu_desktop_tests
run_step "10_ubuntu_desktop_build"   "Build Ubuntu release binaries (CLI + Desktop)"       step_10_ubuntu_desktop_build
run_step "11_ubuntu_packages"        "Package .deb and portable .tar.gz"                   step_11_ubuntu_packages
run_step "12_windows_cross_compile"  "Cross-compile Windows x64 binaries (llvm-mingw)"     step_12_windows_cross_compile
run_step "13_windows_packages"       "Package Windows portable zip and NSIS Setup.exe"     step_13_windows_packages
run_step "14_release_bundles"        "Assemble source and combined release bundles"        step_14_source_and_qa_bundles
run_step "15_verify_checksums"       "Generate and verify SHA256SUMS.txt"                  step_15_verify_and_checksums

echo ""
echo "ALL CONFIGURED STEPS FINISHED. Output directory: $OUT_RELEASE"
echo "Reminder: Native build success does NOT certify physical Samsung Galaxy M20 camera accuracy,"
echo "          physical metrology, native Windows runtime, or licensed Optitex PDS 25 import."
