# 08 — Complete Bug and Fix History (`scanCAD by Nexvora`)

Source of truth: `BUGS.md` (32 entries: `BUG-001`–`BUG-032`), `reports/BUG_TRACKER.csv` (30 entries: `BUG-001`–`BUG-030` — **lags behind `BUGS.md` by 2 entries!**), plus **new finding `BUG-033` discovered live in Stage 12 `/tmp/stage12_gui_test.log`**.

---

## 1. Open / Failing Bugs (Discovered Live)

| Bug ID | Severity | Area | Problem | Root Cause / Evidence | Status |
|---|---|---|---|---|---|
| **BUG-033** *(new, not yet in `BUGS.md`)* | **Major** | `apps/desktop` (`ui_eframe.rs`) | `ui_eframe::gui::tests::gui_renders_all_10_screens_headlessly_in_egui` panics on `cargo test -p scancad-desktop --features gui-eframe`. | `/tmp/stage12_gui_test.log`: panicked at `epaint-0.38.1/src/textures.rs:337:9: Dropped TexturesDelta with 1 unapplied deltas. Deltas need to be handled. If you want to drop this intentionally call clear before dropping.` The test drops `_out` returned by `ctx.run_ui(...)` without calling `out.textures_delta.clear()`. | **`OPEN`** (documented only — NOT fixed in this read-only audit) |

## 2. Fixed-but-Unverified Bugs (`FIXED_UNVERIFIED` in `BUGS.md`)

| Bug ID | Severity | Area | Original Problem | Fix Implemented | Files Changed | Unverified Reason |
|---|---|---|---|---|---|---|
| `BUG-021` | Major | `packaging/windows` | `scancad_setup.nsi.template` referenced nonexistent `scancad-cli.exe`, wrote outside `dist/`, lacked overrides/docs/uninstall registry. | Fixed to `scancad.exe`, added `VERSION`/`OUT_DIR`/`TARGET_DIR` overrides, bundled docs, HKLM Uninstall keys preserving user folders. | `packaging/windows/scancad_setup.nsi.template` | Native Windows NSIS compile & install/uninstall runtime `NOT_RUN`. |
| `BUG-022` | Major | `.github/workflows` | `ci.yml` lacked Ubuntu 24.04, pinned toolchain, `gui-eframe`/OpenCV gates, `ezdxf`, smoke tests, checksums, source bundle. | Rewrote `ci.yml` for Ubuntu 22.04/24.04 + Windows x64 MSVC + `dxf-ezdxf-qa` + optional OpenCV probe + source bundle. | `.github/workflows/ci.yml` | No `.git` / GitHub Actions runner in sandbox. |
| `BUG-030` | Major | `scripts/` & `.github/` | NSIS silent `/D=$InstDir` quoted separately (`"/S","/D=$InstDir"`), breaking paths with spaces. | Changed to single unquoted trailing `"/S /D=$InstDir"`. | `scripts/qualify_local.ps1`, `.github/workflows/ci.yml` | Native Windows NSIS silent install `NOT_RUN`. |

## 3. Historical Bugs (`BUG-001` through `BUG-032` from `BUGS.md`)

> **Important Note on Verification Status**: `BUGS.md` labels `BUG-001`–`BUG-020`, `BUG-023`–`BUG-029`, `BUG-031`, and `BUG-032` as `VERIFIED`. On the current post-restart container, pure-Rust unit tests cover them (112/112 pass live), **except** `BUG-024` (`ezdxf 1.4.5` not installed right now) and `BUG-028` (no Windows binary currently on disk).

