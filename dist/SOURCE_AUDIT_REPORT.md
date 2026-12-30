# Independent Source Audit Report — scanCAD `0.2.0-alpha.0`

**Date:** 2026-12-29  
**Auditor Role:** Independent QA & Security Audit (source-level + static inspection; Rust toolchain absent after sandbox restart so post-edit execution is pending native build host).

## 1. Exact Disk Inventory
Excluding `.git`, `target`, `dist`, `node_modules`, `build`, `.gradle`, `__pycache__`, `Cargo.lock`, and AI Studio Node.js preview shims (`package.json`, `bun.lock`, `metadata.json`, `scripts/preview_status.mjs`):

| Area | Files | Lines | Audit Focus |
|---|---:|---:|---|
| `.github/workflows` | 2 | 594 | Desktop CI (`ci.yml`) + Android CI (`android-ci.yml`) |
| `apps/android` | 31 | 3,204 | Kotlin/Compose UI (16 screens), CameraX, JNI bridge, TLS pinning, storage |
| `apps/cli` | 3 | 1,846 | Native CLI commands, calibration, export |
| `apps/desktop` | 13 | 6,845 | eframe/egui 11+1 screens, `mobile_receiver.rs`, live camera recovery |
| `crates/apparel-dxf` | 14 | 3,424 | Draft AAMA (`LAYER_TEXT=19`) & ASTM D6673 (`LAYER_TEXT=15`) DXF |
| `crates/calibration` | 11 | 3,011 | Brown-Conrady `undistort_pixel`, homography, board detection |
| `crates/camera-quality` | 4 | 984 | Quality guidance + **12-profile** deterministic camera simulator |
| `crates/capture` | 11 | 2,715 | Abstract camera pipeline, frame buffers, recovery |
| `crates/capture-linux` | 4 | 640 | V4L2/Linux capture adapter |
| `crates/capture-windows` | 5 | 1,136 | Windows capture adapter |
| `crates/geometry` | 10 | 2,398 | Curves, Bézier arc length, area, notches, `independent_garment_metrology.rs` |
| `crates/mobile-core` | 6 | 1,164 | Shared Android/desktop data contracts & validation |
| `crates/pattern-core` | 8 | 1,672 | Core piece/semantic model |
| `crates/pipeline` | 10 | 2,697 | End-to-end digitize pipeline & `corpus_and_bench.rs` |
| `crates/project-store` | 9 | 2,642 | Project persistence, atomic writes |
| `crates/transfer-protocol` | 8 | 2,824 | `scancad-transfer/v1`, pairing, HMAC, package verify, `security_hardening.rs` |
| `crates/vision` | 8 | 2,206 | Contour extraction, thresholding, segmentation |
| `packaging/native_build_kit` | 13 | 685 | Resumable `build_all_v020.sh`, NSIS, Ubuntu scripts, Codex & Antigravity prompts |
| `packaging/{linux,windows}` | 5 | 201 | `.deb`, portable tarball, Windows scripts |
| `qa/*` | 46 | 2,174 | Acceptance pack, garment corpus, camera/measurement labs, testing kits |
| `scripts/*` | 11 | 440 | Build, branding, APK, emulator, local qualification scripts |
| `docs/`, `reports/`, `assets/`, `PROJECT_HANDOVER/`, root | 66 | 5,636 | Architecture, handover, licensing, traceability, root Cargo/config |
| **TOTAL** | **302** | **49,502** | Complete repository excluding preview shim & build caches |

*(Note: Core source/config subset prior to adding `android-ci.yml`, `build_all_v020.sh`, `security_hardening.rs`, `independent_garment_metrology.rs`, and handover prompts was 180 files / 40,128 lines.)*

## 2. Bugs Found & Fixed (Pending Native Rust/Gradle Re-Run)
1. **`BUG-SEC-005` (CRITICAL) — `crates/transfer-protocol/src/receiver.rs`**:
   - *Finding:* Unauthenticated `GET /v1/pair/status` could expose a newly approved shared secret to any LAN caller who guessed `device_id`.
   - *Root-Cause Fix:* Added `decision_pickup_codes`; pickup now requires matching `X-ScanCAD-Pair-Code` verified in constant time and **consumes/removes** the decision on first pickup (one-time delivery). Updated `TransferClient.kt`, Rust client, and tests.
2. **`BUG-SEC-006` (HIGH) — `crates/transfer-protocol/src/receiver.rs`**:
   - *Finding:* `LocalReceiver` allowed binding to non-loopback LAN addresses without TLS configured.
   - *Root-Cause Fix:* Added `require_tls_for_lan: bool` (default `true`) and `tls_terminator_configured: bool` (default `false`). `LocalReceiver::start` now refuses non-loopback binds unless TLS termination + 64-hex `tls_fingerprint_sha256` are provided.
