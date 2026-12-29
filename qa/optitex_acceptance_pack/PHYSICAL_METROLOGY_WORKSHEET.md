# Physical Metrology Worksheet — scanCAD by Nexvora

**Status**: **`NOT_RUN`** (blank template until real physical captures are measured).  
**Important**: Targets below are engineering acceptance criteria from `docs/01_PRODUCT_REQUIREMENTS.md` and `docs/09_TEST_ACCEPTANCE.md` — **NOT** verified factory accuracy guarantees. Keep exports labeled **`DRAFT_UNCALIBRATED`** until every required physical check passes.

- **Station ID / Mount**: `________`
- **Camera / Phone Model & Mode**: `________` *(e.g., Samsung Galaxy M20 rear main camera, native full-res JPEG)*
- **Fixture Sheets Used**: `qa/acceptance_kit/ref_pattern_1to1_a4.svg` (Sheet 1, fiducials `260×170 mm`, diag `310.644 mm`) & `ref_rect_100x200_a4_portrait.svg` (Sheet 2, fiducials `160×240 mm`, diag `288.444 mm`)
- **Printed 100.0 mm Check Bars (actual ruler readings)**: Sheet 1 H=`____` V=`____` | Sheet 2 H=`____` V=`____`
- **Reference Instrument & Stated Uncertainty**: `________` *(steel ruler / digital caliper)*
- **Independent Held-Out Check Distances** *(must NOT be used to fit homography `H`)*: `REF_ASYM_160X110` `H1–D1 = 65.192 mm`, `D1→arc mid = 50.000 mm`, `BL→(30,110) = 114.018 mm`, `BL→(110,110) = 155.563 mm`; `REF_RECT_100X200` diag = `223.607 mm`.

## Measurement Table (Pre-Populated Reference Truth — `NOT_RUN`)

| Capture ID | Piece ID | Feature / Check | Reference Truth (mm / °) | Rectified Raw | Fitted | Optitex Imported | Signed Error | Repeat Spread (3+ shots) | Status |
|---|---|---|---|---|---|---|---|---|---|
| CAP-01..03 | `REF_ASYM_160X110` | Bottom straight edge | `160.000 mm` | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | Top straight edge | `80.000 mm` | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | Left / right straight | `80.000 / 60.000 mm` | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | 45° bevel length | `42.426 mm` | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | Quarter-circle arc (R=50) | `78.540 mm` (chord `70.711`) | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | Hole `H1` diameter | `12.000 mm` | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | Held-out `H1–D1` dist | `65.192 mm` | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | Held-out `D1→arc mid` | `50.000 mm` | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | V-notch `N1` / `N2` pos | `(80,0)` / `(0,40)` | | | | | | `NOT_RUN` |
| CAP-01..03 | `REF_ASYM_160X110` | Grainline `G1` len / angle | `100.000 mm` / `0.0°` | | | | | | `NOT_RUN` |
| CAP-04 (LED) | `REF_ASYM_160X110` | Bottom / `H1–D1` | `160.000 / 65.192 mm` | | | | | | `NOT_RUN` |
| CAP-05 (shadow) | `REF_ASYM_160X110` | Bottom / threshold note | `160.000 mm` | | | | | | `NOT_RUN` |
| CAP-06 (tilted) | `REF_ASYM_160X110` | Bottom / `H1–D1` / arc | `160.000 / 65.192 / 78.540` | | | | | | `NOT_RUN` |
| CAP-07 | `REF_RECT_100X200` | Width × Height | `100.000 × 200.000 mm` | | | | | | `NOT_RUN` |
| CAP-07 | `REF_RECT_100X200` | Diagonal | `223.607 mm` | | | | | | `NOT_RUN` |
| CAP-07 | `REF_RECT_100X200` | Grainline `RG1` len / angle | `120.000 mm` / `90.0°` | | | | | | `NOT_RUN` |
| CAP-09 (EXIF) | `REF_ASYM_160X110` | Orientation + Bottom | `160.000 mm` (bevel TL) | | | | | | `NOT_RUN` |
| CAP-10 (UVC) | `REF_ASYM_160X110` | Bottom / `H1–D1` | `160.000 / 65.192 mm` | | | | | | `NOT_RUN` |
| *(Add 8+ garment pieces × 3 shots for full V1 release gate)* | | | | | | | | | `NOT_RUN` |

## Approved Thresholds (Declared Supported Setup Only — NOT Guarantees)
- Max absolute straight distance / contour / notch / drill error: **`<= 1.0 mm`**
- Repeat capture spread: **`<= 1.0 mm`**
- Grainline angle error: **`<= 1.0°`**
- 100.0 mm printed check bar: **`<= 1.0 mm`**
- Never average away a single out-of-tolerance feature; report per-feature failures honestly.

Reviewer / Date (UTC): `________`  
Disposition: `[ ] PASS  [ ] FAIL  [ ] BLOCKED  [ ] INCONCLUSIVE`
