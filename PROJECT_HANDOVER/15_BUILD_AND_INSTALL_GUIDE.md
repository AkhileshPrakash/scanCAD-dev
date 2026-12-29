# 15 — Build and Install Guide (`scanCAD by Nexvora`)

> **Important**: End users installing packaged binaries do **NOT** need Rust, Cargo, compilers, Python, or Node.js. Note that on the current live disk (`2026-12-28 UTC`), **no prebuilt installers exist under `dist/`** — only the Stage 11 source recovery archive (`dist/archives/scancad-0.1.0-alpha.0-stage11-recovery-20261228T033717Z.tar.gz`) is present.

---

## 1. Prerequisites (Building From Source Only)

- **Rust Toolchain**: `1.100.1` (`rust-toolchain.toml`, components: `rustfmt`, `clippy`, `profile = minimal`).
- **Linux x86_64 Build Deps**: `gcc` (for `crates/capture-linux/csrc/linux_v4l2.c` + `<linux/videodev2.h>`), `dpkg-deb` (for `.deb`), `tar`/`gzip`.
- **Windows x64 Native Build Deps**: Visual Studio Build Tools (MSVC `x86_64-pc-windows-msvc`), Windows 10/11 SDK (Media Foundation + WPD headers), NSIS v3.x (`makensis`).
- **Optional Cross-Build From Linux → Windows**: `rustup target add x86_64-pc-windows-gnullvm`, `llvm-mingw` UCRT toolchain (`x86_64-w64-mingw32-clang`), Debian `nsis` (`makensis`). Note: if `xz` is unavailable, extract `llvm-mingw.tar.xz` using Python's built-in `lzma` + `tarfile`.
- **Optional QA-Only**: Python 3 + `ezdxf==1.4.5` (isolated venv) for `qa/dxf/verify_dxf.py`.
- **Not Required**: Node.js / Bun / npm are ONLY for the isolated AI Studio status shim (`scripts/preview_status.mjs`) and are never used by `scanCAD`.

## 2. Build & Test Commands

```bash
# Formatting & branding check
bash scripts/check_branding.sh
cargo fmt --all -- --check

# Check & lint (keep -j2 on 4–8 GB hosts)
cargo check -j2 --workspace --all-targets
cargo clippy -j2 --workspace --all-targets -- -D warnings
cargo clippy -j2 -p scancad-desktop --features gui-eframe --all-targets -- -D warnings

# Run tests
cargo test -j2 --workspace
cargo test -j2 -p scancad-desktop --features gui-eframe

# Build Linux release binaries
cargo build -j2 --release -p scancad-cli -p scancad-desktop --features gui-eframe

# Optional: cross-compile Windows x64 release binaries from Linux
CC_x86_64_pc_windows_gnullvm="$HOME/.local/llvm-mingw/bin/x86_64-w64-mingw32-clang" \
CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$HOME/.local/llvm-mingw/bin/x86_64-w64-mingw32-clang" \
  cargo build -j2 --release --target x86_64-pc-windows-gnullvm \
  -p scancad-cli -p scancad-desktop --features gui-eframe

# Corpus & benchmarks
cargo build -j2 --release -p scancad-pipeline --example corpus_and_bench
./target/release/examples/corpus_and_bench --corpus qa/garment_corpus/generated
./target/release/examples/corpus_and_bench --bench-res 2mp
./target/release/examples/corpus_and_bench --bench-res 8mp
./target/release/examples/corpus_and_bench --bench-res 12mp
./target/release/examples/corpus_and_bench --bench-res batch
```

## 3. Packaging Commands

```bash
# Ubuntu .deb & portable tarball (run after Linux release build)
bash packaging/linux/build_deb.sh
bash packaging/linux/build_portable_tarball.sh

# Deterministic source tarball
bash scripts/export_source_bundle.sh 0.1.0-alpha.0

# Full automated local qualification runner
bash scripts/qualify_local.sh        # Linux
# PowerShell: .\scripts\qualify_local.ps1   # Windows
```

For Windows installer: compile `packaging/windows/scancad_setup.nsi.template` via `makensis` (passing `-DVERSION=0.1.0-alpha.0`, `-DOUT_DIR=dist`, `-DTARGET_DIR=...`); for portable ZIP: run `packaging/windows/package_portable.ps1`.

## 4. End-User Install & Uninstall (Once Packages Exist)

### Ubuntu 22.04 / 24.04 (`.deb`)
```bash
sha256sum -c SHA256SUMS.txt
sudo dpkg -i scancad_0.1.0-alpha.0_amd64.deb
scancad version && scancad doctor
scancad-desktop
sudo dpkg --remove scancad   # preserves external user projects
```
Installed paths: `/usr/local/bin/scancad`, `/usr/local/bin/scancad-desktop`, `/usr/share/applications/scancad.desktop`, `/usr/share/doc/scancad/`.

### Ubuntu Portable (`.tar.gz`, No Root)
```bash
tar -xzf scanCAD-0.1.0-alpha.0-linux-x86_64-portable.tar.gz
./scanCAD-0.1.0-alpha.0-linux-x86_64-portable/bin/scancad doctor
./scanCAD-0.1.0-alpha.0-linux-x86_64-portable/bin/scancad-desktop
```

### Windows 10/11 (x64 Installer / Portable)
- Run `scanCAD-Windows-x64-Setup.exe` (silent install with spaces: `Setup.exe /S /D=C:\Path With Spaces\scanCAD`), OR extract `scanCAD-Windows-x64-Portable.zip` and run `scancad-desktop.exe` / `scancad.exe`.
- Uninstall via **Apps & Features / Control Panel** (`HKLM\...\Uninstall\Nexvora.scanCAD`); external user project folders are preserved.

## 5. Offline Usage & Recovery Notes
- Always keep project folders outside install directories.
- `scancad-desktop` requires an active `DISPLAY`/`WAYLAND_DISPLAY` (Linux) or desktop session (Windows). Running headless exits cleanly with code `2`.
- Verify checksums before running installers. Restore backups via `scancad restore-zip <archive.scancad> <dest_dir>`.
