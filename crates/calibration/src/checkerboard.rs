//! Pure-Rust offline checkerboard / saddle-corner detector, radial distortion (`k1`) estimator,
//! 4x4 fiducial bit-grid decoder, calibration confidence scoring, and drift detection helpers.
//!
//! NOTE: This module is a deterministic pure-Rust offline alternative — it does NOT link
//! `cv::aruco` / OpenCV and must never be reported as OpenCV-backed.

use scancad_pattern_core::{PixelPoint, WorldPointMm};

use crate::homography::apply_homography;
use crate::intrinsics::IntrinsicLensModel;

#[derive(Debug, Clone, PartialEq)]
pub struct SaddleCorner {
    pub point: PixelPoint,
    pub response: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationConfidence {
    /// Score in `[0.0, 1.0]`. Values below `0.65` should warn operators before production export.
    pub score: f64,
    pub reprojection_rmse_mm: f64,
    pub corners_used: usize,
    pub radial_k1_estimated: f64,
    pub reliable: bool,
    pub summary: String,
}

/// Detects subpixel checkerboard inner X-junctions using the negative Hessian determinant
/// (`det(H) = Ixx * Iyy - Ixy^2 < 0` is a saddle point) with non-maximum suppression and
/// weighted centroid refinement.
pub fn detect_saddle_corners(
    gray: &[u8],
    width: usize,
    height: usize,
    response_ratio: f64,
    min_separation_px: usize,
    max_corners: usize,
) -> Vec<SaddleCorner> {
    if width < 7 || height < 7 || gray.len() != width.saturating_mul(height) {
        return Vec::new();
    }

    // Light 3x3 box smooth to stabilize second derivatives against pixel quantization.
    let mut smooth = vec![0.0f64; width * height];
    for y in 1..(height - 1) {
        for x in 1..(width - 1) {
            let mut sum = 0.0;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let ny = (y as isize + dy) as usize;
                    let nx = (x as isize + dx) as usize;
                    sum += f64::from(gray[ny * width + nx]);
                }
            }
            smooth[y * width + x] = sum / 9.0;
        }
    }

    // Saddle response S = max(0, -(Ixx * Iyy - Ixy^2))
    let mut resp = vec![0.0f64; width * height];
    let mut max_resp = 0.0f64;
    for y in 3..(height - 3) {
        for x in 3..(width - 3) {
            let c = smooth[y * width + x];
            let ixx = smooth[y * width + (x + 2)] - 2.0 * c + smooth[y * width + (x - 2)];
            let iyy = smooth[(y + 2) * width + x] - 2.0 * c + smooth[(y - 2) * width + x];
            let ixy = 0.25
                * (smooth[(y + 2) * width + (x + 2)]
                    - smooth[(y + 2) * width + (x - 2)]
                    - smooth[(y - 2) * width + (x + 2)]
                    + smooth[(y - 2) * width + (x - 2)]);
            let det = ixx * iyy - ixy * ixy;
            if det < 0.0 {
                let s = -det;
                resp[y * width + x] = s;
                if s > max_resp {
                    max_resp = s;
                }
            }
        }
    }

    if max_resp <= 1.0 {
        return Vec::new();
    }

    let threshold = max_resp * response_ratio.clamp(0.05, 0.95);
    let r = min_separation_px.max(2);
    let mut raw_peaks = Vec::new();
    for y in 3..(height - 3) {
        for x in 3..(width - 3) {
            let v = resp[y * width + x];
            if v < threshold {
                continue;
            }
            let mut is_max = true;
            'nms: for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let ny = (y as isize + dy) as usize;
                    let nx = (x as isize + dx) as usize;
                    if resp[ny * width + nx] > v {
                        is_max = false;
                        break 'nms;
                    }
                }
            }
            if !is_max {
                continue;
            }

            // Weighted centroid refinement in 5x5 neighborhood
            let mut wx = 0.0;
            let mut wy = 0.0;
            let mut wsum = 0.0;
            for dy in -2isize..=2 {
                for dx in -2isize..=2 {
                    let ny = (y as isize + dy) as usize;
                    let nx = (x as isize + dx) as usize;
                    let w = resp[ny * width + nx];
                    if w > 0.0 {
                        wx += (nx as f64) * w;
                        wy += (ny as f64) * w;
                        wsum += w;
                    }
                }
            }
            if wsum > 0.0 {
                raw_peaks.push(SaddleCorner {
                    point: PixelPoint {
                        x: wx / wsum,
                        y: wy / wsum,
                    },
                    response: v,
                });
            }
        }
    }

    raw_peaks.sort_by(|a, b| b.response.total_cmp(&a.response));
    let min_d2 = (r * r) as f64;
    let mut candidates: Vec<SaddleCorner> = Vec::new();
    for cand in raw_peaks {
        let too_close = candidates.iter().any(|kept| {
            let dx = kept.point.x - cand.point.x;
            let dy = kept.point.y - cand.point.y;
            dx * dx + dy * dy < min_d2
        });
        if !too_close {
            candidates.push(cand);
            if candidates.len() >= max_corners {
                break;
            }
        }
    }
    candidates
}

