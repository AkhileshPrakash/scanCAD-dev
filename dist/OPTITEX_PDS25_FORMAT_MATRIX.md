# Optitex PDS 25 Format Compatibility Matrix — scanCAD by Nexvora

**Verification Status:** Format taxonomy verified against official Optitex PDS 25 documentation (`search_web` completed 2026-12-29). **Actual import into a licensed Optitex PDS 25 workstation remains `NOT_RUN` / `UNVERIFIED`.**

## 1. Format Support Matrix

| Format | Extension(s) | Category | Optitex PDS 25 Support | scanCAD Export Status | Honesty / Notes |
|---|---|---|---|---|---|
| **AAMA DXF** | `.dxf` | Universal open apparel standard | Supported (Import/Export) | **Implemented (Draft)** (`crates/apparel-dxf/src/aama.rs`) | Verified static layer mapping (`LAYER_TEXT="19"`, `LAYER_CUTOUT="11"`). **NOT yet imported in licensed Optitex PDS 25.** |
| **ASTM D6673 DXF** | `.dxf` | Universal open apparel standard | Supported (Import/Export) | **Implemented (Draft)** (`crates/apparel-dxf/src/astm.rs`) | Verified static layer mapping (`LAYER_TEXT="15"`, `LAYER_CUTOUT="11"`). **NOT yet imported in licensed Optitex PDS 25.** |
| **AutoCAD / Standard DXF** | `.dxf` | Open CAD geometry | Supported (Import/Export) | **Implemented (Generic DXF)** | Geometry only — lacks apparel-specific seam/notch/grade semantics. |
| **Gerber AccuMark** | `.zip` | Direct 3rd-party converter | Supported (Optitex converter) | **NOT implemented** | Proprietary multi-file archive; requires licensed validation. |
| **Lectra Modaris** | `.mdl` | Direct 3rd-party converter | Supported (Optitex converter) | **NOT implemented** | Proprietary binary format; do NOT fabricate. |
| **Investronica** | `.exp` | Direct 3rd-party converter | Supported (Optitex converter) | **NOT implemented** | Proprietary format; do NOT fabricate. |
| **Optitex PDS** | `.pds` | Native Optitex proprietary | Native | **NOT implemented (by policy)** | Proprietary binary format. scanCAD will **never** rename `.dxf` to `.pds` or fabricate proprietary headers. |
| **Optitex DSN / RUL** | `.dsn`, `.rul` | Native Optitex proprietary | Native | **NOT implemented (by policy)** | Proprietary design/grading rule formats; use AAMA/ASTM DXF exchange instead. |
| **Adobe Illustrator / EPS** | `.ai`, `.eps` | Vector interchange | Supported | **NOT implemented** | Out of scope for `0.2.0-alpha.0`. |
| **HPGL / HPGL-2 / ISO / NC** | `.plt`, `.hpgl`, `.iso`, `.nc` | Plotter / cutter output | Supported | **NOT implemented** | Downstream marker/cutter formats; Optitex PDS handles plotting natively. |
| **IGES** | `.igs`, `.iges` | 3D surface interchange | Supported (3D) | **NOT implemented** | scanCAD targets 2D physical pattern digitization. |

## 2. Semantic Fidelity Rules Enforced by scanCAD
1. **Never silently drop semantic pattern features** — explicit warnings emitted for unsupported entities, unverified layers, or missing metadata.
2. **Never infer unseen seam allowance** — cut lines vs sew lines are exported strictly from operator-verified data.
3. **Never silently scale** — uncalibrated captures are permanently tagged `UNCALIBRATED` / `UNCALIBRATED_INCOMPLETE_MARKERS`.
4. **Atomic writes** — all DXF exports write to temp file + flush + atomic rename to prevent corrupted half-written files.

## 3. Local Optitex PDS 25 Acceptance Procedure
When a licensed Optitex PDS 25 host is available, follow `qa/manual/OPTITEX_PDS25_WORKSHEET.md` using the synthetic fixtures inside `qa/optitex_acceptance_pack/` and record:
- Exact Optitex PDS 25 build number.
- Imported piece count vs expected.
- Measured width/height/perimeter error in mm (must verify 1:1 scale, zero silent unit conversion).
- Presence and correctness of grainline, notches (slit/V/U), drill/internal cutouts, piece names, and seam allowance.
- Screenshots of any import warnings or layer remapping dialogs.
