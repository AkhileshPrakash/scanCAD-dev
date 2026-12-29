# TEAM_ROLES.md — scanCAD by Nexvora

**Execution Model**: Honest **sequential single-agent role execution** inside Google AI Studio (separate autonomous multi-agent workers are NOT active in this environment; each work package is executed cleanly under one assigned role to prevent conflicting edits).

| # | Engineering Role | Primary Scope & Owned Paths | Current Assignment |
|---|---|---|---|
| R01 | Project Manager | Scope, schedule, deadline, blockers, tracking docs (`STATUS.md`, `TASKS.md`, `DEADLINE_STATUS.md`, `WORK_LOG.md`, `MODULE_STATUS.md`) | Active — P0–P7 coordination |
| R02 | Software Architect & Rust Lead Developer | Workspace architecture, `crates/pattern-core`, `crates/pipeline`, cross-crate contracts | Active — core model, preferences, shortcuts, commands |
| R03 | UI/UX Designer & Native Desktop Developer | `apps/desktop` (`eframe`/`egui` UI, Dark/Light themes, Black/White/Grey canvas, contrast checks, Guided/Advanced modes, lazy tabs) | Active — V1 workspace & contrast audit |
| R04 | Camera & Hardware Integration Engineer | `crates/capture` (MTP/file import, UVC `480p`/`720p`/`1080p`, native still, auto-reconnect, timer, stability trigger, batch) | Active — V1 capture & state machines |
| R05 | Computer Vision & Calibration Engineer | `crates/calibration`, `crates/vision` (intrinsic lens profiles, planar registration, image quality checks, multi-piece + holes + feature proposals) | Active — V1 calibration & quality gate |
| R06 | Textile CAD & Geometry Engineer | `crates/geometry` (curves, smoothing, rotate/align/mirror/duplicate, half↔full unfold, per-edge SA, corner/intersection checks, overlay diff) | Active — V1 geometry & SA engine |
| R07 | DXF-AAMA/ASTM & Optitex Integration Engineer | `crates/apparel-dxf` (DXF-AAMA, DXF-ASTM, Generic DXF, SVG, PDF 1:1 full/tiled + 100 mm bar, JSON, CSV, PNG, `DRAFT_UNCALIBRATED` gating) | Active — complete export suite & P1 samples |
| R08 | Storage, Memory & Performance Engineer | `crates/project-store` (folder structure, relative paths, atomic writes, backup retention, ZIP/`.scancad` archive, library search, lazy RAM eviction) | Active — storage & memory bounds |
| R09 | Quality Assurance & Regression Testing Engineer | Rust unit/integration tests, synthetic fixtures, `qa/dxf/`, `qa/manual/`, contrast verification, Codex QA handoff | Active — feature-specific tests & honest `NOT_RUN` gates |
| R10 | Integration & Bug-Fixing Engineer | `apps/cli`, cross-crate wiring, `INTEGRATION_REPORT.md`, `BUGS.md` fixes & regression checks | Active — CLI/GUI parity & integration review |
| R11 | Build, Packaging & Release Engineer | `scripts/`, `packaging/{windows,linux}/`, `.github/workflows/ci.yml`, `RELEASE_GATE.md`, Antigravity build handoff | Queued — Saturday stabilization |
| R12 | Technical Documentation & Handoff Engineer | `README.md`, `HANDOFF.md`, `CHANGELOG.md`, `NEXT_ACTION.md`, operator manuals, `scanCAD-dev` sync instructions | Ongoing — updated every checkpoint |
