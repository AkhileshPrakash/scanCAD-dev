# STATUS.md — scanCAD by Nexvora

- **Repository Target (Ongoing Dev)**: `scanCAD-dev` (protecting official `scanCAD` repository; current AI Studio workspace is not a git repo)
- **Current Phase**: **Checkpoint — Windows Media Foundation UVC + WPD/MTP FFI Adapter, 14-Case Realistic Garment Pattern Corpus, and Measured Low-Memory Performance Pass**
- **Branding**: `scanCAD by Nexvora`
- **Licence**: `Apache-2.0` (`<LEGAL_COPYRIGHT_HOLDER_PENDING_CONFIRMATION>`)
- **Latest Verified Check (Post-Recycle Live Run)**:
  - **Rust workspace tests**: **`96 passed, 0 failed, 0 ignored`** (`rustc 1.100.1`, `cargo 1.100.1`, `cargo fmt --all` clean)
    - `scancad-apparel-dxf`: 12 unit + 1 integration
    - `scancad-calibration`: 9
    - `scancad-capture`: 19 (incl. bounded `CaptureController` mock contracts + immutable SHA-256 MTP folder importer + Samsung Galaxy M20 guide)
    - `scancad-capture-windows`: 2 (flat JSON escape parser + MF error mapping + non-Windows stub)
    - `scancad-desktop`: 2 base (Windows `--features gui-eframe` release binary built cleanly)
    - `scancad-geometry`: 12
    - `scancad-pattern-core`: 10
    - `scancad-pipeline`: 3 unit + 4 `photo_digitize_e2e`
    - `scancad-project-store`: 12
    - `scancad-vision`: 10 (incl. new solid-dark-piece hollow-interior regression test `BUG-031`)
  - **Windows cross-compile (`x86_64-pc-windows-gnullvm` + `llvm-mingw-20261215-ucrt`)**:
    - `cargo clippy --target x86_64-pc-windows-gnullvm -p scancad-capture-windows -- -D warnings`: **PASS (0 warnings)**
    - `scancad.exe` (2.1 MiB PE32+) & `scancad-desktop.exe` (11 MiB PE32+, `--features gui-eframe`): **BUILT**, verified real Windows 10/11 imports (`ole32.dll`, `MFPlat.DLL`, `MF.dll`, `OPENGL32.dll`, `dwmapi.dll`, `shell32.dll`)
    - Note: Windows `gnullvm` cross-compilation is **NOT** live Windows runtime or MSVC qualification.
  - **Track 2 — 14-Case Realistic Garment Pattern Corpus E2E** (`crates/pipeline/examples/corpus_and_bench.rs`):
    - **14/14 PASSED** (`bodice_front`, `bodice_back`, `sleeve`, `collar`, `pocket`, `shorts_front`, `asymmetric_cutout`, `cond_dark_mat`, `cond_shadow_ramp`, `cond_blur_3x3`, `cond_noise_tex`, `cond_perspective`, `cond_exif6_jpeg`, `cond_barrel_dist`)
    - **28/28** exported `*_aama.dxf` / `*_astm.dxf` files passed pure-Rust `scancad audit-dxf` (`valid=true`, `errors=0`, `warnings=0`).
  - **Track 3 — Measured Before-vs-After Performance & Peak RSS** (4 vCPU / 4.0 GiB gVisor container; **NOT** physical Intel i3 hardware; raw JSON in `dist/qualification-evidence/perf_{baseline,after}.json`):
    - **2 MP (1600×1250)**: `186.8 ms` / `60.7 MiB` → **`156.25 ms` / `28.12 MiB`** (-16% time, -54% peak RSS)
    - **8 MP (3264×2448)**: `971.6 ms` / `181.4 MiB` → **`576.75 ms` / `85.25 MiB`** (-41% time, -53% peak RSS)
    - **12 MP (4000×3000)**: `1462.9 ms` / `271.7 MiB` → **`894.55 ms` / `115.53 MiB`** (-39% time, -57% peak RSS)
    - **4× 8 MP sequential batch**: `936.6 ms` / `181.7 MiB` → **`480.55 ms` / `101.27 MiB`** (-49% time, -44% peak RSS)

## Rebuilt Checkpoint Artifacts (`dist/`, SHA-256 verified in `dist/SHA256SUMS.txt`)
- `dist/scanCAD-0.1.0-alpha.0-x64-setup.exe` (4.8 MiB, NSIS v3.08 cross-built; Windows runtime `NOT_RUN`)
- `dist/scanCAD-0.1.0-alpha.0-windows-x64-portable.zip` (4.7 MiB, cross-built; Windows runtime `NOT_RUN`)
- `dist/scancad_0.1.0-alpha.0_amd64.deb` (710 KiB, native Linux x86_64)
- `dist/scanCAD-0.1.0-alpha.0-linux-x86_64-portable.tar.gz` (1.1 MiB, native Linux x86_64)
- `dist/scanCAD-0.1.0-alpha.0-source.tar.gz` (549 KiB, 232 files, reproducible export excluding preview shim)
- `dist/RELEASE_MANIFEST.json`, `dist/SHA256SUMS.txt`, `dist/SOURCE_MANIFEST.sha256`

## Honest `NOT_RUN` / External Gates
1. Live Windows 10/11 runtime execution and MSVC toolchain build
2. Live UVC camera capture via Media Foundation on Windows hardware
3. Physical Samsung Galaxy M20 USB MTP discovery/import on Windows
4. Physical Intel Core i3 / 8 GB RAM laptop performance benchmark
5. Independent Python `ezdxf` check on this recycled container (pure-Rust `audit-dxf` passed 28/28; prior pre-recycle `ezdxf 1.4.5` run is historical only)
6. Live Linux X11/Wayland GUI launch
7. Licensed Optitex PDS 25 AAMA/ASTM DXF import & physical metrology
8. `OWN-01` legal copyright holder & `OWN-02` authorized `scanCAD-dev` Git remote
