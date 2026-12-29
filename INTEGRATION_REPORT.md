# INTEGRATION_REPORT.md — Module Compatibility & Unresolved Conflicts

## Container Integration Environment
- **Available**: Node.js 22.24.0, Bun 1.4.5, Python 3.11.2, bash, curl.
- **Unavailable (honest `NOT_RUN` boundary)**: `rustc`, `cargo`, `clang`, `libopencv-dev`, `ezdxf`, UVC camera drivers, Samsung Galaxy M20 USB MTP, physical calibration board, licensed **Optitex PDS 25**.

## Cross-Crate Interface Audit (Updated as Modules Complete)
| Interface Boundary | Producer → Consumer | Status | Notes / Conflicts |
|---|---|---|---|
| Domain types & units | `pattern-core` → all crates | `IN_PROGRESS` | Expanding cleanly with `Option::None` defaults and backward-compatible constructors |
| Folder layout & atomic save | `project-store` → `pipeline`, `apps/*` | `IN_PROGRESS` | Ensuring `project.json`, `images/`, `calibration/`, `patterns/`, `exports/`, `reports/`, `backups/` with relative paths |
| Capture capabilities & quality | `capture` + `vision` → `pipeline`, `apps/desktop` | `IN_PROGRESS` | Preview vs native still resolution strictly separated; auto-capture gated on stability + quality pass |
| Seam allowance & fold unfold | `geometry` → `apparel-dxf`, `apps/desktop` | `IN_PROGRESS` | Explicit per-edge SA only; zero silent offset inference on cut lines |
| Export gating & QC sidecar | `apparel-dxf` → `pipeline`, `apps/cli`, `apps/desktop` | `IN_PROGRESS` | `DRAFT_UNCALIBRATED` labels metadata/filename/report without adding watermark curves to pattern geometry |
| Container preview shim | `package.json` + `scripts/preview_status.mjs` | `ISOLATED` | Zero dependencies; excluded from `Cargo.toml`, native build scripts, `.deb`, and Windows installers |

## Unresolved External / Hardware Blockers
1. `rustc`/`cargo` compilation check on all crates (`NOT_RUN` in AI Studio container — handed off to Antigravity/local host).
2. `UPSTREAM_LOCK.json` exact version/SHA pinning for `serde`, `kurbo`, `opencv`, `eframe`/`egui`, `clap`, `zip`, etc. (requires local networked Rust host).
3. `scanCAD-dev` remote repository URL confirmation before external Git push.
4. Authorized **Optitex PDS 25** AAMA/ASTM import test (`qa/manual/OPTITEX_PDS25_WORKSHEET.md`).
