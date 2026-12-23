# BUILD_STATUS.md — scanCAD by Nexvora

| Target / Check | Host / Runner | Status | Notes |
|---|---|---|---|
| `bash scripts/check_branding.sh` | AI Studio container | `PASS` | Verified zero stale `Nexvor` references and required legal files present |
| `python3 -m py_compile qa/dxf/verify_dxf.py` | AI Studio container (Python 3.11.2) | `PASS` | Syntax check only; `ezdxf` package execution `NOT_RUN` |
| TOML manifest syntax (`tomllib`) | AI Studio container (Python 3.11.2) | `PASS` | All workspace & crate `Cargo.toml` + `rust-toolchain.toml` parsed cleanly |
| `cargo fmt / clippy / test / build` | AI Studio container | `NOT_RUN` | No `rustc`/`cargo` toolchain installed in container — run locally via `scripts/build.{sh,ps1}` |
| Windows 10/11 x64 MSVC release build | Local Windows laptop (i3 10th/11th gen) | `NOT_RUN` | Pending local execution |
| Ubuntu 22.04 amd64 `.deb` build baseline | Local Ubuntu PC / runner | `NOT_RUN` | Pending local execution |
| Ubuntu 24.04 amd64 verification | Local Ubuntu PC | `NOT_RUN` | Pending local execution |
| Intel 3rd-gen i3 legacy GPU fallback | Local legacy PC (~10 GB RAM) | `NOT_RUN` | Pending P5 `eframe`/`egui` GUI build |
| Python `ezdxf` independent DXF audit | Local QA venv | `NOT_RUN` | Requires `ezdxf` installed locally |
| Licensed Optitex PDS 25 import (AAMA & ASTM) | Local Windows host | `NOT_RUN` | Worksheet ready at `qa/manual/OPTITEX_PDS25_WORKSHEET.md` |
| Physical metrology SOP (`≤ 1 mm` target) | Physical station + Samsung M20 / camera | `NOT_RUN` | Worksheet ready at `qa/manual/PHYSICAL_METROLOGY_WORKSHEET.md` |
| GitHub push to `AkhileshPrakash/scanCAD` | AI Studio container | `NOT_RUN` | No remote push credentials inside container |
