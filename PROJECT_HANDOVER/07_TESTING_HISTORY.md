# 07 — Testing and QA History (`scanCAD by Nexvora`)

**Strict Distinction**: Historical test reports recorded in repo docs (`2026-12-23`/`2026-12-24`) are separated clearly from live tests executed in the current recovered workspace (`2026-12-28 UTC`). **`#[test]` source markers are NOT counted as executed tests.**

---

## 1. Live Executed Tests on Current Recovered Workspace (`2026-12-28 UTC`)

Environment: Linux x86_64 sandbox container (`rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`, `rustfmt 1.11.0-stable`, `clippy 0.1.100`, `gcc 12.2.0`, `python3 3.11.2`, `dpkg-deb 1.21.23`, no `ezdxf`, no `xz`, no `makensis`, no `wine`, no `xvfb-run`, no physical hardware).

| Check / Suite | Log / Evidence | Passed | Failed | Ignored | Result |
|---|---|---:|---:|---:|---|
| `bash scripts/check_branding.sh` | Live stdout (`2026-12-28`) | 2 checks | 0 | 0 | **PASS** |
| `qa/acceptance_kit/sha256sum -c SHA256SUMS.txt` | Live stdout (`2026-12-28`) | 5 | 0 | 0 | **PASS** |
| `python3 qa/acceptance_kit/generate_reference_kit.py --check` | Live stdout (`2026-12-28`) | 6 | 0 | 0 | **PASS** |
| `python3 qa/dxf/verify_dxf.py --self-test` | Live stdout (`2026-12-28`) | 1 | 0 | 0 | **PASS** (`ezdxf` absent) |
| Stage 11 archive `sha256sum -c` | Live stdout (`2026-12-28`) | 1 | 0 | 0 | **PASS** (304 tar entries) |
| `cargo fmt --all -- --check` | Stage 12 pre-audit run | — | 0 | 0 | **PASS** |
| `cargo check -j2 --workspace --all-targets` | Stage 12 pre-audit run | — | 0 | 0 | **PASS** |
| `cargo clippy -j2 --workspace --all-targets -- -D warnings` | Stage 12 pre-audit run | — | 0 | 0 | **PASS** (1 cargo manifest warning: unused `workspace.package.description`) |
| `cargo clippy -j2 -p scancad-desktop --features gui-eframe --all-targets -- -D warnings` | Stage 12 pre-audit run | — | 0 | 0 | **PASS** (1 cargo manifest warning) |
| `cargo test -j2 --workspace` (default features) | `/tmp/stage12_ws_test.log` | **112** | **0** | **0** | **PASS** |
| `cargo test -j2 -p scancad-desktop --features gui-eframe` | `/tmp/stage12_gui_test.log` | **6** | **1** | **0** | **FAIL** |

### Exact Live Per-Crate Breakdown (`/tmp/stage12_ws_test.log`)

| Test Binary | Passed | Failed | Ignored | Duration |
|---|---:|---:|---:|---:|
| `scancad-apparel-dxf` (lib) | 12 | 0 | 0 | 0.03s |
| `scancad-apparel-dxf::integration_roundtrip` | 1 | 0 | 0 | 0.09s |
| `scancad-calibration` (lib) | 12 | 0 | 0 | 0.00s |
| `scancad-capture` (lib) | 19 | 0 | 0 | 0.01s |
| `scancad-capture-linux` (lib) | 4 | 0 | 0 | 0.00s |
| `scancad-capture-windows` (lib) | 2 | 0 | 0 | 0.00s |
| `scancad-cli` (bin) | 0 | 0 | 0 | 0.00s |
| `scancad-cli::cli_workflows` | 3 | 0 | 0 | 0.25s |
| `scancad-desktop` (lib, default features) | 2 | 0 | 0 | 0.00s |
| `scancad-desktop` (bin) | 0 | 0 | 0 | 0.00s |
| `scancad-geometry` (lib) | 14 | 0 | 0 | 0.01s |
| `scancad-pattern-core` (lib) | 10 | 0 | 0 | 0.01s |
| `scancad-pipeline` (lib) | 4 | 0 | 0 | 0.04s |
| `scancad-pipeline::photo_digitize_e2e` | 4 | 0 | 0 | 0.08s |
| `scancad-project-store` (lib) | 12 | 0 | 0 | 0.01s |
| `scancad-vision` (lib) | 13 | 0 | 0 | 0.01s |
| All Doc-tests (11 library/bin targets) | 0 | 0 | 0 | 0.00s |
| **Workspace Default Total** | **112** | **0** | **0** | — |

### Exact Live `gui-eframe` Breakdown (`/tmp/stage12_gui_test.log`)

