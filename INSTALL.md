# scanCAD by Nexvora — Install & Quickstart Guide (`0.1.0-alpha.0` Preview)

> **Status: PREVIEW — NOT PRODUCTION / FACTORY-CERTIFIED.**
> Exports remain labeled `DRAFT_UNCALIBRATED` / `Provisional` until physical metrology, camera capture, clean OS installs, and licensed Optitex PDS 25 verification pass `RELEASE_GATE.md`.

## 1. Verify Downloads First

From the directory containing the downloaded files:

```bash
sha256sum -c SHA256SUMS.txt
```

Every listed file must report `OK` before installing.

## 2. Ubuntu 22.04 / 24.04 (`.deb` Package — Recommended)

Requires an x86_64 Ubuntu desktop (`DISPLAY` or `WAYLAND_DISPLAY` for the GUI). Both binaries link only `libc6`, `libgcc-s1`, and `libm`; the GUI loads system GL/X11/Wayland libraries at runtime.

```bash
# Install
sudo dpkg -i scancad_0.1.0-alpha.0_amd64.deb

# Verify CLI (works offline, headless or desktop)
scancad version
scancad doctor

# Launch GUI (from desktop launcher "scanCAD" or terminal)
scancad-desktop

# Clean uninstall (preserves your external project folders)
sudo dpkg --remove scancad
```

Installed layout:
- Binaries: `/usr/local/bin/scancad`, `/usr/local/bin/scancad-desktop`
- Desktop entry: `/usr/share/applications/scancad.desktop`
- Documentation & licenses: `/usr/share/doc/scancad/`

## 3. Ubuntu x86_64 Portable Archive (No Root Required)

```bash
tar -xzf scanCAD-0.1.0-alpha.0-linux-x86_64-portable.tar.gz
cd scanCAD-0.1.0-alpha.0-linux-x86_64-portable
./bin/scancad version
./bin/scancad doctor
./bin/scancad-desktop
```

To remove, delete the extracted folder.

## 4. Useful Offline CLI Commands

```bash
scancad check-contrast
scancad demo-export aama ref_aama.dxf
scancad demo-export astm ref_astm.dxf
scancad audit-dxf ref_aama.dxf --dialect aama --json
scancad demo-svg ref.svg
scancad demo-pdf a4 ref_a4.pdf
scancad digitize-image <photo.jpg|png|pgm> <out_dir> [--board-mm 320x220] [--polarity auto|dark|light] [--roi x,y,w,h]
```

Without a display server (`DISPLAY` / `WAYLAND_DISPLAY`), `scancad-desktop` exits cleanly with code `2` (`winit EventLoopError`).

## 5. Build from Source / Windows x64 Qualification

No Windows `.exe` or `.zip` installer was built in this Linux container (`NOT_RUN`). To build and test locally from `scanCAD-0.1.0-alpha.0-source.tar.gz` (pinned `rustc 1.100.1`):

- **Linux**:
  ```bash
  tar -xzf scanCAD-0.1.0-alpha.0-source.tar.gz
  cd scanCAD-0.1.0-alpha.0
  bash scripts/qualify_local.sh 0.1.0-alpha.0
  ```
- **Windows x64 (MSVC + optional NSIS)**:
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts\qualify_local.ps1 -Version "0.1.0-alpha.0" -RunNsisSmoke
  ```

## 6. Physical Acceptance Kit & Optitex PDS 25

Start at `acceptance_kit/README.md` (or `qa/acceptance_kit/README.md` in source):
- Print `ref_pattern_1to1_a4.svg` and `ref_rect_100x200_a4_portrait.svg` at **100% scale** (no fit-to-page).
- Verify the 100.0 mm bars and diagonals (`310.644 mm`, `288.444 mm`).
- Record capture, metrology, and Optitex PDS 25 import results in the included worksheets (`CAPTURE_AND_SMOKE_CHECKLIST.md`, `PHYSICAL_METROLOGY_WORKSHEET.md`, `OPTITEX_PDS25_WORKSHEET.md`).

## 7. Known External Blockers (`NOT_RUN`)

- Live X11/Wayland/`xvfb` desktop window launch & GPU rendering on Intel i3 integrated graphics
- Root `sudo dpkg -i` / `dpkg --remove` test on clean Ubuntu 22.04/24.04
- Native C++ OpenCV 4.x bindings (`opencv-calib`, `opencv-vision` adapter-boundary Rust tests pass `9/9` + `9/9`)
- Windows x64 MSVC GUI, NSIS installer, and portable ZIP build/smoke
- GitHub Actions CI run & authorized push to private `scanCAD-dev`
- Physical UVC webcam & Samsung Galaxy M20 USB MTP photo transfer tests
- Physical 100.0 mm print metrology & licensed Optitex PDS 25 AAMA/ASTM import
- Legal copyright holder confirmation (`OWN-01`)
