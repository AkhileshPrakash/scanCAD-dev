# scanCAD Capture by Nexvora — Android & Desktop Integration QA Report (`0.2.0-alpha.0`)

Date: 2026-12-29  
Scope: Complete `0.2.0-alpha.0` independent QA pass covering Android companion (`apps/android/`), desktop receiver (`apps/desktop/src/mobile_receiver.rs`), shared Rust crates (`crates/transfer-protocol`, `crates/camera-quality`, `crates/mobile-core`, `crates/geometry`, `crates/calibration`, `crates/apparel-dxf`), CI (`.github/workflows/android-ci.yml`), and resumable native build kit (`packaging/native_build_kit/build_all_v020.sh`).

## Summary of Evidence (Strict Separation)
| Check | Status | Evidence / Notes |
|---|---|---|
| `bun install` (AI Studio preview shim) | **PASS** | Exit 0 (`5.00ms`) after container recovery. |
| `node --check scripts/preview_status.mjs` | **PASS** | Exit 0. |
| `cargo test -j2 --workspace` *(pre-reset baseline)* | **PASS (145 passed, 0 failed)** | Executed before container reset wiped `rustc`/`cargo` and `dist/`. Must re-run post-edit on native host. |
| `cargo check -j2 -p scancad-android-bridge --features android-jni` *(pre-reset)* | **PASS** | Compiled cleanly prior to reset. |
| Phase 2 Security Hardening (`BUG-SEC-005..008`) | **IMPLEMENTED (UNTESTED POST-RESET)** | Fixes written in `receiver.rs`, `TransferClient.kt`, and `tests/security_hardening.rs`. No `rustc` in sandbox to execute. |
| Android Hardening (`BUG-AND-008..010`) | **IMPLEMENTED (UNTESTED BUILD)** | Overflow guard, atomic rename preservation, and all 16 Compose screens wired. Gradle/JDK/SDK absent. |
| Independent Garment Metrology Suite | **IMPLEMENTED (UNTESTED POST-RESET)** | `crates/geometry/tests/independent_garment_metrology.rs` created (T-shirt, Bézier `<0.05 mm`, V-neck, sleeve, collar, trouser, unit conversion). |
| Camera Simulator (`10` → `12` profiles) | **IMPLEMENTED (UNTESTED POST-RESET)** | Added `document_camera` & `industrial_camera`; updated `lists_all_12_camera_profiles`. |
| Optitex PDS 25 Research & Matrix | **RESEARCHED / IMPORT NOT_RUN** | `dist/OPTITEX_PDS25_FORMAT_MATRIX.md` created from official Optitex docs; licensed PDS 25 import remains `NOT_RUN`. |
| `scancad-desktop --features gui-eframe` | **BLOCKED BY ENVIRONMENT** | Wayland compilation triggers `RPC::DEADLINE_EXCEEDED` in sandbox. Deferred to native Ubuntu host. |
| Android APK / JNI `.so` / Emulator | **NOT BUILT / NOT_RUN** | Android SDK, NDK, JDK 17, Gradle, and KVM emulator are not installed in this sandbox. |
| Physical Samsung Galaxy M20 / Windows / Optitex | **NOT_RUN** | Pending physical hardware and licensed Optitex PDS 25 host. |
| Git branch `feature/android-capture` | **NOT CREATED** | `.git/` is absent on disk. |

## Security Controls Added in This Pass
- Fail-closed non-loopback LAN bind refusal unless TLS terminator + 64-hex pin configured (`BUG-SEC-006`).
- Constant-time one-time `X-ScanCAD-Pair-Code` pickup preventing unauthenticated shared-secret exposure (`BUG-SEC-005`).
- `501 Not Implemented` rejection of `Transfer-Encoding: chunked` + pre-allocation `Content-Length` caps + auth-before-buffer ordering (`BUG-SEC-007`).
- 5-attempt brute-force lockout (`429 Too Many Requests`) with automatic pairing code rotation (`BUG-SEC-008`).
- Android `TransferClient.kt` fail-closed `TLSv1.3` leaf SHA-256 `X509TrustManager` + `HostnameVerifier` + `usesCleartextTraffic="false"`.

## Handover Assets Generated
See `dist/SHA256SUMS.txt` and `packaging/native_build_kit/{build_all_v020.sh,CODEX_COMPLETE_NATIVE_BUILD_PROMPT.md,ANTIGRAVITY_INDEPENDENT_QA_PROMPT.md}`.
