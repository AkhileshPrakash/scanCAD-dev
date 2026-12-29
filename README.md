# scanCAD by Nexvora — Offline Native Rust Pattern Digitizer (`0.1.0-alpha.0` Preview)

**scanCAD by Nexvora** is an offline, pure-Rust (`#![forbid(unsafe_code)]`) industrial textile pattern digitizer with an `eframe 0.38.1` / `egui 0.38.1` desktop GUI, a 23-command CLI (`scancad`), bounded-memory JPEG/PNG/PGM photo import (with EXIF 1–8 orientation), 4-fiducial homography calibration, AAMA/ASTM/Generic R12 DXF export with built-in self-audit, and deterministic QA acceptance fixtures.

> **Disposition: PREVIEW — NOT PRODUCTION / FACTORY-CERTIFIED.**
> Exports remain labeled `DRAFT_UNCALIBRATED` / `Provisional` until external hardware, live desktop, Windows, OpenCV C++, physical metrology, and licensed Optitex PDS 25 gates pass `RELEASE_GATE.md`.

## Verified Checkpoint (`rustc 1.100.1`, `Cargo.lock` 302 packages)
- `cargo fmt --all -- --check`: **PASS** (`0` diffs)
- `cargo clippy` (workspace + `gui-eframe`): **PASS** (`0` code warnings)
- Release tests: **`94/94` PASS** (`89` workspace + `5` additional `gui-eframe`), plus OpenCV adapter-boundary feature-gate tests (`9/9` + `9/9`)
- WCAG graphical contrast check (`scancad check-contrast`): **`27/27` PASS**
- Independent `ezdxf 1.4.5 --strict`: **PASS** (`0` errors, `0` fixes across all 5 CLI & acceptance-kit DXFs)
- Linux x86_64 packages: `dist/scancad_0.1.0-alpha.0_amd64.deb`, `dist/scanCAD-0.1.0-alpha.0-linux-x86_64-portable.tar.gz`, reproducible `dist/scanCAD-0.1.0-alpha.0-source.tar.gz`, `dist/SHA256SUMS.txt`

## Quickstart
See **`INSTALL.md`** for `.deb` install, portable extraction, checksum verification, CLI commands, and local Ubuntu/Windows build-from-source scripts (`scripts/qualify_local.sh`, `scripts/qualify_local.ps1`).
Third-party crate licenses are recorded in **`THIRD_PARTY_NOTICES.md`** and **`NOTICE`**.

## Key Documentation Read Order
`START_AI_STUDIO.md` → `BRANDING.md` → `AGENTS.md` → `STATUS.md` → `NEXT_ACTION.md` → `RELEASE_GATE.md` → `HANDOFF.md` → `docs/01_PRODUCT_REQUIREMENTS.md` through `docs/12_PREVIOUS_CORE_BLUEPRINT.md`.

Original repository protection rule: ongoing development targets private **`scanCAD-dev`**; keep official `scanCAD` (`main`) protected without force pushes.

