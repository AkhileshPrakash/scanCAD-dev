# 06 — GUI and CLI Complete Inventory (`scanCAD by Nexvora`)

Verified directly against live source code (`apps/desktop/src/workspace.rs`, `apps/desktop/src/ui_eframe.rs`, `apps/cli/src/main.rs`, `apps/cli/tests/cli_workflows.rs`).

---

## 1. Desktop GUI Inventory (`apps/desktop`, `scancad-desktop`)

- **Framework**: `eframe =0.38.1` / `egui =0.38.1` (feature-gated behind `gui-eframe`; default feature builds a headless banner only).
- **Windows Release Mode**: `#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]` (`BUG-028`).
- **Workspace Tabs**: Multi-project lazy tabs (`workspace.rs`) with independent `CommandHistory` undo/redo and automatic full-res image RAM eviction on tab switch.
- **Operating Modes**: `Guided` (5 steps: `Capture` → `Calibrate` → `Detect` → `Edit` → `Export`) and `Advanced`.
- **Visual Themes**: Dark/Light UI + independent Black / Grey / White CAD canvas background (`ctx.set_zoom_factor`, `BUG-026`).
- **Headless Test Status**: `gui_renders_all_10_screens_headlessly_in_egui` currently **FAILS** (`epaint 0.38.1` panic: `Dropped TexturesDelta with 1 unapplied deltas`). Live X11/Wayland/Windows GPU launch: **NOT_TESTED**.

### All 10 Desktop Screens (`ScreenView` in `apps/desktop/src/workspace.rs`)

| # | Enum Variant | Render Function (`ui_eframe.rs`) | Actual Functionality | Known Gaps |
|---|---|---|---|---|
| 1 | `HomeLibrary` | `render_home` (L861) | Local library root input, scan & search projects, open demo/existing project tab. | Live GUI untested. |
| 2 | `CameraImport` | `render_camera` (L954) | Image file import (JPEG/PNG/PGM), inspection output, Windows MF/WPD and Linux V4L2 device enumeration buttons, Samsung M20 MTP guide & folder import. | **Live UVC camera video preview/capture loop NOT wired** (enumeration only). |
| 3 | `CalibrationWizard` | `render_calibration` (L1189) | Board preset selector, manual pixel↔mm correspondences, planar homography solve, ChArUco/fiducial SVG target export paths. | `checkerboard.rs` (`detect_saddle_corners`, `calibrate_planar_with_k1`, `decode_fiducial_4x4`) NOT wired; ChArUco SVG uses surrogate bits. |
| 4 | `DigitizeSegment` | `render_digitize` (L1329) | Photo input (`PGM`/PNG/JPEG), ROI crop inputs (`x,y,w,h`), auto-polarity toggle, optional 4-fiducial board dimensions (`W×H mm`), invokes `digitize_image_file` / `digitize_grayscale_buffer`. | Live photo UX untested on real smartphone images. |
| 5 | `CadWorkspace` | `render_cad_canvas` (L1676) + `render_right_panel` (L515) | Interactive 2D CAD canvas with 10 tools (`Select`, `Pan`, `Measure`, `TraceContour`, `Freehand`, `EditVertex`, `EditBezier`, `PlaceNotch`, `PlaceDrill`, `PlaceGrain`), V/U notch wings, directed grainline arrows, transform buttons (rotate/mirror/duplicate/unfold), per-edge SA editor, feature confirm/reject/delete, undo/redo (`Ctrl+Z`/`Ctrl+Y`), fit (`F`, focus-guarded). | Grading UI (`apply_grade_spec`) NOT wired; headless render test fails on `TexturesDelta`. |
| 6 | `MeasurementsCompare` | `render_compare` (L2831) | Contour overlay comparison (raw vs edited mm deviation), piece metrics display. | `qc.rs` `evaluate_piece_qc` report NOT wired. |
| 7 | `ExportQcGate` | `render_export` (L2866) + `execute_export` (L2929) | Output folder, export toggles (`AAMA`/`ASTM`/`SVG`/`PDF`/`PNG`/`CSV`/`separate DXF`/`.scancad` ZIP), validation/loss summary, `DRAFT_UNCALIBRATED` gate, atomic file write + DXF self-audit log. | Optitex PDS 25 unverified. |
| 8 | `RecoveryDiagnostics` | `render_recovery` (L3112) | Crash marker check, backup listing/archive tools, local offline diagnostics. | Real USB/external HDD disconnect untested. |
| 9 | `SettingsShortcuts` | `render_settings` (L3169) | UI theme (Dark/Light), independent canvas background (Black/Grey/White), Guided/Advanced toggle, shortcut legend. | Persistence/UX untested in live display. |
| 10 | `About` | `render_about` (L3236) | Displays `scanCAD by Nexvora`, version, Apache-2.0, dynamic OS/arch (`BUG-027`), honest preview/unverified notices. | Legal copyright holder placeholder; no logo asset yet. |

