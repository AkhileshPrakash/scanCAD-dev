# Optitex PDS 25 Import Verification Worksheet — scanCAD by Nexvora

**Status**: **`NOT_RUN`** (blank template until executed on a legitimately licensed Optitex PDS 25 installation).  
**Important**: Current AAMA/ASTM layer assignments (`1/4/7/8/13/14/19`) are **provisional R12 numeric drafts** (`crates/apparel-dxf/src/{aama,astm}.rs`), **UNVERIFIED** against Optitex PDS 25 until this worksheet is completed with screenshots and measured values.

- **Optitex PDS 25 exact version / build**: `________`
- **Windows edition / build**: `________`
- **DXF dialect tested** *(run separate copy of this sheet for each)*: `[ ] AAMA` / `[ ] ASTM`
- **Test fixture imported**:
  - `[ ] qa/acceptance_kit/ref_pattern_aama_draft.dxf` (or `ref_pattern_astm_draft.dxf`) — independent reference fixture
  - `[ ] scanCAD exported sample (.dxf + qc_report.json)` — from live `CAP-01`/`CAP-07` capture
- **Input DXF filename & SHA-256**: `________`
- **Working units & import dialog settings**: Metric (`mm`), **Scale = 1:1** *(NEVER fix dimension errors by arbitrary scaling)*
- **Import dialog screenshot path**: `________`

## Step-by-Step Optitex PDS 25 Import Procedure

1. Launch licensed **Optitex PDS 25** on Windows and confirm working units are **centimeters/millimeters (Metric)** — record exact display unit setting.
2. *(Optional comparison baseline, where licence permits)*: Export a known simple piece from Optitex PDS 25 as AAMA and/or ASTM DXF to compare exact layer/entity conventions; record hash only (never commit proprietary binaries).
3. Open **File → Data Exchange → Import** (or your PDS 25 build's equivalent CAD Exchange dialog). Select matching profile: **AAMA** for `*_aama*.dxf`, **ASTM** for `*_astm*.dxf`.
4. Confirm import scale = **1.0 / 1:1**, **units = Metric (mm)**, no auto-mirror, no auto-grading, no auto-seam generation. Screenshot the import dialog before clicking OK.
5. Inspect piece count, block/piece names, orientation (verify 45° bevel on `REF_ASYM_160X110` is **top-left**, NOT mirrored!), and any import warning log messages.
6. Measure every item in the tables below using Optitex's native measure tools (**no manual scaling or smoothing**). Record exact observed values and signed/absolute errors.
7. Test saving as a **new `.pds` file** (never overwrite the source `.dxf`). Close and reopen the `.pds` to confirm persistence of all features.
8. Repeat Steps 3–7 **separately** for the second dialect (ASTM after AAMA, or mark `BLOCKED` if that dialect is unavailable in your PDS 25 licence).

## Provisional Layer Mapping Under Test (AC1009 R12 ASCII)

| Layer | Semantic Role | Expected DXF Entity | Verified in PDS 25? | Notes / Mismatch |
|---|---|---|---|---|
| `1` | Cut boundary & internal cutout hole | Closed `POLYLINE` (`flags=1`), `CIRCLE` | `NOT_RUN` | Check if hole `H1` imports as internal contour vs hole/cutout |
| `4` | Notches (V-notch wings) | Two `LINE` segments meeting at apex | `NOT_RUN` | Check whether PDS 25 recognizes V-notch semantics vs plain lines |
| `7` | Grainline | `LINE` (directed start → end) | `NOT_RUN` | Check recognized grain angle & direction |
| `8` | Internal stitch / fold guide | `LINE` | `NOT_RUN` | Check internal line import |
| `13` | Drill point | `POINT` | `NOT_RUN` | Check drill recognition & exact `(x, y)` |
| `14` | Sew line *(when piece has sew boundary)* | Closed `POLYLINE` | `NOT_RUN` | Reference fixture omits sew line; test with scanCAD export containing sew line |
| `19` | Piece name / draft label | `TEXT` | `NOT_RUN` | Verify `Piece Name:` and `DRAFT_UNVERIFIED_PROVISIONAL` remain visible |

## Exact Expected Entities & Pass/Fail Recording Table

*(Ground truth from `qa/acceptance_kit/ref_pattern_truth.json`; target threshold `<= 1.0 mm` / `<= 1.0°` from `docs/09_TEST_ACCEPTANCE.md`.)*

| Check | Expected Value | Observed in PDS 25 | Abs Error | Limit | Evidence / Screenshot | Status |
|---|---|---|---|---|---|---|
| Piece count | `2` (`REF_ASYM_160X110`, `REF_RECT_100X200`) | | | exact | | `NOT_RUN` |
| Piece names (unique, no truncation collision) | `REF_ASYM_160X110`, `REF_RECT_100X200` | | | exact | | `NOT_RUN` |
| Orientation / mirroring (`REF_ASYM_160X110`) | 45° bevel **top-left**, arc **top-right** | | | exact | | `NOT_RUN` |
| `REF_RECT_100X200` width × height | `100.000 × 200.000 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_RECT_100X200` diagonal | `223.607 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_RECT_100X200` perimeter / area | `600.000 mm` / `20000.0 mm²` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_RECT_100X200` V-notch `RN1` | Bottom `(50.0, 0.0)`, width `6.0`, depth `5.0 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_RECT_100X200` drill `RD1` | Center `(50.0, 100.0)` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_RECT_100X200` grainline `RG1` | Length `120.000 mm`, angle `90.0°` | | | `<= 1.0 mm` / `<= 1.0°` | | `NOT_RUN` |
| `REF_RECT_100X200` internal line `RI1` | Horizontal `100.000 mm` at `y=150.0` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_ASYM_160X110` bounding box W × H | `160.000 × 110.000 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_ASYM_160X110` straight edges | B `160.0`, R `60.0`, T `80.0`, L `80.0`, bevel `42.426 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_ASYM_160X110` curve arc length (R=50) | `78.540 mm` (chord `70.711 mm`) | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_ASYM_160X110` perimeter | `500.966 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_ASYM_160X110` cutout hole `H1` | Center `(45.0, 55.0)`, `Ø 12.000 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_ASYM_160X110` drill `D1` | Center `(110.0, 60.0)`; `D1→arc = 50.0 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_ASYM_160X110` V-notches `N1` & `N2` | `N1`: `(80,0)` `6×5`; `N2`: `(0,40)` `5×4 mm` | | | `<= 1.0 mm` | | `NOT_RUN` |
| `REF_ASYM_160X110` grainline `G1` | Length `100.000 mm`, angle `0.0°` | | | `<= 1.0 mm` / `<= 1.0°` | | `NOT_RUN` |
| `REF_ASYM_160X110` internal line `I1` | Horizontal `80.000 mm` at `y=80.0` | | | `<= 1.0 mm` | | `NOT_RUN` |
| Boundary closure & no self-intersections | Both closed, zero extra/missing segments | | | exact | | `NOT_RUN` |
| Save as new `.pds` & reopen | Saves cleanly; source `.dxf` untouched | | | exact | | `NOT_RUN` |

## Recorded Dialect Findings & Required Writer Changes
*(Note any dropped features, approximated curves, layer-number changes, or R12 header warnings such as `$INSUNITS`/`$MEASUREMENT`.)*

`________`

- **Reviewer / Date (UTC)**: `________`
- **Disposition**: `[ ] PASS  [ ] FAIL  [ ] BLOCKED  [ ] INCONCLUSIVE`
