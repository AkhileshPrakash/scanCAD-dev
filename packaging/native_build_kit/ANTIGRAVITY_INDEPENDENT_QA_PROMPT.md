# Antigravity Independent QA Prompt — scanCAD `0.2.0-alpha.0`

Act as an **independent QA engineer** reviewing and challenging the **built artifacts** of **scanCAD by Nexvora** (`0.1.0-alpha.0` Desktop + `0.2.0-alpha.0` Android companion **scanCAD Capture**). Do NOT blindly trust prior reports; independently verify every claim against the actual binaries, logs, and files on disk.

## Safety & Honesty Rules
- Test the **actual distributed installers/APK** (`.deb`, `.tar.gz`, `.exe`, portable `.zip`, `.apk`) — never silently substitute a debug `cargo run`.
- Use isolated synthetic test media and temporary project directories (never personal/production data).
- Report every failure, warning, hang, or unverified claim. Do not downgrade severity to pass a gate.
- Distinguish: `PASS (verified)`, `FAIL`, `SIMULATED`, `UNVERIFIED`, and `BLOCKED_BY_ENVIRONMENT`.

## QA Checklist

### A. Static & Packaging Verification
1. Verify `SHA256SUMS.txt` with `sha256sum -c SHA256SUMS.txt`.
2. Inspect `scanCAD-Ubuntu-amd64.deb` (`dpkg-deb -I`, `dpkg-deb -c`): confirm `/usr/local/bin/scancad`, `/usr/local/bin/scancad-desktop`, desktop entry, docs, and **zero** Node.js / `package.json` / `preview_status.mjs` files.
3. Inspect `scanCAD-Capture-Android-Universal.apk` (`unzip -l`, `aapt2 dump badging`, `apksigner verify`):
   - Package ID, versionName (`0.2.0-alpha.0`), minSdk/targetSdk.
   - `usesCleartextTraffic` MUST be `false`.
   - Confirm `libscancad_android_bridge.so` exists for `arm64-v8a`, `armeabi-v7a`, and `x86_64`.
4. Inspect `scanCAD-Windows-x64-Portable.zip` & `scanCAD-Windows-x64-Setup.exe`: confirm PE32+ x86_64 headers and DLL imports (`UCRT` / Windows system DLLs only).

### B. Security & Protocol Adversarial Testing
Test against the running receiver binary & `crates/transfer-protocol/tests/security_hardening.rs`:
1. **Unencrypted LAN refusal (`BUG-SEC-006`)**: Starting `LocalReceiver` on `0.0.0.0` or LAN IP without `tls_terminator_configured=true` and a 64-hex `tls_fingerprint_sha256` MUST fail closed.
2. **One-time pairing pickup (`BUG-SEC-005`)**: `GET /v1/pair/status` without matching `X-ScanCAD-Pair-Code` MUST return `401/403`; a valid second pickup MUST fail (one-time delivery).
3. **Brute-force lockout (`BUG-SEC-008`)**: 5 consecutive wrong pairing codes MUST trigger `429 Too Many Requests` and rotate the 6-digit code.
4. **Chunked & oversized payload caps (`BUG-SEC-007`)**: `Transfer-Encoding: chunked` MUST return `501 Not Implemented`; oversized `/v1/pair/request` MUST return `413 Payload Too Large` before allocating memory.
5. **Path traversal & malformed URIs**: `../`, `%2e%2e/`, null bytes, and duplicate filenames MUST be rejected or sanitized safely without overwriting originals.
6. **Android certificate pinning**: Point Android client at a self-signed certificate with a *mismatched* SHA-256 fingerprint — connection MUST be aborted immediately.
7. **Red-team regression suite (`RT-001`..`RT-011`)**: Run `cargo test -j2 -p scancad-transfer-protocol --test red_team_penetration` verifying Slowloris concurrency cap (`16`), `414`/`431`/`400` header defenses, CRLF client guard, pickup-code `429` lockout, per-device nonce isolation, unlisted ZIP entry rejection, and central-directory spoofing detection.
8. **Dependency & CSPRNG audit (`SEC-DEP-001`, `SEC-GAP-001`)**: Verify updated `Cargo.lock` locks `rustls`/`rustls-pemfile`/`rcgen`/`ring`, run `cargo audit`, and confirm Windows entropy uses an OS-backed CSPRNG (`getrandom` or `BCryptGenRandom`) before signing off Windows builds.
9. **Re-run Python & C ASan QA labs**: `python3 qa/red_team_lab/run_jni_shim_asan.py`, `python3 qa/red_team_lab/run_security_lab.py`, `python3 qa/fuzz/run_python_redteam_fuzz.py`, `python3 qa/camera_simulator/run_exhaustive_camera_sim.py`, `python3 qa/measurement_lab/run_garment_metrology_lab.py`, `python3 qa/optitex_acceptance_pack/run_dxf_independent_validator.py`, and `python3 qa/stress_lab/run_stress_reliability.py`.

