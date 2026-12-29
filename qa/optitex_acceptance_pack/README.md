# scanCAD by Nexvora — Optitex PDS 25 Acceptance Pack

**Status:** `NOT VERIFIED` in licensed Optitex PDS 25 (no licensed installation available in the build sandbox).  
**Format revisions:** `AAMA-R12-DRAFT-2` | `ASTM-D6673-R12-DRAFT-2` | `GENERIC-R12-DRAFT-1`

## Contents
- `01_Single_Garments_AAMA/`: Real digitized corpus exports (bodice front/back, sleeve, collar, shorts/trouser front, pocket, asymmetric cutout) + canonical `ref_rect_100x200_aama.dxf`.
- `02_Single_Garments_ASTM/`: Matching ASTM D6673 R12 draft exports across the same garments + `ref_rect_100x200_astm.dxf`.
- `03_Generic_DXF/`: Generic R12 ASCII DXF reference (`ref_rect_100x200_generic.dxf`).
- `04_Multi_Piece_and_Fold/`: Separate multi-piece exports (AAMA/ASTM/Generic), 1:1 SVG sheet, tiled A4 1:1 PDF, measurements CSV.
- `05_Graded_Size_Sets/`: Explicitly graded size set (`XS, S, M, L, XL`, base `M`, user-entered `dx=12.5 mm`, `dy=15.0 mm` per step — never auto-invented).
- `06_Validation_Reports/`: Pure-Rust `audit-dxf` summary, export QC reports (`.md`/`.json`), `verify_dxf` outputs, `corpus_results.json`, `ref_pattern_truth.json`.

## Layer Mapping Summary (Verify in Optitex PDS 25 Import Dialog)
| Feature | AAMA (`AAMA-R12-DRAFT-2`) | ASTM D6673 (`ASTM-D6673-R12-DRAFT-2`) |
|---|---|---|
| Piece boundary (cut/sew) | Layer `1` | Layer `1` |
| Turn/sew/draft internal line | Layer `8` | Layer `8` |
| Cutout / internal hole | Layer `11` | Layer `11` |
| Drill hole | Layer `13` | Layer `13` |
| Grainline | Layer `7` | Layer `7` |
| Notch | Layer `4` | Layer `4` |
| Piece annotation / text | Layer `19` | Layer `15` |

## Units & Scale Verification
- Expected DXF units: **millimetres (`$INSUNITS = 4`, metric 1:1)**.
- Canonical reference rectangle: **100.00 mm × 200.00 mm**, area **20,000.00 mm²**.
- Graded sizes (`M` base, `dx=12.5 mm`, `dy=15.0 mm`):
  - `XS`: `75.00 × 170.00 mm` (`12,750.0 mm²`)
  - `S`: `87.50 × 185.00 mm` (`16,187.5 mm²`)
  - `M`: `100.00 × 200.00 mm` (`20,000.0 mm²`)
  - `L`: `112.50 × 215.00 mm` (`24,187.5 mm²`)
  - `XL`: `125.00 × 230.00 mm` (`28,750.0 mm²`)

## Optitex PDS 25 Import Checklist
1. Open Optitex PDS 25 → **File → Data Exchange → Import from CAD/CAM Files**.
2. Select **AAMA** for `01_Single_Garments_AAMA/*.dxf`, **ASTM** for `02_Single_Garments_ASTM/*.dxf`, or **AutoCAD DXF** for `03_Generic_DXF/*.dxf`.
3. Confirm import units = **mm (1:1)** — do NOT enable auto-scale.
4. Measure `ref_rect_100x200_*.dxf`: verify **W = 100.00 mm ± 0.10 mm**, **H = 200.00 mm ± 0.10 mm**.
5. Confirm closed cut boundary, V-notch orientation & depth, drill hole center/radius, grainline angle, cutout (`Layer 11`), and piece text (`Layer 19` AAMA / `Layer 15` ASTM).
6. Import all 5 graded DXFs (`05_Graded_Size_Sets/`), overlay in PDS, and verify every size bbox matches the table above.
7. Record screenshots, warnings, and **PASS / FAIL** per dialect in `OPTITEX_PDS25_WORKSHEET.md`. Do NOT treat draft exports as factory-ready until accepted by an independent operator.
