# scanCAD Capture — Compatibility Matrix (`0.2.0-alpha.0`)

| Component / Target | Source Ready | Automated Test Status | Native Build Status | Hardware / Runtime Status |
|---|---|---|---|---|
| `scancad-camera-quality` (Rust) | YES | `4/4 PASS` (pre-restart) | Built in sandbox | N/A (pure Rust library) |
| `scancad-transfer-protocol` (Rust) | YES | `12/12 PASS` (pre-restart) | Built in sandbox (2 Clippy lints fixed) | N/A (pure Rust library) |
| `scancad-mobile-core` (Rust) | YES | `2/2 PASS` (pre-restart) | Built in sandbox | N/A (pure Rust library) |
| `scancad-android-bridge` (`rlib` / `cdylib`) | YES | `1/1 PASS` (pre-restart) | `--features android-jni` check PASS | `cargo-ndk` build `NOT_RUN` |
| `apps/android` (`minSdk 28`, `targetSdk 35`) | YES (16 screens) | JVM/Instrumentation written (`NOT_RUN`) | APK `NOT BUILT` | Emulator & Galaxy M20 `NOT_RUN` |
| `apps/desktop` Screen #12 (`MobileCapture`) | YES | `mobile_receiver` unit test PASS | `gui-eframe` `BLOCKED BY ENVIRONMENT` | Ubuntu/Windows native `NOT_RUN` |
| `arm64-v8a` / `armeabi-v7a` / `x86_64` ABIs | Configured | — | `NOT BUILT` | `NOT_RUN` |
| Samsung Galaxy M20 (Android 9+/10) | Targeted (`minSdk 28`, throttled Y-plane) | Synthetic profile tested only | `NOT BUILT` | `NOT_RUN` |
| Optitex PDS 25 Interop | Preserved from Stage 22 | `ezdxf` validated on `0.1.0` pack | — | Licensed Optitex `NOT_RUN` |
