//! Pure Rust 4-point planar homography solver (8x8 Gaussian elimination with partial pivoting).
//!
//! Maps oriented undistorted pixel coordinates `(u, v)` to world coordinates `(X, Y)` in mm.
//! Manual 4-point solutions are ALWAYS labelled `CalibrationStatus::Provisional` because no
//! ChArUco intrinsic lens distortion profile has been applied.

use scancad_pattern_core::{
    CalibrationStatus, CaptureTransform, CheckDistance, CheckResidual, PixelPoint, WorldPointMm,
};

fn polygon_area_abs(pts: &[(f64, f64)]) -> f64 {
    let mut sum = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        sum += a.0 * b.1 - b.0 * a.1;
    }
    (sum * 0.5).abs()
}

fn is_strictly_convex_quad(pts: &[(f64, f64)]) -> bool {
    if pts.len() != 4 {
        return false;
    }
    let mut sign = 0.0f64;
    for i in 0..4 {
        let a = pts[i];
        let b = pts[(i + 1) % 4];
        let c = pts[(i + 2) % 4];
        let cross = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        if !cross.is_finite() || cross.abs() < 1e-6 {
            return false;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

fn solve_linear_system<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for col in 0..N {
        let mut pivot_row = col;
        let mut max_abs = a[col][col].abs();
        for (row, a_row) in a.iter().enumerate().skip(col + 1) {
            let val = a_row[col].abs();
            if val > max_abs {
                max_abs = val;
                pivot_row = row;
            }
        }
        if !max_abs.is_finite() || max_abs < 1e-12 {
            return None;
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            b.swap(col, pivot_row);
        }
        let pivot = a[col][col];
        for cell in &mut a[col][col..N] {
            *cell /= pivot;
        }
        b[col] /= pivot;
        for row in 0..N {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            for j in col..N {
                a[row][j] -= factor * a[col][j];
            }
            b[row] -= factor * b[col];
        }
    }
    if b.iter().all(|v| v.is_finite()) {
        Some(b)
    } else {
        None
    }
}

pub fn invert_3x3(m: &[f64; 9]) -> Option<[f64; 9]> {
    let [a, b, c, d, e, f, g, h, i] = *m;
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if !det.is_finite() || det.abs() < 1e-15 {
        return None;
    }
    let inv = 1.0 / det;
    Some([
        (e * i - f * h) * inv,
        (c * h - b * i) * inv,
        (b * f - c * e) * inv,
        (f * g - d * i) * inv,
        (a * i - c * g) * inv,
        (c * d - a * f) * inv,
        (d * h - e * g) * inv,
        (b * g - a * h) * inv,
        (a * e - b * d) * inv,
    ])
}

pub fn apply_homography(h: &[f64; 9], pt: PixelPoint) -> Option<WorldPointMm> {
    let denom = h[6] * pt.x + h[7] * pt.y + h[8];
    if !denom.is_finite() || denom.abs() < 1e-12 {
        return None;
    }
    let x = (h[0] * pt.x + h[1] * pt.y + h[2]) / denom;
    let y = (h[3] * pt.x + h[4] * pt.y + h[5]) / denom;
    WorldPointMm::new(x, y)
}

pub fn solve_planar_homography(
    id: impl Into<String>,
    source_id: Option<String>,
    pairs: &[(PixelPoint, WorldPointMm)],
    heldout_checks: &[CheckDistance],
) -> CaptureTransform {
    let transform_id = id.into();
    let rejected = |reason: String| CaptureTransform {
        id: transform_id.clone(),
        source_id: source_id.clone(),
        profile_id: None,
        homography_pixel_to_world: None,
        homography_world_to_pixel: None,
        sampling_mm_per_px: None,
        max_fit_residual_mm: None,
        check_residuals: Vec::new(),
        status: CalibrationStatus::Rejected,
        reason,
    };

    if pairs.len() < 4 {
        return CaptureTransform {
            id: transform_id,
            source_id,
            profile_id: None,
            homography_pixel_to_world: None,
            homography_world_to_pixel: None,
            sampling_mm_per_px: None,
            max_fit_residual_mm: None,
            check_residuals: Vec::new(),
            status: CalibrationStatus::Unverified,
            reason: "Four non-collinear pixel-to-mm correspondences are required.".to_string(),
        };
    }

    let pts = &pairs[..4];
    let px_pts: Vec<(f64, f64)> = pts.iter().map(|(p, _)| (p.x, p.y)).collect();
    let w_pts: Vec<(f64, f64)> = pts.iter().map(|(_, w)| (w.x, w.y)).collect();
    let px_area = polygon_area_abs(&px_pts);
    let w_area = polygon_area_abs(&w_pts);

    if px_area < 100.0 || w_area < 1.0 {
        return rejected("Degenerate or collinear correspondence quad.".to_string());
    }
    if !is_strictly_convex_quad(&px_pts) || !is_strictly_convex_quad(&w_pts) {
        return rejected(
            "Non-convex or self-intersecting (bowtie) correspondence quad rejected.".to_string(),
        );
    }

    let mut mat = [[0.0; 8]; 8];
    let mut rhs = [0.0; 8];
    for (idx, (p, w)) in pts.iter().enumerate() {
        let r0 = idx * 2;
        let r1 = r0 + 1;
        mat[r0] = [p.x, p.y, 1.0, 0.0, 0.0, 0.0, -p.x * w.x, -p.y * w.x];
        rhs[r0] = w.x;
        mat[r1] = [0.0, 0.0, 0.0, p.x, p.y, 1.0, -p.x * w.y, -p.y * w.y];
        rhs[r1] = w.y;
    }

    let Some(sol) = solve_linear_system(mat, rhs) else {
        return rejected("Homography linear system is singular or ill-conditioned.".to_string());
    };
    let h = [
        sol[0], sol[1], sol[2], sol[3], sol[4], sol[5], sol[6], sol[7], 1.0,
    ];
    let Some(h_inv) = invert_3x3(&h) else {
        return rejected("Computed homography matrix is not invertible.".to_string());
    };

    let mut max_fit_err = 0.0_f64;
    for (p, w) in pts {
        let Some(mapped) = apply_homography(&h, *p) else {
            return rejected("Forward projection failed (point mapped to infinity).".to_string());
        };
        let err = mapped.distance_mm(*w);
        if err > max_fit_err {
            max_fit_err = err;
        }
    }

    if max_fit_err > 0.5 {
        return rejected(format!(
            "Control-point residual {max_fit_err:.4} mm exceeds 0.500 mm limit."
        ));
    }

    let sampling = (w_area / px_area).sqrt();
    let mut check_residuals = Vec::new();
    for check in heldout_checks {
        if let (Some(wa), Some(wb)) = (
            apply_homography(&h, check.pixel_a),
            apply_homography(&h, check.pixel_b),
        ) {
            let computed_mm = wa.distance_mm(wb);
            let signed_error_mm = computed_mm - check.measured_mm;
            check_residuals.push(CheckResidual {
                id: check.id.clone(),
                label: check.label.clone(),
                expected_mm: check.measured_mm,
                computed_mm,
                signed_error_mm,
                abs_error_mm: signed_error_mm.abs(),
            });
        }
    }

    CaptureTransform {
        id: transform_id,
        source_id,
        profile_id: None,
        homography_pixel_to_world: Some(h),
        homography_world_to_pixel: Some(h_inv),
        sampling_mm_per_px: Some(sampling),
        max_fit_residual_mm: Some(max_fit_err),
        check_residuals,
        status: CalibrationStatus::Provisional,
        reason: "Manual 4-point homography solved (PROVISIONAL: no ChArUco lens distortion profile applied).".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_exact_scale_and_flip_y() {
        // 4 px/mm (0.25 mm/px), image height 1600 px mapping to 400 mm height
        let pairs = [
            (
                PixelPoint::new(0.0, 0.0).unwrap(),
                WorldPointMm::new(0.0, 400.0).unwrap(),
            ),
            (
                PixelPoint::new(2400.0, 0.0).unwrap(),
                WorldPointMm::new(600.0, 400.0).unwrap(),
            ),
            (
                PixelPoint::new(2400.0, 1600.0).unwrap(),
                WorldPointMm::new(600.0, 0.0).unwrap(),
            ),
            (
                PixelPoint::new(0.0, 1600.0).unwrap(),
                WorldPointMm::new(0.0, 0.0).unwrap(),
            ),
        ];
        let check = CheckDistance {
            id: "chk1".into(),
            label: "Center 100mm".into(),
            pixel_a: PixelPoint::new(1000.0, 800.0).unwrap(),
            pixel_b: PixelPoint::new(1400.0, 800.0).unwrap(),
            measured_mm: 100.0,
        };
        let t = solve_planar_homography("t1", None, &pairs, &[check]);
        assert_eq!(t.status, CalibrationStatus::Provisional);
        assert!((t.sampling_mm_per_px.unwrap() - 0.25).abs() < 1e-6);
        assert!(t.check_residuals[0].abs_error_mm < 1e-6);
    }

    #[test]
    fn rejects_collinear_points() {
        let pairs = [
            (
                PixelPoint::new(0.0, 0.0).unwrap(),
                WorldPointMm::new(0.0, 0.0).unwrap(),
            ),
            (
                PixelPoint::new(100.0, 0.0).unwrap(),
                WorldPointMm::new(100.0, 0.0).unwrap(),
            ),
            (
                PixelPoint::new(200.0, 0.0).unwrap(),
                WorldPointMm::new(200.0, 0.0).unwrap(),
            ),
            (
                PixelPoint::new(300.0, 0.0).unwrap(),
                WorldPointMm::new(300.0, 0.0).unwrap(),
            ),
        ];
        let t = solve_planar_homography("t_bad", None, &pairs, &[]);
        assert_eq!(t.status, CalibrationStatus::Rejected);
    }
}
