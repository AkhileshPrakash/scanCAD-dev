# BUILD_STATUS.md — scanCAD by Nexvora

| Target / Check | Host / Runner | Status | Notes |
|---|---|---|---|
| `bash scripts/check_branding.sh` | AI Studio container | `PASS` | Verified `scanCAD by Nexvora`, zero stale `Nexvor`, no fabricated logo |
| TOML manifest syntax (`tomllib`) | AI Studio container (Python 3.11.2) | `PASS` | All 12 TOML manifests parsed cleanly |
| Rust static delimiter & struct audit | AI Studio container (Python 3.11.2) | `PASS` | 59 `.rs` files checked; zero delimiter mismatches; zero stale `Astmm`; `LICENSE_SPDX` re-export fixed |
| WCAG contrast audit (Black/Grey/White canvas) | AI Studio container (Python 3.11.2) | `PASS` | All 9 semantic geometry colors verified (`min ratio = 4.09:1`; ruler text `>= 4.5:1`) |
| `bash -n packaging/linux/build_deb.sh` | AI Studio container | `PASS` | Shell syntax valid; excludes AI Studio preview shim |
| `python3 -m py_compile qa/dxf/verify_dxf.py` | AI Studio container (Python 3.11.2) | `PASS` | Syntax check only; `ezdxf` execution `NOT_RUN` |
| `bun install` / `compile_applet` / `lint_applet` | AI Studio container (Bun 1.4.5 / Node 22.24.0) | `PASS` | Zero-dep read-only status viewer shim ONLY (`DEC-008`, excluded from Rust product) |
| `cargo fmt / clippy / test / build` | AI Studio container | `NOT_RUN` | No `rustc`/`cargo` toolchain in container — run via `qa/HANDOFF_ANTIGRAVITY_CODEX.md` |
| Windows `setup.exe` / portable ZIP | Local Windows i3 | `NOT_RUN` | NSIS template ready at `packaging/windows/scancad_setup.nsi.template` |
| Ubuntu 22.04/24.04 `.deb` / portable | Local Ubuntu i3 | `NOT_RUN` | Script ready at `packaging/linux/build_deb.sh` |
| Python `ezdxf` independent DXF audit | Local QA venv | `NOT_RUN` | Requires `ezdxf` installed locally |
| Licensed Optitex PDS 25 import (AAMA & ASTM) | Local Windows host | `NOT_RUN` | Worksheet ready at `qa/manual/OPTITEX_PDS25_WORKSHEET.md` |
| Physical metrology SOP (`<= 1 mm` target) | Physical station + M20 / UVC | `NOT_RUN` | Worksheet ready at `qa/manual/PHYSICAL_METROLOGY_WORKSHEET.md` |
| GitHub push to `scanCAD-dev` | AI Studio container | `NOT_RUN` | No push credentials in container; official `scanCAD` protected |
