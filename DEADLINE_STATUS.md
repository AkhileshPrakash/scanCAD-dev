# DEADLINE_STATUS.md — scanCAD by Nexvora

- **Approved Target Deadline**: **Saturday, 26 December 2026, at 11:59 PM IST** (`2026-12-26T23:59:00+05:30`)
- **Current Checkpoint Date**: Wednesday, 23 December 2026 (ahead of Thursday/Friday source milestones!)
- **Repository Target**: `scanCAD-dev` (protecting official `scanCAD`)
- **Rust Source Inventory**: **59 `.rs` files** across 10 workspace members (`# ![forbid(unsafe_code)]`, zero fabricated external crate pins).

## Schedule Tracking (Mapped Directly to Real Requirements — Zero Fabricated Percentages)

| Day Window | Planned Scope | Current Source Status | Container Checks | Native / HW / Optitex |
|---|---|---|---|---|
| Wed Night (23 Dec) | `P0` complete: roles, tracking docs, `scanCAD-dev` governance, pure-Rust foundation | `IMPLEMENTED` | `PASS` (branding, TOML, bash, Python, preview shim) | `NOT_RUN` (no `rustc`) |
| Thu (24 Dec) | `P1`–`P3`: capture/MTP/UVC/quality, calibration/intrinsics/scale checks, multi-piece vision, geometry/smooth/unfold/per-edge SA/overlay diff, early AAMA/ASTM refs | Core pure-Rust logic `IMPLEMENTED`; OpenCV C++ feature adapters still pending local pin | `PASS` (delimiters, WCAG `min 4.09:1`, zero `Astmm`) | `NOT_RUN` (no `rustc`/OpenCV/HW) |
| Fri (25 Dec) | `P4`–`P5`: DXF/SVG/PDF(full+tiled+100mm)/CSV/PNG, folder storage/ZIP/`.scancad`/library/recovery, CLI 14 cmds, Desktop lazy multi-tab state/canvas/export state | Export suite, storage, CLI, desktop state `IMPLEMENTED`; `eframe`/`egui` widget rendering layer pending local crate pin | `PASS` (delimiters, preview server `/health`) | `NOT_RUN` (no `rustc`/`eframe`/Optitex) |
| Sat (26 Dec) | `P6`–`P7`: regression tests, packaging (`setup.exe` NSIS template, Ubuntu `.deb` script), docs, Antigravity & Codex QA handoffs | Packaging templates & `qa/HANDOFF_ANTIGRAVITY_CODEX.md` `IMPLEMENTED` | `PASS` (`bash -n`, `py_compile`) | `NOT_RUN` (requires local Windows/Ubuntu hosts) |

## Exact Unfinished Items Requiring Local Network / Hardware / Owner Action
1. Native `cargo fmt / clippy / test / build` execution on Ubuntu/Windows (Antigravity).
2. Local upstream crate audit & `UPSTREAM_LOCK.json` pinning for `serde`, `serde_json`, `kurbo`, `opencv`, `eframe`/`egui`, `rfd` (enables live widget rendering, OpenCV ChArUco/contour hierarchy, V4L2/MSMF camera streaming, and full `serde` project reload).
3. Python `ezdxf` audit & licensed **Optitex PDS 25** import testing (`qa/manual/OPTITEX_PDS25_WORKSHEET.md`).
4. Physical metrology & Intel i3 RAM/speed benchmarks (`qa/manual/PHYSICAL_METROLOGY_WORKSHEET.md`).
5. Owner confirmations: exact `scanCAD-dev` GitHub URL, legal copyright holder (`Q-01`), official logo (`Q-02`).