---

## 2. CLI Inventory (`apps/cli/src/main.rs`, binary `scancad`)

**Exact Verified Count: `27` commands** (note: older root docs inaccurately state 14, 21, 23, or 26 — `main.rs` lines 257–682 contain exactly **27** command match arms).

Exit codes (documented at `apps/cli/src/main.rs:3–7`):
- `0`: success
- `1`: invalid arguments / usage / unknown command
- `2`: validation or I/O failure
- `3`: unsupported / feature-gated capability

| # | Exact Command Syntax | Purpose | Input → Output | Category | Test Status |
|---|---|---|---|---|---|
| 1 | `scancad doctor` | Environment & enabled-feature diagnostics | None → stdout text | Inspection / diagnostic | `TESTED_PASS` (`cli_workflows`) |
| 2 | `scancad version` | Print brand lockup and crate version | None → stdout text | Inspection | `TESTED_PASS` (`cli_workflows`) |
| 3 | `scancad check-contrast` | Audit WCAG contrast ratios on Black/Grey/White | None → stdout table | QA / inspection | `TESTED_PASS` (`cli_workflows`) |
| 4 | `scancad inspect-image <path>` | Validate JPEG/PNG header & 40 MP limits | Image file → stdout metadata | Real utility | `NOT_IN_CLI_WORKFLOWS` (unit-tested in `capture`) |
| 5 | `scancad generate-target <out.svg>` | Write provisional fiducial board SVG | Path → SVG file | Target generator | `TESTED_PASS` (`cli_workflows`) |
| 6 | `scancad generate-charuco <out.svg>` | Write ChArUco-layout SVG (**surrogate bits!**) + 100 mm bar | Path → SVG file | Target generator (surrogate) | `TESTED_PASS` (`cli_workflows`) |
| 7 | `scancad demo-export <aama\|astm\|generic> <out>` | Export synthetic 100×200 mm DXF | Dialect + path → `.dxf` | **Demo only** | `TESTED_PASS` (`cli_workflows`) |
| 8 | `scancad demo-svg <out.svg>` | Export synthetic 1:1 mm SVG + 100 mm bar | Path → `.svg` | **Demo only** | `TESTED_PASS` (`cli_workflows`) |
| 9 | `scancad demo-pdf <full\|a4\|a3> <out.pdf>` | Export synthetic 1:1 PDF (full or tiled) | Mode + path → `.pdf` | **Demo only** | `TESTED_PASS` (`cli_workflows`) |
| 10 | `scancad demo-csv <out.csv>` | Export synthetic piece metadata/metrics CSV | Path → `.csv` | **Demo only** | `TESTED_PASS` (`cli_workflows`) |
| 11 | `scancad demo-png <out.png>` | Export synthetic PNG preview raster | Path → `.png` | **Demo only** | `TESTED_PASS` (`cli_workflows`) |
| 12 | `scancad qc-report <md\|json> <out_file>` | Write export QC/loss report for **demo** project | Format + path → `.md`/`.json` | **Demo only** | `TESTED_PASS` (`cli_workflows` json) |
| 13 | `scancad export-separate <dialect> <out_dir>` | Export each **demo** piece as separate DXF | Dialect + dir → `.dxf` files | **Demo only** | `NOT_IN_CLI_WORKFLOWS` (unit-tested in `apparel-dxf`) |
| 14 | `scancad save-load-demo <project_dir>` | Save **demo** project & verify JSON reload | Dir → project folder + stdout | **Demo / self-test** | `NOT_IN_CLI_WORKFLOWS` (codec unit-tested in `project-store`) |
| 15 | `scancad digitize-demo <out.json>` | End-to-end pure-Rust digitization on **synthetic** buffer | Path → `.json` | **Demo / self-test** | `TESTED_PASS` (`cli_workflows`) |
| 16 | `scancad digitize-image <in> <out_dir> [--dialect aama\|astm\|generic] [--mm-per-px <v>] [--correspondences "..."] [--board-mm WxH] [--polarity auto\|dark-on-light\|light-on-dark] [--roi x,y,w,h]` | Decode & digitize real JPEG/PNG/PGM photo to project/DXF/QC | Photo + flags → `out_dir` artifacts | **Real production workflow** | `PREVIOUSLY_TESTED` (Stage 12 `pipeline` E2E tests pass; CLI flag smoke not in `cli_workflows.rs`) |
| 17 | `scancad batch-digitize <in_dir> <out_dir> [--dialect ...] [--mm-per-px <v>] [--polarity ...] [--no-norm]` | Sequential low-RAM batch digitization | Folder → `out_dir` + `batch_summary.json` | **Real production workflow** | `TESTED_PASS` (`cli_workflows` synthetic PGM) |
| 18 | `scancad audit-dxf <file.dxf> [--dialect aama\|astm\|generic] [--json]` | Pure-Rust R12 ASCII DXF structural & scale audit | DXF file → stdout report / exit `0` or `2` | **Real QA tool** | `TESTED_PASS` (`cli_workflows`, valid=0, corrupt=2) |
| 19 | `scancad backup-zip <project_dir> <out.zip>` | Create CRC-32 STORE ZIP / `.scancad` backup | Dir → `.zip`/`.scancad` | Real storage tool | `NOT_IN_CLI_WORKFLOWS` (unit-tested in `project-store`) |
| 20 | `scancad restore-zip <in.zip> <dest_dir>` | Safely extract verified ZIP backup | Archive → dir | Real storage tool | `NOT_IN_CLI_WORKFLOWS` (unit-tested in `project-store`) |
| 21 | `scancad library-scan <root_dir>` | List local projects under storage root | Root dir → stdout list | Real storage tool | `NOT_IN_CLI_WORKFLOWS` (unit-tested in `project-store`) |
| 22 | `scancad sha256 <file>` | Compute FIPS 180-4 SHA-256 hex digest | File → stdout hex | Real utility | `NOT_IN_CLI_WORKFLOWS` (unit-tested in `capture`) |
| 23 | `scancad batch-scan <folder>` | List & validate JPEG/PNG images for batch/MTP | Folder → stdout list | Real utility | `NOT_IN_CLI_WORKFLOWS` (unit-tested in `capture`) |
| 24 | `scancad list-cameras` | Enumerate UVC cameras (Linux V4L2 / Win MF) | None → stdout JSON/list | Real hardware probe | `NOT_TESTED_HW` |
| 25 | `scancad list-mtp-devices` | Enumerate USB MTP phones (Win WPD) | None → stdout JSON/list | Real hardware probe | `NOT_TESTED_HW` |
| 26 | `scancad import-mtp-folder <src> <dest>` | Immutable SHA-256-verified MTP folder copy | Src dir → Dest dir | Real import tool | `TESTED_PASS` (`cli_workflows` synthetic PGM) |
| 27 | `scancad m20-guide` | Print Samsung Galaxy M20 USB MTP guide (no ADB) | None → stdout text | Documentation helper | `TESTED_PASS` (`cli_workflows`) |

### Summary of CLI Command Breakdown
- **Real workflow / utility / hardware / QA commands**: **16** (`doctor`, `version`, `check-contrast`, `inspect-image`, `generate-target`, `generate-charuco`, `digitize-image`, `batch-digitize`, `audit-dxf`, `backup-zip`, `restore-zip`, `library-scan`, `sha256`, `batch-scan`, `list-cameras`, `list-mtp-devices`, `import-mtp-folder`, `m20-guide` = **18** incl. `doctor`/`version`/`check-contrast`/`m20-guide`/`generate-*`).
- **Demo / synthetic self-test commands**: **9** (`demo-export`, `demo-svg`, `demo-pdf`, `demo-csv`, `demo-png`, `qc-report`, `export-separate`, `save-load-demo`, `digitize-demo`).
- **Missing CLI gaps**: No CLI command exposes `apply_grade_spec` (grading/size set) or `evaluate_piece_qc` (piece QC) or live camera frame capture / `detect_saddle_corners` / `calibrate_planar_with_k1`.