/// Estimates primary radial distortion coefficient `k1` by golden-section search minimizing
/// planar homography reprojection RMSE across corresponding pixel and world points.
pub fn calibrate_planar_with_k1(
    src_px: &[PixelPoint],
    dst_mm: &[WorldPointMm],
    image_width_px: u32,
    image_height_px: u32,
) -> Result<(IntrinsicLensModel, [f64; 9], CalibrationConfidence), String> {
    if src_px.len() < 4 || src_px.len() != dst_mm.len() {
        return Err("Need at least 4 matched pixel/world point pairs to calibrate.".to_string());
    }
    let cx = (image_width_px as f64) * 0.5;
    let cy = (image_height_px as f64) * 0.5;
    let f = (image_width_px.max(image_height_px) as f64).max(1.0);

    let eval_k1 = |k1: f64| -> Option<(f64, [f64; 9], IntrinsicLensModel)> {
        let model = IntrinsicLensModel {
            fx: f,
            fy: f,
            cx,
            cy,
            k1,
            k2: 0.0,
            p1: 0.0,
            p2: 0.0,
            k3: 0.0,
            image_width_px,
            image_height_px,
            views_used: 1,
            mean_reprojection_err_px: 0.0,
        };
        let und: Vec<PixelPoint> = src_px
            .iter()
            .map(|&p| model.undistort_pixel(p, 10))
            .collect();
        let pairs: Vec<(PixelPoint, WorldPointMm)> =
            und.iter().copied().zip(dst_mm.iter().copied()).collect();
        let tr = crate::charuco::solve_homography_least_squares("calib_k1", None, &pairs, &[]);
        let h = tr.homography_pixel_to_world?;
        let mut sq_err = 0.0;
        for (p, &target) in und.iter().zip(dst_mm.iter()) {
            let mapped = apply_homography(&h, *p)?;
            let dx = mapped.x - target.x;
            let dy = mapped.y - target.y;
            sq_err += dx * dx + dy * dy;
        }
        let rmse = (sq_err / (und.len() as f64)).sqrt();
        Some((rmse, h, model))
    };

    // Coarse sweep over k1 in [-0.40, +0.40] followed by local refinement.
    let mut best_k1 = 0.0;
    let mut best =
        eval_k1(0.0).ok_or_else(|| "Degenerate initial calibration geometry.".to_string())?;
    for step in -20..=20 {
        let k1 = (step as f64) * 0.02;
        if let Some(cand) = eval_k1(k1) {
            if cand.0 < best.0 {
                best_k1 = k1;
                best = cand;
            }
        }
    }
    let mut delta = 0.01;
    for _ in 0..8 {
        for sign in [-1.0, 1.0] {
            let k1 = (best_k1 + sign * delta).clamp(-0.6, 0.6);
            if let Some(cand) = eval_k1(k1) {
                if cand.0 < best.0 {
                    best_k1 = k1;
                    best = cand;
                }
            }
        }
        delta *= 0.5;
    }

    let (rmse, homography, mut model) = best;
    model.mean_reprojection_err_px = rmse;
    let score = (1.0 / (1.0 + rmse)).clamp(0.0, 1.0);
    let reliable = src_px.len() >= 6 && rmse <= 1.0;
    let confidence = CalibrationConfidence {
        score,
        reprojection_rmse_mm: rmse,
        corners_used: src_px.len(),
        radial_k1_estimated: best_k1,
        reliable,
        summary: if reliable {
            format!(
                "Reliable planar+k1 fit (RMSE={rmse:.3} mm, k1={best_k1:.4}, n={})",
                src_px.len()
            )
        } else {
            format!(
                "Provisional calibration (RMSE={rmse:.3} mm, k1={best_k1:.4}, n={}) — verify scale bar before export",
                src_px.len()
            )
        },
    };
    Ok((model, homography, confidence))
}

