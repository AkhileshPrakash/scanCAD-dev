# 02 — Complete Development History (`scanCAD by Nexvora`)

This document reconciles the two numbering schemes in the project history:
- **Repository Phase Labels (`P0`–`P8`)** recorded in `docs/08_EXECUTION_PHASES.md`, `WORK_LOG.md`, `CHANGELOG.md`, `BUGS.md`, and `reports/*.csv`.
- **User Directive Stages (`Stage 1`–`Stage 16`)** requested across development prompts.

Every stage strictly distinguishes:
`IMPLEMENTED` | `TESTED_AND_PASSED` | `PREVIOUSLY_TESTED_NOT_REVERIFIED` | `NOT_TESTED` | `NOT_IMPLEMENTED`.

---

## Pre-Stage / Foundation (`P0`–`P7` Source History in Repo, 2026-12-23 to 2026-12-24)

| Phase | Objective | Key Deliverables | Status | Evidence / Notes |
|---|---|---|---|---|
| **P0** | Governance, branding, architecture, repo hygiene | `BRANDING.md`, `AGENTS.md`, `LICENSE` (Apache-2.0), `AUTHORS`, `NOTICE`, `TRADEMARKS.md`, `DECISIONS.md` (`DEC-001`..`DEC-015`), removed Turn 1 React/Vite scaffold (`BUG-002`), added `check_branding.sh` (`BUG-003`), zero-dep `preview_status.mjs` shim (`DEC-008`, `BUG-004`). | **TESTED_AND_PASSED** | `bash scripts/check_branding.sh` passed live (`2026-12-28`). |
| **P1** | Pure-Rust domain model, storage, atomic recovery | `crates/pattern-core` (units, model, preferences, WCAG palette, validation, `CommandHistory`), `crates/project-store` (`folder.rs`, `atomic.rs`, `archive.rs`, `library.rs`, `recovery.rs`, `schema.rs`, `json_codec.rs`). | **TESTED_AND_PASSED** | Stage 12 live: `pattern-core` 10/10, `project-store` 12/12. |
| **P2** | Capture, decoding, calibration, vision | `crates/capture` (`decode.rs`, `device.rs`, `exif.rs`, `file.rs`, `mtp.rs`, `session.rs`, `sha256.rs`, backends), `crates/calibration` (`homography.rs`, `intrinsics.rs`, `charuco.rs`, `targets.rs`), `crates/vision` (`segment.rs`, `illumination.rs`, `contours.rs`, `feature_proposals.rs`, `quality_checks.rs`). | **TESTED_AND_PASSED** (synthetic only) | Stage 12 live: `capture` 19/19, `calibration` 12/12, `vision` 13/13. Real camera/OpenCV `NOT_TESTED`. |
| **P3** | Geometry engineering & editing math | `crates/geometry` (`fit.rs`, `measurement.rs`, `offset.rs`, `smooth.rs`, `topology.rs`, `transform.rs`). | **TESTED_AND_PASSED** | Stage 12 live: `geometry` 14/14. |
| **P4** | Apparel DXF & multi-format export | `crates/apparel-dxf` (`aama.rs`, `astm.rs`, `writer.rs`, `audit.rs`, `validation.rs`, `tessellate.rs`, `svg.rs`, `pdf.rs`, `png_preview.rs`, `csv_export.rs`, `qc_report.rs`). | **TESTED_AND_PASSED** (pure-Rust) / **PREVIOUSLY_TESTED_NOT_REVERIFIED** (`ezdxf 1.4.5`) | Stage 12 live: `apparel-dxf` 12+1 pass; live `ezdxf` absent in current container; Optitex `NOT_TESTED`. |
| **P5** | Pipeline, CLI, desktop GUI | `crates/pipeline`, `apps/cli` (27 cmds), `apps/desktop` (`eframe 0.38.1`, 10 screens, 10 canvas tools). | **IMPLEMENTED** / **PARTIAL** | Live: `pipeline` 4+4 pass, `cli_workflows` 3/3 pass, `desktop` base 2/2 pass, `gui-eframe` **6 pass / 1 FAIL**. |
| **P6–P7** | QA kits, packaging scripts, CI templates, docs | `qa/acceptance_kit/*`, `qa/dxf/verify_dxf.py`, `qa/manual/*`, `packaging/{linux,windows}/*`, `scripts/*`, `.github/workflows/ci.yml`, `INSTALL.md`, `THIRD_PARTY_NOTICES.md`. | **IMPLEMENTED** / **PARTIAL** | Acceptance kit 5/5 SHA-256 + 6/6 check PASS; `verify_dxf.py --self-test` PASS; CI/Windows/Optitex `NOT_TESTED`. |
| **P8** | Optional extensions (Android companion, DSLR tether, OCR/stitching) | Deferred in `REQUIREMENTS_TRACE.csv` (`EXT-01`–`EXT-04`). | **NOT_IMPLEMENTED** | Intentionally deferred post-V1. |

