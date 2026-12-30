# Codex Complete Native Build Prompt — scanCAD `0.2.0-alpha.0`

You are building and verifying **scanCAD by Nexvora** (`0.1.0-alpha.0` Desktop + `0.2.0-alpha.0` Android companion **scanCAD Capture**) on a local **Ubuntu 22.04/24.04 x86_64** workstation (Intel Core i3-10100, 16 GB RAM, no Docker required).

## Ground Rules
- Use **only free, official toolchains** (rustup, Android SDK/NDK, Eclipse Temurin JDK 17, Gradle 8.9, LLVM-MinGW UCRT, NSIS, dpkg-dev).
- **Never** weaken `usesCleartextTraffic="false"` in `apps/android/app/src/main/AndroidManifest.xml` or re-enable unencrypted LAN binds by default in `crates/transfer-protocol/src/receiver.rs`.
- **Never** fabricate APK binaries, `.exe`/`.deb` installers, Optitex PDS 25 results, or physical Galaxy M20 results.
- Keep `CARGO_BUILD_JOBS=2` (or lower if RAM spikes) to avoid OOM on 16 GB RAM.
- Preserve all existing features and `0.1.0-alpha.0` desktop baseline compatibility.
- Exclude `package.json`, `bun.lock`, `metadata.json`, and `scripts/preview_status.mjs` from release archives (AI Studio preview shim only).

## Exact Task Checklist

### 1. Inspect Source & Environment
1. Confirm workspace root contains `Cargo.toml` (16 workspace members), `apps/android/`, `crates/transfer-protocol/`, `crates/camera-quality/`, `crates/geometry/`.
2. Check available disk space (`df -h`), RAM (`free -h`), and installed tools (`rustc`, `cargo`, `java`, `gradle`, `sdkmanager`, `ndk-build`, `x86_64-w64-mingw32-clang`, `makensis`, `dpkg-deb`, `zip`, `python3`).
3. If Git is initialized, check `git status` and ensure you work on `feature/android-capture` (never force-push `main`).

### 2. Run Unified Resumable Build Script
Use `packaging/native_build_kit/build_all_v020.sh` (resume-safe via stamps in `$SCANCAD_CACHE_DIR`):
```bash
export SCANCAD_CACHE_DIR="$HOME/.cache/scancad-build-v020"
export CARGO_BUILD_JOBS=2
export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/27.1.12297006"
export LLVM_MINGW_DIR="$HOME/tools/llvm-mingw"   # optional if building Windows on Ubuntu
bash packaging/native_build_kit/build_all_v020.sh
```
Fix any genuine compiler, Clippy, JNI, Gradle, or test failures at their **root cause** (do not delete tests or lower thresholds).

### 3. Mandatory Tests to Execute & Report
Record exact pass/fail/ignored counts and run logs for:
- `cargo fmt --all -- --check`
- `cargo clippy -j2 --workspace --exclude scancad-desktop --all-targets -- -D warnings`
- `cargo clippy -j2 -p scancad-desktop --features gui-eframe --all-targets -- -D warnings` *(previously blocked inside AI Studio sandbox by Wayland deadline error — MUST run natively here!)*
- `cargo test -j2 --workspace --exclude scancad-desktop`
- `cargo test -j2 -p scancad-desktop --features gui-eframe`
- `cargo test -j2 -p scancad-transfer-protocol --test security_hardening` *(verifies BUG-SEC-005..008)*
- `cargo test -j2 -p scancad-transfer-protocol --test red_team_penetration` *(verifies RT-001..005: Slowloris cap, 414/431/400, CRLF guard, pickup 429 lockout, nonce isolation, unlisted ZIP entry & central-dir spoofing)*
- `cargo update -p scancad-transfer-protocol && cargo audit` *(resolves `SEC-DEP-001`: locks newly added optional `rustls`, `rustls-pemfile`, `rcgen`, `ring` crates and checks advisories)*
- `cargo test -j2 -p scancad-transfer-protocol --test end_to_end_tls_and_recovery` *(std-only pairing, expiry, replay, interruption, corruption, duplicate, revocation, restart)*
- `cargo test -j2 -p scancad-transfer-protocol --features tls-self-signed --test end_to_end_tls_and_recovery` *(real rustls 0.23 TLS 1.3/1.2 handshake, pin match, wrong pin rejection, certificate rotation, plaintext rejection)*
- `cargo clippy -j2 -p scancad-transfer-protocol --features tls-self-signed --all-targets -- -D warnings`
- `cargo test -j2 -p scancad-transfer-protocol --test desktop_mobile_e2e`
- `cargo test -j2 -p scancad-geometry --test independent_garment_metrology`
- `cargo test -j2 -p scancad-camera-quality` *(verifies 12 camera profiles including `document_camera` & `industrial_camera`)*
- `cargo check -j2 -p scancad-android-bridge --features android-jni`
- Android JVM tests: `(cd apps/android && ./gradlew --no-daemon testDebugUnitTest)` *(includes `ConnectivityAndSecurityTest` covering API 28 TLSv1.2 selection, restart persistence, pin rotation, corruption, and failure classification)*
- Android instrumentation tests (API 28 emulator + API 34 emulator + physical Samsung Galaxy M20): `bash scripts/run_android_emulator_tests.sh` *(verifies real `KeystoreEncryptedStore` AES-256-GCM test `keystoreAesGcmPersistsRotatesAndWipesCredentials`)*
- Executable Python/C QA labs (baseline cross-check): `python3 qa/red_team_lab/run_jni_shim_asan.py`, `python3 qa/red_team_lab/run_security_lab.py`, `python3 qa/fuzz/run_python_redteam_fuzz.py`, `python3 qa/camera_simulator/run_exhaustive_camera_sim.py`, `python3 qa/measurement_lab/run_garment_metrology_lab.py`, `python3 qa/optitex_acceptance_pack/run_dxf_independent_validator.py`, `python3 qa/stress_lab/run_stress_reliability.py`

