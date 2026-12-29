# 16 — Architecture Overview (`scanCAD by Nexvora`)

## 1. Design Principles
- **Offline Native Rust**: Single-machine desktop & CLI application, zero network calls, zero telemetry, zero cloud/API subscriptions.
- **Safety Boundary**: `#![forbid(unsafe_code)]` on all 10 pure-Rust crates/apps; isolated `unsafe` C11 FFI only inside `crates/capture-linux/` and `crates/capture-windows/`.
- **Zero-Dependency Core**: Core domain, storage, JSON codec, ZIP archive, calibration math, vision, geometry, SVG, PDF, PNG preview, and DXF writers use **zero** external crates (only `capture` adds `png`/`zune-jpeg`/`zune-core`, and `desktop` optionally adds `eframe`).
- **Explicit Semantics**: No silent scaling, no silent feature dropping, no automatic seam-allowance injection on cut lines, uncalibrated exports explicitly tagged `DRAFT_UNCALIBRATED` without geometry watermarks.
- **Low-Memory Target**: Designed for Intel Core i3 / 8–16 GB RAM integrated-graphics PCs via lazy inactive-tab RAM eviction, coarse-grid illumination normalization (`<= 4 KiB`), bounded decode/archive limits, and sequential batch execution.

## 2. The 12 Cargo Workspace Members

```
                     ┌──────────────────────┐    ┌──────────────────────┐
                     │    apps/desktop      │    │      apps/cli        │
                     │  (eframe 0.38.1 GUI) │    │  (27 subcommands)    │
                     └──────────┬───────────┘    └──────────┬───────────┘
                                │   (cfg target_os)         │
                 ┌──────────────┼───────────────┬───────────┴──────────────┐
                 ▼              ▼               ▼                          ▼
        crates/capture-linux  crates/pipeline  crates/capture-windows   (direct helpers)
         (C11 V4L2 FFI)       (digitize/batch)  (C11 MF + WPD FFI)
                 │              │               │
                 └──────┬───────┼───────┬───────┘
                        ▼       ▼       ▼
             crates/capture  vision  apparel-dxf
             (decode/EXIF/  (Otsu/   (AAMA/ASTM/
              MTP/session)  contours/ Generic/SVG/
                            quality)  PDF/PNG/CSV)
                        │       │       │
                        └───┬───┼───┬───┘
                            ▼   ▼   ▼
                 calibration  geometry  project-store
                 (homography/ (fit/SA/  (folder/ZIP/
                  intrinsics/  smooth/   atomic/JSON/
                  surrogate    xform/    library/
                  ChArUco)     qc+grade) recovery)
                            │   │   │
                            └───┴───┘
                                ▼
                       crates/pattern-core
                   (0 deps: model, units, brand,
                    preferences, validation, undo)
```

