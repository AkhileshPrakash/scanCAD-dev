# LOCAL_BUILD_AUDIT_REPORT.md — scanCAD by Nexvora

**Honesty Boundary**: This audit was executed **inside the Google AI Studio cloud sandbox** (`Linux localhost 4.19.0-gvisor x86_64`), **NOT** on your personal Ubuntu PC or secondary SSD. No native Rust compiler, OpenCV headers, physical camera, secondary SSD mount, Git remote credentials, or Optitex PDS 25 installation exist here.

---

## 1. Environment Probe (Observed Directly)

| Tool / Resource | Observed Result | Status |
|---|---|---|
| Kernel / OS | `Linux localhost 4.19.0-gvisor x86_64` | Sandbox container (NOT Ubuntu desktop) |
| `rustc` | `MISSING` | Blocks native compile |
| `cargo` | `MISSING` | Blocks native compile/test |
| `rustfmt` | `MISSING` | Blocks native fmt check |
| `clippy-driver` | `MISSING` | Blocks native Clippy check |
| `clang` / `libclang` | `MISSING` | Blocks `opencv-rust` bindings (P2+) |
| `pkg-config` / `opencv4` | `MISSING` | Blocks OpenCV detection (P2+) |
| `cmake` / `ninja` | `MISSING` | Blocks native C++ build deps if needed |
| `python3` | `Python 3.11.2` | Present (`ezdxf` not executed) |
| `git` | `git version 2.34.1` (`NOT_A_GIT_REPO`) | Cannot push to `scanCAD-dev` from sandbox |
| Secondary SSD | Not mounted / unavailable | Sandbox disk only (`/` 189G virtual) |

---

## 2. Static Source Audit Findings & Fixes Applied

### Bug Caught & Fixed (`BUG-005` — **Fixed, Pending Native Compile Verification**)
- **Location**: `crates/geometry/src/offset.rs:135`
- **Issue**: Called `has_self_intersection(&result)` with **1 argument**, whereas `crates/geometry/src/topology.rs:22` defines `pub fn has_self_intersection(points: &[WorldPointMm], closed: bool) -> bool`. Would have caused a hard `E0061` compiler error on the first `cargo build`.
- **Fix**: Updated to `has_self_intersection(&result, true)`.

### Cross-Crate Checks Confirmed Clean
- All **12** TOML manifests parse via Python `tomllib`.
- All **59 `.rs` files** have balanced delimiters and zero `todo!`/`unimplemented!`/`panic!` macros.
- Zero stale `DxfDialect::Astmm` typos remaining.
- `LICENSE_SPDX` re-exported cleanly from `crates/pattern-core/src/lib.rs`.
- `apps/cli/Cargo.toml`, `crates/project-store/Cargo.toml`, and `crates/geometry/Cargo.toml` all declare required workspace path dependencies.
- `scripts/check_branding.sh` → **PASS** (exit `0`).

### Incomplete / Placeholder Modules (Honest Inventory)
| File | Current State | Needed to Complete |
|---|---|---|
| `apps/desktop/src/main.rs` | Prints P0 scaffold banner (no live window yet) | Audit & pin `eframe`/`egui`/`rfd` in `UPSTREAM_LOCK.json`, wire `gui-eframe` feature |
| `apps/desktop/src/{calibration,properties}.rs` | Minimal state structs | Add live `egui` panel rendering & interactive editing |
| `crates/capture/src/backend_linux.rs` | Returns `CaptureError::NotSupported` | Wire Linux V4L2/OpenCV `videoio` behind feature gate |
| `crates/capture/src/backend_windows.rs` | Returns `CaptureError::NotSupported` | Wire Windows MSMF/DirectShow behind feature gate |
| `crates/vision/src/contours.rs` | Reject-reason enum contract only | Wire OpenCV `findContours` hierarchy + subpixel extraction |
| `crates/vision/src/feature_proposals.rs` | Feature-kind enum contract only | Wire notch/drill/grain/fold/dart proposal detectors + UI confirm |
| `crates/project-store/src/folder.rs` | Pure-Rust deterministic JSON **writer** only | Add full `serde`/`serde_json` deserialize round-trip once pinned |
| `crates/geometry/src/fit.rs` | Douglas-Peucker polyline simplifier | Wire `kurbo` cubic Bézier spline auto-fitter once pinned |
| `Cargo.toml` | Zero external crate pins (intentional) | Run local `UPSTREAM_LOCK.json` audit on networked Ubuntu host |