### C. Garment Metrology & Calibration Verification
1. Run `cargo test -p scancad-geometry --test independent_garment_metrology` and verify all assertions pass (`<0.05 mm` Bézier arc error vs 2048-step midpoint integral).
2. Run barrel-distortion check (`cond_barrel_dist` / `lens_undistortion_reduces_barrel_distortion_error_below_one_mm`) confirming Brown-Conrady undistortion reduces the uncorrected ~`11.00 mm` error below `1.0 mm` on calibrated synthetic geometry.
3. Verify unit conversion exactness (`mm`, `cm`, `in`) and zero silent scaling on export.

### D. Camera Simulator (12 Profiles) & Android Lifecycle
1. Run `cargo test -p scancad-camera-quality` and confirm all **12 profiles** (`samsung_galaxy_m20`, `older_android_phone`, `modern_android_phone`, `dslr_camera`, `mirrorless_camera`, `usb_webcam`, `small_board_camera`, `fixed_focus_camera`, `wide_angle_camera`, `high_resolution_camera`, `document_camera`, `industrial_camera`) execute deterministically.
2. Verify Android navigation reaches **all 16 screens** including `Duplicates`, `Diagnostics`, and `About` (`BUG-AND-010`).
3. Verify `OfflineProjectStore.kt` atomic save preserves existing file if rename fails (`BUG-AND-009`) and `ScanCadNative.kt` rejects overflowed image dimensions (`BUG-AND-008`).

### E. Physical Hardware Tests (Execute When Hardware Available)
1. **Ubuntu desktop**: Install `.deb`, launch `scancad-desktop`, verify all 11 screens, test USB webcam hotplug/recovery, uninstall cleanly while preserving user project folder.
2. **Windows laptop**: Run `Setup.exe` and Portable `.zip` on Windows 10/11, test SmartScreen prompt, launch GUI + CLI, test offline export, uninstall cleanly.
3. **Samsung Galaxy M20**: Install APK via `adb install`, test runtime camera/storage permissions (denial + grant + revoke), airplane-mode offline capture, low-light/blur/skew guidance, process death & rotation recovery, LAN QR pairing with TLS pin, multi-photo transfer with Wi-Fi drop/resume.
4. **Physical calibration & Optitex PDS 25**: Print calibration board at 100% scale, verify ruler error across center/corners, export AAMA & ASTM D6673 DXF from `qa/optitex_acceptance_pack/`, import into **licensed Optitex PDS 25**, verify piece count, scale, perimeter, seam allowance, grainline, notches, and drill holes. Fill out `qa/manual/OPTITEX_PDS25_WORKSHEET.md`.

### F. Output Required
Return a structured **Independent QA Verdict**:
- Release Gate Decision (`PASS` / `PASS WITH LIMITATIONS` / `BLOCK`)
- Exact tests run & raw outputs (no paraphrasing)
- New bugs discovered with severity (`CRITICAL`/`HIGH`/`MEDIUM`/`LOW`), file:line, repro steps, and root cause
- Hardware/Optitex items still marked `NOT_RUN`
