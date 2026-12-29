# Release Artifact Inventory

# scanCAD by Nexvora — Build Report

**Version:** `0.1.0-alpha.0` | **License:** `Apache-2.0` | **Generated:** `2026-12-29T07:16:12Z`  
**Toolchain:** `rustc 1.100.1` (`rustfmt 1.11.0-stable`, `clippy 0.1.100`), `x86_64-pc-windows-gnullvm`, `llvm-mingw-20261215-ucrt-ubuntu-22.04-x86_64`, `NSIS v3.08-3+deb12u1`

## Build Matrix
| Target | Artifact | Status | Verification |
|---|---|---|---|
| Windows x64 Installer | `scanCAD-Windows-x64-Setup.exe` | **PASS** (cross-built) | PE32+ x86_64 UCRT system DLLs only; NSIS v3.08 CRC verified; native Windows runtime `NOT VERIFIED` |
| Windows x64 Portable | `scanCAD-Windows-x64-Portable.zip` | **PASS** (cross-built) | `testzip() == None`, 56 entries; native Windows runtime `NOT VERIFIED` |
| Ubuntu x86_64 `.deb` | `scanCAD-Ubuntu-amd64.deb` | **PASS** (built) | ELF64 x86-64 (X11+Wayland), `ldd` clean (`libc`/`libm`/`libgcc_s`), `dpkg-deb` verified; live display `HARDWARE TEST REQUIRED` |
| Ubuntu x86_64 Portable | `scanCAD-Ubuntu-x86_64-Portable.tar.gz` | **PASS** (built) | ELF64 x86-64 (X11+Wayland), launcher `run_scancad.sh` included |
| Optitex Acceptance Pack | `scanCAD-Optitex-Acceptance-Pack.zip` | **PASS** (structural) | `ezdxf 1.4.5`: **25/25 DXFs, 0 audit errors, 0 fixes**; native Optitex PDS 25 `NOT VERIFIED` |
| Local Testing Kit | `scanCAD-Local-Testing-Kit.zip` | **PASS** | 12 checklists incl. native GUI Clippy & camera recovery diagnostic |
| Source Archives | `scanCAD-Complete-Source.zip`, `scanCAD-Source-Recovery.tar.gz` | **PASS** | Full reproducible workspace + docs + kits + handover |

## Sandbox Environment Blocker
- `cargo clippy -j2 -p scancad-desktop --features gui-eframe --all-targets -- -D warnings`: **`BLOCKED BY ENVIRONMENT`** — reproducibly hung while checking `wayland-backend`/`wayland-protocols`, triggering container RPC timeout and reset. Deferred to native Ubuntu runner (see `08-Local-Testing/NATIVE_GUI_CLIPPY_AND_RECOVERY.md`).
- Full `cargo build --locked --release -j2 -p scancad-desktop --features gui-eframe` (Wayland + X11) **SUCCEEDED** cleanly in `4m 37s`.
