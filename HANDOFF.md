# HANDOFF.md — Self-Contained AI Agent Resumption Guide

Any new AI coding agent (Google AI Studio, Antigravity, Codex, or human developer) resuming `scanCAD by Nexvora` should read files in this exact order before editing anything:

1. `STATUS.md` & `NEXT_ACTION.md` — current checkpoint, deadline (`2026-12-26 23:59 IST`), blockers, and unverified status.
2. `MODULE_STATUS.md`, `TEST_RESULTS.json`, `UPSTREAM_LOCK.json` — per-module state, real release test counts, and pinned crate SHA-256 checksums.
3. `BUGS.md`, `DECISIONS.md`, `MASTER_PLAN.md`, `RELEASE_GATE.md`.
4. `AGENTS.md`, `BRANDING.md`, `docs/01`–`12` — complete product specification.

## Non-Negotiable Rules
- Product name **`scanCAD`**, developer/publisher **`Nexvora`**, lockup **`scanCAD by Nexvora`**.
- Licence: **Apache-2.0** (`<LEGAL_COPYRIGHT_HOLDER_PENDING_CONFIRMATION>`). Logo deferred (text-only fallback).
- Ongoing development targets **`scanCAD-dev`**; keep official **`scanCAD`** protected from destructive sync.
- Native Rust (`eframe 0.38.1`/`egui 0.38.1` + audited `opencv-rust` + `kurbo 0.13.2`) is the ONLY deliverable product. Zero browser/JS substitute (`package.json` + `scripts/preview_status.mjs` is strictly an isolated read-only container shim excluded from `dist/`).
- Never fabricate crate versions, commit SHAs, compiler outputs, test passes, driver compatibility, or Optitex import results.
- Never commit secrets, credentials, or private factory photos.

