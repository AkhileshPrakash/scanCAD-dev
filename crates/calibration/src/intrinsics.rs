//! Intrinsic lens calibration parameters, Brown-Conrady undistortion point model,
//! independent physical scale verification, and station drift check records.

use scancad_pattern_core::{CalibrationStatus, CheckResidual, PixelPoint};

/// Brown-Conrady pinhole + radial/tangential distortion model (`k1, k2, p1, p2, k3`).
#[derive(Debug, Clone, PartialEq)]
pub struct IntrinsicLensModel {
    pub fx: f64,
    pub fy: f64,
    pub cx: f64,
    pub cy: f64,
    pub k1: f64,
    pub k2: f64,
    pub p1: f64,
    pub p2: f64,
    pub k3: f64,
    pub image_width_px: u32,
    pub image_height_px: u32,
    pub views_used: u32,
    pub mean_reprojection_err_px: f64,
}

impl IntrinsicLensModel {
    pub fn to_matrix_row_major(&self) -> [f64; 9] {
        [self.fx, 0.0, self.cx, 0.0, self.fy, self.cy, 0.0, 0.0, 1.0]
    }

    pub fn distortion_coeffs(&self) -> Vec<f64> {
        vec![self.k1, self.k2, self.p1, self.p2, self.k3]
    }

    /// Applies forward distortion to a normalized camera coordinate `(xn, yn)`.
    pub fn distort_pixel(&self, pt: PixelPoint) -> PixelPoint {
        if !pt.x.is_finite()
            || !pt.y.is_finite()
            || !self.fx.is_finite()
            || !self.fy.is_finite()
            || self.fx.abs() < 1e-9
            || self.fy.abs() < 1e-9
        {
            return pt;
        }
        let x = (pt.x - self.cx) / self.fx;
        let y = (pt.y - self.cy) / self.fy;
        let r2 = x * x + y * y;
        let r4 = r2 * r2;
        let r6 = r4 * r2;
        let radial = 1.0 + self.k1 * r2 + self.k2 * r4 + self.k3 * r6;
        let xd = x * radial + 2.0 * self.p1 * x * y + self.p2 * (r2 + 2.0 * x * x);
        let yd = y * radial + self.p1 * (r2 + 2.0 * y * y) + 2.0 * self.p2 * x * y;
        PixelPoint {
            x: self.fx * xd + self.cx,
            y: self.fy * yd + self.cy,
        }
    }

    /// Damped iterative undistortion (`distorted px -> ideal pinhole px`).
    /// Safe for strong wide-angle barrel distortion (`k1 <= -0.18`) and invalid focal lengths.
    pub fn undistort_pixel(&self, distorted: PixelPoint, iterations: usize) -> PixelPoint {
        if !distorted.x.is_finite()
            || !distorted.y.is_finite()
            || !self.fx.is_finite()
            || !self.fy.is_finite()
            || self.fx.abs() < 1e-9
            || self.fy.abs() < 1e-9
        {
            return distorted;
        }
        let xd = (distorted.x - self.cx) / self.fx;
        let yd = (distorted.y - self.cy) / self.fy;
        let mut x = xd;
        let mut y = yd;
        for _ in 0..iterations.clamp(1, 30) {
            let r2 = x * x + y * y;
            let r4 = r2 * r2;
            let r6 = r4 * r2;
            let radial = 1.0 + self.k1 * r2 + self.k2 * r4 + self.k3 * r6;
            if !radial.is_finite() || radial < 0.1 {
                break;
            }
            let dx = 2.0 * self.p1 * x * y + self.p2 * (r2 + 2.0 * x * x);
            let dy = self.p1 * (r2 + 2.0 * y * y) + 2.0 * self.p2 * x * y;
            let nx = (xd - dx) / radial;
            let ny = (yd - dy) / radial;
            if !nx.is_finite() || !ny.is_finite() {
                break;
            }
            // Damped step prevents oscillation on steep wide-angle barrel distortion near corners.
            let step_x = nx - x;
            let step_y = ny - y;
            let err = step_x.hypot(step_y);
            if err < 1e-9 {
                x = nx;
                y = ny;
                break;
            }
            let damp = if err > 0.25 { 0.5 } else { 1.0 };
            x += damp * step_x;
            y += damp * step_y;
        }
        let out_x = self.fx * x + self.cx;
        let out_y = self.fy * y + self.cy;
        if out_x.is_finite() && out_y.is_finite() {
            PixelPoint { x: out_x, y: out_y }
        } else {
            distorted
        }
    }
}

