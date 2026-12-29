# Capture, Scale & OS Install/GUI Smoke Checklist — scanCAD by Nexvora

**Status**: **`NOT_RUN`** (blank owner template; fill in actual measurements, hashes, and screenshots).  
**Important**: Targets below come from `docs/01_PRODUCT_REQUIREMENTS.md` and `docs/09_TEST_ACCEPTANCE.md`. They are **acceptance thresholds**, not guaranteed factory accuracy. Keep all uncalibrated exports labeled **`DRAFT_UNCALIBRATED`**.

- **Candidate source bundle SHA-256**: `________`
- **Build commit SHA (`scanCAD-dev`)**: `________`
- **Tester / Date (UTC)**: `________`

---

## A. Printed 1:1 Reference Sheet & 100.0 mm Scale Verification

Reference files: `qa/acceptance_kit/ref_pattern_1to1_a4.svg` (Sheet 1, A4 Landscape) and `qa/acceptance_kit/ref_rect_100x200_a4_portrait.svg` (Sheet 2, A4 Portrait).  
Printer model / paper weight / viewer & scale setting: `________` (must be **100% / Actual Size, Fit-to-Page OFF**).  
Ruler / caliper model & stated uncertainty: `________` (e.g., ±0.5 mm steel ruler or ±0.05 mm digital caliper).

| Check | Expected (mm) | Measured (mm) | Abs Error (mm) | Limit | Status |
|---|---|---|---|---|---|
| Sheet 1 horizontal check bar | `100.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 1 vertical check bar | `100.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 1 fiducial span W (`F0–F1` / `F3–F2`) | `260.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 1 fiducial span H (`F0–F3` / `F1–F2`) | `170.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 1 diagonal `F0–F2` / `F1–F3` | `310.644` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 1 piece straight bottom (`REF_ASYM_160X110`) | `160.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 1 piece hole `H1` diameter | `12.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 1 `D1` to arc (`160,60` / mid / `110,110`) | `50.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 2 horizontal check bar | `100.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 2 vertical check bar | `100.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 2 fiducial span (`160 × 240`) | `160.0 / 240.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 2 diagonal `F0–F2` / `F1–F3` | `288.444` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 2 rect width × height (`REF_RECT_100X200`) | `100.0 × 200.0` | | | `<= 1.0` | `NOT_RUN` |
| Sheet 2 rect diagonal | `223.607` | | | `<= 1.0` | `NOT_RUN` |

---

## B. Photo Capture Setup — Samsung Galaxy M20 & UVC Webcam

### Samsung Galaxy M20 Setup (MTP File Transfer — No USB Debugging / No Root)
1. Mount phone rigidly above flat work surface (tripod/arm, roughly parallel to table).
2. Use **rear main camera** at native full resolution.
3. **OFF**: ultrawide lens, digital zoom, portrait/bokeh, beauty/filters, auto-crop, HDR ghosting if unstable.
4. Use **2 s / 3 s shutter timer** (or voice/remote) to eliminate hand shake; tap focus cleanly on pattern edge.
5. Verify entire sheet **plus all 4 fiducials (`F0–F3`)** sit comfortably inside frame (nominal sampling target **`<= 0.5 mm/px`**).
6. Connect via USB data cable → select **USB File Transfer (MTP)** on phone → copy **original JPEG** from `DCIM/Camera/` via OS file manager (**never** send through WhatsApp/messaging apps that recompress or strip EXIF).
7. Record original file size, resolution, EXIF orientation tag, and SHA-256 before importing into `scanCAD`. Confirm original SHA-256 is unchanged after import.

### UVC Webcam Setup (Windows Media Foundation / Ubuntu V4L2)
1. Plug directly into USB port (avoid unpowered hubs); close other camera apps.
2. Ubuntu check: `lsusb && v4l2-ctl --list-devices` and `v4l2-ctl --device /dev/videoX --list-formats-ext`.
3. Windows check: Camera privacy permission enabled, Device Manager lists UVC camera without warning icon.
4. Record actual native still/stream mode (never upscale lower-res stream to claim higher precision).
5. Test disconnect/reconnect recovery: unplug during preview, confirm clear error message and zero crash, replug and recover.

### Capture Matrix (Minimum Required Variation Set)

| Capture ID | Device & Mode | Sheet | Lighting Condition | Camera Angle / Perspective | Surface / Background | EXIF Tag | Original SHA-256 | Notes | Status |
|---|---|---|---|---|---|---|---|---|---|
| CAP-01 | Samsung M20 rear main | Sheet 1 | Diffuse daylight (no harsh shadow) | Overhead perpendicular (~0°) | Flat matte table | | | Baseline repeat 1/3 | `NOT_RUN` |
| CAP-02 | Samsung M20 rear main | Sheet 1 | Diffuse daylight | Overhead perpendicular (~0°) | Flat matte table | | | Baseline repeat 2/3 | `NOT_RUN` |
| CAP-03 | Samsung M20 rear main | Sheet 1 | Diffuse daylight | Overhead perpendicular (~0°) | Flat matte table | | | Baseline repeat 3/3 | `NOT_RUN` |
| CAP-04 | Samsung M20 rear main | Sheet 1 | Warm indoor LED | Overhead perpendicular (~0°) | Flat matte table | | | Color temp / white balance check | `NOT_RUN` |
| CAP-05 | Samsung M20 rear main | Sheet 1 | Mixed daylight + side shadow | Overhead perpendicular (~0°) | Flat matte table | | | Threshold / shadow rejection check | `NOT_RUN` |
| CAP-06 | Samsung M20 rear main | Sheet 1 | Diffuse daylight | Moderate tilt (~15°–20° keystone) | Flat matte table | | | 4-fiducial homography test | `NOT_RUN` |
| CAP-07 | Samsung M20 rear main | Sheet 2 | Diffuse daylight | Overhead perpendicular (~0°) | Flat matte table | | | `100×200 mm` Optitex ref | `NOT_RUN` |
| CAP-08 | Samsung M20 rear main | Cut cardboard | Diffuse daylight | Overhead perpendicular (~0°) | Dark mat (light-on-dark) | | | Auto-polarity + ROI clutter test | `NOT_RUN` |
| CAP-09 | Samsung M20 rotated 90° | Sheet 1 | Diffuse daylight | Portrait phone orientation | Flat matte table | `6` or `8` | | EXIF rotation verification | `NOT_RUN` |
| CAP-10 | UVC Webcam (mode: `___`) | Sheet 1 | Diffuse daylight | Overhead mount | Flat matte table | N/A | | USB UVC capture + unplug test | `NOT_RUN` |

