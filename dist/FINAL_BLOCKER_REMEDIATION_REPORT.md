# Final Engineering Blocker Remediation Report — scanCAD `0.2.0-alpha.0`

**Date:** 2026-12-29  
**Verification Status:** **IMPLEMENTED BUT NOT VERIFIED** (no `rustc`, `cargo`, `java`, `gradle`, `adb`, or Android SDK/NDK installed in this sandbox; no Git repository `.git/` present — changes were NOT pushed to GitHub).

## 1. Remediated Blockers & Root-Cause Fixes

| ID | Component | Status | Summary |
|---|---|---|---|
| **BUG-AND-003** | `apps/android/.../network/PairingManager.kt` | **IMPLEMENTED BUT NOT VERIFIED** | Replaced in-memory facade with platform `AndroidKeyStore` AES-256-GCM store (`KeystoreEncryptedStore`), randomized 12-byte IV, AAD record binding, fail-closed corruption wipe, synchronous `commit()` writes, stable encrypted `deviceId`, unexpired pending offer recovery, and explicit `rotateTlsFingerprint()`. |
| **BUG-AND-004** | `crates/transfer-protocol/{Cargo.toml,src/tls.rs,src/receiver.rs,src/lib.rs}`, `apps/desktop/{Cargo.toml,src/mobile_receiver.rs}` | **IMPLEMENTED BUT NOT VERIFIED** | Added optional maintained `rustls 0.23` (`ring`, `std`, `tls12` + `tls13`) + `rustls-pemfile 2` + optional `rcgen 0.13` self-signed ECDSA P-256 cert generator/rotator (`0600` Unix key permissions). Refactored `handle_connection` to generic `handle_stream<S: Read + Write>` using `BufReader<S>` (zero `try_clone()`). Computes exact leaf DER SHA-256 pin matching Android. Non-loopback plaintext binds and missing-feature `rustls` requests fail closed. |
| **BUG-AND-011** | `apps/android/.../network/TransferWorker.kt`, `ui/navigation/CaptureNav.kt`, `ui/screens/ConnectivityScreens.kt`, `storage/OfflineProjectStore.kt` | **IMPLEMENTED BUT NOT VERIFIED** | Connected `TransferWorker` to Keystore-backed `PairingManager.create(applicationContext)`, added pre-upload SHA-256 corruption check, duplicate suppression (`transferredAtUnix` + `ExistingWorkPolicy.KEEP`), permanent vs retryable classification, `isStopped` handling, coroutine-scoped `PairingScreen.onSubmitOffer` with restart resume and disposal cancellation, manual 64-hex TLS pin input, and live `Queue All`/`Retry`/`Cancel` wiring. |
| **BUG-AND-012** *(new catch)* | `apps/android/.../network/TransferClient.kt` | **IMPLEMENTED BUT NOT VERIFIED** | **Android API 28 / Samsung Galaxy M20 fix:** `SSLContext.getInstance("TLSv1.3")` throws `NoSuchAlgorithmException` on Android 9.0 (API 28). Replaced with `SSLContext.getInstance("TLS")` + `TlsVersionEnforcingSocketFactory` restricting enabled protocols strictly to `TLSv1.3` (API 29+) and `TLSv1.2` (API 28+), rejecting legacy SSLv3/TLS 1.0/1.1. |

## 2. Android API 28 (Samsung Galaxy M20) Compatibility Findings
- `SSLContext.getInstance("TLS")` + `enabledProtocols` filter ensures API 28 connects with `TLSv1.2` and API 29–35 negotiates `TLSv1.3` (fallback `TLSv1.2`).
- Desktop `rustls 0.23` explicitly enables `&[&TLS13, &TLS12]` and uses ECDSA P-256 self-signed certificates (natively supported by Android 9.0 Conscrypt).
- `AndroidKeyStore` `KeyGenParameterSpec` AES-256-GCM with randomized IVs is natively available since API 23 (no deprecated `EncryptedSharedPreferences` dependency required).
- `usesCleartextTraffic="false"`, `cleartextTrafficPermitted="false"`, `allowBackup="false"`, and `fullBackupContent="false"` remain strictly enforced.

