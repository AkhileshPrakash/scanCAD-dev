//! Deterministic synthetic camera simulator for testing Android & Desktop quality pipelines.
//!
//! IMPORTANT: Simulated profiles are synthetic models only and do NOT verify physical hardware.

#[derive(Debug, Clone, PartialEq)]
pub struct CameraProfileSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub width: usize,
    pub height: usize,
    pub noise_sigma: f64,
    pub barrel_k1: f64,
    pub tangential_p1: f64,
    pub default_blur_passes: u32,
    pub fixed_focus: bool,
    pub wide_angle: bool,
    pub exif_orientation: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimulationParams {
    pub width: usize,
    pub height: usize,
    pub blur_passes: u32,
    pub noise_sigma: f64,
    pub shadow_gradient: f64,
    pub brightness_offset: f64,
    pub exposure_gain: f64,
    pub perspective_skew: f64,
    pub barrel_k1: f64,
    pub tangential_p1: f64,
    pub jpeg_quant_step: u8,
    pub rotate_90: bool,
    pub include_markers: bool,
    pub clip_pattern_border: bool,
    pub exif_orientation: u8,
    pub seed: u64,
}

impl Default for SimulationParams {
    fn default() -> Self {
        Self {
            width: 640,
            height: 480,
            blur_passes: 0,
            noise_sigma: 0.0,
            shadow_gradient: 0.0,
            brightness_offset: 0.0,
            exposure_gain: 1.0,
            perspective_skew: 0.0,
            barrel_k1: 0.0,
            tangential_p1: 0.0,
            jpeg_quant_step: 1,
            rotate_90: false,
            include_markers: true,
            clip_pattern_border: false,
            exif_orientation: 1,
            seed: 42,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SimulatedCapture {
    pub profile_id: String,
    pub width: usize,
    pub height: usize,
    pub exif_orientation: u8,
    pub gray: Vec<u8>,
    pub ground_truth_bbox_norm: [f64; 4],
}

/// Returns the 12 standard synthetic camera profiles (clearly synthetic, never physical proof).
pub fn list_camera_profiles() -> Vec<CameraProfileSpec> {
    vec![
        CameraProfileSpec {
            id: "samsung_galaxy_m20",
            label: "Samsung Galaxy M20 (Simulated 13MP rear, scaled)",
            width: 640,
            height: 480,
            noise_sigma: 3.5,
            barrel_k1: -0.04,
            tangential_p1: 0.002,
            default_blur_passes: 0,
            fixed_focus: false,
            wide_angle: false,
            exif_orientation: 6,
        },
        CameraProfileSpec {
            id: "older_android_phone",
            label: "Older Android Phone (Simulated 8MP)",
            width: 640,
            height: 480,
            noise_sigma: 6.0,
            barrel_k1: -0.06,
            tangential_p1: 0.004,
            default_blur_passes: 1,
            fixed_focus: false,
            wide_angle: false,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "modern_android_phone",
            label: "Modern Android Phone (Simulated 12MP binned)",
            width: 800,
            height: 600,
            noise_sigma: 1.5,
            barrel_k1: -0.02,
            tangential_p1: 0.001,
            default_blur_passes: 0,
            fixed_focus: false,
            wide_angle: false,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "dslr_camera",
            label: "DSLR Camera (Simulated APS-C 3:2)",
            width: 900,
            height: 600,
            noise_sigma: 0.8,
            barrel_k1: -0.01,
            tangential_p1: 0.0,
            default_blur_passes: 0,
            fixed_focus: false,
            wide_angle: false,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "mirrorless_camera",
            label: "Mirrorless Camera (Simulated Full-Frame)",
            width: 900,
            height: 600,
            noise_sigma: 0.5,
            barrel_k1: -0.005,
            tangential_p1: 0.0,
            default_blur_passes: 0,
            fixed_focus: false,
            wide_angle: false,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "usb_webcam",
            label: "USB Webcam (Simulated 720p UVC)",
            width: 640,
            height: 480,
            noise_sigma: 5.5,
            barrel_k1: -0.05,
            tangential_p1: 0.003,
            default_blur_passes: 1,
            fixed_focus: true,
            wide_angle: false,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "small_board_camera",
            label: "Small Board Camera (Simulated M12 lens)",
            width: 640,
            height: 480,
            noise_sigma: 7.0,
            barrel_k1: -0.14,
            tangential_p1: 0.006,
            default_blur_passes: 1,
            fixed_focus: true,
            wide_angle: true,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "fixed_focus_camera",
            label: "Fixed-Focus Camera (Simulated soft edges)",
            width: 640,
            height: 480,
            noise_sigma: 4.0,
            barrel_k1: -0.03,
            tangential_p1: 0.002,
            default_blur_passes: 2,
            fixed_focus: true,
            wide_angle: false,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "wide_angle_camera",
            label: "Wide-Angle Camera (Simulated strong barrel)",
            width: 800,
            height: 600,
            noise_sigma: 3.0,
            barrel_k1: -0.18,
            tangential_p1: 0.005,
            default_blur_passes: 0,
            fixed_focus: false,
            wide_angle: true,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "high_resolution_camera",
            label: "High-Resolution Camera (Simulated crisp studio)",
            width: 1200,
            height: 900,
            noise_sigma: 0.4,
            barrel_k1: 0.0,
            tangential_p1: 0.0,
            default_blur_passes: 0,
            fixed_focus: false,
            wide_angle: false,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "document_camera",
            label: "Overhead Document Camera (Simulated 4:3 fixed stand)",
            width: 800,
            height: 600,
            noise_sigma: 1.8,
            barrel_k1: -0.025,
            tangential_p1: 0.001,
            default_blur_passes: 0,
            fixed_focus: true,
            wide_angle: false,
            exif_orientation: 1,
        },
        CameraProfileSpec {
            id: "industrial_camera",
            label: "Industrial Machine-Vision Camera (Simulated global shutter)",
            width: 1024,
            height: 768,
            noise_sigma: 0.3,
            barrel_k1: -0.008,
            tangential_p1: 0.0,
            default_blur_passes: 0,
            fixed_focus: true,
            wide_angle: false,
            exif_orientation: 1,
        },
    ]
}

fn lcg_next(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let top = (*state >> 40) as f64 / ((1u64 << 24) as f64);
    top * 2.0 - 1.0
}

fn sample_clean_pattern(u: f64, v: f64, include_markers: bool, clip_border: bool) -> u8 {
    // u, v in [0, 1]
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return 220;
    }
    let (l, r, t, b) = if clip_border {
        (0.0, 0.85, 0.15, 0.90)
    } else {
        (0.24, 0.76, 0.18, 0.82)
    };
    // Dark garment torso silhouette with curved neckline notch on matte light table
    if u >= l && u <= r && v >= t && v <= b {
        let dx = u - 0.5;
        let dy = v - t;
        if !clip_border && dy < 0.10 && dx * dx + dy * dy < 0.0085 {
            return 232;
        }
        return 42;
    }
    // Optional four crisp corner fiducial squares
    if include_markers {
        let corners = [(0.06, 0.06), (0.84, 0.06), (0.84, 0.84), (0.06, 0.84)];
        for (idx, (cx, cy)) in corners.iter().enumerate() {
            if u >= *cx && u < *cx + 0.10 && v >= *cy && v < *cy + 0.10 {
                let lu = (u - cx) / 0.10;
                let lv = (v - cy) / 0.10;
                let border = !(0.18..0.82).contains(&lu) || !(0.18..0.82).contains(&lv);
                if border {
                    return 18;
                }
                let cell_x = ((lu - 0.18) / 0.16) as usize;
                let cell_y = ((lv - 0.18) / 0.16) as usize;
                let bit = (cell_x + cell_y * 2 + idx) % 2;
                return if bit == 0 { 240 } else { 18 };
            }
        }
    }
    232
}

/// Renders a deterministic synthetic garment photograph under the specified profile & degradations.
pub fn render_simulated_pattern(profile_id: &str, params: &SimulationParams) -> SimulatedCapture {
    let w = params.width.max(16);
    let h = params.height.max(16);
    let mut img = vec![0u8; w * h];
    let mut rng = params.seed;

    for y in 0..h {
        let ny = (y as f64 / h.max(1) as f64) * 2.0 - 1.0;
        for x in 0..w {
            let nx = (x as f64 / w.max(1) as f64) * 2.0 - 1.0;

            // Perspective skew approximation
            let denom = (1.0 + params.perspective_skew * ny).max(0.35);
            let px = nx / denom;
            let py = ny / denom;

            // Radial barrel/pincushion + tangential distortion
            let r2 = px * px + py * py;
            let rad = 1.0 + params.barrel_k1 * r2;
            let dx = px * rad + 2.0 * params.tangential_p1 * px * py;
            let dy = py * rad + params.tangential_p1 * (r2 + 2.0 * py * py);

            let u = (dx + 1.0) * 0.5;
            let v = (dy + 1.0) * 0.5;

            let base = f64::from(sample_clean_pattern(
                u,
                v,
                params.include_markers,
                params.clip_pattern_border,
            ));
            let grad = params.shadow_gradient * ((x as f64 / w as f64) - 0.5) * 140.0;
            let noise = if params.noise_sigma > 0.0 {
                lcg_next(&mut rng) * params.noise_sigma * 1.73
            } else {
                0.0
            };
            let mut val = base * params.exposure_gain + params.brightness_offset + grad + noise;
            if params.jpeg_quant_step > 1 {
                let q = f64::from(params.jpeg_quant_step);
                val = (val / q).round() * q;
            }
            img[y * w + x] = val.clamp(0.0, 255.0) as u8;
        }
    }

    // Optional separable 3x3 box blur passes
    for _ in 0..params.blur_passes {
        let mut next = img.clone();
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let mut sum = 0u32;
                for dy in -1isize..=1 {
                    let row = (y as isize + dy) as usize * w;
                    for dx in -1isize..=1 {
                        sum += u32::from(img[row + (x as isize + dx) as usize]);
                    }
                }
                next[y * w + x] = (sum / 9) as u8;
            }
        }
        img = next;
    }