## Current Checkpoint Summary
- **Date**: 2026-12-24
- **Source**: **77 `.rs` files** across 10 workspace crates (`#![forbid(unsafe_code)]`, `Cargo.lock` with 302 locked packages).
- **Verified in container (`rustc 1.100.1`, `CARGO_BUILD_JOBS=1`, `--offline --release`)**:
  - `cargo fmt --all -- --check` (`PASS`, 0 diffs)
  - `cargo clippy --offline --workspace --all-targets -j1` & `-p scancad-desktop --features gui-eframe --all-targets -j1` (`PASS`, 0 code warnings)
  - `cargo test --offline --release -j1 --workspace -- --test-threads=1` (`PASS`, **89/89** incl. `13` `scancad-apparel-dxf`, `9` `scancad-calibration`, `9` `scancad-vision`, `7` `scancad-pipeline`, `15` `scancad-capture`, `12` `scancad-geometry`, `12` `scancad-project-store`)
  - `cargo test --offline --release -j1 -p scancad-desktop --features gui-eframe -- --test-threads=1` (`PASS`, 7/7 = **5 additional GUI tests**, **94/94 unique total**)
  - Pure-Rust photo decode (`crates/capture/src/decode.rs`: `png 0.18.1`, `zune-jpeg 0.5.19`, `zune-core 0.5.6`, PGM `P5`/`P2`, EXIF 1–8) wired into CLI `digitize-image` (23 cmds total, with `--polarity`, `--roi`, `--board-mm`, and `audit-dxf`) and GUI `DigitizeSegment` / `CameraImport` / CAD right inspector.
  - Fixed **BUG-010** (midpoint Otsu plateau threshold), **BUG-011** (span-bounded grainline proposal), **BUG-012** (DXF `sew_boundary` + `STYLE`/`SIZE`/`MAT` metadata, `audit.rs` Z-scale `43` + `CIRCLE` bounds + `sew_polyline_count`, `qc_report.rs` sew count + Unicode `block_name_map`), **BUG-013** (`transform.rs` `raw_contour` & `internal_lines` preservation + safe unfold mirroring & `sew_boundary` guard), **BUG-014** (SVG/PDF/PNG preview parity incl. rejected grainline filter & V/U notch wings), **BUG-015** (`archive.rs` duplicate entry rejection, size caps, CD/EOCD validation), **BUG-016** (`validation.rs` tessellated self-intersection checks on `cut`/`sew`/`holes`), **BUG-017** (`atomic.rs` symlink & non-empty `.bak` guard; `folder.rs` 256 MiB import cap, symlink rejection, disconnect-safe `load_project_json`), **BUG-018** (`fit.rs` bidirectional curve fit error, overshoot handle clamp, duplicate-vertex tangent lookahead), **BUG-019** (`charuco.rs` SVG `xml_escape` & adaptive Otsu fiducial threshold estimator), and **BUG-020** (`contours.rs` bounded area-scaled `max_steps`; `ui_eframe.rs` `V`/`U` notch wings, directed grainline arrows, `show_proposed_features` grainline filter).
  - Added perspective-warped 4-fiducial PNG E2E test (`119.987×80.006` vs `120×80 mm`, err `0.013×0.006 mm`, discrete raster only, `Provisional`/`DRAFT_UNCALIBRATED`).
  - Release binaries built cleanly: `target/release/scancad` (`2006176B`) & `target/release/scancad-desktop` (`14296912B`, `gui-eframe 0.38.1`, 0 missing `ldd` libs).
  - **Live Native Recovery & Qualification Pass (`rustc 1.100.1`, `ezdxf 1.4.5` isolated in `/tmp/qa-py` then removed)**:
    - Fixed **`BUG-025`** (`clippy::useless_vec` in `crates/calibration/src/charuco.rs:779`) and upgraded **`BUG-024`** (`qa/dxf/verify_dxf.py` `INSERT`-translated `world_bounds_mm`, now **`VERIFIED`**).
    - Verified **live**: `cargo fmt` (0 diffs), Windows `x86_64-pc-windows-gnullvm` `cargo clippy` (workspace + `gui-eframe`, 0 code warnings), `scancad-project-store` (`12/12 PASS`), `scancad-desktop --features gui-eframe` (`7/7 PASS`), `scancad check-contrast` (`27/27` WCAG), **live `ezdxf 1.4.5 --strict`** (`0` errors, `0` fixes on all 5 DXFs), `THIRD_PARTY_NOTICES.md` (`292` external crates audited via `cargo metadata`), `INSTALL.md`, **`BUG-026`–`BUG-030`** Windows-first fixes (`set_zoom_factor`, `Ctrl+Y` / `egui_wants_keyboard_input`, `windows_subsystem`, cross-platform Windows path/DOS guards + rename backoff, NSIS `/S /D=` quoting).
    - **Windows-first cross-compiled artifacts (`dist/`, `llvm-mingw-20261215-ucrt` + Debian 12 `makensis v3.08`; Windows execution `NOT_RUN`)**: `scanCAD-Windows-x64-Setup.exe` (`4914526B`, `50744f984969aad0e3c5743de6dba8020a43da0363a1cffbad95f2c47e6a4a95`), `scanCAD-Windows-x64-Portable.zip` (`4876367B`, `6c1a86a3f744c85253656dffd3f3bd950654a7b3635a84d8d3bfe9d1810b9a9b`).
    - **Preserved Ubuntu x86_64 artifacts (`dist/`)**: `scancad_0.1.0-alpha.0_amd64.deb` (`3984792B`, `6a7acd206411df8d3d60d0890c745c117ec78bda887553f6b101fc9bf4c9c4d9`), `scanCAD-0.1.0-alpha.0-linux-x86_64-portable.tar.gz` (`5679473B`, `5a3d64da6aff91c3a8bc1830a67d2096c422aa6233c49edb4e3e4ce771cd317a`).
    - Reproducible source bundle + `dist/RELEASE_MANIFEST.json` + `dist/SHA256SUMS.txt` served read-only on preview URL `/download/<file>`.
- **Low-Memory Container Tip**: Always build `gui-eframe` with `-j2` (or `-j1` if RAM < 3.5 GiB) and keep `--locked`.
- **Remaining `NOT_RUN` (Strictly External Host/Hardware/License Gates)**: Native Windows 10/11 execution & MSVC build, Windows UVC/Media Foundation capture, Samsung M20 USB MTP hardware test, live X11/Wayland/`xvfb` GUI launch, root `dpkg -i` / `--remove`, native OpenCV 4.x C++ bindings, GitHub Actions CI run & private `scanCAD-dev` sync, physical 100.0 mm print metrology, licensed Optitex PDS 25 import, and `OWN-01` legal copyright holder.

