# Optitex PDS 25 Import Verification Checklist
- [ ] Import `10-Optitex-Acceptance/01_Single_Garments_AAMA/*.dxf` using Optitex **AAMA** importer (1:1 mm).
- [ ] Import `10-Optitex-Acceptance/02_Single_Garments_ASTM/*.dxf` using Optitex **ASTM** importer (1:1 mm).
- [ ] Verify `ref_rect_100x200_*.dxf` measures exactly **100.00 mm × 200.00 mm**.
- [ ] Confirm AAMA piece text (`Layer 19`) and ASTM piece text (`Layer 15`), cutouts (`Layer 11`), notches (`Layer 4`), grainlines (`Layer 7`), drill holes (`Layer 13`).
- [ ] Import all 5 graded DXFs (`05_Graded_Size_Sets/`), overlay sizes, confirm exact bboxes.
- [ ] Record any warnings/rejections in `OPTITEX_PDS25_WORKSHEET.md`.
