//! Image quality gate checks for camera live preview and imported full-resolution photos.
//! Checks: blur/sharpness, camera movement, lighting/exposure, shadow & glare/reflection,
//! missing markers, clipping/overlap, and resolution/sampling suitability.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QualityCheckItem {
    pub code: &'static str,
    pub label: &'static str,
    pub status: CheckStatus,
    pub metric: String,
    pub advice: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImageQualityReport {
    pub items: Vec<QualityCheckItem>,
    pub overall_pass: bool,
    pub recommend_retake: bool,
}

impl ImageQualityReport {
    pub fn allow_auto_capture(&self) -> bool {
        self.overall_pass && !self.recommend_retake
    }
}

/// Computes variance of a discrete 3x3 Laplacian on an 8-bit grayscale buffer.
/// Higher values indicate sharper focus; very low values warn/fail blur.
pub fn laplacian_variance(gray: &[u8], width: usize, height: usize) -> f64 {
    if width < 3 || height < 3 || gray.len() < width * height {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    let mut count = 0u64;
    for y in 1..(height - 1) {
        for x in 1..(width - 1) {
            let c = f64::from(gray[y * width + x]);
            let l = f64::from(gray[y * width + (x - 1)]);
            let r = f64::from(gray[y * width + (x + 1)]);
            let u = f64::from(gray[(y - 1) * width + x]);
            let d = f64::from(gray[(y + 1) * width + x]);
            let lap = l + r + u + d - 4.0 * c;
            sum += lap;
            sum_sq += lap * lap;
            count += 1;
        }
    }
    if count == 0 {
        return 0.0;
    }
    let mean = sum / (count as f64);
    (sum_sq / (count as f64) - mean * mean).max(0.0)
}

/// Mean absolute difference between two equal-sized grayscale frames (camera movement score).
pub fn frame_motion_mad(prev: &[u8], curr: &[u8]) -> f64 {
    let n = prev.len().min(curr.len());
    if n == 0 {
        return 0.0;
    }
    let sum: u64 = prev
        .iter()
        .zip(curr.iter())
        .map(|(&a, &b)| u64::from(a.abs_diff(b)))
        .sum();
    (sum as f64) / (n as f64)
}

/// Computes exposure stats `(mean_luma, dark_ratio, clipped_white_ratio)`.
pub fn exposure_stats(gray: &[u8]) -> (f64, f64, f64) {
    if gray.is_empty() {
        return (0.0, 1.0, 0.0);
    }
    let mut sum = 0u64;
    let mut dark = 0u64;
    let mut blown = 0u64;
    for &p in gray {
        sum += u64::from(p);
        if p <= 20 {
            dark += 1;
        }
        if p >= 250 {
            blown += 1;
        }
    }
    let n = gray.len() as f64;
    ((sum as f64) / n, (dark as f64) / n, (blown as f64) / n)
}

/// Checks if foreground mask touches the outer image margin (possible cropped/clipped pattern).
pub fn touches_border(mask: &[bool], width: usize, height: usize, margin_px: usize) -> bool {
    if width == 0 || height == 0 || mask.len() < width * height {
        return false;
    }
    for y in 0..height {
        for x in 0..width {
            if (x < margin_px || y < margin_px || x + margin_px >= width || y + margin_px >= height)
                && mask[y * width + x]
            {
                return true;
            }
        }
    }
    false
}

#[derive(Debug, Clone)]
pub struct QualityThresholds {
    pub min_sharpness_laplacian: f64,
    pub max_motion_mad: f64,
    pub min_mean_luma: f64,
    pub max_mean_luma: f64,
    pub max_glare_ratio: f64,
    pub max_shadow_ratio: f64,
    pub required_markers: usize,
    pub max_sampling_mm_per_px: f64,
}

impl Default for QualityThresholds {
    fn default() -> Self {
        Self {
            min_sharpness_laplacian: 80.0,
            max_motion_mad: 2.5,
            min_mean_luma: 45.0,
            max_mean_luma: 220.0,
            max_glare_ratio: 0.05,
            max_shadow_ratio: 0.25,
            required_markers: 4,
            max_sampling_mm_per_px: 0.50,
        }
    }
}

/// Runs the full image quality gate used before stability auto-capture and digitization.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_image_quality(
    gray: &[u8],
    prev_gray: Option<&[u8]>,
    mask: Option<&[bool]>,
    width: usize,
    height: usize,
    detected_markers: usize,
    sampling_mm_per_px: Option<f64>,
    has_overlapping_pieces: bool,
    thresholds: &QualityThresholds,
) -> ImageQualityReport {
    let mut items = Vec::new();

    // 1. Sharpness / Blur
    let sharp = laplacian_variance(gray, width, height);
    let sharp_status = if sharp < thresholds.min_sharpness_laplacian * 0.5 {
        CheckStatus::Fail
    } else if sharp < thresholds.min_sharpness_laplacian {
        CheckStatus::Warn
    } else {
        CheckStatus::Pass
    };
    items.push(QualityCheckItem {
        code: "SHARPNESS",
        label: "Blur / sharpness",
        status: sharp_status,
        metric: format!("laplacian var {sharp:.1}"),
        advice: "Hold camera steady and tap focus on the flat pattern.".to_string(),
    });

    // 2. Movement
    if let Some(prev) = prev_gray {
        let mad = frame_motion_mad(prev, gray);
        let st = if mad > thresholds.max_motion_mad * 2.0 {
            CheckStatus::Fail
        } else if mad > thresholds.max_motion_mad {
            CheckStatus::Warn
        } else {
            CheckStatus::Pass
        };
        items.push(QualityCheckItem {
            code: "MOVEMENT",
            label: "Camera movement",
            status: st,
            metric: format!("MAD {mad:.2}"),
            advice: "Wait until camera mount or hand stops moving.".to_string(),
        });
    }

    // 3. Exposure, shadows & glare
    let (mean, dark, blown) = exposure_stats(gray);
    let exp_status = if mean < thresholds.min_mean_luma || mean > thresholds.max_mean_luma {
        CheckStatus::Fail
    } else {
        CheckStatus::Pass
    };
    items.push(QualityCheckItem {
        code: "EXPOSURE",
        label: "Lighting / exposure",
        status: exp_status,
        metric: format!("mean {mean:.1}"),
        advice: "Adjust diffused lighting so pattern edges remain crisp.".to_string(),
    });

    let glare_status = if blown > thresholds.max_glare_ratio * 2.0 {
        CheckStatus::Fail
    } else if blown > thresholds.max_glare_ratio {
        CheckStatus::Warn
    } else {
        CheckStatus::Pass
    };
    items.push(QualityCheckItem {
        code: "GLARE",
        label: "Reflection / glare",
        status: glare_status,
        metric: format!("{:.1}% clipped white", blown * 100.0),
        advice: "Diffuse overhead lamps to avoid glossy hotspots.".to_string(),
    });

    let shadow_status = if dark > thresholds.max_shadow_ratio * 1.5 {
        CheckStatus::Fail
    } else if dark > thresholds.max_shadow_ratio {
        CheckStatus::Warn
    } else {
        CheckStatus::Pass
    };
    items.push(QualityCheckItem {
        code: "SHADOW",
        label: "Deep shadows",
        status: shadow_status,
        metric: format!("{:.1}% dark", dark * 100.0),
        advice: "Use two balanced side lights to flatten cast shadows.".to_string(),
    });

    // 4. Calibration markers
    let marker_status = if detected_markers < thresholds.required_markers {
        CheckStatus::Fail
    } else {
        CheckStatus::Pass
    };
    items.push(QualityCheckItem {
        code: "MARKERS",
        label: "Calibration markers",
        status: marker_status,
        metric: format!("{detected_markers} / {}", thresholds.required_markers),
        advice: "Keep all corner calibration markers visible and unoccluded.".to_string(),
    });

    // 5. Clipping & overlap
    if let Some(m) = mask {
        let clipped = touches_border(m, width, height, 2);
        items.push(QualityCheckItem {
            code: "CLIPPING",
            label: "Border clipping",
            status: if clipped {
                CheckStatus::Fail
            } else {
                CheckStatus::Pass
            },
            metric: if clipped {
                "touches border".into()
            } else {
                "clear".into()
            },
            advice: "Move camera higher or pull pattern away from image edge.".to_string(),
        });
    }
    if has_overlapping_pieces {
        items.push(QualityCheckItem {
            code: "OVERLAP",
            label: "Piece separation",
            status: CheckStatus::Fail,
            metric: "overlap detected".into(),
            advice: "Separate pattern pieces so silhouettes do not touch.".to_string(),
        });
    }

    // 6. Sampling resolution suitability
    if let Some(samp) = sampling_mm_per_px {
        let st = if !samp.is_finite() || samp <= 0.0 {
            CheckStatus::Fail
        } else if samp > thresholds.max_sampling_mm_per_px {
            CheckStatus::Warn
        } else {
            CheckStatus::Pass
        };
        items.push(QualityCheckItem {
            code: "SAMPLING",
            label: "Resolution suitability",
            status: st,
            metric: format!("{samp:.3} mm/px"),
            advice: "Aim for <= 0.500 mm/px (closer framing or higher native resolution)."
                .to_string(),
        });
    }

    let any_fail = items.iter().any(|i| i.status == CheckStatus::Fail);
    ImageQualityReport {
        items,
        overall_pass: !any_fail,
        recommend_retake: any_fail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_blur_exposure_motion_and_border_clip() {
        let flat = vec![128u8; 16 * 16];
        assert!(laplacian_variance(&flat, 16, 16) < 1.0);

        let mut checker = vec![30u8; 16 * 16];
        for y in 0..16 {
            for x in 0..16 {
                if (x + y) % 2 == 0 {
                    checker[y * 16 + x] = 220;
                }
            }
        }
        assert!(laplacian_variance(&checker, 16, 16) > 10_000.0);

        let mut mask = vec![false; 16 * 16];
        mask[0] = true;
        assert!(touches_border(&mask, 16, 16, 2));

        let report = evaluate_image_quality(
            &flat,
            Some(&checker),
            Some(&mask),
            16,
            16,
            2,
            Some(0.75),
            true,
            &QualityThresholds::default(),
        );
        assert!(!report.overall_pass);
        assert!(report.recommend_retake);
        assert!(!report.allow_auto_capture());
    }
}