3. **`BUG-SEC-007` (MEDIUM) — `crates/transfer-protocol/src/receiver.rs`**:
   - *Finding:* Missing rejection of `Transfer-Encoding: chunked` and late body-size/auth validation risked oversized allocations from unauthenticated callers.
   - *Root-Cause Fix:* Rejects chunked transfers with `501 Not Implemented`, enforces per-route `Content-Length` caps (`0`, `16 KiB`, `64 MiB`, `256 MiB`) and device auth/revocation **before** buffering large request bodies.
4. **`BUG-SEC-008` (MEDIUM) — `crates/transfer-protocol/src/receiver.rs`**:
   - *Finding:* Unlimited pairing code attempts permitted brute-force guessing of the 6-digit code.
   - *Root-Cause Fix:* Added `failed_pair_attempts`; after 5 consecutive failures, returns `429 Too Many Requests` and auto-rotates the pairing code and expiry.
5. **`BUG-AND-008` (MEDIUM) — `apps/android/.../rust/ScanCadNative.kt`**:
   - *Finding:* `width * height` in 32-bit `Int` arithmetic could overflow for malicious/corrupt frame dimensions.
   - *Root-Cause Fix:* Upgraded to 64-bit `Long` multiplication with an explicit `48 MiB` cap.
6. **`BUG-AND-009` (MEDIUM) — `apps/android/.../storage/OfflineProjectStore.kt`**:
   - *Finding:* Calling `target.delete()` before `tmp.renameTo(target)` risked losing an existing capture if rename failed.
   - *Root-Cause Fix:* Attempts atomic `renameTo` first (deleting target only as fallback on failure) and hardened `sanitizeFilename` against null bytes, dot-only names, and `>140`-char names.
7. **`BUG-AND-010` (LOW) — `apps/android/.../ui/screens/LibraryAndInfoScreens.kt`, `CaptureNav.kt`**:
   - *Finding:* `Duplicates`, `Diagnostics`, and `About` screens existed but lacked reachable navigation buttons.
   - *Root-Cause Fix:* Wired all 3 buttons so all **16 Android Compose screens** are reachable.
8. **`BUG-AND-001` & `BUG-AND-002` (LOW) — `crates/transfer-protocol/src/{package,receiver}.rs`**:
   - *Root-Cause Fix:* Added `VerifiedPackage` type alias (`clippy::type_complexity`) and removed redundant `.trim_end()` before `.split_whitespace()` (`clippy::trim_split_whitespace`).
9. **Simulator Test Alignment — `crates/camera-quality/src/simulator.rs`**:
   - *Finding:* Profile list expanded from 10 to 12 (`document_camera`, `industrial_camera`) while test still asserted 10.
   - *Root-Cause Fix:* Updated doc comment and `lists_all_12_camera_profiles` unit test.

## 3. Open Items Remaining (NOT Claimed Fixed)
- **`BUG-AND-003` (MEDIUM)**: `PairingManager.kt` is still an in-memory facade; wire Android Keystore AES-256-GCM persistent storage on native build host.
- **`BUG-AND-004` (MEDIUM)**: Desktop `LocalReceiver` has no embedded `rustls`/OS TLS listener yet (fails closed on LAN binds by default).
- **`BUG-AND-011` (MEDIUM)**: `TransferWorker.kt` and `CaptureNav.kt` (`PairingScreen.onSubmitOffer`) require live coroutine + Keystore integration.
- **`BUG-AND-005` (INFO / BLOCKED)**: `scancad-desktop --features gui-eframe` Clippy/test triggers `RPC::DEADLINE_EXCEEDED` on Wayland deps in this sandbox; deferred to native Ubuntu host.
- **`.git/` Absent**: No local Git repository exists in this sandbox; cannot commit or create branch `feature/android-capture`.
- **11.00 mm Barrel Distortion Root Cause**: Verified via source inspection — `11.00 mm` comes from uncorrected `cond_barrel_dist` (`k1 = -0.06`) in `crates/pipeline/examples/corpus_and_bench.rs`. Brown-Conrady iterative undistortion already exists in `crates/calibration/src/intrinsics.rs::undistort_pixel` and is wired prior to homography in `crates/pipeline/src/digitize.rs` (`lens_undistortion_reduces_barrel_distortion_error_below_one_mm`).
- **Physical Verification**: Samsung Galaxy M20 camera/permissions, Android emulator matrix, native Windows 10/11 runtime, physical calibration board metrology, and licensed Optitex PDS 25 import remain **`NOT_RUN`**.
- **Version Split (`BUG-VER-001`)**: Root `Cargo.toml` stays `0.1.0-alpha.0` to preserve the desktop recovery baseline while `apps/android` targets `0.2.0-alpha.0`.

## 4. Honest Completion Notice
This report does **not** claim the codebase is bug-free. All fixes written after the sandbox reset **must be compiled and executed** via `packaging/native_build_kit/build_all_v020.sh` on a native host with Rust, Android SDK/NDK, and JDK 17 before any production or release-candidate claim.
