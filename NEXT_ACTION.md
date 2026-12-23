# NEXT_ACTION.md — scanCAD by Nexvora

**Immediate Next Action (Local Builder — Ubuntu / Windows):**
Clone/sync the latest snapshot from `https://github.com/AkhileshPrakash/scanCAD`, then run on your local machine:

```bash
# Ubuntu
bash scripts/bootstrap.sh
bash scripts/build.sh
cargo run -p scancad-cli -- doctor
cargo run -p scancad-cli -- demo-export aama /tmp/ref_rect_aama_draft.dxf
cargo run -p scancad-cli -- demo-export astm /tmp/ref_rect_astm_draft.dxf
cargo run -p scancad-cli -- generate-target /tmp/fiducial_board_600x400.svg
```

```powershell
# Windows (PowerShell)
powershell -ExecutionPolicy Bypass -File scripts/bootstrap.ps1
powershell -ExecutionPolicy Bypass -File scripts/build.ps1
cargo run -p scancad-cli -- doctor
```

Then return to AI Studio with:
1. Exact `rustc --version`, `cargo --version`, OS version, and any compiler/clippy error packet (per `docs/11_HANDOFF_TEMPLATES.md`).
2. Local `UPSTREAM_LOCK.json` audit findings (`opencv-rust`, OpenCV 4.x, `kurbo`, `eframe`/`egui`, `fashioncraft`, `ezdxf`).
3. If Optitex PDS 25 is available, record early import results of `ref_rect_aama_draft.dxf` and `ref_rect_astm_draft.dxf` inside `qa/manual/OPTITEX_PDS25_WORKSHEET.md`.