/// Evaluates independent physical scale check measurements against the provisional `<= 1.0 mm` budget.
pub fn evaluate_scale_checks(
    residuals: &[CheckResidual],
    max_allowed_err_mm: f64,
    has_intrinsic_profile: bool,
) -> (CalibrationStatus, String) {
    if residuals.is_empty() {
        return (
            CalibrationStatus::Provisional,
            "No independent held-out scale checks supplied; calibration remains PROVISIONAL."
                .to_string(),
        );
    }
    let max_abs = residuals
        .iter()
        .map(|r| r.abs_error_mm)
        .fold(0.0f64, f64::max);
    if !max_abs.is_finite() {
        return (
            CalibrationStatus::Rejected,
            "Non-finite calibration residual detected.".to_string(),
        );
    }
    if max_abs > max_allowed_err_mm {
        return (
            CalibrationStatus::Rejected,
            format!(
                "Independent check max error {max_abs:.3} mm exceeds budget {max_allowed_err_mm:.3} mm; retake or recalibrate."
            ),
        );
    }
    if !has_intrinsic_profile {
        return (
            CalibrationStatus::Provisional,
            format!(
                "Held-out scale checks passed ({max_abs:.3} mm), but no intrinsic lens profile is attached; remains PROVISIONAL."
            ),
        );
    }
    (
        CalibrationStatus::VerifiedSetup,
        format!(
            "Setup checks passed (max abs error {max_abs:.3} mm <= {max_allowed_err_mm:.3} mm)."
        ),
    )
}

/// Station drift log entry for ongoing repeatability tracking.
#[derive(Debug, Clone, PartialEq)]
pub struct DriftLogEntry {
    pub timestamp_utc: String,
    pub station_label: String,
    pub expected_span_mm: f64,
    pub measured_span_mm: f64,
    pub abs_error_mm: f64,
    pub status: CalibrationStatus,
}

impl DriftLogEntry {
    pub fn record(
        timestamp_utc: impl Into<String>,
        station_label: impl Into<String>,
        expected_span_mm: f64,
        measured_span_mm: f64,
        tolerance_mm: f64,
    ) -> Self {
        let abs_error_mm = (measured_span_mm - expected_span_mm).abs();
        let status = if abs_error_mm.is_finite() && abs_error_mm <= tolerance_mm {
            CalibrationStatus::VerifiedSetup
        } else {
            CalibrationStatus::Rejected
        };
        Self {
            timestamp_utc: timestamp_utc.into(),
            station_label: station_label.into(),
            expected_span_mm,
            measured_span_mm,
            abs_error_mm,
            status,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undistort_inverts_barrel_distortion() {
        let model = IntrinsicLensModel {
            fx: 2800.0,
            fy: 2800.0,
            cx: 2000.0,
            cy: 1500.0,
            k1: -0.12,
            k2: 0.02,
            p1: 0.0005,
            p2: -0.0004,
            k3: 0.0,
            image_width_px: 4000,
            image_height_px: 3000,
            views_used: 20,
            mean_reprojection_err_px: 0.25,
        };
        let ideal = PixelPoint {
            x: 3100.0,
            y: 2250.0,
        };
        let distorted = model.distort_pixel(ideal);
        let recovered = model.undistort_pixel(distorted, 10);
        assert!(recovered.distance_to(ideal) < 0.01);
    }

    #[test]
    fn scale_check_gates_verified_vs_provisional_vs_rejected() {
        let good = vec![CheckResidual {
            id: "c1".into(),
            label: "100mm bar".into(),
            expected_mm: 100.0,
            computed_mm: 100.4,
            signed_error_mm: 0.4,
            abs_error_mm: 0.4,
        }];
        let bad = vec![CheckResidual {
            id: "c2".into(),
            label: "diagonal".into(),
            expected_mm: 500.0,
            computed_mm: 502.3,
            signed_error_mm: 2.3,
            abs_error_mm: 2.3,
        }];
        assert_eq!(
            evaluate_scale_checks(&[], 1.0, true).0,
            CalibrationStatus::Provisional
        );
        assert_eq!(
            evaluate_scale_checks(&good, 1.0, false).0,
            CalibrationStatus::Provisional
        );
        assert_eq!(
            evaluate_scale_checks(&good, 1.0, true).0,
            CalibrationStatus::VerifiedSetup
        );
        assert_eq!(
            evaluate_scale_checks(&bad, 1.0, true).0,
            CalibrationStatus::Rejected
        );
    }
}