---

## 3. Native Commands Status (`NOT_RUN` in Container)
| Command | Status | Exit Code | Reason |
|---|---|---|---|
| `cargo fmt --all -- --check` | `NOT_RUN` | N/A | `cargo` / `rustfmt` missing |
| `cargo clippy --workspace --all-targets -- -D warnings` | `NOT_RUN` | N/A | `cargo` / `clippy-driver` missing |
| `cargo test --workspace` | `NOT_RUN` | N/A | `rustc` / `cargo` missing |
| `cargo build --workspace --release` | `NOT_RUN` | N/A | `rustc` / `cargo` missing |
| Launch `target/release/scancad-desktop` | `NOT_RUN` | N/A | No display server / GUI crate pinned yet |
| `python3 qa/dxf/verify_dxf.py ...` | `NOT_RUN` | N/A | DXF sample requires `scancad-cli` + `ezdxf` |
| Optitex PDS 25 import (AAMA/ASTM) | `NOT_RUN` | N/A | Windows + licensed PDS 25 required |

---

## 4. Exact Runbook for Antigravity on Your Ubuntu PC (Secondary SSD)

Replace `/mnt/SECONDARY_SSD` with your actual mounted secondary SSD path (`lsblk -f` / `df -h` to confirm):

```bash
# 1. Isolate ALL Rust/Cargo caches & build artifacts on secondary SSD
export SSD_ROOT="/mnt/SECONDARY_SSD/scancad-dev"
mkdir -p "$SSD_ROOT"/{repo,cargo-home,rustup-home,target,tmp,qa-out}
export CARGO_HOME="$SSD_ROOT/cargo-home"
export RUSTUP_HOME="$SSD_ROOT/rustup-home"
export CARGO_TARGET_DIR="$SSD_ROOT/target"
export TMPDIR="$SSD_ROOT/tmp"

# 2. Check existing tools & clone/sync ONLY scanCAD-dev (protect official scanCAD)
# git clone <YOUR_SCANCAD_DEV_URL> "$SSD_ROOT/repo"
# cd "$SSD_ROOT/repo"
bash scripts/bootstrap.sh

# 3. Install Rust stable (if missing) into $RUSTUP_HOME / $CARGO_HOME on SSD
# curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path
# export PATH="$CARGO_HOME/bin:$PATH"
rustc --version && cargo --version && rustfmt --version && cargo clippy --version

# 4. Run full native verification & capture exit codes
bash scripts/check_branding.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release

# 5. Generate early P1 reference outputs (outside repo)
cargo run --release -p scancad-cli -- doctor
cargo run --release -p scancad-cli -- check-contrast
cargo run --release -p scancad-cli -- demo-export aama "$SSD_ROOT/qa-out/ref_rect_aama_draft.dxf"
cargo run --release -p scancad-cli -- demo-export astm "$SSD_ROOT/qa-out/ref_rect_astm_draft.dxf"
cargo run --release -p scancad-cli -- demo-svg "$SSD_ROOT/qa-out/ref_rect.svg"
cargo run --release -p scancad-cli -- demo-pdf a4 "$SSD_ROOT/qa-out/ref_rect_tiled_a4.pdf"
cargo run --release -p scancad-cli -- demo-csv "$SSD_ROOT/qa-out/ref_rect.csv"
cargo run --release -p scancad-cli -- demo-png "$SSD_ROOT/qa-out/ref_rect.png"

# 6. Note: P2+ OpenCV / GUI system packages (review before running sudo):
# sudo apt install build-essential pkg-config cmake clang libclang-dev libopencv-dev libgl1-mesa-dev libxkbcommon-dev v4l-utils
```

Return the **exact terminal stdout/stderr, exit codes, `rustc --version`, `pkg-config --modversion opencv4`, Ubuntu version (`lsb_release -a`), and `lsblk` SSD mount path** here to AI Studio so we can fix any real compiler/clippy diagnostics and pin `UPSTREAM_LOCK.json` with verified versions.
