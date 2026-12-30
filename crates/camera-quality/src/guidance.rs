//! Real-time and still-capture guidance for garment technicians using Android or Desktop cameras.
//!
//! Wraps `scancad_vision::quality_checks` and `scancad_calibration::aruco` with practical checks
//! for motion blur anisotropy, uneven illumination, glare, low pattern contrast, coverage ratio,
//! border clipping, perspective skew proxy, and honest `UNCALIBRATED` labeling.

use scancad_calibration::{
    detect_aruco_markers_in_gray, detect_charuco_corners_in_gray, CharucoBoardConfig,
    DetectedArucoMarker,
};
use scancad_vision::quality_checks::{
    exposure_stats, frame_motion_mad, laplacian_variance, touches_border,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuidanceSeverity {
    Ok,
    Warn,
    Error,
}

impl GuidanceSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationGuidanceStatus {
    MarkersDetectedVerified,
    MarkersInsufficient,
    Uncalibrated,
}

impl CalibrationGuidanceStatus {
    pub fn badge_label(self) -> &'static str {
        match self {
            Self::MarkersDetectedVerified => "MARKERS_DETECTED",
            Self::MarkersInsufficient => "UNCALIBRATED_INCOMPLETE_MARKERS",
            Self::Uncalibrated => "UNCALIBRATED",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuidanceIssue {
    pub code: &'static str,
    pub severity: GuidanceSeverity,
    pub headline: String,
    pub instruction: String,
    pub metric: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureGuidanceReport {
    pub width: usize,
    pub height: usize,
    pub sharpness_laplacian: f64,
    pub motion_mad: Option<f64>,
    pub mean_luma: f64,
    pub dark_ratio: f64,
    pub blown_ratio: f64,
    pub uneven_illumination_spread: f64,
    pub directional_blur_ratio: f64,
    pub contrast_delta: f64,
    pub estimated_coverage_ratio: f64,
    pub detected_aruco_markers: usize,
    pub detected_charuco_corners: usize,
    pub perspective_skew_ratio: f64,
    pub calibration_status: CalibrationGuidanceStatus,
    pub border_clipped: bool,
    pub ready_to_capture: bool,
    pub recommend_retake: bool,
    pub issues: Vec<GuidanceIssue>,
}

/// Computes `max(mean_luma) - min(mean_luma)` across the 4 image quadrants to flag uneven lighting.
pub fn quadrant_luminance_spread(gray: &[u8], width: usize, height: usize) -> f64 {
    if width < 2 || height < 2 || gray.len() < width * height {
        return 0.0;
    }
    let mx = width / 2;
    let my = height / 2;
    let mut sums = [0u64; 4];
    let mut counts = [0u64; 4];
    for y in 0..height {
        let qy = usize::from(y >= my);
        let row = y * width;
        for x in 0..width {
            let qx = usize::from(x >= mx);
            let qi = qy * 2 + qx;
            sums[qi] += u64::from(gray[row + x]);
            counts[qi] += 1;
        }
    }
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for i in 0..4 {
        if counts[i] > 0 {
            let m = sums[i] as f64 / counts[i] as f64;
            lo = lo.min(m);
            hi = hi.max(m);
        }
    }
    if lo.is_finite() && hi.is_finite() {
        hi - lo
    } else {
        0.0
    }
}

/// Estimates directional blur anisotropy (`max(Gx, Gy) / min(Gx, Gy)`).
/// Values well above `2.2` indicate directional motion blur (hand shake).
pub fn directional_blur_anisotropy(gray: &[u8], width: usize, height: usize) -> f64 {
    if width < 4 || height < 4 || gray.len() < width * height {
        return 1.0;
    }
    let mut gx_sum = 0u64;
    let mut gy_sum = 0u64;
    let step = (width.max(height) / 160).max(1);
    let mut y = 1;
    while y + 1 < height {
        let row = y * width;
        let row_u = (y - 1) * width;
        let row_d = (y + 1) * width;
        let mut x = 1;
        while x + 1 < width {
            gx_sum += u64::from(gray[row + x + 1].abs_diff(gray[row + x - 1]));
            gy_sum += u64::from(gray[row_d + x].abs_diff(gray[row_u + x]));
            x += step;
        }
        y += step;
    }
    let a = gx_sum.max(gy_sum) as f64;
    let b = gx_sum.min(gy_sum).max(1) as f64;
    a / b
}

/// Estimates perspective skew proxy from detected marker centroids.
/// Returns `1.0` for level/unknown quads, and `> 1.25` when opposite sides differ significantly.
pub fn estimate_quad_skew_ratio(markers: &[DetectedArucoMarker]) -> f64 {
    if markers.len() < 4 {
        return 1.0;
    }
    let pts: Vec<(f64, f64)> = markers
        .iter()
        .take(4)
        .map(|m| {
            let cx = m.corners_px.iter().map(|c| c.x).sum::<f64>() * 0.25;
            let cy = m.corners_px.iter().map(|c| c.y).sum::<f64>() * 0.25;
            (cx, cy)
        })
        .collect();
    let cx = pts.iter().map(|p| p.0).sum::<f64>() / 4.0;
    let cy = pts.iter().map(|p| p.1).sum::<f64>() / 4.0;
    let mut sorted = pts;
    sorted.sort_by(|a, b| {
        let aa = (a.1 - cy).atan2(a.0 - cx);
        let ba = (b.1 - cy).atan2(b.0 - cx);
        aa.total_cmp(&ba)
    });
    let dist = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let e0 = dist(sorted[0], sorted[1]);
    let e1 = dist(sorted[1], sorted[2]);
    let e2 = dist(sorted[2], sorted[3]);
    let e3 = dist(sorted[3], sorted[0]);
    let r_horiz = e0.max(e2) / e0.min(e2).max(1.0);
    let r_vert = e1.max(e3) / e1.min(e3).max(1.0);
    r_horiz.max(r_vert)
}

/// Lightweight foreground estimation via border mean thresholding to report coverage & clipping.
fn estimate_foreground_mask(gray: &[u8], width: usize, height: usize) -> (Vec<bool>, f64, f64) {
    if width < 4 || height < 4 || gray.len() < width * height {
        return (vec![false; gray.len()], 0.0, 0.0);
    }
    let mut border_sum = 0u64;
    let mut border_n = 0u64;
    for x in 0..width {
        border_sum += u64::from(gray[x]) + u64::from(gray[(height - 1) * width + x]);
        border_n += 2;
    }
    for y in 1..height - 1 {
        border_sum += u64::from(gray[y * width]) + u64::from(gray[y * width + (width - 1)]);
        border_n += 2;
    }
    let bg = border_sum as f64 / border_n.max(1) as f64;
    let mut fg_sum = 0u64;
    let mut fg_n = 0u64;
    let mut mask = vec![false; width * height];
    let diff_thresh = 28.0f64;
    for (i, &px) in gray[..width * height].iter().enumerate() {
        if (f64::from(px) - bg).abs() >= diff_thresh {
            mask[i] = true;
            fg_sum += u64::from(px);
            fg_n += 1;
        }
    }
    let coverage = fg_n as f64 / (width * height) as f64;
    let contrast = if fg_n > 0 {
        (fg_sum as f64 / fg_n as f64 - bg).abs()
    } else {
        0.0
    };
    (mask, coverage, contrast)
}

/// Evaluates a grayscale frame (preview or still) for technician-friendly capture guidance.
/// Never claims physical camera distance or millimetre accuracy unless calibrated on desktop.
pub fn analyze_capture_frame(
    gray: &[u8],
    width: usize,
    height: usize,
    prev_gray: Option<&[u8]>,
    require_markers: bool,
    min_markers: usize,
    landscape_preferred: bool,
) -> CaptureGuidanceReport {
    let mut issues = Vec::new();
    let needed = width.saturating_mul(height);
    if width < 8 || height < 8 || gray.len() < needed {
        issues.push(GuidanceIssue {
            code: "INVALID_FRAME",
            severity: GuidanceSeverity::Error,
            headline: "Frame unavailable".to_string(),
            instruction: "Restart the camera preview and try again.".to_string(),
            metric: format!("{width}x{height} len={}", gray.len()),
        });
        return CaptureGuidanceReport {
            width,
            height,
            sharpness_laplacian: 0.0,
            motion_mad: None,
            mean_luma: 0.0,
            dark_ratio: 1.0,
            blown_ratio: 0.0,
            uneven_illumination_spread: 0.0,
            directional_blur_ratio: 1.0,
            contrast_delta: 0.0,
            estimated_coverage_ratio: 0.0,
            detected_aruco_markers: 0,
            detected_charuco_corners: 0,
            perspective_skew_ratio: 1.0,
            calibration_status: CalibrationGuidanceStatus::Uncalibrated,
            border_clipped: false,
            ready_to_capture: false,
            recommend_retake: true,
            issues,
        };
    }

    let sharp = laplacian_variance(gray, width, height);
    let motion = prev_gray.map(|p| frame_motion_mad(p, &gray[..needed]));
    let (mean_luma, dark_ratio, blown_ratio) = exposure_stats(&gray[..needed]);
    let spread = quadrant_luminance_spread(&gray[..needed], width, height);
    let blur_dir = directional_blur_anisotropy(&gray[..needed], width, height);
    let (mask, coverage, contrast) = estimate_foreground_mask(&gray[..needed], width, height);
    let margin = (width.min(height) / 50).max(2);
    let clipped = touches_border(&mask, width, height, margin);

    // Orientation check
    if landscape_preferred && height > width {
        issues.push(GuidanceIssue {
            code: "ORIENTATION",
            severity: GuidanceSeverity::Warn,
            headline: "Rotate phone sideways".to_string(),
            instruction: "Landscape framing fits wide garment patterns better.".to_string(),
            metric: format!("{width}x{height}"),
        });
    }

    // Focus / blur
    if sharp < 35.0 {
        issues.push(GuidanceIssue {
            code: "BLUR",
            severity: GuidanceSeverity::Error,
            headline: "Image is blurry".to_string(),
            instruction: "Hold the camera steady and tap the pattern to refocus.".to_string(),
            metric: format!("laplacian {sharp:.1}"),
        });
    } else if sharp < 80.0 {
        issues.push(GuidanceIssue {
            code: "SOFT_FOCUS",
            severity: GuidanceSeverity::Warn,
            headline: "Focus is slightly soft".to_string(),
            instruction: "Hold still and wait for autofocus before capturing.".to_string(),
            metric: format!("laplacian {sharp:.1}"),
        });
    }

    // Motion blur
    if let Some(mad) = motion {
        if mad > 5.0 {
            issues.push(GuidanceIssue {
                code: "MOTION",
                severity: GuidanceSeverity::Error,
                headline: "Camera moved".to_string(),
                instruction: "Hold the phone steady over the table before capturing.".to_string(),
                metric: format!("MAD {mad:.2}"),
            });
        } else if mad > 2.5 {
            issues.push(GuidanceIssue {
                code: "SLIGHT_MOTION",
                severity: GuidanceSeverity::Warn,
                headline: "Minor hand shake".to_string(),
                instruction: "Brace your elbows or use the capture timer.".to_string(),
                metric: format!("MAD {mad:.2}"),
            });
        }
    }
    if blur_dir > 2.6 {
        issues.push(GuidanceIssue {
            code: "MOTION_BLUR_DIR",
            severity: GuidanceSeverity::Warn,
            headline: "Possible motion smear".to_string(),
            instruction: "Use brighter lighting and hold steady during capture.".to_string(),
            metric: format!("anisotropy {blur_dir:.2}"),
        });
    }

    // Exposure / lighting / shadows / glare
    if mean_luma < 45.0 {
        issues.push(GuidanceIssue {
            code: "LOW_LIGHT",
            severity: GuidanceSeverity::Error,
            headline: "Too dark".to_string(),
            instruction: "Improve lighting or turn on diffused overhead lights.".to_string(),
            metric: format!("luma {mean_luma:.0}"),
        });
    } else if mean_luma > 225.0 {
        issues.push(GuidanceIssue {
            code: "OVEREXPOSED",
            severity: GuidanceSeverity::Error,
            headline: "Too bright / overexposed".to_string(),
            instruction: "Lower exposure or move away from direct harsh light.".to_string(),
            metric: format!("luma {mean_luma:.0}"),
        });
    }
    if blown_ratio > 0.10 {
        issues.push(GuidanceIssue {
            code: "GLARE",
            severity: GuidanceSeverity::Error,
            headline: "Strong reflections / glare".to_string(),
            instruction: "Angle overhead lamps away from glossy tape or plastic.".to_string(),
            metric: format!("{:.1}% clipped white", blown_ratio * 100.0),
        });
    } else if blown_ratio > 0.05 {
        issues.push(GuidanceIssue {
            code: "MILD_GLARE",
            severity: GuidanceSeverity::Warn,
            headline: "Minor glare detected".to_string(),
            instruction: "Diffuse direct lighting for crisp pattern edges.".to_string(),
            metric: format!("{:.1}% clipped white", blown_ratio * 100.0),
        });
    }
    if dark_ratio > 0.35 {
        issues.push(GuidanceIssue {
            code: "SHADOWS",
            severity: GuidanceSeverity::Warn,
            headline: "Strong dark shadows".to_string(),
            instruction: "Light the table evenly from both sides to remove shadows.".to_string(),
            metric: format!("{:.1}% dark", dark_ratio * 100.0),
        });
    }
    if spread > 45.0 {
        issues.push(GuidanceIssue {
            code: "UNEVEN_LIGHT",
            severity: GuidanceSeverity::Warn,
            headline: "Uneven lighting".to_string(),
            instruction: "Balance lights across all four corners of the pattern.".to_string(),
            metric: format!("quadrant spread {spread:.1}"),
        });
    }

    // Contrast & coverage & clipping
    if contrast < 35.0 {
        issues.push(GuidanceIssue {
            code: "LOW_CONTRAST",
            severity: GuidanceSeverity::Warn,
            headline: "Low contrast".to_string(),
            instruction: "Place light paper patterns on a dark mat (or dark fabric on light paper)."
                .to_string(),
            metric: format!("contrast {contrast:.1}"),
        });
    }
    if coverage < 0.04 {
        issues.push(GuidanceIssue {
            code: "TOO_FAR",
            severity: GuidanceSeverity::Warn,
            headline: "Pattern appears very small".to_string(),
            instruction: "Move closer so the pattern fills more of the frame.".to_string(),
            metric: format!("{:.1}% frame coverage", coverage * 100.0),
        });
    } else if coverage > 0.90 || clipped {
        issues.push(GuidanceIssue {
            code: "CLIPPED",
            severity: GuidanceSeverity::Error,
            headline: "Pattern edge near border".to_string(),
            instruction: "Move the camera higher to include the entire pattern and margin."
                .to_string(),
            metric: if clipped {
                "edge clipped".to_string()
            } else {
                format!("{:.1}% coverage", coverage * 100.0)
            },
        });
    }

    // ArUco DICT_4X4_50 & ChArUco detection (downscale hint not required for typical analysis buffers)
    let aruco_markers = detect_aruco_markers_in_gray(&gray[..needed], width, height, 2);
    let board_cfg = CharucoBoardConfig::default();
    let charuco_corners = detect_charuco_corners_in_gray(&gray[..needed], width, height, &board_cfg);
    let skew = estimate_quad_skew_ratio(&aruco_markers);

    let calibration_status = if aruco_markers.len() >= min_markers {
        CalibrationGuidanceStatus::MarkersDetectedVerified
    } else if !aruco_markers.is_empty() {
        CalibrationGuidanceStatus::MarkersInsufficient
    } else {
        CalibrationGuidanceStatus::Uncalibrated
    };

    if require_markers && aruco_markers.len() < min_markers {
        issues.push(GuidanceIssue {
            code: "MISSING_MARKERS",
            severity: GuidanceSeverity::Error,
            headline: "Include the calibration target".to_string(),
            instruction: format!(
                "Show at least {min_markers} DICT_4X4_50 markers clearly (found {}).",
                aruco_markers.len()
            ),
            metric: format!("{} / {min_markers} markers", aruco_markers.len()),
        });
    } else if !require_markers && aruco_markers.len() < min_markers {
        issues.push(GuidanceIssue {
            code: "UNCALIBRATED",
            severity: GuidanceSeverity::Warn,
            headline: "Photo will be marked UNCALIBRATED".to_string(),
            instruction: "Add a printed DICT_4X4_50 calibration target for accurate sizing."
                .to_string(),
            metric: format!("{} / {min_markers} markers", aruco_markers.len()),
        });
    }

    if skew > 1.25 {
        issues.push(GuidanceIssue {
            code: "TILT",
            severity: GuidanceSeverity::Warn,
            headline: "Camera is tilted".to_string(),
            instruction: "Keep the phone parallel to the pattern table.".to_string(),
            metric: format!("skew ratio {skew:.2}"),
        });
    }

    let has_error = issues.iter().any(|i| i.severity == GuidanceSeverity::Error);
    CaptureGuidanceReport {
        width,
        height,
        sharpness_laplacian: sharp,
        motion_mad: motion,
        mean_luma,
        dark_ratio,
        blown_ratio,
        uneven_illumination_spread: spread,
        directional_blur_ratio: blur_dir,
        contrast_delta: contrast,
        estimated_coverage_ratio: coverage,
        detected_aruco_markers: aruco_markers.len(),
        detected_charuco_corners: charuco_corners.len(),
        perspective_skew_ratio: skew,
        calibration_status,
        border_clipped: clipped,
        ready_to_capture: !has_error,
        recommend_retake: has_error,
        issues,
    }
}
