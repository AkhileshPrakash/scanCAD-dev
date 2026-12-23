# HANDOFF.md — Self-Contained AI Agent Resumption Guide

Any new AI coding agent (Google AI Studio, Antigravity, Codex, or human developer) resuming `scanCAD by Nexvora` from `https://github.com/AkhileshPrakash/scanCAD` should read files in this exact order before editing anything:

1. `STATUS.md` — current phase, implemented crates, blockers, and unverified status.
2. `NEXT_ACTION.md` — exact local verification commands and next executable task.
3. `DECISIONS.md` — locked owner decisions (`Nexvora`, Apache 2.0, native Rust, `P0`–`P8`, modular capture, configurable calibration).
4. `MASTER_PLAN.md` — architecture, crate dependency graph, module IDs, acceptance gates, and upstream audit matrix.
5. `TASKS.md` & `BUGS.md` — task dependencies and defect history.
6. `BUILD_STATUS.md`, `TEST_RESULTS.json`, `UPSTREAM_LOCK.json`, `RELEASE_GATE.md` — real observed evidence only.
7. `AGENTS.md`, `BRANDING.md`, `docs/01`–`12` — complete product specification.

## Non-Negotiable Rules
- Product name **`scanCAD`**, developer/publisher **`Nexvora`**, lockup **`scanCAD by Nexvora`**.
- Logo will be supplied later; text-only fallback only (`assets/branding/README.md`).
- Native Rust (`eframe`/`egui` + audited `opencv-rust` + `kurbo`) is the ONLY deliverable product. Do NOT introduce React/Vite/Electron/browser substitutes.
- Never fabricate crate versions, commit SHAs, compiler outputs, test passes, driver compatibility, or Optitex import results.
- Never commit secrets, credentials, or private factory photos (repository is currently public).
- Never claim a GitHub push succeeded unless verified.

## Current Checkpoint Summary
- **Date**: 2026-12-23
- **State**: `P0` native Rust workspace skeleton and initial pure-Rust core crates (`pattern-core`, `project-store`, `capture`, `calibration`, `vision`, `geometry`, `apparel-dxf`, `pipeline`, `apps/cli`, `apps/desktop`) implemented with zero fabricated external crate versions. Turn 1 web preview scaffold removed (`BUG-002`).
- **Verified in container**: `scripts/check_branding.sh` (`PASS`), `python3 -m py_compile qa/dxf/verify_dxf.py` (`PASS`), TOML/JSON parsing (`PASS`).
- **NOT_RUN in container**: ALL `cargo` commands (`rustc`/`cargo` absent), OpenCV, UVC camera capture, `ezdxf` audit, Optitex PDS 25 import, physical metrology, and remote GitHub push.