| # | Workspace Member | Role | `.rs` Files | Lines | External Deps | `unsafe`? |
|---|---|---|---:|---:|---|---|
| 1 | `crates/pattern-core` | Domain model, units, branding, preferences, WCAG palette, validation, `CommandHistory` | 7 | 1,668 | None | Forbidden |
| 2 | `crates/project-store` | Folder layout, immutable image guard, atomic writes, pure-Rust JSON codec, CRC-32 STORE ZIP, library index, crash recovery, cross-platform path validation | 8 | 2,634 | None | Forbidden |
| 3 | `crates/capture` | `CaptureSource` trait, bounded `CaptureController`, PNG/JPEG/PGM decode, EXIF 1–8, SHA-256, MTP folder import, session SM | 10 | 2,705 | `png`, `zune-jpeg`, `zune-core` | Forbidden |
| 4 | `crates/capture-linux` | Isolated C11 Linux V4L2 ioctl camera FFI (`linux_v4l2.c` 257L) | 2 | 371 | `cc` (build) | **Yes (isolated)** |
| 5 | `crates/capture-windows` | Isolated C11 Windows Media Foundation UVC + WPD MTP FFI (`win_mf_camera.c` 447L, `win_wpd_mtp.c` 200L) | 2 | 477 | `cc` (build) | **Yes (isolated)** |
| 6 | `crates/calibration` | Planar 4-pt & least-squares DLT homography, Brown-Conrady intrinsics, radial `k1`, Hessian saddle corners, **surrogate** ChArUco SVG + custom 8-ID 4×4 fiducial decoder, `opencv-calib` stub | 9 | 1,917 | None | Forbidden |
| 7 | `crates/vision` | Coarse-grid flat-field normalizer, midpoint Otsu, border auto-polarity, 3×3 morphology, `u32` connected components/holes, Moore contour trace, quality checks, feature proposals, `opencv-vision` stub | 7 | 2,197 | None | Forbidden |
| 8 | `crates/geometry` | Measurements, CCW/self-intersection topology, Douglas-Peucker + cubic Bézier fitting, anchor-preserving smoothing, transforms/unfold, explicit per-edge SA offset, `qc.rs` (QC + grading) | 8 | 2,250 | None | Forbidden |
| 9 | `crates/apparel-dxf` | Separate AAMA/ASTM/Generic R12 ASCII DXF writers (provisional shared layer IDs), Bézier tessellation, DXF structural self-audit, SVG, PDF, PNG preview, CSV, QC JSON/MD reports | 13 | 3,410 | None | Forbidden |
| 10 | `crates/pipeline` | End-to-end `digitize_grayscale_buffer`/`digitize_image_file`, `CancelToken`, sequential batch runner, autosave/preferences session coordinator, 14-case corpus & bench example | 9 | 2,686 | `png` (dev) | Forbidden |
| 11 | `apps/cli` | Deterministic `scancad` CLI (27 subcommands, exit codes `0`/`1`/`2`/`3`) | 2 | 1,569 | None (direct) | Forbidden |
| 12 | `apps/desktop` | `scancad-desktop` GUI (`eframe 0.38.1`, 10 screens, 10 canvas tools, lazy multi-tab RAM eviction) | 9 | 4,130 | `eframe` (opt) | Forbidden |

## 3. Data & Processing Pipeline Flow

1. **Ingest**: Local image file (JPEG/PNG/PGM) or immutable SHA-256 MTP folder copy → EXIF 1–8 normalize → BT.601 luma grayscale buffer (bounded dims/RAM).
2. **Preprocess & Segment**: Optional ROI crop → coarse-grid percentile flat-field illumination normalizer → border polarity auto-detect + midpoint Otsu (or adaptive threshold) → 3×3 morphology → `u32` connected components + nested holes → Moore contour trace.
3. **Calibrate**: Manual pixel↔mm correspondences, 4-fiducial dark-centroid auto-detection (`--board-mm WxH`), or `mm-per-px` fallback → planar homography (`Provisional` / `DRAFT_UNCALIBRATED` unless held-out check & metrology pass).
4. **Vectorize & Propose**: Protected corner detection → Douglas-Peucker + cubic Bézier fitting → `Proposed` V-notch/dart/drill/grainline/fold candidates.
5. **Review & Edit**: Operator confirms/rejects/edits vertices, Bézier handles, notches, drills, grainlines, transforms, unfold, explicit per-edge seam allowance (full undo/redo + review invalidation).
6. **Persist & Export**: Atomic sibling-temp writes with non-empty `.bak` guard, pure-Rust JSON (`project.json`), CRC-32 STORE `.scancad`/ZIP archive, R12 ASCII DXF (AAMA/ASTM/Generic) + pure-Rust `audit-dxf` + SVG/PDF/PNG/CSV/QC reports.

## 4. Known Architectural Integration Gaps
- `crates/capture-linux` and `crates/capture-windows` expose full camera capture structs, **but** `apps/desktop` and `apps/cli` only call device *enumeration* functions (`list_*_cameras` / `list_windows_mtp_devices`).
- `crates/calibration/src/checkerboard.rs` and `crates/geometry/src/qc.rs` are isolated inside library crates (unit-tested, **not** wired to GUI/CLI/pipeline).
- `crates/calibration/src/charuco.rs` uses a deterministic visual surrogate pattern instead of real OpenCV ArUco dictionary bitcodes.
- `crates/apparel-dxf/src/{aama,astm}.rs` currently share identical layer IDs (`1/4/7/8/13/14/19`); confirm exact dialect differences against licensed Optitex PDS 25 before production.
