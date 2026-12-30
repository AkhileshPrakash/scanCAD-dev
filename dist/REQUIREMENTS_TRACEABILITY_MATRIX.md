# Requirements Traceability Matrix — scanCAD `0.2.0-alpha.0`

Legend: `PASS_PRE_RESET` = passed `cargo test` before sandbox reset wiped `rustc` (re-run required on native host); `ADDED_UNEXECUTED` = test code added post-reset, pending native Rust run; `STATIC_VERIFIED` = verified by source inspection; `NOT_RUN` = requires native/Android/hardware/Optitex host.

| Req ID | Requirement | Implementation File(s) | Test File(s) / Evidence | Status |
|---|---|---|---|---|
| **SEC-001** | Refuse unencrypted non-loopback LAN receiver binds by default (`BUG-SEC-006`) | `crates/transfer-protocol/src/receiver.rs` (`ReceiverConfig.require_tls_for_lan`) | `crates/transfer-protocol/tests/security_hardening.rs` | `ADDED_UNEXECUTED` |
| **SEC-002** | One-time pairing decision pickup via constant-time `X-ScanCAD-Pair-Code` (`BUG-SEC-005`) | `crates/transfer-protocol/src/receiver.rs`, `client.rs`, `TransferClient.kt` | `crates/transfer-protocol/src/receiver.rs`, `tests/desktop_mobile_e2e.rs` | `ADDED_UNEXECUTED` |
| **SEC-003** | Reject `Transfer-Encoding: chunked` (`501`) & cap body sizes before allocation (`BUG-SEC-007`) | `crates/transfer-protocol/src/receiver.rs` | `crates/transfer-protocol/tests/security_hardening.rs` | `ADDED_UNEXECUTED` |
| **SEC-004** | Brute-force lockout after 5 wrong pairing codes (`429`) + auto code rotation (`BUG-SEC-008`) | `crates/transfer-protocol/src/receiver.rs` | `crates/transfer-protocol/tests/security_hardening.rs` | `ADDED_UNEXECUTED` |
| **SEC-005** | Reject path traversal, malformed URIs, null bytes; collision-safe concurrent uploads | `crates/transfer-protocol/src/receiver.rs`, `package.rs`, `OfflineProjectStore.kt` | `crates/transfer-protocol/tests/security_hardening.rs` | `ADDED_UNEXECUTED` |
| **SEC-006** | Fail-closed Android TLSv1.3 leaf SHA-256 certificate pinning + `usesCleartextTraffic="false"` | `apps/android/.../network/TransferClient.kt`, `AndroidManifest.xml` | Static inspection; instrumentation/device test pending | `STATIC_VERIFIED` / `NOT_RUN` |
| **SEC-007** | Android Keystore AES-GCM persistent secret storage | `apps/android/.../pairing/PairingManager.kt` | In-memory facade only (`BUG-AND-003`) | `OPEN` |
| **SEC-008** | Native desktop TLS termination (`rustls` / OS TLS) for LAN | `crates/transfer-protocol/src/receiver.rs` | Enforced via config refusal (`BUG-AND-004`) | `OPEN` |
| **AND-001** | Prevent 32-bit `Int` overflow on frame buffer size (`BUG-AND-008`) | `apps/android/.../rust/ScanCadNative.kt` | Static fix verified (`Long` + `48 MiB` cap) | `STATIC_VERIFIED` |
| **AND-002** | Preserve existing file on failed atomic rename (`BUG-AND-009`) | `apps/android/.../storage/OfflineProjectStore.kt` | Static fix verified | `STATIC_VERIFIED` |
| **AND-003** | All 16 Android Compose screens reachable (`BUG-AND-010`) | `LibraryAndInfoScreens.kt`, `CaptureNav.kt` | Static navigation wiring verified | `STATIC_VERIFIED` |
| **AND-004** | Multi-ABI JNI bridge (`arm64-v8a`, `armeabi-v7a`, `x86_64`) | `apps/android/rust-bridge/src/lib.rs`, `jni_shim.c`, `CMakeLists.txt` | Pre-reset `cargo check --features android-jni` passed; `.so` build needs NDK | `PASS_PRE_RESET` / `NOT_BUILT` |
| **AND-005** | Live `TransferWorker` upload & `PairingScreen` coroutine wiring | `TransferWorker.kt`, `CaptureNav.kt` | Pending Keystore integration | `OPEN` |
| **MET-001** | Garment curve metrology accuracy (`<0.05 mm` Bézier vs 2048-step midpoint integral) | `crates/geometry/` | `crates/geometry/tests/independent_garment_metrology.rs` | `ADDED_UNEXECUTED` |
| **MET-002** | Exact mm/cm/in conversion & scale invariance | `crates/geometry/` | `crates/geometry/tests/independent_garment_metrology.rs` | `ADDED_UNEXECUTED` |
| **CAL-001** | Barrel distortion correction (`~11.00 mm` uncorrected -> `<1.0 mm` corrected synthetic) | `crates/calibration/src/intrinsics.rs`, `crates/pipeline/src/digitize.rs` | `lens_undistortion_reduces_barrel_distortion_error_below_one_mm` | `PASS_PRE_RESET` |
| **CAM-001** | Deterministic 12-profile camera simulator (`document_camera`, `industrial_camera` added) | `crates/camera-quality/src/simulator.rs` | `lists_all_12_camera_profiles` (updated) | `ADDED_UNEXECUTED` |
| **DXF-001** | Draft AAMA & ASTM D6673 DXF export (no proprietary `.pds` fabrication) | `crates/apparel-dxf/src/aama.rs`, `astm.rs` | `scancad-apparel-dxf` unit tests + Optitex format matrix | `PASS_PRE_RESET` / `OPTITEX_UNVERIFIED` |
| **CI-001** | Free GitHub Actions CI for Android + Rust shared crates | `.github/workflows/android-ci.yml`, `.github/workflows/ci.yml` | Syntax created; requires GitHub push to execute | `STATIC_VERIFIED` / `NOT_RUN` |
| **PKG-001** | Resumable Ubuntu native build kit (i3-10100 / 16 GB RAM, `-j2`, no Docker) | `packaging/native_build_kit/build_all_v020.sh` | `bash -n` syntax verified; native build pending | `STATIC_VERIFIED` / `NOT_RUN` |
| **HW-001** | Samsung Galaxy M20 physical capture, permissions, LAN transfer | Physical device | `qa/android_local_testing_kit/` | `NOT_RUN` |
| **HW-002** | Native Windows 10/11 runtime, installer, SmartScreen | Physical Windows laptop | `packaging/native_build_kit/ANTIGRAVITY_INDEPENDENT_QA_PROMPT.md` | `NOT_RUN` |
| **HW-003** | Licensed Optitex PDS 25 import verification | Licensed Optitex workstation | `qa/manual/OPTITEX_PDS25_WORKSHEET.md` | `NOT_RUN` |
