# 05 — Complete Feature Inventory (`scanCAD by Nexvora`)

Status legend:
- `TESTED_PASS` — verified in current Stage 12 live tests (synthetic/unit/integration)
- `PREVIOUSLY_TESTED` — recorded in historical repo docs, not re-run post-restart
- `PARTIAL_UNWIRED` — implemented in library crate, not yet exposed in GUI/CLI
- `FAILING_TEST` — implemented, currently has a failing test
- `STUB_OR_SURROGATE` — contract/surrogate only (not standards-compatible / no native backend)
- `NOT_TESTED_HW` — requires physical hardware, OS GUI, or licensed Optitex PDS 25

---

## 1. Image Processing

| Feature | Exact Source Location(s) | Status | Notes |
|---|---|---|---|
| PNG decode (pure Rust, `png 0.18.1`) | `crates/capture/src/decode.rs` | `TESTED_PASS` | BT.601 luma, bounded max dims/RAM (`MAX_DECODE_DIMENSION_PX`, `MAX_DECODE_MEMORY_BYTES`). |
| JPEG decode (pure Rust, `zune-jpeg 0.5.19`) | `crates/capture/src/decode.rs` | `TESTED_PASS` | Bounded decode; real smartphone corpus `NOT_TESTED_HW`. |
| PGM `P5`/`P2` decode | `crates/capture/src/decode.rs`, `apps/desktop/src/ui_eframe.rs` (`parse_pgm`) | `TESTED_PASS` | Used across CLI batch, corpus, and GUI tests. |
| EXIF Orientation 1–8 parsing & normalization | `crates/capture/src/exif.rs`, `crates/capture/src/decode.rs` | `TESTED_PASS` | Supports JPEG & PNG EXIF orientation; E2E `exif_orient6_jpg` in corpus. |
| Illumination normalization (flat-field) | `crates/vision/src/illumination.rs` (`normalize_flat_field`) | `TESTED_PASS` | Coarse-grid percentile background envelope (`<= 4 KiB` work mem, `BUG-031` fix) with dark-mat bypass. |
| Global & adaptive thresholding | `crates/vision/src/segment.rs` (`otsu_threshold`, `threshold_mask`, `adaptive_threshold_mask`) | `TESTED_PASS` | Midpoint Otsu plateau (`BUG-010`). |
| Auto polarity detection | `crates/vision/src/segment.rs` (`detect_polarity_from_borders`) | `TESTED_PASS` | Distinguishes `DarkOnLight` vs `LightOnDark` from border median. |
| Morphological operations | `crates/vision/src/segment.rs` (`morph_erode_3x3`, `morph_dilate_3x3`, `morph_open_3x3`, `morph_close_3x3`) | `TESTED_PASS` | Pure-Rust 3×3 binary ops. |
| Connected components & hole hierarchy | `crates/vision/src/contours.rs` (`label_connected_components_u32`) | `TESTED_PASS` | `u32` union-find + bbox-scoped nested hole extraction. |
| Contour tracing (Moore neighborhood) | `crates/vision/src/contours.rs` | `TESTED_PASS` | Area-scaled bounded `max_steps` (`BUG-020`). |
| Pattern segmentation & ROI crop | `crates/pipeline/src/digitize.rs` (`RoiRectPx`, `digitize_grayscale_buffer`) | `TESTED_PASS` | Also exposed in CLI `--roi` & GUI `DigitizeSegment`. |
| Noise removal & quality checks | `crates/vision/src/quality_checks.rs` (`laplacian_variance`, `frame_motion_mad`, `exposure_stats`, `touches_border`, `evaluate_image_quality`) | `TESTED_PASS` | Synthetic threshold checks; real M20 photo thresholds `NOT_TESTED_HW`. |
| Feature proposals (V-notch, dart, drill, grainline, fold) | `crates/vision/src/feature_proposals.rs` | `TESTED_PASS` | All emitted as `Proposed` requiring operator confirmation; real-paper false-positive rate `NOT_TESTED_HW`. |
| OpenCV vision adapter | `crates/vision/src/opencv_adapter.rs` | `STUB_OR_SURROGATE` | Capability descriptor behind `opencv-vision` gate; zero native OpenCV C++ linking. |

---

## 2. Camera and Connectivity

