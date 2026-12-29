# 09 — Dependencies and Technology Inventory (`scanCAD by Nexvora`)

Verified directly from `Cargo.toml`, all 12 member `Cargo.toml` files, `Cargo.lock` (**304 total packages: 12 workspace + 292 external**), `rust-toolchain.toml`, `UPSTREAM_LOCK.json`, `THIRD_PARTY_NOTICES.md`, `package.json`, and live container tool probes (`2026-12-28 UTC`).

---

## 1. Rust Toolchain

| Component | Version (Verified Live) | Pin (`rust-toolchain.toml`) |
|---|---|---|
| `rustc` | `1.100.1 (20ddd0171 2026-11-25)` | `channel = "1.100.1"` |
| `cargo` | `1.100.1 (3acc79c0c 2026-11-05)` | `profile = "minimal"` |
| `rustfmt` | `1.11.0-stable (20ddd01716 2026-11-25)` | `components = ["rustfmt", ...]` |
| `clippy` | `0.1.100 (20ddd01716 2026-11-25)` | `components = [..., "clippy"]` |
| Installed Rust targets | `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-gnullvm` | Host + Windows cross-target |

## 2. Direct External Cargo Dependencies (Only 6!)

| Crate | Version | Kind | Used In | Purpose | Status |
|---|---|---|---|---|---|
| `eframe` | `=0.38.1` | Optional (`gui-eframe`), `default-features = false`, `features = ["default_fonts", "glow", "x11", "wayland"]` | `apps/desktop/Cargo.toml` | Native desktop GUI shell (`egui 0.38.1`, OpenGL via `glow`, X11 + Wayland + Win32) | Compiled & tested (1 headless test failing on `epaint 0.38.1`) |
| `png` | `=0.18.1` | Runtime | `crates/capture/Cargo.toml` | Pure-Rust PNG decoding | Compiled & tested |
| `png` | `=0.18.1` | Dev-dep | `crates/pipeline/Cargo.toml` | E2E PNG fixture generation/tests | Compiled & tested |
| `zune-jpeg` | `=0.5.19` | Runtime | `crates/capture/Cargo.toml` | Pure-Rust JPEG decoding | Compiled & tested |
| `zune-core` | `=0.5.6` | Runtime | `crates/capture/Cargo.toml` | Decoder core for `zune-jpeg` | Compiled & tested |
| `cc` | `=1.15.0` | Build-dep | `crates/capture-linux/Cargo.toml`, `crates/capture-windows/Cargo.toml` | Compiles C11 FFI camera/MTP shims | Compiled (`capture-linux` live; `capture-windows` cross-target) |

> **Notable Zero-Dependency Crates**: `crates/pattern-core`, `crates/project-store`, `crates/calibration`, `crates/vision`, `crates/geometry`, `crates/apparel-dxf` have **zero external runtime crate dependencies** (no `serde`, `serde_json`, `clap`, `thiserror`, `tracing`, `sha2`, `zip`, `pdf`, `svg`, etc. — all implemented in pure Rust).

## 3. Transitive Key Dependencies in `Cargo.lock` (`UPSTREAM_LOCK.json`)

292 external crates locked in `Cargo.lock` (134 `MIT OR Apache-2.0`, 62 `MIT`, 26 `Apache-2.0 OR MIT`, 12 `MIT/Apache-2.0`, 10 `Apache-2.0`, 8 `Zlib OR Apache-2.0 OR MIT`, 6 `MIT OR Apache-2.0 OR Zlib`, 4 `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`, plus dual-licensed `r-efi 7.2.0` and `self_cell 1.3.0` noted in `NOTICE`). Highlights:
- GUI / rendering / font stack: `egui 0.38.1`, `egui-winit 0.38.1`, `egui_glow 0.38.1`, `epaint 0.38.1`, `epaint_default_fonts 0.38.1`, `glow 0.17.0`, `glutin 0.32.3`, `glutin-winit 0.5.0`, `winit 0.30.13`, `kurbo 0.13.2` (transitive via `eframe`/`vello_common`), `skrifa 0.49.0`, `harfrust 0.15.0`, `accesskit 0.25.2`, `x11rb 0.13.2`, `wayland-client 0.31.15`, `smithay-client-toolkit 0.19.2`.
- Image stack: `image 0.25.10` (transitive), `png 0.18.1`, `zune-jpeg 0.5.19`, `zune-core 0.5.6`.

