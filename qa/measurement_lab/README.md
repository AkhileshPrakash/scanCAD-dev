# Independent Garment Measurement & Barrel-Distortion Laboratory

## Reference Patterns Covered
Automated tests in `crates/geometry/tests/independent_garment_metrology.rs` validate exact analytical geometry for:
- T-shirt half-body and unfolded full-body blocks (mirror symmetry area invariant `2x`).
- Curved round neckline cubic Bézier arc length verified against 2048-step midpoint integration (`< 0.05 mm` error).
- V-neck notch projection, sleeve block, collar band (`400 × 35 mm`), shorts/trouser panel length (`1020 mm`).
- Notch relocation drift flagging (`<= 1.0 mm` pass vs `5.0 mm` flagged).
- Exact unit conversions (`254.00 mm` = `25.40 cm` = `10.000 in`).
- Scale invariance property (`perimeter ~ k`, `area ~ k²`).

## Investigation of Previously Reported 11.00 mm Barrel Distortion Error
- Source test: `crates/pipeline/examples/corpus_and_bench.rs` case `cond_barrel_dist` (`k1 = -0.06` radial barrel distortion) measured an uncorrected height/width deviation of **`11.00 mm`** when no camera lens profile was applied.
- Root cause: Wide/budget phone optics bow straight pattern edges inward/outward radially; planar homography alone cannot invert nonlinear radial distortion (`r²`, `r⁴`).
- Implemented correction: Brown-Conrady iterative undistortion (`crates/calibration/src/intrinsics.rs::undistort_pixel`) executed BEFORE planar homography (`crates/pipeline/src/digitize.rs`).
- Verified synthetic test: `scancad-pipeline::digitize::tests::lens_undistortion_reduces_barrel_distortion_error_below_one_mm` verifies error reduction below `1.0 mm` when calibrated with the matching intrinsic profile.
- **Honest status**: Uncalibrated phone photos will ALWAYS retain lens-distortion error (often 5–15 mm on wide lenses). Physical Samsung Galaxy M20 calibration profiles must be measured with a printed ChArUco board and verified against a steel ruler.