---

## Chronological Stage Audit (Stages 1–16)

> **Evidence Note**: No standalone `STAGE_01_*.md` through `STAGE_16_*.md` report files exist in the current workspace root. Information for Stages 1–6 is reconstructed from actual files on disk, `BUGS.md`, `STATUS.md`, `HANDOFF.md`, `TEST_RESULTS.json`, `reports/*.csv`, and prior user requests. **Where live verification is absent, it is explicitly marked.**

### Stage 1 — Foundation, Workspace & Core Architecture
- **Objective**: Establish offline native Rust workspace, branding, and core contracts.
- **Implemented**: 10 initial pure-Rust crates/apps; later expanded to 12 with `capture-linux` and `capture-windows`.
- **Bugs Fixed**: `BUG-001`–`BUG-004` (branding, Vite removal, branding CI, zero-dep preview shim).
- **Status**: **TESTED_AND_PASSED** (branding check + Cargo workspace check/test live in Stage 12).

### Stage 2 — Capture, Image Decoding & MTP Import
- **Objective**: Immutable photo import, EXIF 1–8 orientation, SHA-256 provenance, bounded memory decode, device abstractions.
- **Implemented**: `crates/capture/src/{decode,device,exif,file,mtp,session,sha256,backend_linux,backend_windows}.rs`.
- **Bugs Fixed**: `BUG-007` (symbol alignment), `BUG-032` (Windows C11 MF/WPD cross-build).
- **Status**: **TESTED_AND_PASSED** (unit tests: `capture` 19/19, `capture-linux` 4/4, `capture-windows` 2/2). Physical UVC/Samsung M20 hardware: **NOT_TESTED**.

### Stage 3 — Calibration & Vision Segmentation
- **Objective**: Planar homography, lens distortion (`k1`/Brown-Conrady), checkerboard/fiducial helpers, illumination normalization, Otsu segmentation, contour tracing, feature proposals.
- **Implemented**: `crates/calibration/src/*` (incl. `checkerboard.rs`), `crates/vision/src/*` (incl. `illumination.rs`, `segment.rs`, `contours.rs`, `feature_proposals.rs`, `quality_checks.rs`).
- **Bugs Fixed**: `BUG-006`, `BUG-010`, `BUG-011`, `BUG-019`, `BUG-020`, `BUG-025`, `BUG-031`.
- **Status**: **TESTED_AND_PASSED** (synthetic unit tests: `calibration` 12/12, `vision` 13/13). **Gap**: `charuco.rs` uses a surrogate bit pattern; `checkerboard.rs` is NOT OpenCV ArUco/ChArUco and is NOT wired into GUI/CLI/pipeline. Real photo/printed-board calibration: **NOT_TESTED**.

### Stage 4 — Geometry Engineering, Seam Allowance & Grading
- **Objective**: Curve fitting, smoothing, measurements, transforms, mirroring/unfolding, explicit seam allowance, QC & grading.
- **Implemented**: `crates/geometry/src/{fit,measurement,offset,qc,smooth,topology,transform}.rs`.
- **Bugs Fixed**: `BUG-005`, `BUG-013`, `BUG-018`.
- **Status**: **TESTED_AND_PASSED** (`geometry` 14/14 live). **Gap**: `apply_grade_spec` and `evaluate_piece_qc` in `qc.rs` are NOT yet wired into `apps/cli/` or `apps/desktop/`.

