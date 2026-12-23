# DECISIONS.md — scanCAD by Nexvora

## DEC-001: Official Branding Finalized as `scanCAD by Nexvora`
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Exact product name is **`scanCAD`** (case-sensitive). Official developer and publisher credit is **`Nexvora`**. Display lockup is **`scanCAD by Nexvora`**. Earlier draft references to `Nexvor` across `README.md`, `BRANDING.md`, `START_AI_STUDIO.md`, `docs/12_PREVIOUS_CORE_BLUEPRINT.md`, and tracking files have been replaced.
- **Logo & Legal**: Official logo artwork will be supplied later (`assets/branding/logo.svg` or `logo.png`); text-only fallback used until then. No fabricated trademark registration or legal entity claim. Copyright holder uses `<LEGAL_COPYRIGHT_HOLDER_PENDING_CONFIRMATION>`.

## DEC-002: Apache License 2.0 Approved for Original Source
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Existing root `LICENSE` (Apache License 2.0) is approved for original `scanCAD` source code, subject to third-party licence compatibility audits (`UPSTREAM_LOCK.json`). `AUTHORS`, `NOTICE`, and `TRADEMARKS.md` created and maintained.

## DEC-003: Native Rust Desktop Architecture Approved (`eframe`/`egui` + OpenCV)
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Rust owns domain geometry, calibration orchestration, image-processing interfaces, data model, DXF export, persistence, desktop UI (`eframe`/`egui`), and CLI. Thin OpenCV C++ bindings (`opencv-rust`) are approved. React/Vite/Firebase/Electron/browser apps are explicitly rejected as product substitutes. Python (`ezdxf`) is QA-only, never a runtime dependency.

## DEC-004: Turn 1 Browser Preview Scaffold Quarantined for Removal
- **Date**: 2026-12-23
- **Status**: `PENDING_PLAN_APPROVAL`
- **Context**: During initial GitHub import migration (prior to native-Rust clarification), a Vite + React scaffold (`package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `metadata.json`, `src/`) was created.
- **Decision**: Quarantined immediately; no further web-app development will occur. Scheduled for removal in `P0-T02` upon approval of `MASTER_PLAN.md`, confirming zero loss of documentation or specs.

## DEC-005: Authoritative Phase Schedule is P0–P8 (`docs/08`)
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: `P0`–`P8` from `docs/08_EXECUTION_PHASES.md` is the authoritative execution schedule. `M0`–`M6` in `docs/12_PREVIOUS_CORE_BLUEPRINT.md` is historical reference only. Optional extensions (`EXT-01`–`EXT-04`) stay in `P8` until V1 core is functional.

## DEC-006: Modular Capture & Configurable Calibration
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: No hardcoded camera model, board dimension, or capture area. V1 supports (1) JPEG/PNG import, (2) USB UVC camera preview/still, (3) Samsung Galaxy M20 original photo transfer via ordinary USB MTP (no UVC assumption, no USB debugging/root), (4) DSLR file/SD import. All calibration parameters are configurable with provisional defaults.

## DEC-007: Upstream Reuse & DXF Strategy
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Audit every candidate upstream repo (`FashionCraft`, `OpenCV`, `opencv-rust`, `kurbo`, `egui`, `dxf-rs`, `ezdxf`, `nokhwa`, `windows-rs`, etc.) for exact SHA, licence, dependencies, and defects before reuse. Prefer reusing stable compatible components; if `FashionCraft`'s DXF module is overly coupled or its documented drill-hole gap introduces risk, build a clean-room lightweight Rust R12 writer in `crates/apparel-dxf`. Validate independently with `ezdxf` and real Optitex PDS 25 imports.
