# 01 — Executive Summary (`scanCAD by Nexvora`)

- **Project Name**: `scanCAD` (display lockup: `scanCAD by Nexvora`)
- **Version**: `0.1.0-alpha.0` (Cargo workspace version across all 12 members)
- **License**: `Apache-2.0` (`LICENSE`; copyright holder string still `<LEGAL_COPYRIGHT_HOLDER_PENDING_CONFIRMATION>`)
- **Audit Timestamp**: `2026-12-28T03:47Z` (sandbox local clock: `2026-12-27T19:47 PST`)
- **Workspace Root (Shell)**: `/app/applet` (file tools root `/`)
- **Current Development Phase**: **Stage 12 Verification In Progress / Handover Audit Snapshot** (Stage 11 recovery archive completed and verified; Stage 12 automated verification executed with 1 failing `gui-eframe` unit test; Stages 13–16 not yet formally executed/packaged on the live filesystem).
- **Production Readiness Verdict**: **NOT PRODUCTION-READY — PREVIEW / ALPHA (`0.1.0-alpha.0`)**

## Overall Estimated Completion (Evidence-Weighted)

| Category | Estimate | Basis |
|---|---|---|
| Software Implementation (Source Code) | **78%** | All 12 Rust crates/apps exist (86 `.rs` files, 25,928 lines; 3 C files, 904 lines); core logic implemented; several advanced helpers (`checkerboard.rs`, `qc.rs` grading, live camera frame streaming) not yet wired to UI/CLI; no real OpenCV/ArUco dictionary linking. |
| Feature Completeness (vs. V1 Spec) | **72%** | Core import/segment/vectorize/edit/export/storage workflows implemented; grading & saddle/k1 calibration UI missing; live UVC streaming not wired to UI; standard OpenCV ArUco/ChArUco absent. |
| GUI Readiness (`scancad-desktop`) | **65%** | All 10 screens and 10 canvas tools implemented in `eframe 0.38.1` (`4,130` lines); **1 failing headless egui unit test** (`TexturesDelta` drop panic in `epaint 0.38.1`); zero live X11/Wayland/Windows GPU verification. |
| CLI Readiness (`scancad`) | **88%** | **27 subcommands** implemented with consistent exit codes (`0`/`1`/`2`/`3`); `cli_workflows.rs` passes 3/3; some commands are synthetic demos (`demo-*`, `digitize-demo`, `save-load-demo`). |
| Windows Readiness | **45%** | Cross-compile adapter (`capture-windows`: MF + WPD C11 FFI), NSIS template, PowerShell scripts, and prior historical cross-build reports exist; **zero Windows binaries currently in `dist/`**; zero live Windows 10/11 or MSVC execution. |
| Ubuntu Readiness | **60%** | Native Linux workspace builds and passes 112/112 default tests + V4L2 C adapter; `.deb` and portable `.tar.gz` scripts exist; **zero `.deb`/`.tar.gz` binaries currently in `dist/`**; zero live X11/Wayland/dpkg-install/hardware camera verification. |
| Hardware Readiness | **5%** | Synthetic/unit tests and checklists exist; **0%** verified on physical UVC camera, Samsung Galaxy M20 USB MTP, printed calibration boards, or Intel Core i3 target PCs. |
| Optitex PDS 25 Compatibility | **25%** | R12 ASCII AAMA/ASTM/Generic writers + pure-Rust `audit-dxf` + acceptance kit exist; `aama.rs`/`astm.rs` share identical unverified layer numbers (`1/4/7/8/13/14/19`); **0** verified imports into licensed Optitex PDS 25. |
| **Overall Project Readiness** | **~58%** | Strong offline Rust engineering foundation, but **not release-packaged on current disk**, 1 failing GUI unit test, and all external hardware/OS/Optitex gates remain unverified. |

## Architecture Evolution