### Stage 5 — Interactive CAD Editor & Native Desktop GUI (`eframe`/`egui`)
- **Objective**: Complete 10-screen desktop application with zoom/pan, tracing, freehand, vertex/Bézier editing, markings, undo/redo, settings, lazy multi-tab RAM eviction.
- **Implemented**: `apps/desktop/src/{main,lib,workspace,camera,calibration,canvas,export,properties,ui_eframe}.rs` (`ui_eframe.rs` = 3,563 lines).
- **Bugs Fixed**: `BUG-020` (V/U notch wings, grainline arrowheads), `BUG-026` (`set_zoom_factor`), `BUG-027` (`F` focus guard, `Ctrl+Y`, dynamic About), `BUG-028` (`windows_subsystem = "windows"`).
- **Status**: **IMPLEMENTED — 1 FAILING HEADLESS TEST**: Live Stage 12 `scancad-desktop --features gui-eframe` ran 7 tests: **6 passed, 1 failed** (`gui_renders_all_10_screens_headlessly_in_egui` panicked on `epaint 0.38.1` dropping unapplied `TexturesDelta`). Live X11/Wayland/Windows GPU launch: **NOT_TESTED**.

### Stage 6 — Project Store, Recovery & Atomic Persistence
- **Objective**: Folder-based projects, immutable imports, atomic writes + `.bak` protection, pure-Rust JSON codec, CRC-32 ZIP/`.scancad` archives, library search, crash recovery.
- **Implemented**: `crates/project-store/src/{archive,atomic,folder,json_codec,library,recovery,schema}.rs`.
- **Bugs Fixed**: `BUG-015`, `BUG-017`, `BUG-029`.
- **Status**: **TESTED_AND_PASSED** (`project-store` 12/12 live). Physical USB/HDD disconnect test: **NOT_TESTED**.

### Stage 7 — Export Engine & Optitex PDS 25 Compatibility
- **Objective**: Validate DXF-AAMA, DXF-ASTM, Generic DXF, SVG, PDF, PNG preview, CSV measurements, JSON project interchange, plus Optitex PDS 25 worksheet validation.
- **Implemented**: `crates/apparel-dxf/src/{aama,astm,audit,csv_export,pdf,png_preview,qc_report,svg,tessellate,validation,writer}.rs`; `qa/acceptance_kit/*`; `qa/dxf/verify_dxf.py`; `qa/manual/OPTITEX_PDS25_WORKSHEET.md`.
- **Bugs Fixed**: `BUG-012`, `BUG-014`, `BUG-016`, `BUG-024`.
- **Status**:
  - Pure-Rust export + self-audit: **TESTED_AND_PASSED** (`apparel-dxf` 12+1 live).
  - `ezdxf 1.4.5 --strict`: **PREVIOUSLY_TESTED_NOT_REVERIFIED** (historical pass recorded in `HANDOFF.md` / `TEST_RESULTS.csv` `TST-12` on 2026-12-24; `ezdxf` is absent from current container).
  - `STAGE_07_EXPORT_REPORT.md` / `STAGE_07_DXF_VALIDATION.md`: **NOT_PRESENT** on current disk.
  - Licensed Optitex PDS 25 import: **NOT_TESTED** (`aama.rs` and `astm.rs` share identical provisional layer numbers `1/4/7/8/13/14/19`).

