# CHANGELOG.md — scanCAD by Nexvora

## Unreleased — P0 Native Rust Workspace Checkpoint (2026-12-23)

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

## Earlier — Planning & Brand Revision (2026-12-23)
- Finalized branding to **`scanCAD by Nexvora`** (`DEC-001`, `BUG-001`).
- Added `MASTER_PLAN.md`, `STATUS.md`, `TASKS.md`, `NEXT_ACTION.md`, `QUESTIONS.md`, `DECISIONS.md`, `BUGS.md`, `HANDOFF.md`, `BUILD_STATUS.md`, `AUTHORS`, `NOTICE`, `TRADEMARKS.md`.