| Test Name | Result |
|---|---|
| `canvas::tests::zoom_at_cursor_keeps_world_point_anchored` | **PASS** |
| `workspace::tests::switching_tabs_evicts_inactive_full_res_buffers` | **PASS** |
| `ui_eframe::gui::tests::gui_transforms_use_undo_redo_and_invalidate_review` | **PASS** |
| `ui_eframe::gui::tests::gui_execute_export_writes_dxf_svg_qc_atomically` | **PASS** |
| `ui_eframe::gui::tests::parse_pgm_p5_and_p2_and_rejects_bad_header` | **PASS** |
| `ui_eframe::gui::tests::parse_roi_and_fiducial_board_inputs_validates_bounds` | **PASS** |
| `ui_eframe::gui::tests::gui_renders_all_10_screens_headlessly_in_egui` | **FAIL** — panicked at `epaint-0.38.1/src/textures.rs:337:9: Dropped TexturesDelta with 1 unapplied deltas. Deltas need to be handled. If you want to drop this intentionally call clear before dropping.` |

### Unique Test Accounting
- Total `#[test]` markers found in source (inventory metric only, **not** execution count): **117**.
- Total **unique executed** tests across `/tmp/stage12_ws_test.log` + `/tmp/stage12_gui_test.log`: **117** (`112` default + `5` `gui-eframe`-gated; **116 passed, 1 failed, 0 ignored**).

---

## 2. Historical Test Reports (NOT Re-Verified Post-Restart)

Recorded inside `STATUS.md`, `HANDOFF.md`, `TEST_RESULTS.json`, `reports/TEST_RESULTS.csv`, and `reports/DASHBOARD.json` on `2026-12-23` / `2026-12-24`:

| Historical Test | Date | Recorded Result | Current Live Status |
|---|---|---|---|
| `cargo test --release --workspace` | 2026-12-24 | `89/89` → later `96/96` pass (before `capture-linux`, `cli_workflows`, and extra calibration/geometry/vision tests brought total to 112) | Superseded by Stage 12 live **112/112** (debug profile) |
| `scancad-desktop --features gui-eframe` release tests | 2026-12-24 | `7/7` pass | **Regressed / failing live** (6/7 pass, 1 `TexturesDelta` panic) |
| `corpus_and_bench --corpus` (14 cases) | 2026-12-24 | `14/14` pass; `28/28` `audit-dxf` pass (`qa/garment_corpus/generated/corpus_results.json` still on disk) | **PREVIOUSLY_TESTED_NOT_REVERIFIED** |
| `corpus_and_bench --bench-res` (`2mp`/`8mp`/`12mp`/`batch`) | 2026-12-24 | 2 MP `186.8→156.25 ms` (`60.7→28.12 MiB`); 8 MP `971.6→576.75 ms` (`181.4→85.25 MiB`); 12 MP `1462.9→894.55 ms` (`271.7→115.53 MiB`); 4×8 MP batch `936.6→480.55 ms` (`181.7→101.27 MiB`) | **PREVIOUSLY_TESTED_NOT_REVERIFIED** (`perf_*.json` files missing from `dist/`) |
| `ezdxf 1.4.5 --strict` (isolated `/tmp/qa-py`) | 2026-12-24 | `0` errors, `0` fixes on 5 DXFs (`ref_rect_{aama,astm,generic}`, `ref_pattern_{aama,astm}_draft`) | **PREVIOUSLY_TESTED_NOT_REVERIFIED** (`ezdxf` absent) |
| `scancad check-contrast` | 2026-12-24 | `27/27` WCAG checks pass | Verified via `cli_workflows` exit 0 (full table not re-captured) |
| OpenCV feature-gate tests (`opencv-calib`, `opencv-vision`) | 2026-12-24 | `9/9` + `9/9` (boundary stubs only, no C++ OpenCV) | **PREVIOUSLY_TESTED_NOT_REVERIFIED** |
| Windows `x86_64-pc-windows-gnullvm` cross-compile & NSIS | 2026-12-24 | `scancad.exe` + `scancad-desktop.exe` + `Setup.exe` + `Portable.zip` | **NOT_PRESENT_ON_DISK / NOT_REVERIFIED** |
| Linux `.deb` & portable `.tar.gz` non-root `dpkg-deb -x` smoke | 2026-12-24 | Passed | **NOT_PRESENT_ON_DISK / NOT_REVERIFIED** |

---

## 3. Never Tested (`NOT_RUN`)

- Live Windows 10/11 runtime execution & MSVC build
- Live Linux X11/Wayland/xvfb GUI launch & interactive GPU rendering
- Root `dpkg -i` / `dpkg --remove` clean OS install/uninstall smoke
- Physical USB UVC camera capture (Linux V4L2 & Windows Media Foundation)
- Physical Samsung Galaxy M20 USB MTP discovery & transfer (no ADB/root)
- Physical Intel Core i3-10100 (16 GB) & i3 10th/11th gen (8 GB) benchmarks
- Printed 100.0 mm calibration board metrology (`<= 1.0 mm` target)
- Real smartphone fabric/paper garment photograph corpus
- Native C++ OpenCV 4.x (`opencv-rust`) bindings & standards-compatible ArUco/ChArUco detection
- Licensed **Optitex PDS 25** AAMA/ASTM DXF import & inspection
- GitHub Actions CI matrix (`.github/workflows/ci.yml`)
- Real USB/external HDD disconnect stress test
- Memory leak / long-running soak test