### 4. Verify Newly Implemented Final Blockers & Red-Team Fixes (`IMPLEMENTED BUT NOT VERIFIED` in sandbox)
All blockers plus the red-team audit fixes (`RT-001`..`RT-011`) have been implemented in source and **MUST** be compiled, audited for compiler errors/warnings, and tested natively:
1. **`BUG-AND-003` (`PairingManager.kt`)**: Platform `AndroidKeyStore` AES-256-GCM store (`KeystoreEncryptedStore`) with randomized 12-byte IV, AAD record binding, fail-closed corruption wipe, synchronous `commit()`, stable `deviceId`, pending offer recovery, and explicit pin rotation.
2. **`BUG-AND-004` (`crates/transfer-protocol/src/tls.rs`, `receiver.rs`, `apps/desktop/src/mobile_receiver.rs`)**: Real maintained `rustls 0.23` (`ring`, `std`, `tls12` + `tls13`) + `rustls-pemfile 2` + optional `rcgen 0.13` self-signed ECDSA P-256 cert generator/rotator. Compile desktop release with `--features gui-eframe,tls-self-signed` so LAN HTTPS binds work end-to-end with Android certificate pinning. Audit `Cargo.toml` versions and generate/commit `Cargo.lock` once resolved online.
3. **`BUG-AND-011` (`TransferWorker.kt`, `CaptureNav.kt`, `ConnectivityScreens.kt`)**: Live `TransferWorker` Keystore lookup, streaming `64 KiB` pre-upload SHA-256 integrity check, duplicate suppression (`transferredAtUnix` + `ExistingWorkPolicy.KEEP`), permanent vs retryable error classification, coroutine-managed `PairingScreen.onSubmitOffer` with resume on restart, and manual 64-hex TLS pin input field.
4. **`BUG-AND-012` (`TransferClient.kt` API 28 / Samsung Galaxy M20)**: Replaced `SSLContext.getInstance("TLSv1.3")` (crashes on API 28 Android 9.0) with `SSLContext.getInstance("TLS")` + `TlsVersionEnforcingSocketFactory` restricting enabled protocols strictly to `TLSv1.3` / `TLSv1.2`. Test on an **API 28 emulator or physical Samsung Galaxy M20** against a `rustls` desktop receiver!
5. **`SEC-GAP-001` (`crates/transfer-protocol/src/crypto.rs` Windows CSPRNG)**: Replace the non-CSPRNG Windows fallback inside `fill_entropy` with an OS-backed CSPRNG (`getrandom` or isolated audited `BCryptGenRandom` adapter) before any Windows production build.
6. **`RT-001`..`RT-011` (`receiver.rs`, `tls.rs`, `package.rs`, `protocol.rs`, `crypto.rs`, `archive.rs`, `decode.rs`, `exif.rs`, `intrinsics.rs`, `homography.rs`, `measurement.rs`, `writer.rs`, `jni_shim.c`, `OfflineProjectStore.kt`, `TransferClient.kt`)**: Verify all 11 native hardening fixes compile cleanly with `-D warnings` and pass `red_team_penetration.rs` and Android tests.


### 5. Verify Built Artifacts & Checksums
Confirm every produced file inside `dist/release-v020/`:
- `scanCAD-Capture-Android-Universal.apk` (verify via `apksigner verify` / `unzip -l` contains `lib/arm64-v8a/libscancad_android_bridge.so`, `lib/armeabi-v7a/...`, `lib/x86_64/...`)
- `scanCAD-Capture-Android-Debug.apk`
- `scanCAD-Ubuntu-amd64.deb` (verify via `dpkg-deb -I` and `dpkg-deb -c`)
- `scanCAD-Ubuntu-x86_64-Portable.tar.gz`
- `scanCAD-Windows-x64-Setup.exe` (verify PE32+ x86_64 via `file` / `llvm-objdump`)
- `scanCAD-Windows-x64-Portable.zip`
- `scanCAD-Windows-Android-Complete-Bundle.zip`
- `scanCAD-Ubuntu-Android-Complete-Bundle.zip`
- `scanCAD-Complete-Release-Bundle.zip`
- `scanCAD-v0.2.0-Complete-Source.zip`
- `SHA256SUMS.txt` (`sha256sum -c SHA256SUMS.txt`)

### 6. Final Evidence Report
Output a factual summary separating:
1. Actually built & verified binaries (with exact byte sizes & SHA-256).
2. Exact test suites executed with counts & durations.
3. Code changes made and root causes fixed.
4. Items still requiring physical hardware (Samsung Galaxy M20 camera/permissions/storage, native Windows 10/11 runtime, physical calibration board metrology, licensed Optitex PDS 25 import).