    let (out_w, out_h, out_gray) = if params.rotate_90 {
        let mut rot = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                rot[x * h + (h - 1 - y)] = img[y * w + x];
            }
        }
        (h, w, rot)
    } else {
        (w, h, img)
    };

    SimulatedCapture {
        profile_id: profile_id.to_string(),
        width: out_w,
        height: out_h,
        exif_orientation: params.exif_orientation,
        gray: out_gray,
        ground_truth_bbox_norm: if params.clip_pattern_border {
            [0.0, 0.15, 0.85, 0.90]
        } else {
            [0.24, 0.18, 0.76, 0.82]
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guidance::analyze_capture_frame;

    #[test]
    fn lists_all_12_camera_profiles() {
        let profiles = list_camera_profiles();
        assert_eq!(profiles.len(), 12);
        assert!(profiles.iter().any(|p| p.id == "samsung_galaxy_m20"));
        assert!(profiles.iter().any(|p| p.id == "wide_angle_camera"));
        assert!(profiles.iter().any(|p| p.id == "high_resolution_camera"));
        assert!(profiles.iter().any(|p| p.id == "document_camera"));
        assert!(profiles.iter().any(|p| p.id == "industrial_camera"));
    }

    #[test]
    fn detects_low_light_overexposure_blur_uneven_shadow_and_clipping() {
        let dark = render_simulated_pattern(
            "samsung_galaxy_m20",
            &SimulationParams {
                exposure_gain: 0.12,
                ..Default::default()
            },
        );
        let r_dark = analyze_capture_frame(&dark.gray, dark.width, dark.height, None, false, 4, true);
        assert!(r_dark.issues.iter().any(|i| i.code == "LOW_LIGHT"));

        let over = render_simulated_pattern(
            "modern_android_phone",
            &SimulationParams {
                brightness_offset: 180.0,
                ..Default::default()
            },
        );
        let r_over = analyze_capture_frame(&over.gray, over.width, over.height, None, false, 4, true);
        assert!(r_over.issues.iter().any(|i| i.code == "OVEREXPOSED" || i.code == "GLARE"));

        let blurred = render_simulated_pattern(
            "fixed_focus_camera",
            &SimulationParams {
                blur_passes: 6,
                ..Default::default()
            },
        );
        let r_blur = analyze_capture_frame(&blurred.gray, blurred.width, blurred.height, None, false, 4, true);
        assert!(r_blur.sharpness_laplacian < 200.0);

        let clipped = render_simulated_pattern(
            "older_android_phone",
            &SimulationParams {
                clip_pattern_border: true,
                ..Default::default()
            },
        );
        let r_clip = analyze_capture_frame(&clipped.gray, clipped.width, clipped.height, None, false, 4, true);
        assert!(r_clip.border_clipped);
        assert!(r_clip.issues.iter().any(|i| i.code == "CLIPPED"));

        let uneven = render_simulated_pattern(
            "usb_webcam",
            &SimulationParams {
                shadow_gradient: 1.1,
                ..Default::default()
            },
        );
        let r_uneven = analyze_capture_frame(&uneven.gray, uneven.width, uneven.height, None, false, 4, true);
        assert!(r_uneven.uneven_illumination_spread > 45.0);
        assert!(r_uneven.issues.iter().any(|i| i.code == "UNEVEN_LIGHT"));
    }

    #[test]
    fn uncalibrated_missing_markers_never_claims_calibrated() {
        let cap = render_simulated_pattern(
            "dslr_camera",
            &SimulationParams {
                include_markers: false,
                ..Default::default()
            },
        );
        let rep = analyze_capture_frame(&cap.gray, cap.width, cap.height, None, true, 4, true);
        assert!(rep.calibration_status.badge_label().contains("UNCALIBRATED"));
        assert!(rep.issues.iter().any(|i| i.code == "MISSING_MARKERS"));
        assert!(!rep.ready_to_capture);
    }

    #[test]
    fn rotates_and_reports_orientation_warning() {
        let cap = render_simulated_pattern(
            "samsung_galaxy_m20",
            &SimulationParams {
                rotate_90: true,
                exif_orientation: 6,
                ..Default::default()
            },
        );
        assert_eq!((cap.width, cap.height), (480, 640));
        let rep = analyze_capture_frame(&cap.gray, cap.width, cap.height, None, false, 4, true);
        assert!(rep.issues.iter().any(|i| i.code == "ORIENTATION"));
    }
}