## 4. Native / OS Runtime Libraries & Camera Libraries

- **Ubuntu x86_64 Runtime** (`scancad`, `scancad-desktop`):
  - Core libc/libm/libgcc (`libc6`, `libgcc-s1`, `libm`).
  - GUI (`eframe` `glow` + `x11` + `wayland`): dynamically loads system OpenGL (`libGL.so.1`), X11 (`libX11`, `libxkbcommon`), or Wayland (`libwayland-client`) libraries at runtime.
  - Camera (`crates/capture-linux/csrc/linux_v4l2.c`): Linux V4L2 kernel headers (`<linux/videodev2.h>`) via ioctl — **no external libv4l2/OpenCV runtime library needed**.
- **Windows x64 Runtime** (`scancad.exe`, `scancad-desktop.exe`):
  - Built-in Windows 10/11 system DLLs only (historical `gnullvm` PE import audit noted `ole32.dll`, `MFPlat.DLL`, `MF.dll`, `OPENGL32.dll`, `dwmapi.dll`, `shell32.dll`; WPD/MTP via `win_wpd_mtp.c`).
  - Universal C Runtime (UCRT, included in Windows 10/11).
  - **No MSVC runtime DLL / Python / OpenCV / Rust redistributable required** for end users (when built with UCRT `gnullvm` or static CRT; verify exact DLL imports after next Windows build!).

## 5. Build-Time & Packaging Tools (Current Container Probe)

| Tool | Status Live (`2026-12-28`) | Purpose |
|---|---|---|
| `gcc 12.2.0` | **PRESENT** | Compiling `linux_v4l2.c` and C build scripts |
| `python3 3.11.2` | **PRESENT** | `qa/dxf/verify_dxf.py`, `qa/acceptance_kit/generate_reference_kit.py` |
| `dpkg-deb 1.21.23` | **PRESENT** | Building Ubuntu `.deb` package |
| `git` | **PRESENT** | (No `.git` repo present) |
| `node` / `npm` | **PRESENT** | AI Studio container shim ONLY (`scripts/preview_status.mjs`) |
| `xz` | **MISSING** | Needed by `tar -xJf` (Python stdlib `lzma` can extract `.tar.xz` without it) |
| `llvm-mingw` | **DOWNLOADED, NOT EXTRACTED** | `/tmp/llvm-mingw.tar.xz` (`84,086,044 B`) — blocked only by missing `xz` binary |
| `makensis` | **MISSING** | Required to build Windows NSIS `Setup.exe` |
| `wine` | **MISSING** | Optional Windows smoke testing (not a substitute for real Windows) |
| `ezdxf` | **MISSING** | QA-only Python independent DXF validator (`1.4.5` historical pin) |
| `xvfb-run` | **MISSING** | Headless X11 virtual framebuffer GUI smoke |
| `pkg-config` / `cmake` / `ninja` / `opencv4` / `clang` | **MISSING** | Optional native OpenCV 4.x C++ bindings (`opencv-calib`/`opencv-vision`) |

## 6. Unnecessary / Unused / Out-of-Sync Items

- **AI Studio container shim** (`package.json`, `scripts/preview_status.mjs`, `metadata.json`, empty `node_modules/`): zero dependencies, strictly excluded from Rust workspace & release packages.
- **Unused workspace manifest field warning**: `Cargo.toml:24` `workspace.package.description` triggers `cargo::unused_workspace_package_fields` warning on every `cargo` build because all member crates specify their own `description`.
- **Feature-gate count mismatch**: `crates/capture/Cargo.toml` defines `uvc-opencv`, `uvc-windows-mf`, `uvc-linux-v4l2`, while actual native FFI lives in separate crates `capture-linux` and `capture-windows` wired via `[target.'cfg(...)'.dependencies]` in `apps/{cli,desktop}/Cargo.toml`.
- **Optional unlinked deps**: `opencv-rust` (`0.102.0` candidate), `fashioncraft` (`NOT_CLONED`), `ezdxf` (`1.4.5` QA-only, not installed), `kurbo-fit` feature flag in `crates/geometry/Cargo.toml` (empty feature — `kurbo` not declared in `crates/geometry`).
- **Stale `UPSTREAM_LOCK.json` / `NOTICE` count**: Both say `302` total packages (10 workspace crates); actual `Cargo.lock` currently has **`304` packages (12 workspace crates + 292 external)** after `capture-linux` and `capture-windows` were added.
