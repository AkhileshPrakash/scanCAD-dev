# Final Handover Report — scanCAD by Nexvora

# scanCAD by Nexvora — Final QA Report

**Generated:** `2026-12-29T07:16:12Z` | **Release Classification:** **Development Preview (NOT Production-Ready until physical hardware & Optitex sign-off)**

## Automated Verification (Verified Prior to Latest Restart; Source Intact)
- `cargo fmt --all --check`: **PASS**
- `cargo check -j2 --workspace --all-targets`: **PASS** (4 pre-existing `cargo::unused_dependencies` warnings)
- `cargo clippy -j2 --workspace --all-targets -- -D warnings`: **PASS**
- `cargo clippy -j2 -p scancad-desktop --features gui-eframe --all-targets -- -D warnings`: **BLOCKED BY ENVIRONMENT** (wayland-backend/wayland-protocols hang in sandbox; deferred to native Ubuntu)
- `cargo test -j2 --workspace`: **PASS** (`125 passed; 0 failed; 0 ignored`)
- `scancad-desktop --features gui-eframe` (sequential `--test-threads=1 --nocapture`): **PASS** (`15 passed; 0 failed; 0 ignored`, `2.49s`)
- `scancad-desktop --features gui-eframe` (parallel `--test-threads=2`): **PASS** (`15 passed; 0 failed; 0 ignored`, `1.26s`)
- Total unique unit/integration tests: **130 passed, 0 failed** (125 workspace + 5 GUI-only tests in `ui_eframe::gui::tests`).
- Camera recovery regression test (`camera_live::tests::stream_recovers_from_transient_disconnect_and_saves_pgm`): **PASS** (`0.92s`, all 7 checkpoints: 2 injected disconnects, 3 opens, frame recovery, still capture, atomic PGM save+decode in unique temp dir, bounded stop, `close_calls >= 1`).

## Note on Earlier Hang Root Cause
- Exact root cause of the earlier 15-minute `RPC::DEADLINE_EXCEEDED` hang during chained workspace + GUI tests remains **UNCONFIRMED** (no live stacktrace was captured from the wedged container).
- Hardening applied in `apps/desktop/src/camera_live.rs` and `crates/project-store/src/atomic.rs`: bounded `stop_with_timeout`, `ExitFlagGuard` + `SourceCloseGuard` RAII cleanup, stop-checked reconnect before `open()`, interruptible sleeps, bounded 500 ms still-capture `try_send` loop, PID+sequence temp filenames preserving `.scancad_tmp`, and unique per-test temp directories.

## Stage 22 DXF & Optitex Structural Validation (Executed Fresh)
- Pure-Rust `scancad audit-dxf` + independent **`ezdxf 1.4.5`**: **25/25 DXF files, 0 audit errors, 0 fixes**.
- Confirmed layer separation: AAMA text on `Layer 19`, ASTM D6673 text on `Layer 15`, cutouts on `Layer 11`, notches on `Layer 4`, grainlines on `Layer 7`.
- Licensed **Optitex PDS 25** import: **`NOT VERIFIED`**.

## Stage 23 Garment Corpus & Benchmarks (Executed Fresh in Sandbox CPU)
- Garment corpus: **14/14 PASSED** (`cond_barrel_dist` has `dh=11.00 mm` when run uncorrected without lens profile — expected until calibration distortion is applied).
- Benchmarks (sandbox container, **NOT** physical Intel Core i3-10100 / 8 GB laptop):
  - `2mp` (`1600×1250`): `162.53 ms`, peak RSS `26.87 MiB`
  - `8mp` (`3264×2448`): `584.45 ms`, peak RSS `82.86 MiB`
  - `12mp` (`4000×3000`): `908.34 ms`, peak RSS `116.37 MiB`
  - `batch` (4×8MP): `456.81 ms/frame`, peak RSS `101.36 MiB`

## Remaining Mandatory Verification (Before Production Release)
- Native Windows 10/11 runtime, installer, and uninstaller smoke: **`NOT VERIFIED`**
- Native Ubuntu X11 & Wayland live desktop GUI smoke: **`HARDWARE TEST REQUIRED`**
- Native `cargo clippy -p scancad-desktop --features gui-eframe -- -D warnings`: **`BLOCKED BY ENVIRONMENT`** (run locally)
- Physical USB webcam (V4L2 / Media Foundation) live streaming & unplug recovery: **`HARDWARE TEST REQUIRED`**
- Samsung Galaxy M20 USB MTP folder import (NOT live phone streaming): **`HARDWARE TEST REQUIRED`**
- Printed ChArUco board & physical ruler/caliper metrology (±0.5 mm): **`HARDWARE TEST REQUIRED`**
- Licensed Optitex PDS 25 AAMA/ASTM/graded import: **`NOT VERIFIED`**
- Physical Intel i3-10100 & 8 GB RAM laptop benchmarks: **`HARDWARE TEST REQUIRED`**


# Known Limitations — scanCAD by Nexvora (`0.1.0-alpha.0`)

1. **Not Production-Ready:** Release is a **development preview** pending physical hardware, calibration, native OS installer, and licensed Optitex PDS 25 acceptance.
2. **Sandbox Clippy Blocker:** `cargo clippy -j2 -p scancad-desktop --features gui-eframe --all-targets -- -D warnings` hangs in the AI Studio sandbox on `wayland-backend`/`wayland-protocols` and is marked `BLOCKED BY ENVIRONMENT`.
3. **Cross-Compiled Windows Binaries:** Built cleanly on Linux with `x86_64-pc-windows-gnullvm` + `NSIS v3.08`; unsigned (SmartScreen warning expected); native Windows execution has not been tested.
4. **Samsung Galaxy M20:** USB MTP supports **immutable folder image import only** — it does **not** provide live phone camera streaming.
5. **Optitex PDS 25:** Exports are structurally verified by `ezdxf 1.4.5` (`25/25`, `0` errors) as `AAMA-R12-DRAFT-2` / `ASTM-D6673-R12-DRAFT-2`, NOT yet imported into licensed Optitex PDS 25.
6. **Uncorrected Barrel Distortion:** Without applying a calibrated lens profile, `cond_barrel_dist` exhibits `dh = 11.00 mm` synthetic error (verified by corpus).
7. **4 Pre-Existing Manifest Warnings:** `cargo::unused_dependencies` in `crates/capture/Cargo.toml`, `apps/desktop/Cargo.toml`, `crates/pipeline/Cargo.toml`, and `crates/vision/Cargo.toml`.
8. **Earlier Deadlock Root Cause:** Previous 15-minute hang during chained workspace + GUI tests remains `UNCONFIRMED`; lifecycle hardening is implemented and covered by 6 regression tests.
9. **Sandbox Benchmarks:** Recorded RSS/timing metrics come from the cloud container, not physical Intel Core i3-10100 / UHD 630 or 8 GB RAM Windows hardware.