| Feature | Exact Source Location(s) | Status | Notes |
|---|---|---|---|
| Capture trait & bounded controller | `crates/capture/src/device.rs` (`CaptureSource`, `CaptureController`, `CameraMode`) | `TESTED_PASS` | `MAX_CAPTURE_FRAME_BYTES`, cancel flag, mock contract tests (19/19). |
| Preview/still policy & stability gate | `crates/capture/src/session.rs` (`PreviewResolution`, `StabilityGate`, `ConnectionState`) | `TESTED_PASS` | `480p`/`720p`/`1080p` preview separated from native still; reconnect backoff. |
| Windows Media Foundation UVC camera | `crates/capture-windows/csrc/win_mf_camera.c`, `crates/capture-windows/src/lib.rs`, `crates/capture/src/backend_windows.rs` | `PARTIAL_UNWIRED` / `NOT_TESTED_HW` | Enumeration (`list_windows_uvc_cameras`) wired to CLI/GUI; `WindowsMediaFoundationCamera` live frame streaming NOT wired into GUI loop. Historical `gnullvm` clippy pass; live Windows `NOT_TESTED_HW`. |
| Linux V4L2 camera | `crates/capture-linux/csrc/linux_v4l2.c`, `crates/capture-linux/src/lib.rs`, `crates/capture/src/backend_linux.rs` | `PARTIAL_UNWIRED` / `NOT_TESTED_HW` | `list_linux_v4l2_cameras` wired to CLI/GUI; `LinuxV4l2Camera` live preview/still streaming NOT wired into GUI loop. Live V4L2 unit/parser tests pass (4/4); hardware camera `NOT_TESTED_HW`. |
| USB camera preview (live GUI) | `apps/desktop/src/ui_eframe.rs` (`render_camera`), `apps/desktop/src/camera.rs` | `PARTIAL_UNWIRED` | Shows probe/device list & folder/file import controls; live video texture stream from V4L2/MF not wired. |
| Samsung Galaxy M20 MTP (no ADB/root) | `crates/capture/src/mtp.rs` (`samsung_m20_mtp_guide`, `import_folder_immutably`), `crates/capture-windows/csrc/win_wpd_mtp.c` | `TESTED_PASS` (folder import) / `NOT_TESTED_HW` (USB WPD) | SHA-256 immutable folder importer works cross-platform; Windows WPD device discovery `NOT_TESTED_HW`. |
| Connection recovery / backoff | `crates/capture/src/session.rs` (`ConnectionState`) | `TESTED_PASS` (state machine) / `NOT_TESTED_HW` | Unplug/replug on physical USB bus not tested. |

---

## 3. Calibration

| Feature | Exact Source Location(s) | Status | Notes |
|---|---|---|---|
| Planar 4-point homography & 3×3 inversion | `crates/calibration/src/homography.rs` | `TESTED_PASS` | Exact solver + residual evaluation. |
| Multi-point (4+) normalized DLT least-squares homography | `crates/calibration/src/charuco.rs` (`solve_homography_least_squares`, `solve_homography_from_four_fiducials`, `order_quad_tl_tr_br_bl`) | `TESTED_PASS` | Tested with warped 4-fiducial E2E (`photo_digitize_e2e.rs`). |
| Dark fiducial centroid detection & adaptive threshold | `crates/calibration/src/charuco.rs` (`detect_dark_fiducial_centroids`, `estimate_dark_fiducial_threshold`) | `TESTED_PASS` | Pure-Rust blob/centroid detector (not OpenCV ArUco). |
| Checkerboard inner saddle-corner detector | `crates/calibration/src/checkerboard.rs` (`detect_saddle_corners`) | `PARTIAL_UNWIRED` | Pure-Rust negative Hessian determinant + 3×3 box smooth + greedy NMS; unit-tested (12/12 crate total), **not wired into GUI/CLI/pipeline**. |
| Custom 4×4 fiducial decoder | `crates/calibration/src/checkerboard.rs` (`decode_fiducial_4x4`) | `PARTIAL_UNWIRED` / `STUB_OR_SURROGATE` | **Custom 8-ID 4×4 bit-grid decoder — NOT OpenCV `DICT_4X4_50`/`DICT_6X6_250`!** |
| ChArUco board SVG generator | `crates/calibration/src/charuco.rs` (`generate_charuco_board_svg`) | `STUB_OR_SURROGATE` | **IMPORTANT**: `marker_bit()` uses a deterministic LCG visual surrogate pattern (`id * 1103515245 + 12345`), NOT standards-compatible OpenCV ArUco bitcodes. XML-escaped (`BUG-019`). Includes 100.0 mm check bar. |
| Standards-compatible ArUco / ChArUco detection | `crates/calibration/src/opencv_adapter.rs` | `STUB_OR_SURROGATE` | Capability descriptor behind `opencv-calib` gate; **OpenCV NOT linked or compiled**. |
| Radial distortion (`k1`) & Brown-Conrady lens model | `crates/calibration/src/intrinsics.rs`, `crates/calibration/src/checkerboard.rs` (`calibrate_planar_with_k1`) | `PARTIAL_UNWIRED` | Math implemented & unit-tested; `calibrate_planar_with_k1` not wired into GUI/CLI/pipeline. |
| Drift check & calibration confidence | `crates/calibration/src/checkerboard.rs` (`check_measurement_drift`), `crates/calibration/src/intrinsics.rs` | `PARTIAL_UNWIRED` | Unit-tested in library; physical station drift untested. |
| Unit conversion & calibration profiles | `crates/pattern-core/src/units.rs` (`Mm`, `DisplayUnit`), `crates/calibration/src/profile.rs`, `crates/calibration/src/targets.rs` | `TESTED_PASS` | Internal mm with mm/cm/inch conversion. |