1. **Initial Turn 1 / P0 Blueprint**: Planning docs (`docs/01`–`12`), branding finalized to `scanCAD by Nexvora`, Apache-2.0 legal scaffolding. An auto-generated Vite/React browser scaffold (`BUG-002`) was removed and replaced only by a zero-dependency Node.js status viewer shim (`package.json` + `scripts/preview_status.mjs`, `DEC-008`), strictly excluded from the native Rust product.
2. **Core Pure-Rust Expansion (P1–P5)**: Built 10 workspace crates covering domain model, atomic folder/ZIP storage, pure-Rust JSON codec, image decoding (`png`/`zune-jpeg`/PGM/EXIF 1–8), planar homography & synthetic ChArUco SVG, Otsu/illumination/contour/feature vision, curve fitting/transforms/seam-allowance/grading, separate AAMA/ASTM/Generic R12 DXF + SVG/PDF/PNG/CSV export, pipeline orchestration, CLI, and `eframe 0.38.1`/`egui 0.38.1` desktop shell.
3. **Hardening & Native Adapters (Stages 1–8 / BUG-005..BUG-032)**: Fixed 32 logged bugs, added isolated `unsafe` C11 FFI crates (`crates/capture-linux` for V4L2, `crates/capture-windows` for Media Foundation + WPD/MTP), added `checkerboard.rs`, `qc.rs` (QC + grading), 14-case synthetic garment corpus (`corpus_and_bench.rs`), and low-memory flat-field optimization (`BUG-031`).
4. **Recovery & Current Audit Snapshot (Stage 11–12)**: After an earlier sandbox filesystem RPC timeout and container restart, all 12 workspace members were confirmed intact and archived in `dist/archives/scancad-0.1.0-alpha.0-stage11-recovery-20261228T033717Z.tar.gz` (SHA-256 verified). Current Stage 12 live tests show `112/112` default workspace tests passing, `6/7` `gui-eframe` tests passing (`1` failing `epaint 0.38.1` `TexturesDelta` drop assertion). Release packages under `dist/` from earlier pre-restart runs are **not present** on the current disk.

## Key Technical Facts

- **All 12 Workspace Members**: `crates/pattern-core`, `crates/project-store`, `crates/capture`, `crates/capture-linux`, `crates/capture-windows`, `crates/calibration`, `crates/vision`, `crates/geometry`, `crates/apparel-dxf`, `crates/pipeline`, `apps/cli`, `apps/desktop`.
- **Languages**: Rust (`edition 2021`, `rustc 1.100.1`), C11 (`linux_v4l2.c`, `win_mf_camera.c`, `win_wpd_mtp.c`), Python 3 (QA scripts only), Bash/PowerShell (build/packaging scripts).
- **Offline Operation**: Zero runtime network calls, zero cloud APIs, zero OAuth, zero AI/LLM APIs, zero paid subscriptions.
- **External Dependencies**: Only **6** direct external crates in `Cargo.toml` manifests (`eframe`, `png`, `zune-jpeg`, `zune-core`, plus build-dep `cc`); `Cargo.lock` locks **304 total packages** (**12 workspace + 292 external**).
- **Unsafe Code Boundary**: `#![forbid(unsafe_code)]` enforced on all pure-Rust crates and apps; `unsafe` C FFI is strictly isolated inside `crates/capture-linux/src/lib.rs` and `crates/capture-windows/src/lib.rs`.
- **Supported Targets**: Linux `x86_64` (`x86_64-unknown-linux-gnu`), Windows `x86_64` (`x86_64-pc-windows-gnullvm` / MSVC target in CI template).
- **Critical Truths**:
  1. `crates/calibration/src/charuco.rs` uses a **visual surrogate marker bit pattern**, NOT real OpenCV `DICT_4X4_50` bitcodes.
  2. `crates/calibration/src/checkerboard.rs` implements a **custom pure-Rust 8-ID 4×4 fiducial decoder + Hessian saddle detector**, NOT OpenCV ArUco/ChArUco.
  3. `dist/` currently contains **only** the Stage 11 source recovery archive — no compiled `.exe`, `.zip`, `.deb`, `.tar.gz`, or release bundle exists on disk right now.
  4. `PROJECT_HANDOVER/` is a read-only audit output; no source code or release artifacts were modified or rebuilt.