## 3. All 14 Required Independent Test Scenarios Mapped
| # | Scenario | Rust Test (`end_to_end_tls_and_recovery.rs`) | Android Test (`ConnectivityAndSecurityTest.kt` / `CaptureInstrumentedTest.kt`) | Status |
|---|---|---|---|---|
| 1 | Successful secure pairing | `pairing_success_wrong_code_and_expired_code` | `credentialPersistenceAndDeviceIdSurviveSimulatedRestart` | NOT EXECUTED (no toolchain) |
| 2 | Incorrect pairing code | `pairing_success_wrong_code_and_expired_code` + `security_hardening.rs` lockout | Manual/device test pending | NOT EXECUTED |
| 3 | Expired pairing code | `pairing_success_wrong_code_and_expired_code` (TTL=0s) | `expiredOfferRejectedBeforeNetworkConnection` | NOT EXECUTED |
| 4 | Unauthorized device | `unauthorized_revoked_replay_corrupted_and_duplicate_transfers` | `transferWorkerClassifiesPermanentVsRetryableFailures` | NOT EXECUTED |
| 5 | Incorrect certificate | `rustls_pinned_handshake_wrong_cert_rotation_and_plaintext_rejection` | `trustManagerFailsClosedOnEmptyChainOrInvalidPin` | NOT EXECUTED |
| 6 | Certificate rotation | `rustls_pinned_handshake_wrong_cert_rotation_and_plaintext_rejection` | `certificateRotationPersistsNewPinAndRejectsInvalidPin` + instrumented test | NOT EXECUTED |
| 7 | Replay attempts | `unauthorized_revoked_replay_corrupted_and_duplicate_transfers` | N/A (server-enforced nonce cache + ±300s skew) | NOT EXECUTED |
| 8 | Credential persistence after restart | N/A (phone-side) | `credentialPersistenceAndDeviceIdSurviveSimulatedRestart` + `keystoreAesGcmPersistsRotatesAndWipesCredentials` | NOT EXECUTED |
| 9 | Credential revocation | `unauthorized_revoked_replay_corrupted_and_duplicate_transfers` | `credentialRevocationClearsCredentialsSynchronously` + instrumented test | NOT EXECUTED |
| 10 | Interrupted transfers | `interrupted_transfer_and_receiver_shutdown_restart` | `transferWorkerClassifiesPermanentVsRetryableFailures` | NOT EXECUTED |
| 11 | Corrupted photographs | `unauthorized_revoked_replay_corrupted_and_duplicate_transfers` (`422`) | `corruptedPhotographRejectedBeforeUpload` | NOT EXECUTED |
| 12 | Duplicate transfers | `unauthorized_revoked_replay_corrupted_and_duplicate_transfers` | `offlineStoreMarksTransferredAndReloadsAcrossRestart` (`KEEP` policy) | NOT EXECUTED |
| 13 | Android termination & recovery | N/A (phone-side) | `pendingOfferSurvivesRestartWhenUnexpiredAndClearsWhenExpired` + `LaunchedEffect` resume | NOT EXECUTED |
| 14 | Desktop shutdown & restart | `interrupted_transfer_and_receiver_shutdown_restart` | `transferWorkerClassifiesPermanentVsRetryableFailures` (`IOException` retry) | NOT EXECUTED |

## 4. Exact Change Inventory (for Local Git Update)
Modified:
- `crates/transfer-protocol/Cargo.toml`
- `crates/transfer-protocol/src/lib.rs`
- `crates/transfer-protocol/src/receiver.rs`
- `apps/desktop/Cargo.toml`
- `apps/desktop/src/mobile_receiver.rs`
- `apps/android/app/src/main/java/com/nexvora/scancad/capture/network/PairingManager.kt`
- `apps/android/app/src/main/java/com/nexvora/scancad/capture/network/TransferClient.kt`
- `apps/android/app/src/main/java/com/nexvora/scancad/capture/network/TransferWorker.kt`
- `apps/android/app/src/main/java/com/nexvora/scancad/capture/storage/OfflineProjectStore.kt`
- `apps/android/app/src/main/java/com/nexvora/scancad/capture/ui/navigation/CaptureNav.kt`
- `apps/android/app/src/main/java/com/nexvora/scancad/capture/ui/screens/ConnectivityScreens.kt`
- `apps/android/app/src/androidTest/java/com/nexvora/scancad/capture/CaptureInstrumentedTest.kt`
- `packaging/native_build_kit/build_all_v020.sh`
- `packaging/native_build_kit/CODEX_COMPLETE_NATIVE_BUILD_PROMPT.md`
- `dist/scanCAD-Android-Bug-Tracker.csv`

Created:
- `crates/transfer-protocol/src/tls.rs`
- `crates/transfer-protocol/tests/end_to_end_tls_and_recovery.rs`
- `apps/android/app/src/test/java/com/nexvora/scancad/capture/ConnectivityAndSecurityTest.kt`
- `dist/FINAL_BLOCKER_REMEDIATION_REPORT.md`
- `dist/scanCAD-v0.2.0-Final-Source.zip` (+ `.sha256`)

## 5. Native Verification Commands (Run on Ubuntu Host)
```bash
cargo test -j2 -p scancad-transfer-protocol --test security_hardening
cargo test -j2 -p scancad-transfer-protocol --test end_to_end_tls_and_recovery
cargo test -j2 -p scancad-transfer-protocol --features tls-self-signed --test end_to_end_tls_and_recovery
cargo clippy -j2 -p scancad-transfer-protocol --features tls-self-signed --all-targets -- -D warnings
cargo test -j2 -p scancad-desktop --features gui-eframe,tls-self-signed
(cd apps/android && ./gradlew --no-daemon testDebugUnitTest assembleDebug)
bash scripts/run_android_emulator_tests.sh
```