---

## 4. CAD Editor (`apps/desktop/src/ui_eframe.rs` + `crates/geometry` + `crates/pattern-core`)

| Feature | Exact Source Location(s) | Status | Notes |
|---|---|---|---|
| Canvas tools (10 modes) | `apps/desktop/src/ui_eframe.rs` (`CanvasTool`: `Select`, `Pan`, `Measure`, `TraceContour`, `Freehand`, `EditVertex`, `EditBezier`, `PlaceNotch`, `PlaceDrill`, `PlaceGrain`) | `FAILING_TEST` / `NOT_TESTED_HW` | Implemented in `render_cad_canvas` (L1676–2830); headless render test fails on `epaint 0.38.1` `TexturesDelta` drop; no live GUI test. |
| Undo / redo command stack | `crates/pattern-core/src/commands.rs` (`CommandHistory`, `EditCommand`), `apps/desktop/src/ui_eframe.rs` | `TESTED_PASS` | `gui_transforms_use_undo_redo_and_invalidate_review` PASS; `Ctrl+Y` redo (`BUG-027`). |
| Notches (`V`/`U` wings), drill holes, grainlines | `apps/desktop/src/ui_eframe.rs`, `crates/pattern-core/src/model.rs` | `TESTED_PASS` (logic) / `NOT_TESTED_HW` (live visual) | `BUG-020` wings/arrowheads + `show_proposed_features` toggle. |
| Seam allowance (explicit per-edge) | `crates/geometry/src/offset.rs` (`compute_per_edge_offset_polygon`), `apps/desktop/src/properties.rs` | `TESTED_PASS` | Never auto-added silently; `explicit_offset_not_enabled` guard for unconfirmed generic offset. |
| Rotate, mirror, duplicate, unfold half-pattern | `crates/geometry/src/transform.rs`, `apps/desktop/src/ui_eframe.rs` (`transform_active_piece`) | `TESTED_PASS` | `BUG-013` preserves `raw_contour` & `internal_lines`; guards existing `sew_boundary` on unfold. |
| Batch digitization | `crates/pipeline/src/batch.rs`, `apps/cli/src/main.rs` (`batch-digitize`) | `TESTED_PASS` | CLI workflow tested on synthetic PGM (`cli_workflows.rs`). |
| Cursor-anchored zoom & snap | `apps/desktop/src/canvas.rs` (`zoom_at_cursor`, `maybe_snap`) | `TESTED_PASS` | Unit test passes. |

---

## 5. Garment Engineering (`crates/geometry`)

| Feature | Exact Source Location(s) | Status | Notes |
|---|---|---|---|
| Geometry math (signed area, perimeter, bbox, projection, arc length) | `crates/geometry/src/measurement.rs` | `TESTED_PASS` | Exact mm calculations + curved `ContourPath` length. |
| Topology checks (CCW winding, self-intersection) | `crates/geometry/src/topology.rs` | `TESTED_PASS` | Used by `validation.rs` and `offset.rs`. |
| Simplification & cubic Bézier curve fitting | `crates/geometry/src/fit.rs` (`simplify_polyline_mm`, `fit_contour_with_protected_anchors`) | `TESTED_PASS` | Douglas-Peucker + bidirectional error + overshoot clamp (`BUG-018`). |
| Corner-preserving smoothing & Bézier eval | `crates/geometry/src/smooth.rs` | `TESTED_PASS` | Preserves protected corner/notch anchors. |
| Pattern validation | `crates/pattern-core/src/validation.rs`, `crates/apparel-dxf/src/validation.rs` | `TESTED_PASS` | Checks cut/sew/hole self-intersections (`BUG-016`), duplicates, folds, SA, features. |
| Piece QC evaluation | `crates/geometry/src/qc.rs` (`evaluate_piece_qc`, `audit_contour_segments`) | `PARTIAL_UNWIRED` | Implemented & unit-tested (14/14 crate total), **not yet wired into CLI/GUI**. |
| Pattern grading & size sets | `crates/geometry/src/qc.rs` (`GradePointRule`, `SizeGradeSpec`, `apply_grade_spec`) | `PARTIAL_UNWIRED` | Implemented & unit-tested (`qc.rs:26,481`), **not yet wired into CLI or GUI**. |
| Measurement reports (CSV/QC JSON/MD) | `crates/apparel-dxf/src/csv_export.rs`, `crates/apparel-dxf/src/qc_report.rs` | `TESTED_PASS` | Exported by CLI & GUI `execute_export`. |

