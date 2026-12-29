# Antigravity, Codex & Owner — Native Qualification Runner Guide

This guide supersedes older pre-compiler handoff notes. All workflows use the pinned toolchain **`rustc 1.100.1`** (`rust-toolchain.toml`, released 2026-11-27), locked **`Cargo.lock`** (302 crates), and offline pure-Rust architecture (`#![forbid(unsafe_code)]`).

## 1. Repository & Reproducible Source Export
- Ongoing development target: **`scanCAD-dev`** (only when remote URL & authorization are verified by the owner).
- **Protect official `main` / `scanCAD`**: no force pushes, no unreviewed overwrites.
- Current AI Studio workspace is **not** a `.git` repository; use the deterministic source export:
  ```bash
  bash scripts/export_source_bundle.sh 0.1.0-alpha.0
  cd dist && sha256sum -c scanCAD-0.1.0-alpha.0-source.tar.gz.sha256
  ```
- Excluded automatically: `.git/`, `target/`, `dist/`, `node_modules/`, `.venv*`, `package.json`, `scripts/preview_status.mjs`, `metadata.json`, `.env*`, `*.db`, `*.log`.

## 2. Ubuntu 22.04 / 24.04 Local Qualification (One Command)
```bash
# Prerequisites (install manually after review):
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential pkg-config libx11-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libgl1-mesa-dev libwayland-dev xvfb python3-venv

# Isolated QA-only ezdxf venv (MIT license, never bundled in app):
python3 -m venv .venv-qa
.venv-qa/bin/pip install --upgrade pip ezdxf==1.4.5

# Run full qualification (branding, fmt, clippy, workspace + gui-eframe + OpenCV-gate tests,
# release builds, DXF self-audit + ezdxf validation, .tar.gz + .deb + source bundle,
# checksums, and clean .deb install/launch/uninstall smoke):
SCANCAD_VERSION=0.1.0-alpha.0 \
SCANCAD_EZDXF_PY=.venv-qa/bin/python \
SCANCAD_RUN_DEB_SMOKE=1 \
bash scripts/qualify_local.sh
```
On 8 GB RAM hosts, prefix `CARGO_BUILD_JOBS=1`.

Expected evidence output under `dist/qualification-evidence/`:
- `env.txt`, `branding.txt`, `doctor.txt`, `contrast.txt`
- `test_workspace.txt`, `test_gui_eframe.txt`, `test_opencv_calib_gate.txt`, `test_opencv_vision_gate.txt`
- `ldd_scancad.txt`, `ldd_desktop.txt`, `desktop_xvfb.log`
- `ref_rect_{aama,astm,generic}.dxf`, `self_audit_{aama,astm,generic}.json`, `ezdxf_audit_{aama,astm,generic}.json`
- `ref_rect.svg`, `ref_rect_tiled_a4.pdf`, `ref_rect.csv`, `ref_rect.png`, `qc_report.json`
- `dist/SHA256SUMS.txt`

## 3. Windows x64 (MSVC) Local Qualification (One Command)
Prerequisites: Visual Studio Build Tools (C++ x64 workload + Windows SDK), Rust `1.100.1` (`x86_64-pc-windows-msvc`), NSIS (`makensis.exe`), and optional Python 3.11+ with `ezdxf==1.4.5`.
```powershell
powershell -ExecutionPolicy Bypass -File scripts\qualify_local.ps1 `
  -Version "0.1.0-alpha.0" `
  -EzdxfPython ".venv-qa\Scripts\python.exe" `
  -RunNsisSmoke
```
Outputs under `dist\`: `scanCAD-0.1.0-alpha.0-windows-x64-portable.zip`, `scanCAD-0.1.0-alpha.0-x64-setup.exe`, `SHA256SUMS-windows.txt`, and `qualification-evidence-windows\`.

## 4. Independent OpenCV 4.x Probe (Optional, Local Only)
Currently `opencv-calib` and `opencv-vision` Cargo features verify compile-time adapter boundaries. Native `opencv` crate bindings (`0.102.0`, MIT, `twistedfall/opencv-rust`) are **NOT yet pinned** in `Cargo.toml` because Clang/OpenCV 4.x are unavailable in the AI Studio container. To probe on Ubuntu:
```bash
sudo apt-get install -y clang libclang-dev cmake pkg-config libopencv-dev
clang --version | head -n1 && pkg-config --modversion opencv4
```
Only after verifying native compilation and tests on both Ubuntu and Windows, pin the exact crate + checksum in `Cargo.toml`, `Cargo.lock`, and `UPSTREAM_LOCK.json`.

## 5. GitHub Actions CI Workflow
`.github/workflows/ci.yml` runs on `push` (`main`, `scanCAD-dev`), `pull_request`, and `workflow_dispatch`:
- `branding` (shell/Python syntax + Nexvora branding)
- `rust-qualify-ubuntu` (`ubuntu-22.04` & `ubuntu-24.04` matrix: pinned toolchain, fmt, clippy, GUI/OpenCV-gate tests, `.tar.gz`/`.deb`, clean `dpkg -i` / `xvfb-run` / `dpkg --remove` smoke, SHA-256)
- `dxf-ezdxf-qa` (`scancad audit-dxf --json` + isolated `ezdxf==1.4.5` `--strict` validation for AAMA/ASTM/Generic)
- `rust-qualify-windows` (`windows-latest` MSVC: tests, portable ZIP smoke, NSIS silent install/uninstall preserving external user project folder, SHA-256)
- `opencv-native-probe` (optional `workflow_dispatch` with `run_opencv_probe=true`)
- `source-bundle` (deterministic source export + `SOURCE_MANIFEST.sha256`)

## 6. Physical Hardware & Licensed CAD Gates (Still Required Before Release)
- Complete `qa/manual/OPTITEX_PDS25_WORKSHEET.md` on licensed Optitex PDS 25.
- Complete `qa/manual/PHYSICAL_METROLOGY_WORKSHEET.md` (printed ChArUco 100.0 mm check bar, Samsung Galaxy M20 USB MTP photo import, UVC camera capture, and Intel i3 12 MP RAM/time benchmarks).
- Do NOT mark `RELEASE_GATE.md` production-ready until every gate has observed evidence on the exact candidate commit SHA.
