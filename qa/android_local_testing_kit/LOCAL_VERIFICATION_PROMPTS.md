# scanCAD Capture (`0.2.0-alpha.0`) — Local Verification Kit (Antigravity & Codex)

## 1. Native Rust & Desktop Verification Prompt
```text
Verify scanCAD v0.2.0-alpha.0 after extracting scanCAD-v0.2.0-Complete-Source.zip:
1. Run `cargo fmt --all --check`
2. Run `cargo clippy --workspace --all-targets -- -D warnings`
3. Run `cargo test --workspace`
4. Run `cargo clippy -p scancad-desktop --features gui-eframe --all-targets -- -D warnings`
5. Run `cargo test -p scancad-desktop --features gui-eframe -- --test-threads=1` (verifies all 12 screens incl. MobileCapture)
6. Report exact pass/fail counts, warnings, and any build issues without modifying code silently.
```

## 2. Native Android APK Build & Emulator Test Prompt
```text
Build and test scanCAD Capture from apps/android/ on a host with JDK 17, Android SDK API 35, NDK r27+, CMake 3.22.1+, Rust, and cargo-ndk:
1. Run `bash scripts/build_android_apk.sh`
2. Verify generated `.so` libs exist for arm64-v8a, armeabi-v7a, x86_64 inside `apps/android/app/src/main/jniLibs/`.
3. Verify APK installs on an API 28+ emulator and run `bash scripts/run_android_emulator_tests.sh`.
4. Confirm minimal permissions only (`CAMERA`, `INTERNET`, `ACCESS_NETWORK_STATE`, `VIBRATE`).
5. Confirm offline capture/project CRUD works in Airplane mode.
```

## 3. Physical Samsung Galaxy M20 Checklist
- [ ] Install `app-debug.apk` on Samsung Galaxy M20 (Android 9/10).
- [ ] Verify smooth live preview + guidance overlay (no lag/thermal freeze).
- [ ] Capture pattern **with** ChArUco `DICT_4X4_50` board → verify `MARKERS_DETECTED`.
- [ ] Capture pattern **without** board → verify honest `UNCALIBRATED` warning.
- [ ] Export `.scancadcap.zip` over USB/MTP → verify & import in Desktop **Mobile Capture** screen.
- [ ] Test LAN pairing (with native TLS enabled on desktop): verify explicit Approve/Deny, revoke blocks further uploads.
- [ ] Confirm original phone JPEG bytes are never downscaled or deleted after transfer.
