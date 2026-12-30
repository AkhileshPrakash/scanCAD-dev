# Desktop–Mobile Integration QA Pack

Automated pure-Rust integration tests verifying the full local contract between **scanCAD Capture** (Android) and **scanCAD Desktop** (Windows/Ubuntu):

| Scenario | Coverage | Test Location |
|---|---|---|
| A | Guided capture → pairing offer/QR URI → explicit desktop approval → signed upload | `crates/transfer-protocol/tests/desktop_mobile_e2e.rs` |
| B | Offline `.scancadcap.zip` package creation → CRC-32 & SHA-256 verification → collision-safe extract | `crates/transfer-protocol/tests/desktop_mobile_e2e.rs` |
| C | Network interruption → bounded backoff queue retry → cancel → resume/complete | `crates/mobile-core/src/queue.rs` |
| D | Missing markers → honest `UNCALIBRATED` badge preserved end-to-end | `crates/transfer-protocol/tests/desktop_mobile_e2e.rs` |
| E | Exact SHA-256 duplicate detection (never auto-deletes) + confirm-gated delete | `crates/mobile-core/src/store.rs` |
| F | Tampered body/SHA-256, unpaired device, stale timestamp, replayed nonce, revoked device rejection | `crates/transfer-protocol/tests/desktop_mobile_e2e.rs` |
| G | Path traversal filename & tampered zip manifest rejection | `crates/transfer-protocol/src/package.rs` |
| H | 10 synthetic camera profiles & lighting/blur/skew/rotation degradations | `crates/camera-quality/src/simulator.rs` |
| I | Android Rust bridge bounds, JSON guidance, pairing URI, ChArUco SVG | `apps/android/rust-bridge/src/lib.rs` |

Run:
```bash
cargo test -j2 -p scancad-camera-quality -p scancad-transfer-protocol -p scancad-mobile-core -p scancad-android-bridge
```