| Bug ID | Severity | Area | Original Problem | Fix Implemented | Files Changed | Current Status |
|---|---|---|---|---|---|---|
| `BUG-001` | Minor | Branding | Stale draft spelling `Nexvor` in 11 files | Replaced with `Nexvora` | Root docs & specs | `VERIFIED` (`check_branding.sh` live PASS) |
| `BUG-002` | Major | Repo Hygiene | Auto-generated Turn 1 Vite/React scaffold in root | Removed web app source/build files (`DEC-004`) | Root | `VERIFIED` |
| `BUG-003` | Minor | Branding CI | `check_branding.sh` self-matched its regex & test literal | Excluded `check_branding.*`; updated `brand.rs` | `scripts/check_branding.{sh,ps1}`, `crates/pattern-core/src/brand.rs` | `VERIFIED` (live PASS) |
| `BUG-004` | Major | AI Studio Host | Removing `package.json` broke `bun install` | Added zero-dep `package.json` + read-only `scripts/preview_status.mjs` (`DEC-008`) | `package.json`, `scripts/preview_status.mjs` | `VERIFIED` |
| `BUG-005` | Major | `crates/geometry` | `offset.rs:135` called `has_self_intersection` with 1 arg | Updated to `(&result, true)` | `crates/geometry/src/offset.rs` | `VERIFIED` (live 14/14) |
| `BUG-006` | Major | `crates/vision` | `feature_proposals.rs` used `x_mm`/`y_mm` instead of `x`/`y` | Renamed to `x`/`y` | `crates/vision/src/feature_proposals.rs` | `VERIFIED` (live 13/13) |
| `BUG-007` | Major | `apps/desktop` & `cli` | Outdated symbol names (`PreviewPreset`, `android_mtp_import_checklist`, etc.) | Aligned symbols to crate exports | `apps/desktop/src/*`, `apps/cli/src/main.rs` | `VERIFIED` (live build/test) |
| `BUG-008` | Major | `crates/pipeline` | Missing `closed: bool` arg & wrong `&ProjectDirs` arg types | Fixed signatures & wrapped `Result` | `crates/pipeline/src/{digitize,session}.rs` | `VERIFIED` (live 4+4) |
| `BUG-009` | Major | `packaging/linux` | `build_deb.sh` used `scancad-cli`, root output dir, `0700` stage | Fixed to `scancad`, `dist/`, `chmod 0755` | `packaging/linux/build_deb.sh` | `VERIFIED` (source intact; `.deb` not currently in `dist/`) |
| `BUG-010` | Major | `crates/vision` | `otsu_threshold` used strict `>`, picking grey `24` on bimodal `{24,230}` | Tracked plateau and returned midpoint (`127`) | `crates/vision/src/segment.rs` | `VERIFIED` (live 13/13) |
| `BUG-011` | Major | `crates/vision` | `propose_grainline_proposal` clamped `half >= 20 mm`, protruding outside small pieces | Projected span with `0.9 * min(|min_t|,|max_t|)` | `crates/vision/src/feature_proposals.rs` | `VERIFIED` (live 13/13) |
| `BUG-012` | Major | `crates/apparel-dxf` | Dropped `sew_boundary` when role==Cut, omitted `STYLE`/`SIZE`/`MAT`, skipped Z-scale `43` & `CIRCLE` bounds | Emitted `sew_l`, metadata, Z-scale `43==1.0`, `CIRCLE` bounds, QC `block_name_map` | `crates/apparel-dxf/src/{writer,audit,qc_report}.rs` | `VERIFIED` (live 12+1) |
| `BUG-013` | Major | `crates/geometry` | Transforms omitted `raw_contour` & `internal_lines`; unfold left interior features un-mirrored | Updated all 4 transforms + mirrored interior features + `sew_boundary` guard | `crates/geometry/src/transform.rs` | `VERIFIED` (live 14/14) |
| `BUG-014` | Minor | `crates/apparel-dxf` | `svg`/`pdf`/`png_preview` exported rejected grainlines, dropped `sew_boundary`/drills/internals/wings | Filtered rejected grainlines; parity across SVG/PDF/PNG | `crates/apparel-dxf/src/{svg,pdf,png_preview}.rs` | `VERIFIED` (live 12+1) |
| `BUG-015` | Minor | `crates/project-store` | `read_zip_store` lacked dup-entry check, size caps, CD/EOCD validation | Added `HashSet` dup check, 256/128 MiB caps, checked offsets, CD/EOCD check | `crates/project-store/src/archive.rs` | `VERIFIED` (live 12/12) |
| `BUG-016` | Major | `crates/apparel-dxf` | `validation.rs` checked self-intersection only on untessellated cut boundary | Switched to tessellated path + `SEW_SELF_INTERSECTION` + `HOLE_SELF_INTERSECTION` | `crates/apparel-dxf/src/validation.rs` | `VERIFIED` (live 12+1) |
| `BUG-017` | Major | `crates/project-store` | Missing import size cap & symlink guard; `.bak` overwrite risk; disconnect error | Added 256 MiB cap, symlink rejection, non-empty `.bak` guard, `NotFound` msg | `crates/project-store/src/{folder,atomic}.rs` | `VERIFIED` (live 12/12) |
| `BUG-018` | Major | `crates/geometry` | One-sided curve error, no handle clamp, dup vertex tangent bug | Bidirectional error, `max_alpha=3*seg_len`, tangent lookahead | `crates/geometry/src/fit.rs` | `VERIFIED` (live 14/14) |
| `BUG-019` | Minor | `crates/calibration` | Unescaped SVG XML metadata; no dim-photo threshold helper | Added `xml_escape` and `estimate_dark_fiducial_threshold` | `crates/calibration/src/charuco.rs` | `VERIFIED` (live 12/12) |
| `BUG-020` | Minor | `vision` & `desktop` | `trace_moore_contour` capped at `16*(W+H)`; GUI slit notches & no grain arrows | Area-scaled `max_steps`; V/U notch wings + arrowheads + filter | `crates/vision/src/contours.rs`, `apps/desktop/src/ui_eframe.rs` | `VERIFIED` (vision 13/13; GUI live launch `NOT_TESTED`) |
| `BUG-023` | Minor | `rust-toolchain.toml` | Floating `channel = "stable"` | Pinned `channel = "1.100.1"` | `rust-toolchain.toml` | `VERIFIED` (matches live `rustc 1.100.1`) |
| `BUG-024` | Minor | `qa/dxf` | `verify_dxf.py` lacked layer/scale/INSERT/`world_bounds_mm`/`--strict`/`--json`/`--self-test` | Full validator upgrade | `qa/dxf/verify_dxf.py` | `PREVIOUSLY_VERIFIED` (`--self-test` PASS live; `ezdxf` absent) |
| `BUG-025` | Minor | `crates/calibration` | `clippy::useless_vec` in `charuco.rs:779` | Changed to `&[128u8; 64]` | `crates/calibration/src/charuco.rs` | `VERIFIED` (live clippy PASS) |
| `BUG-026` | Major | `apps/desktop` | `ctx.set_pixels_per_point` overrode Windows HiDPI scaling | Replaced with `ctx.set_zoom_factor` | `apps/desktop/src/ui_eframe.rs` | `VERIFIED` (source intact; Windows runtime `NOT_TESTED`) |
| `BUG-027` | Minor | `apps/desktop` | `F` lacked focus guard, missing `Ctrl+Y`, hardcoded `x11 + wayland` | Added focus guard, `Ctrl+Y`, dynamic OS/arch | `apps/desktop/src/ui_eframe.rs` | `VERIFIED` (source intact; live GUI `NOT_TESTED`) |
| `BUG-028` | Minor | `apps/desktop` | Windows release EXE lacked `windows_subsystem = "windows"` | Added `cfg_attr` for Windows release | `apps/desktop/src/main.rs` | `VERIFIED` (source intact; no `.exe` currently on disk) |
| `BUG-029` | Major | `crates/project-store` | Host-dependent path validation missed Windows drive/UNC/DOS names on Unix | OS-independent guards + segment ZIP extract + Windows rename backoff | `crates/project-store/src/{schema,archive,atomic}.rs` | `VERIFIED` (live 12/12) |
| `BUG-031` | Major | `crates/vision` | Small `radius_px=24` box-mean normalizer hollowed large dark pieces (~96 MiB at 12 MP) | Coarse-grid percentile envelope (`<= 4 KiB`) + hole inpainting + dark-mat bypass | `crates/vision/src/illumination.rs` | `VERIFIED` (live 13/13; 14/14 corpus historical) |
| `BUG-032` | Minor | `crates/capture-windows` | Cross-compile C11 MF/WPD headers (`MFGetAttributeSize`, GUIDs) + clippy | Fixed `build.rs`, `win_mf_camera.c`, `win_wpd_mtp.c`, `lib.rs` | `crates/capture-windows/*` | `VERIFIED` (source intact; Linux stub 2/2; Windows runtime `NOT_TESTED`) |
