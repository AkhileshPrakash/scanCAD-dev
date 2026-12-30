# scanCAD Capture Android Architecture

## Layer Diagram
1. **Jetpack Compose UI (16 screens)** — `ui/screens/*.kt`, `ui/navigation/CaptureNav.kt`, `ui/theme/NexvoraTheme.kt`.
2. **CameraX Controller** — `camera/CameraXController.kt`: hardware Preview, throttled Y-plane `ImageAnalysis` (~350 ms interval for Samsung Galaxy M20 responsiveness), full-resolution `ImageCapture` (untouched JPEG bytes), torch, tap-to-focus, exposure compensation.
3. **Offline Scoped Storage** — `storage/OfflineProjectStore.kt`: atomic JSON index with backup recovery, SHA-256 checksum provenance, duplicate review (never auto-deletes), confirm-gated deletion, and STORE-mode `.scancadcap.zip` export byte-compatible with Desktop `scancad-transfer-protocol`.
4. **Security & Networking** — `network/PairingManager.kt`, `network/TransferClient.kt`, `network/TransferWorker.kt`: `scancad-pair://v1` URI validation, explicit desktop operator approval, RFC 2104 HMAC-SHA256 request signing (protocol version, method, path, timestamp, nonce, body SHA-256), bounded exponential backoff via WorkManager.
5. **Isolated Rust Bridge** — `rust-bridge/src/lib.rs` + `rust-bridge/jni_shim.c` + `rust-bridge/CMakeLists.txt`: reuses `scancad-camera-quality`, `scancad-transfer-protocol`, `scancad-calibration`, and `scancad-mobile-core` directly without duplicating marker or blur math.

## Production Hardening Checklist (Local Runner)
- Seal `PairedDesktop.sharedSecretHex` with Android Keystore AES-GCM (`EncryptedSharedPreferences` or `KeyStore` cipher).
- Bind native `rustls`/OS TLS certificate on **scanCAD Desktop** and verify `tls_fingerprint_sha256` inside `TransferClient` TLS `TrustManager`.
- Run `./gradlew testDebugUnitTest`, `scripts/run_android_emulator_tests.sh`, and physical Samsung Galaxy M20 capture + USB/LAN tests before shipping an APK.
