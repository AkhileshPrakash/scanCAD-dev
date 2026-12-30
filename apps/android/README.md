# scanCAD Capture by Nexvora (Android `0.2.0-alpha.0`)

Genuine standalone native Android companion app (`com.nexvora.scancad.capture`) built with **Kotlin**, **Jetpack Compose**, **CameraX**, **WorkManager**, and an isolated **pure-Rust JNI bridge** (`apps/android/rust-bridge`).

## Honest Build Status
- **Source complete in workspace**: Gradle project, manifest, XML security config, 16 Compose screens, CameraX controller, offline scoped storage, HMAC-SHA256 signer, `.scancadcap.zip` exporter, JVM unit tests, and instrumentation smoke test.
- **APK build status**: `NOT BUILT IN SANDBOX` — Android SDK, NDK, Java, Gradle, and emulator are not installed inside the AI Studio container. Build natively using `scripts/build_android_apk.sh` on Ubuntu/Windows/macOS with Android Studio / SDK installed.
- **Hardware testing**: `NOT VERIFIED` — target physical phone is **Samsung Galaxy M20** (`minSdk = 28`, Android 9+).

## Building on a Local Machine
```bash
bash scripts/build_android_apk.sh
```
See `docs/ANDROID_ARCHITECTURE.md` and `scripts/run_android_emulator_tests.sh` for emulator testing.

## Privacy & Safety Defaults
- Minimal permissions only: `CAMERA`, `INTERNET`, `ACCESS_NETWORK_STATE`, `VIBRATE`.
- Zero cloud uploads, zero ads, zero telemetry, zero hardcoded secrets.
- Global cleartext traffic disabled (`usesCleartextTraffic="false"`).
- Originals are never downscaled, overwritten, or auto-deleted after transfer.
- Uncalibrated photos are always labeled **`UNCALIBRATED`**.