*(For the full V1 metrology release gate in `docs/09_TEST_ACCEPTANCE.md`, expand to **>= 10 distinct pieces × >= 3 captures each** covering smallest, largest, straight, curved, and notched pieces.)*

---

## C. Approved Acceptance Thresholds (Targets — NOT Guarantees)

| Metric | Approved Target | Source | Observed Worst Case | Status |
|---|---|---|---|---|
| Max abs straight-distance error | `<= 1.0 mm` | `docs/01`, `docs/09` | | `NOT_RUN` |
| Max abs bidirectional contour error | `<= 1.0 mm` | `docs/01`, `docs/09` | | `NOT_RUN` |
| Max abs notch / drill position error | `<= 1.0 mm` | `docs/01`, `docs/09` | | `NOT_RUN` |
| Repeat capture spread (same piece, 3+ shots) | `<= 1.0 mm` | `docs/01`, `docs/09` | | `NOT_RUN` |
| Grainline angle error | `<= 1.0°` | `docs/01`, `docs/09` | | `NOT_RUN` |
| 100.0 mm check bar error | `<= 1.0 mm` | `docs/09` | | `NOT_RUN` |
| Nominal sampling density (preferred) | `<= 0.5 mm/px` | `docs/01` | | `NOT_RUN` |
| Idle memory working set / RSS | `<= 200 MiB` | `docs/01`, `docs/09` | | `NOT_RUN` |
| Peak memory on 12 MP single job | `<= 1 GiB (1024 MiB)` | `docs/01`, `docs/09` | | `NOT_RUN` |
| 12 MP job duration (i3 10th-gen SSD / i3 3rd-gen) | `<= 15 s` / `<= 30 s` | `docs/01`, `docs/09` | | `NOT_RUN` |
| Installer size aim | `<= 150 MB` | `docs/01`, `docs/09` | | `NOT_RUN` |

---

## D. Ubuntu 22.04 / 24.04 & Windows x64 Install, Uninstall & GUI Input Smoke Checklist

| Step | Action | Expected Result | Ubuntu 22.04 | Ubuntu 24.04 | Windows x64 |
|---|---|---|---|---|---|
| S01 | Verify package SHA-256 (`SHA256SUMS*.txt`) | Matches recorded checksum exactly | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S02 | Disconnect internet; install `.deb` / `setup.exe` (or extract portable archive) on clean user account without Rust/Node/Python | Clean install with zero missing libs or network prompts | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S03 | Launch `scancad-desktop` from app menu / executable | Window opens cleanly on Intel integrated GPU; displays `scanCAD by Nexvora` | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S04 | Click through all 10 workspace screens | Zero crashes, zero hangs, legible text/contrast, clean resize | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S05 | Import `CAP-01` JPEG/PNG (and test `CAP-09` EXIF rotated) | Image displays right-side-up; original file SHA-256 unchanged | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S06 | Enter ROI + 4-fiducial board dims (`260x170 mm` Sheet 1 / `160x240 mm` Sheet 2); run Digitize | Proposes contour + features; uncalibrated status stays explicit | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S07 | Test CAD canvas input: mouse wheel zoom at cursor, drag pan, select/move vertex, snap, toggle mm/cm/in | World point stays anchored on zoom; smooth pan; live dims update | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S08 | Test V/U notch, drill, grainline add/confirm/reject + **Undo / Redo** | Undo/Redo restores exact geometry & invalidates prior review state | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S09 | Save project (external folder outside install dir), close app, reopen project | All pieces, features, units, and provenance match identically | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S10 | Export Draft AAMA & ASTM DXF + SVG + PDF + QC report | Files written atomically; clearly labeled `DRAFT_UNCALIBRATED` if unverified | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S11 | Run CLI `scancad doctor` & `scancad audit-dxf <exported.dxf>` | Reports `BUILTIN_PURE_RUST`; audit exit `0` (bad DXF exit `2`) | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S12 | Verify **Uninstall** (`sudo dpkg --remove scancad` / Windows silent `/S` uninstall) | App binary removed; **external user project folder & saved exports remain intact** | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |
| S13 | Verify zero outbound network traffic during full offline run (REQ-12/16) | Works 100% offline; zero unexpected connections | `NOT_RUN` | `NOT_RUN` | `NOT_RUN` |

Reviewer / Date: `________`  
Overall Disposition: `[ ] PASS  [ ] FAIL  [ ] BLOCKED  [ ] INCONCLUSIVE`