---

## 6. Export Engine (`crates/apparel-dxf`)

| Format | Exact Source Location(s) | Status | Notes |
|---|---|---|---|
| DXF-AAMA (R12 ASCII) | `crates/apparel-dxf/src/aama.rs`, `writer.rs`, `tessellate.rs` | `TESTED_PASS` (pure-Rust) / `NOT_TESTED_HW` (Optitex) | Layer IDs `1/4/7/8/13/14/19` provisional & **identical to ASTM**; `PROFILE_ID = AAMA-R12-DRAFT-1`. |
| DXF-ASTM (R12 ASCII) | `crates/apparel-dxf/src/astm.rs`, `writer.rs`, `tessellate.rs` | `TESTED_PASS` (pure-Rust) / `NOT_TESTED_HW` (Optitex) | Layer IDs `1/4/7/8/13/14/19` provisional; `PROFILE_ID = ASTM-R12-DRAFT-1`. |
| Generic DXF (R12 ASCII) | `crates/apparel-dxf/src/writer.rs` | `TESTED_PASS` (pure-Rust) | Draft R12 ASCII; `ezdxf 1.4.5` previously passed (not re-run post-restart). |
| DXF structural self-audit | `crates/apparel-dxf/src/audit.rs` (`audit_dxf_ascii`) | `TESTED_PASS` | Validates group codes, sections, blocks, inserts, XYZ scale=1.0, `CIRCLE` bounds, `sew_polyline_count`. |
| SVG (1:1 mm + 100 mm bar) | `crates/apparel-dxf/src/svg.rs` | `TESTED_PASS` | Includes `sew_boundary`, V/U notch wings, filters rejected grainlines (`BUG-014`). |
| PDF (1:1 full / tiled A4 / tiled A3 + 100 mm bar) | `crates/apparel-dxf/src/pdf.rs` | `TESTED_PASS` | Pure-Rust PDF writer; includes drills, internals, V/U notch wings, `sew_boundary` (`BUG-014`). |
| PNG preview | `crates/apparel-dxf/src/png_preview.rs` | `TESTED_PASS` | Pure-Rust rasterizer; includes drills, internals, `sew_boundary` (`BUG-014`). |
| CSV measurement report | `crates/apparel-dxf/src/csv_export.rs` | `TESTED_PASS` | Metadata & piece measurements CSV. |
| JSON project interchange | `crates/project-store/src/json_codec.rs` | `TESTED_PASS` | Zero-dep pure-Rust recursive-descent JSON codec (`1,404` lines). |
| ZIP / `.scancad` backup archive | `crates/project-store/src/archive.rs` | `TESTED_PASS` | CRC-32 IEEE STORE ZIP (no DEFLATE compression yet), hardened CD/EOCD/duplicate/size-cap/path-traversal checks (`BUG-015`, `BUG-029`). |

---

## 7. Desktop Shell, Storage, Recovery, Settings & Errors

| Feature | Exact Source Location(s) | Status | Notes |
|---|---|---|---|
| Multi-project lazy tabs & RAM eviction | `apps/desktop/src/workspace.rs` | `TESTED_PASS` | Evicts inactive `active_full_res_bytes` (`switching_tabs_evicts_inactive_full_res_buffers`). |
| Folder layout & immutable import guard | `crates/project-store/src/folder.rs` | `TESTED_PASS` | `project.json`, `images/`, `calibration/`, `patterns/`, `exports/`, `reports/`, `backups/`; 256 MiB cap; symlink guard (`BUG-017`). |
| Atomic writes, `.bak`, crash recovery | `crates/project-store/src/atomic.rs`, `recovery.rs` | `TESTED_PASS` | Non-empty `.bak` guard, Windows `PermissionDenied` rename backoff (`BUG-029`), revision retention, crash temp detection. |
| Cross-platform path safety | `crates/project-store/src/schema.rs` | `TESTED_PASS` | Blocks drive letters, UNC, backslash `..`, DOS reserved names on all OSes (`BUG-029`). |
| Local library search | `crates/project-store/src/library.rs` | `TESTED_PASS` | Lightweight index & filter. |
| Themes, canvas bg, Guided/Advanced, shortcuts | `crates/pattern-core/src/preferences.rs` | `TESTED_PASS` | Dark/Light UI, independent Black/Grey/White canvas, WCAG contrast (`min >= 4.09:1`, ruler `>= 4.5:1`). |
| Error handling & cancellation | `crates/pipeline/src/jobs.rs` (`CancelToken`), `apps/cli/src/main.rs` (exit codes `0`/`1`/`2`/`3`) | `TESTED_PASS` | Explicit errors, no silent scaling/dropping; `DRAFT_UNCALIBRATED` non-destructive export labeling. |