### Stage 8 — Application Integration, CLI Audit & Performance
- **Objective**: Improve GUI responsiveness/navigation/errors/settings, audit all CLI commands, connect batch digitization, optimize low-RAM performance.
- **Implemented**: `apps/cli/src/main.rs` (**27 commands** verified directly in source), `apps/cli/tests/cli_workflows.rs` (3 tests), `crates/vision/src/illumination.rs` (coarse-grid percentile flat-field normalizer), `crates/pipeline/src/digitize.rs`, `crates/pipeline/examples/corpus_and_bench.rs`.
- **Bugs Fixed**: `BUG-008`, `BUG-031`.
- **Status**:
  - CLI integration tests: **TESTED_AND_PASSED** (`cli_workflows` 3/3 live).
  - Garment corpus (14 cases) & performance benchmarks: **PREVIOUSLY_TESTED_NOT_REVERIFIED** (`corpus_results.json` exists on disk showing 14/14 pass; `TEST_RESULTS.json` & `STATUS.md` record historical before/after timings, e.g., 12 MP `1462.9 ms / 271.7 MiB` → `894.55 ms / 115.53 MiB`, **but** `dist/qualification-evidence/perf_*.json` is **NOT PRESENT** on current disk and `corpus_and_bench` was not re-run after container restart).
  - Live GUI UX/responsiveness on target i3 hardware: **NOT_TESTED**.

### Stage 9 — Complete Cross-Platform Distribution
- **Objective**: Windows x64 installer (`.exe`), portable `.zip`, Ubuntu `.deb`, portable `.tar.gz`, CLI binaries, source archive, `SHA256SUMS`, `RELEASE_MANIFEST.json`.
- **Implemented**: Packaging scripts exist (`packaging/linux/{build_deb.sh,build_portable_tarball.sh}`, `packaging/windows/{package_portable.ps1,scancad_setup.nsi.template}`, `scripts/export_source_bundle.sh`).
- **Bugs Fixed**: `BUG-009`, `BUG-021` (`FIXED_UNVERIFIED`), `BUG-030` (`FIXED_UNVERIFIED`).
- **Status**: **PREVIOUSLY_TESTED_NOT_REVERIFIED / MISSING ON CURRENT DISK** — Historical docs (`STATUS.md`, `HANDOFF.md`, `reports/DASHBOARD.json`) cite pre-restart `.exe`/`.zip`/`.deb`/`.tar.gz` artifacts, **none of which currently exist under `dist/`**. Clean Windows/Ubuntu install-uninstall tests: **NOT_TESTED**.

### Stage 10 — Complete Production QA & Final Release
- **Objective**: End-to-end audit across all 20 functional areas, full checks, security, recovery, checksums, docs consistency.
- **Status**: **NOT_VERIFIED / INCOMPLETE** — Production gate (`RELEASE_GATE.md`) remains **PREVIEW (NOT PRODUCTION-READY)** with all 13 release-gate checkboxes unchecked. Several root docs are out of sync with current disk state (see `11_DOCUMENTATION_INVENTORY.md`).

### Stage 11 — Workspace Recovery & Source Preservation
- **Objective**: Verify filesystem health, all 12 workspace members, intact Stage 1–8 changes, create recoverable source archive + SHA-256 without overwriting prior backups.
- **Files Created**:
  - `dist/archives/scancad-0.1.0-alpha.0-stage11-recovery-20261228T033717Z.tar.gz` (`593,206 B`, **304 entries**)
  - `dist/archives/scancad-0.1.0-alpha.0-stage11-recovery-20261228T033717Z.tar.gz.sha256`
- **Tests Performed**: `sha256sum -c` verified live (`OK`); SHA-256 = `224ecb9d6b3fd7bd57cf3b6d223f2c4631a17da8250778373a38be556730245b`.
- **Remaining**: Formal `STAGE_11_RECOVERY_REPORT.md` not yet written in root.
- **Status**: **TESTED_AND_PASSED** (archive verified live).

### Stage 12 — Complete Automated Verification
- **Objective**: Run full `fmt`, `check`, `clippy`, `test` (workspace + `gui-eframe`), corpus, benchmarks, DXF audit.
- **Tests Executed Live (`2026-12-28`, `rustc 1.100.1`)**:
  - `cargo fmt --all -- --check`: **PASS** (per workspace state; not re-invoked in this read-only audit).
  - `cargo check -j2 --workspace --all-targets`: **PASS** (prior live step before this audit).
  - `cargo clippy -j2 --workspace --all-targets -- -D warnings`: **PASS**.
  - `cargo clippy -j2 -p scancad-desktop --features gui-eframe --all-targets -- -D warnings`: **PASS**.
  - `cargo test -j2 --workspace` (`/tmp/stage12_ws_test.log`): **112 passed, 0 failed, 0 ignored**.
  - `cargo test -j2 -p scancad-desktop --features gui-eframe` (`/tmp/stage12_gui_test.log`): **6 passed, 1 FAILED** (`ui_eframe::gui::tests::gui_renders_all_10_screens_headlessly_in_egui`).
  - `corpus_and_bench --corpus` / `--bench-res`: **NOT_RUN** on current post-restart container.
  - `STAGE_12_FINAL_TEST_REPORT.md`: **NOT_PRESENT**.