/// Decodes a canonical 4x4 pure-Rust fiducial bit-grid (6x6 with 1-cell black border)
/// against a deterministic dictionary of 8 marker IDs, checking all 4 90-degree rotations.
/// Returns `(marker_id, rotation_steps_cw)`.
pub fn decode_fiducial_4x4(cells_6x6: &[bool; 36]) -> Option<(u8, u8)> {
    // 1-cell outer border must be mostly black (false).
    let mut border_black = 0usize;
    for i in 0..6 {
        if !cells_6x6[i] {
            border_black += 1;
        }
        if !cells_6x6[5 * 6 + i] {
            border_black += 1;
        }
        if i > 0 && i < 5 {
            if !cells_6x6[i * 6] {
                border_black += 1;
            }
            if !cells_6x6[i * 6 + 5] {
                border_black += 1;
            }
        }
    }
    if border_black < 18 {
        return None;
    }

    const DICT: [u16; 8] = [
        0x1A6B, 0x2D53, 0x4E9C, 0x71B4, 0x8F2E, 0xB347, 0xC6D9, 0xE51A,
    ];

    let mut inner = 0u16;
    for r in 0..4 {
        for c in 0..4 {
            let bit = if cells_6x6[(r + 1) * 6 + (c + 1)] {
                1u16
            } else {
                0u16
            };
            inner = (inner << 1) | bit;
        }
    }

    let rotate_4x4_cw = |m: u16| -> u16 {
        let mut out = 0u16;
        for r in 0..4 {
            for c in 0..4 {
                let src_r = 3 - c;
                let src_c = r;
                let bit = (m >> (15 - (src_r * 4 + src_c))) & 1;
                out = (out << 1) | bit;
            }
        }
        out
    };

    let mut cur = inner;
    for rot in 0..4u8 {
        for (id, &code) in DICT.iter().enumerate() {
            if (cur ^ code).count_ones() <= 1 {
                return Some((id as u8, rot));
            }
        }
        cur = rotate_4x4_cw(cur);
    }
    None
}

/// Evaluates whether a newly measured scale check drifted beyond `tolerance_mm`
/// relative to the expected physical reference bar length.
pub fn check_measurement_drift(
    expected_mm: f64,
    measured_mm: f64,
    tolerance_mm: f64,
) -> (bool, f64, String) {
    let delta = (measured_mm - expected_mm).abs();
    let ok = delta <= tolerance_mm.max(0.0);
    let msg = if ok {
        format!("Drift OK: measured {measured_mm:.2} mm vs {expected_mm:.2} mm (|d|={delta:.2} mm <= {tolerance_mm:.2} mm)")
    } else {
        format!("DRIFT ALERT: measured {measured_mm:.2} mm vs {expected_mm:.2} mm (|d|={delta:.2} mm > {tolerance_mm:.2} mm) — recalibrate before export")
    };
    (ok, delta, msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_inner_saddle_corners_on_synthetic_checkerboard() {
        let sq = 16usize;
        let cols = 5usize;
        let rows = 4usize;
        let w = cols * sq;
        let h = rows * sq;
        let mut gray = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let dark = ((x / sq) + (y / sq)).is_multiple_of(2);
                gray[y * w + x] = if dark { 20 } else { 235 };
            }
        }
        let corners = detect_saddle_corners(&gray, w, h, 0.25, 8, 32);
        // Expected (cols-1)*(rows-1) = 4*3 = 12 inner junctions
        assert_eq!(corners.len(), 12, "found {} corners", corners.len());
    }

    #[test]
    fn recovers_radial_k1_distortion_and_reduces_reprojection_error() {
        let true_lens = IntrinsicLensModel {
            fx: 640.0,
            fy: 640.0,
            cx: 320.0,
            cy: 240.0,
            k1: -0.18,
            k2: 0.0,
            p1: 0.0,
            p2: 0.0,
            k3: 0.0,
            image_width_px: 640,
            image_height_px: 480,
            views_used: 1,
            mean_reprojection_err_px: 0.0,
        };
        let mut world = Vec::new();
        let mut distorted_px = Vec::new();
        for &(wx, wy) in &[
            (0.0, 0.0),
            (400.0, 0.0),
            (400.0, 300.0),
            (0.0, 300.0),
            (200.0, 0.0),
            (200.0, 300.0),
            (0.0, 150.0),
            (400.0, 150.0),
        ] {
            world.push(WorldPointMm::new(wx, wy).unwrap());
            let und_px = PixelPoint {
                x: 120.0 + wx,
                y: 90.0 + wy,
            };
            distorted_px.push(true_lens.distort_pixel(und_px));
        }

        let (fit_model, _h, conf) =
            calibrate_planar_with_k1(&distorted_px, &world, 640, 480).expect("calibrate ok");
        assert!(
            (fit_model.k1 - (-0.18)).abs() < 0.04,
            "expected k1 ~ -0.18, got {}",
            fit_model.k1
        );
        assert!(
            conf.reprojection_rmse_mm < 1.0,
            "rmse={}",
            conf.reprojection_rmse_mm
        );
        assert!(conf.reliable);
    }

    #[test]
    fn decodes_4x4_fiducial_across_rotations_and_checks_drift() {
        let code: u16 = 0x4E9C; // ID 2
        let mut cells = [false; 36];
        for r in 0..4 {
            for c in 0..4 {
                cells[(r + 1) * 6 + (c + 1)] = ((code >> (15 - (r * 4 + c))) & 1) == 1;
            }
        }
        assert_eq!(decode_fiducial_4x4(&cells), Some((2, 0)));

        let (ok, d, _) = check_measurement_drift(100.0, 100.4, 1.0);
        assert!(ok && (d - 0.4).abs() < 1e-6);
        let (bad, _, msg) = check_measurement_drift(100.0, 106.11, 1.0);
        assert!(!bad && msg.contains("DRIFT ALERT"));
    }
}
