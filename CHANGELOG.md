# CHANGELOG.md — scanCAD by Nexvora

## Unreleased — V1 Approved Source Expansion Checkpoint (2026-12-23)

### Added
- Governance & tracking: `TEAM_ROLES.md`, `WORK_LOG.md`, `MODULE_STATUS.md`, `INTEGRATION_REPORT.md`, `DEADLINE_STATUS.md`, `DEC-009`..`DEC-015`, `qa/HANDOFF_ANTIGRAVITY_CODEX.md`, `packaging/windows/scancad_setup.nsi.template`, `packaging/linux/build_deb.sh`.
- `crates/pattern-core`: `preferences.rs` (Dark/Light themes, independent Black/Grey/White canvas, WCAG contrast-verified `GeometryPalette` min `4.09:1`, Guided/Advanced modes, dockable layout, customizable `ShortcutMap`), `PieceSide`, `EdgeZone`, `SeamAllowanceEdge`, `ExportLabel`, duplicate/fold/SA/feature validation, `classify_export_label`, extended `CommandHistory` with review invalidation.
- `crates/project-store`: `folder.rs` (approved folder structure, immutable image import guard, deterministic JSON writer), `archive.rs` (pure-Rust CRC-32 ZIP/`.scancad` reader/writer), `library.rs` (lightweight search index), expanded `recovery.rs` (revision retention, crash markers, restore).
- `crates/capture`: `session.rs` (`480p`/`720p`/`1080p` preview + low-resource mode, native max-res still, stability-gated auto-capture, reconnect backoff, Android M20 MTP guide, batch queue).
- `crates/calibration`: `intrinsics.rs` (Brown-Conrady lens model, undistortion, held-out scale check gate, station drift log).
- `crates/vision`: `quality_checks.rs` (blur/sharpness, motion MAD, exposure, glare, shadow, markers, clipping, overlap, sampling report).
- `crates/geometry`: `transform.rs` (rotate/mirror/duplicate/fold-confirmed unfold/overlay diff), `smooth.rs` (anchor-preserving smoothing, Bézier eval), explicit confirmed per-edge seam allowance polygon builder in `offset.rs`.
- `crates/apparel-dxf`: `svg.rs` (1:1 mm), `pdf.rs` (full-size & tiled A4/A3/custom + 100.0 mm reference bar), `csv_export.rs`, `png_preview.rs`, `export_selected_pieces_dxf`, non-destructive `DRAFT_UNCALIBRATED` headers.
- `apps/cli`: expanded to 14 deterministic commands (`check-contrast`, `demo-svg`, `demo-pdf`, `demo-csv`, `demo-png`, `backup-zip`, `restore-zip`, `library-scan`, etc.).
- `apps/desktop`: lazy multi-project tabs with inactive full-res RAM eviction, cursor-anchored zoom canvas, full V1 export dialog state.

### Fixed
- Fixed remaining `DxfDialect::Astmm` typo to `DxfDialect::Astm` in `crates/apparel-dxf/src/writer.rs`.
- Re-exported `LICENSE_SPDX` from `crates/pattern-core/src/lib.rs` so `apps/cli` resolves cleanly.

## Earlier — P0 Native Rust Workspace Checkpoint (2026-12-23)

### Added
- Complete native Rust Cargo workspace (`Cargo.toml`, `rust-toolchain.toml`, `.gitignore`) with **zero fabricated external dependency version pins**.
- Pure-Rust crates:
  - `crates/pattern-core` (branding constants, typed `Mm`/`PixelPoint`/`WorldPointMm`, canonical model, validation, undo/redo `CommandHistory`)
  - `crates/project-store` (safe relative paths, atomic sibling temp-file write + backup, recovery)
  - `crates/capture` (`CaptureSource` trait, `MockCaptureSource`, PNG/JPEG header parser + 40 MP limit, honest UVC guards)
  - `crates/calibration` (4-point planar homography solver, 3×3 inversion, held-out check residuals, sampling check, configurable printable SVG fiducial board generator)
  - `crates/vision` (deterministic Otsu threshold, mask generator, contour/feature proposal contracts)
  - `crates/geometry` (signed area, perimeter, bbox, point-to-edge projection, self-intersection detector, Douglas-Peucker simplification, explicit offset guard)
  - `crates/apparel-dxf` (separate AAMA/ASTM/Generic R12 ASCII draft writer, unique block sanitizer, validator)
  - `crates/pipeline` (`CancelToken`, export report formatter, synthetic `100×200 mm` demo project)
- Application binaries:
  - `apps/cli` (`scancad doctor | version | inspect-image | generate-target | demo-export | list-cameras`)
  - `apps/desktop` (feature-gated `eframe`/`egui` P0 shell scaffold)
- Build/check scripts (`scripts/{bootstrap,build,check_branding}.{sh,ps1}`), GitHub Actions CI (`.github/workflows/ci.yml`), packaging skeletons (`packaging/{windows,linux}/README.md`), `assets/branding/README.md`, `qa/dxf/verify_dxf.py`, and blank Optitex/metrology worksheets.

### Removed
- Removed quarantined Turn 1 Vite/React browser preview scaffold (`src/`, `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `bun.lock`, `node_modules/`, `dist/`) per `DEC-004` (`BUG-002`).

### Fixed
- Fixed `scripts/check_branding.{sh,ps1}` self-match and `brand.rs` literal test (`BUG-003`).
- Fixed `DxfDialect::Astm` enum variant spelling in `crates/apparel-dxf/src/writer.rs`.
- Fixed AI Studio preview `bun install` failure (`BUG-004`, `DEC-008`) by adding a zero-dependency `package.json` and read-only `scripts/preview_status.mjs` handoff status viewer shim (NOT part of the native Rust desktop product) and removing leftover `.vite/` cache.

## Earlier — Planning & Brand Revision (2026-12-23)
- Finalized branding to **`scanCAD by Nexvora`** (`DEC-001`, `BUG-001`).
- Added `MASTER_PLAN.md`, `STATUS.md`, `TASKS.md`, `NEXT_ACTION.md`, `QUESTIONS.md`, `DECISIONS.md`, `BUGS.md`, `HANDOFF.md`, `BUILD_STATUS.md`, `AUTHORS`, `NOTICE`, `TRADEMARKS.md`.
