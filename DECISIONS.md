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

## DEC-008: Zero-Dependency Container Harness Shim (`package.json` + `scripts/preview_status.mjs`)
- **Date**: 2026-12-23
- **Status**: `APPROVED_INFRA_SHIM`
- **Context**: Removing `package.json` completely caused AI Studio's preview host to fail with `bun install failed: exit status 1`.
- **Decision**: Keep a minimal zero-dependency `package.json` (`dependencies: {}`, `devDependencies: {}`) plus `scripts/preview_status.mjs` using only Node.js built-ins (`http`, `fs`, `path`) to serve **read-only** repository handoff Markdown files on port 3000. Explicitly NOT part of the native Rust desktop application, build, or release installers. Zero React, Vite, Tailwind, Firebase, or browser-CAD code reintroduced.

## DEC-009: `scanCAD-dev` Development Repository Workflow
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Ongoing development and reviewed checkpoints target **`scanCAD-dev`**. The official **`scanCAD`** repository remains protected from destructive synchronization. Never claim a push succeeded without verification.

## DEC-010: Desktop UI Themes, Independent Canvas Backgrounds & Lazy Multi-Project Tabs
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Dark UI default + Light toggle; **independent Black / White / Grey CAD workspace background**; Guided mode + Advanced mode; dockable/resizable/collapsible panels; customizable keyboard shortcuts; full-screen editing workspace; persistent session preferences; **multi-project tabs with independent undo/redo & autosave and lazy-loading (evicting inactive full-res buffers from RAM)**. Verify accessible contrast for every geometry color across Black, Grey, and White backgrounds.

## DEC-011: V1 Camera Preview, Quality Checks & Priority Order
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Implement priority order: (1) full-res image import (phone MTP/DSLR/local), (2) UVC camera preview (`480p`/`720p`/`1080p` + low-resource mode, native max-res still, auto-reconnect, live marker/guide/boundary overlays), (3) calibration & quality checks (blur, movement, lighting/exposure, shadow/reflection, markers, clipping/overlap, sampling suitability), (4) stability-gated auto-capture (manual override labeled unverified), (5) batch capture. Never digitize from reduced-resolution preview frames.

## DEC-012: Complete V1 Textile Digitizing & Explicit Per-Edge Seam Allowance
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Include multi-piece detection, straight/curved/perimeter/area measurements, overlay comparison, manual point/Bézier editing, notches/drills/grainlines/fold lines/darts/internal paths, corner/notch-preserving smoothing, rotate/align/mirror/duplicate, fold-confirmed half↔full conversion, metadata (name/size/fabric/qty/L-R), **per-edge seam allowance** (never auto-added to cut lines without explicit confirmation), closed/duplicate/self-intersection checks, raw-vs-edited comparison, QC reports, and local pattern library. Multi-photo stitching remains deferred to `P8` (`EXT-03`).

## DEC-013: Full V1 Export Suite & Non-Destructive `DRAFT_UNCALIBRATED` Policy
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: V1 exports `DXF-AAMA` (primary Optitex PDS 25), `DXF-ASTM`, `Generic DXF`, `SVG` (1:1), `PDF` (1:1 full & tiled for A4/A3/plotter with **100 mm reference scale bar**), `JSON`, `CSV`, and `PNG` (optional annotations). Support individual/selected/all pieces, separate & combined multi-piece DXF, mm internal with mm/cm/inch display/export units, and pre-export loss reports. Uncalibrated exports are permitted **only** labeled `DRAFT_UNCALIBRATED` (geometry untouched, zero watermark curves); `PRODUCTION_CANDIDATE` export is blocked until calibration, validation, and review pass.

## DEC-014: Folder-Based Project Storage, Archives & Deployment Targets
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Folder structure: `project.json`, `images/`, `calibration/`, `patterns/`, `exports/`, `reports/`, `backups/` with relative paths, immutable originals, SSD/external HDD/USB support, atomic saves, crash recovery, configurable backup frequency/retention, ZIP backup/restore, optional `.scancad` archive, and local search library with thumbnails. Deploy Windows `setup.exe` + portable ZIP and Ubuntu `.deb` + portable `tar.gz` (AppImage evaluated via testing); clean uninstall preserves user projects.

## DEC-015: Target Deadline (26 Dec 2026, 11:59 PM IST) & Honest Verification
- **Date**: 2026-12-23
- **Status**: `APPROVED`
- **Decision**: Target completion for V1 source, tests, docs, and release prep is **Saturday, 26 December 2026, 11:59 PM IST**, executing continuously via sequential specialized roles. Never sacrifice accuracy or honesty to claim completion; mark container-impossible native/HW/Optitex checks `NOT_RUN` with exact Antigravity/Codex handoff procedures.