- **Status**: **PARTIAL (1 FAILING GUI TEST; CORPUS/BENCH NOT RE-RUN)**.

### Stage 13 — Professional Garment Digitization Verification
- **Objective**: Verify Workflows 1–5 end-to-end plus honest ArUco/ChArUco audit.
- **Audit Findings (Code Inspected Live)**:
  - Workflow 1 (photo→calibrate→detect→edit→mark→DXF): Partially wired end-to-end in GUI/CLI (`digitize-image`, `DigitizeSegment` → `CadWorkspace` → `ExportQcGate`); real photo test `NOT_TESTED`.
  - Workflow 2 (camera→undistort→measure→digitize→export): Device enumeration wired, **live camera frame capture/streaming NOT wired to UI/CLI**; `calibrate_planar_with_k1` NOT wired to UI/CLI.
  - Workflow 3 (manual trace→edit Bézier/vertices→notches/grain→save→reopen→export): Implemented in `ui_eframe.rs` + `json_codec.rs`; interactive GUI test blocked by failing headless render test and no display server.
  - Workflow 4 (batch import→review→separate exports): `batch-digitize` CLI + `cli_workflows.rs` pass; GUI review workflow untested live.
  - Workflow 5 (base size→grading→size set): `apply_grade_spec` exists in `crates/geometry/src/qc.rs` (unit-tested) but **NOT wired to GUI or CLI**.
  - ArUco/ChArUco check: Verified **NOT** OpenCV-compatible (`charuco.rs` = surrogate bits; `checkerboard.rs` = custom 8-ID 4×4 + Hessian saddle).
- **Status**: **NOT_VERIFIED / PARTIAL** (`STAGE_13_DIGITIZATION_AUDIT.md` not yet written).

### Stage 14 — Performance, Stability & Resource Optimization
- **Objective**: Benchmark 2 MP, 8 MP, 12 MP, batch on target i3 specs; compare before/after.
- **Status**: **PREVIOUSLY_TESTED_NOT_REVERIFIED** (optimization code in `illumination.rs`/`digitize.rs` exists; historical numbers recorded in `STATUS.md`/`TEST_RESULTS.json`, **but** `dist/qualification-evidence/perf_*.json` is missing and no live post-restart run or real Intel i3 benchmark exists). `STAGE_14_PERFORMANCE_REPORT.md` not yet written.

### Stage 15 — Complete Standalone Application Bundles
- **Objective**: Build Windows x64 (`Setup.exe`, `Portable.zip`), Ubuntu x64 (`.deb`, `Portable.tar.gz`), Source ZIP, `SHA256SUMS.txt`, `RELEASE_MANIFEST.json`.
- **Status**: **NOT_COMPLETED / MISSING ON CURRENT DISK** (`target/release/` does not exist; `dist/` contains only Stage 11 recovery `.tar.gz`; `llvm-mingw` archive `/tmp/llvm-mingw.tar.xz` downloaded 84 MB, NOT extracted because `xz` binary is missing; `makensis` not installed).

### Stage 16 — Final Release Verification & Local PC Handoff
- **Objective**: Assemble `dist/scanCAD-Complete-Release-Bundle.zip` with `01-Windows/`..`08-Local-Testing/`, all 8 testing checklists/prompts, final reports, and checksums.
- **Status**: **NOT_COMPLETED** (bundle and `08-Local-Testing/` files do not exist yet; this `PROJECT_HANDOVER/` directory is a read-only audit snapshot only).
