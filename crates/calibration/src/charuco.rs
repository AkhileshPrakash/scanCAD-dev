//! Pure-Rust configurable ChArUco/checkerboard calibration sheet generator, dark fiducial
//! centroid detector, and multi-point (4+) DLT least-squares planar homography solver.

use crate::homography::{apply_homography, invert_3x3};
use scancad_pattern_core::{
    CalibrationStatus, CaptureTransform, CheckDistance, CheckResidual, PixelPoint, WorldPointMm,
};

#[derive(Debug, Clone, PartialEq)]
pub struct CharucoBoardConfig {
    pub squares_x: u32,
    pub squares_y: u32,
    pub square_size_mm: f64,
    pub marker_size_mm: f64,
    pub dictionary_name: String,
    pub margin_mm: f64,
    pub title: String,
}

impl Default for CharucoBoardConfig {
    fn default() -> Self {
        Self {
            squares_x: 10,
            squares_y: 7,
            square_size_mm: 30.0,
            marker_size_mm: 22.0,
            dictionary_name: "DICT_4X4_50".to_string(),
            margin_mm: 15.0,
            title: "scanCAD by Nexvora — Calibration Sheet (Verify Print Scale with Ruler)"
                .to_string(),
        }
    }
}

impl CharucoBoardConfig {
    pub fn total_width_mm(&self) -> f64 {
        self.squares_x as f64 * self.square_size_mm + 2.0 * self.margin_mm
    }

    pub fn total_height_mm(&self) -> f64 {
        self.squares_y as f64 * self.square_size_mm + 2.0 * self.margin_mm + 20.0
    }

    pub fn is_valid(&self) -> bool {
        self.squares_x >= 4
            && self.squares_y >= 4
            && self.square_size_mm.is_finite()
            && self.square_size_mm >= 5.0
            && self.marker_size_mm.is_finite()
            && self.marker_size_mm > 0.0
            && self.marker_size_mm < self.square_size_mm
            && self.margin_mm.is_finite()
            && self.margin_mm >= 0.0
    }
}

fn marker_bit(id: u32, row: u32, col: u32) -> bool {
    // Genuine OpenCV 4.x DICT_4X4_50 bitcodes (Apache-2.0) — replaces legacy LCG surrogate.
    crate::aruco::aruco_marker_grid(id as usize % crate::aruco::DICT_4X4_50_BYTES.len(), 0)
        .map(|g| g[(row as usize) % 4][(col as usize) % 4] == 1)
        .unwrap_or(false)
}

pub(crate) fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

/// Generates a 1:1 millimetre SVG calibration board including deterministic fiducial markers
/// and a printed **100.0 mm physical check bar** so operators verify printer scaling before use.
pub fn generate_charuco_board_svg(cfg: &CharucoBoardConfig) -> Result<String, String> {
    if !cfg.is_valid() {
        return Err(
            "Invalid ChArUco board config: require >=4x4 squares and 0 < marker < square."
                .to_string(),
        );
    }
    let w = cfg.total_width_mm();
    let h = cfg.total_height_mm();
    let sq = cfg.square_size_mm;
    let mk = cfg.marker_size_mm;
    let inset = (sq - mk) * 0.5;
    let mut svg = String::with_capacity(16 * 1024);

    svg.push_str(&format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.3}mm\" height=\"{h:.3}mm\" viewBox=\"0 0 {w:.3} {h:.3}\">\n\
         <rect x=\"0\" y=\"0\" width=\"{w:.3}\" height=\"{h:.3}\" fill=\"#FFFFFF\"/>\n\
         <text x=\"{:.3}\" y=\"{:.3}\" font-family=\"sans-serif\" font-size=\"4.2\" fill=\"#111111\">{} [{} | square={:.2}mm | marker={:.2}mm]</text>\n",
        cfg.margin_mm,
        cfg.margin_mm * 0.65,
        xml_escape(&cfg.title),
        xml_escape(&cfg.dictionary_name),
        cfg.square_size_mm,
        cfg.marker_size_mm
    ));

    let mut marker_id = 0u32;
    for r in 0..cfg.squares_y {
        for c in 0..cfg.squares_x {
            let x = cfg.margin_mm + c as f64 * sq;
            let y = cfg.margin_mm + r as f64 * sq;
            if (r + c) % 2 == 0 {
                svg.push_str(&format!(
                    "<rect x=\"{x:.3}\" y=\"{y:.3}\" width=\"{sq:.3}\" height=\"{sq:.3}\" fill=\"#000000\"/>\n"
                ));
            } else {
                // White square hosting a bordered 4x4 fiducial marker surrogate.
                let mx = x + inset;
                let my = y + inset;
                svg.push_str(&format!(
                    "<rect x=\"{mx:.3}\" y=\"{my:.3}\" width=\"{mk:.3}\" height=\"{mk:.3}\" fill=\"#000000\"/>\n"
                ));
                let cell = mk / 6.0;
                for mr in 0..4u32 {
                    for mc in 0..4u32 {
                        if marker_bit(marker_id, mr, mc) {
                            let cx = mx + (mc + 1) as f64 * cell;
                            let cy = my + (mr + 1) as f64 * cell;
                            svg.push_str(&format!(
                                "<rect x=\"{cx:.3}\" y=\"{cy:.3}\" width=\"{cell:.3}\" height=\"{cell:.3}\" fill=\"#FFFFFF\"/>\n"
                            ));
                        }
                    }
                }
                marker_id = marker_id.wrapping_add(1);
            }
        }
    }

    // Mandatory 100.0 mm physical check bar below the grid.
    let bar_y = cfg.margin_mm + cfg.squares_y as f64 * sq + 8.0;
    let bar_x = cfg.margin_mm;
    let bar_len = 100.0_f64.min((w - 2.0 * cfg.margin_mm).max(20.0));
    svg.push_str(&format!(
        "<line x1=\"{bar_x:.3}\" y1=\"{bar_y:.3}\" x2=\"{:.3}\" y2=\"{bar_y:.3}\" stroke=\"#000000\" stroke-width=\"0.6\"/>\n\
         <line x1=\"{bar_x:.3}\" y1=\"{:.3}\" x2=\"{bar_x:.3}\" y2=\"{:.3}\" stroke=\"#000000\" stroke-width=\"0.6\"/>\n\
         <line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#000000\" stroke-width=\"0.6\"/>\n\
         <text x=\"{bar_x:.3}\" y=\"{:.3}\" font-family=\"sans-serif\" font-size=\"3.6\" fill=\"#111111\">REFERENCE CHECK BAR: {:.1} mm — Measure printed distance before calibration. Do not rely on 'Fit to Page'.</text>\n",
        bar_x + bar_len,
        bar_y - 2.5,
        bar_y + 2.5,
        bar_x + bar_len,
        bar_y - 2.5,
        bar_x + bar_len,
        bar_y + 2.5,
        bar_y + 6.5,
        bar_len
    ));

    svg.push_str("</svg>\n");
    Ok(svg)
}

/// Estimates a dark fiducial luma threshold using a bimodal Otsu midpoint over the grayscale
/// histogram, returning `None` for flat/low-contrast images. Useful when indoor shadows shift
/// dark matte markers above a fixed `80` cutoff.
pub fn estimate_dark_fiducial_threshold(gray: &[u8]) -> Option<u8> {
    if gray.is_empty() {
        return None;
    }
    let mut hist = [0u64; 256];
    for &px in gray {
        hist[px as usize] += 1;
    }
    let total = gray.len() as f64;
    let mut sum_all = 0.0_f64;
    for (i, &c) in hist.iter().enumerate() {
        sum_all += i as f64 * c as f64;
    }

    let mut w_bg = 0.0_f64;
    let mut sum_bg = 0.0_f64;
    let mut best_var = -1.0_f64;
    let mut best_t = 0usize;
    let mut best_mu_diff = 0.0_f64;

    for (t, &c) in hist.iter().enumerate().take(255) {
        w_bg += c as f64;
        if w_bg == 0.0 {
            continue;
        }
        let w_fg = total - w_bg;
        if w_fg == 0.0 {
            break;
        }
        sum_bg += t as f64 * c as f64;
        let mu_bg = sum_bg / w_bg;
        let mu_fg = (sum_all - sum_bg) / w_fg;
        let diff = mu_fg - mu_bg;
        let var = w_bg * w_fg * diff * diff;
        if var > best_var {
            best_var = var;
            best_t = t;
            best_mu_diff = diff.abs();
        }
    }

    // Require meaningful contrast separation between dark fiducials and matte board surface.
    if best_var <= 0.0 || best_mu_diff < 25.0 {
        return None;
    }
    Some((best_t as u8).clamp(15, 220))
}

/// Detects dark fiducial square centroids in an 8-bit grayscale image (for synthetic sheets
/// and high-contrast matte corner markers). Returns centroids sorted top-left, top-right,
/// bottom-right, bottom-left when exactly 4 strong corner blobs are found.
pub fn detect_dark_fiducial_centroids(
    gray: &[u8],
    width: usize,
    height: usize,
    dark_threshold: u8,
    min_blob_px: usize,
    max_blob_px: usize,
) -> Vec<PixelPoint> {
    let total = width.saturating_mul(height);
    if width == 0 || height == 0 || gray.len() != total {
        return Vec::new();
    }

    let mut visited = vec![false; total];
    let mut stack = Vec::new();
    let mut centroids = Vec::new();

    for y in 0..height {
        for x in 0..width {
            let start_idx = y * width + x;
            if visited[start_idx] || gray[start_idx] > dark_threshold {
                continue;
            }
            visited[start_idx] = true;
            stack.push((x, y));
            let mut count = 0usize;
            let mut sx = 0.0;
            let mut sy = 0.0;
            let mut min_x = x;
            let mut max_x = x;
            let mut min_y = y;
            let mut max_y = y;

            while let Some((cx, cy)) = stack.pop() {
                count += 1;
                sx += cx as f64 + 0.5;
                sy += cy as f64 + 0.5;
                min_x = min_x.min(cx);
                max_x = max_x.max(cx);
                min_y = min_y.min(cy);
                max_y = max_y.max(cy);

                if cx > 0
                    && !visited[cy * width + (cx - 1)]
                    && gray[cy * width + (cx - 1)] <= dark_threshold
                {
                    visited[cy * width + (cx - 1)] = true;
                    stack.push((cx - 1, cy));
                }
                if cx + 1 < width
                    && !visited[cy * width + (cx + 1)]
                    && gray[cy * width + (cx + 1)] <= dark_threshold
                {
                    visited[cy * width + (cx + 1)] = true;
                    stack.push((cx + 1, cy));
                }
                if cy > 0
                    && !visited[(cy - 1) * width + cx]
                    && gray[(cy - 1) * width + cx] <= dark_threshold
                {
                    visited[(cy - 1) * width + cx] = true;
                    stack.push((cx, cy - 1));
                }
                if cy + 1 < height
                    && !visited[(cy + 1) * width + cx]
                    && gray[(cy + 1) * width + cx] <= dark_threshold
                {
                    visited[(cy + 1) * width + cx] = true;
                    stack.push((cx, cy + 1));
                }
            }

            if count >= min_blob_px && count <= max_blob_px {
                let bw = (max_x - min_x + 1) as f64;
                let bh = (max_y - min_y + 1) as f64;
                let aspect = (bw / bh).max(bh / bw);
                let fill = count as f64 / (bw * bh);
                if aspect <= 2.2 && fill >= 0.45 {
                    centroids.push(PixelPoint {
                        x: sx / count as f64,
                        y: sy / count as f64,
                    });
                }
            }
        }
    }

    if centroids.len() == 4 {
        if let Some(ordered) = order_quad_tl_tr_br_bl(&centroids) {
            return ordered.to_vec();
        }
    }
    if centroids.len() >= 2 {
        let cx: f64 = centroids.iter().map(|p| p.x).sum::<f64>() / centroids.len() as f64;
        let cy: f64 = centroids.iter().map(|p| p.y).sum::<f64>() / centroids.len() as f64;
        centroids.sort_by(|a, b| {
            let aa = (a.y - cy).atan2(a.x - cx);
            let ab = (b.y - cy).atan2(b.x - cx);
            aa.total_cmp(&ab)
        });
    }
    centroids
}

/// Deterministically orders 4 planar points in image space (Y down) as
/// `[top_left, top_right, bottom_right, bottom_left]` using sum (`x+y`) and diff (`x-y`).
/// Returns `None` if indices collide (degenerate/collinear quad).
pub fn order_quad_tl_tr_br_bl(pts: &[PixelPoint]) -> Option<[PixelPoint; 4]> {
    if pts.len() != 4 {
        return None;
    }
    let idx_tl = pts
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (a.x + a.y).total_cmp(&(b.x + b.y)))?
        .0;
    let idx_br = pts
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| (a.x + a.y).total_cmp(&(b.x + b.y)))?
        .0;
    let idx_tr = pts
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| (a.x - a.y).total_cmp(&(b.x - b.y)))?
        .0;
    let idx_bl = pts
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (a.x - a.y).total_cmp(&(b.x - b.y)))?
        .0;

    let mut seen = [false; 4];
    for &i in &[idx_tl, idx_tr, idx_br, idx_bl] {
        if seen[i] {
            return None;
        }
        seen[i] = true;
    }
    Some([pts[idx_tl], pts[idx_tr], pts[idx_br], pts[idx_bl]])
}

/// Detects 4 dark corner fiducial squares on a light matte board of known measured dimensions
/// (`board_width_mm x board_height_mm`, right-handed Y up) and solves a planar homography.
/// Honestly returns `CalibrationStatus::Provisional` (never `VerifiedSetup`) because no
/// ChArUco lens distortion profile is applied.
#[allow(clippy::too_many_arguments)]
pub fn solve_homography_from_four_fiducials(
    id: impl Into<String>,
    source_id: Option<String>,
    gray: &[u8],
    width: usize,
    height: usize,
    board_width_mm: f64,
    board_height_mm: f64,
    dark_threshold: u8,
    min_blob_px: usize,
    max_blob_px: usize,
    heldout_checks: &[CheckDistance],
) -> Result<CaptureTransform, String> {
    if !board_width_mm.is_finite()
        || !board_height_mm.is_finite()
        || board_width_mm <= 0.0
        || board_height_mm <= 0.0
    {
        return Err("Board dimensions must be positive finite millimetres.".to_string());
    }
    let centroids = detect_dark_fiducial_centroids(
        gray,
        width,
        height,
        dark_threshold,
        min_blob_px,
        max_blob_px,
    );
    if centroids.len() != 4 {
        return Err(format!(
            "Expected exactly 4 corner fiducial markers, detected {}.",
            centroids.len()
        ));
    }
    let ordered = order_quad_tl_tr_br_bl(&centroids)
        .ok_or_else(|| "Detected 4 fiducials are degenerate or collinear.".to_string())?;
    let pairs = [
        (
            ordered[0],
            WorldPointMm {
                x: 0.0,
                y: board_height_mm,
            },
        ),
        (
            ordered[1],
            WorldPointMm {
                x: board_width_mm,
                y: board_height_mm,
            },
        ),
        (
            ordered[2],
            WorldPointMm {
                x: board_width_mm,
                y: 0.0,
            },
        ),
        (ordered[3], WorldPointMm { x: 0.0, y: 0.0 }),
    ];
    Ok(solve_homography_least_squares(
        id,
        source_id,
        &pairs,
        heldout_checks,
    ))
}

/// Gaussian elimination with partial pivoting for an 8x8 linear normal-equation system.
fn solve_8x8(mut a: [[f64; 8]; 8], mut b: [f64; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let mut pivot_row = col;
        let mut max_abs = a[col][col].abs();
        for (row, a_row) in a.iter().enumerate().skip(col + 1) {
            let v = a_row[col].abs();
            if v > max_abs {
                max_abs = v;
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
        for cell in &mut a[col][col..8] {
            *cell /= pivot;
        }
        b[col] /= pivot;
        for row in 0..8 {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            for j in col..8 {
                a[row][j] -= factor * a[col][j];
            }
            b[row] -= factor * b[col];
        }
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}

/// Solves an overdetermined (4+ correspondence) planar homography using least-squares normal
/// equations (`A^T A h = A^T b`) with coordinate normalization for numerical stability.
pub fn solve_homography_least_squares(
    id: impl Into<String>,
    source_id: Option<String>,
    pairs: &[(PixelPoint, WorldPointMm)],
    heldout_checks: &[CheckDistance],
) -> CaptureTransform {
    let transform_id = id.into();
    let reject = |reason: String| CaptureTransform {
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
            reason: "At least 4 non-collinear correspondences are required.".to_string(),
        };
    }

    // Center & scale both coordinate frames so normal equations remain well-conditioned.
    let n = pairs.len() as f64;
    let mx: f64 = pairs.iter().map(|(p, _)| p.x).sum::<f64>() / n;
    let my: f64 = pairs.iter().map(|(p, _)| p.y).sum::<f64>() / n;
    let md_p: f64 = pairs
        .iter()
        .map(|(p, _)| (p.x - mx).hypot(p.y - my))
        .sum::<f64>()
        / n;

    let wx: f64 = pairs.iter().map(|(_, w)| w.x).sum::<f64>() / n;
    let wy: f64 = pairs.iter().map(|(_, w)| w.y).sum::<f64>() / n;
    let md_w: f64 = pairs
        .iter()
        .map(|(_, w)| (w.x - wx).hypot(w.y - wy))
        .sum::<f64>()
        / n;

    if md_p < 1.0 || md_w < 1.0 {
        return reject("Correspondence points are degenerate or tightly clustered.".to_string());
    }

    let sp = 2.0_f64.sqrt() / md_p;
    let sw = 2.0_f64.sqrt() / md_w;

    let mut ata = [[0.0_f64; 8]; 8];
    let mut atb = [0.0_f64; 8];

    for (p, w) in pairs {
        let u = (p.x - mx) * sp;
        let v = (p.y - my) * sp;
        let xw = (w.x - wx) * sw;
        let yw = (w.y - wy) * sw;

        let r0 = [u, v, 1.0, 0.0, 0.0, 0.0, -u * xw, -v * xw];
        let r1 = [0.0, 0.0, 0.0, u, v, 1.0, -u * yw, -v * yw];

        for i in 0..8 {
            atb[i] += r0[i] * xw + r1[i] * yw;
            for j in 0..8 {
                ata[i][j] += r0[i] * r0[j] + r1[i] * r1[j];
            }
        }
    }

    let Some(hn) = solve_8x8(ata, atb) else {
        return reject("Least-squares normal system is singular or ill-conditioned.".to_string());
    };

    let h_norm = [hn[0], hn[1], hn[2], hn[3], hn[4], hn[5], hn[6], hn[7], 1.0];
    // Denormalize: H = T_w^-1 * H_norm * T_p
    let t_p = [sp, 0.0, -sp * mx, 0.0, sp, -sp * my, 0.0, 0.0, 1.0];
    let t_w_inv = [1.0 / sw, 0.0, wx, 0.0, 1.0 / sw, wy, 0.0, 0.0, 1.0];

    let mul = |a: &[f64; 9], b: &[f64; 9]| -> [f64; 9] {
        let mut out = [0.0; 9];
        for r in 0..3 {
            for c in 0..3 {
                out[r * 3 + c] =
                    a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
            }
        }
        out
    };

    let tmp = mul(&h_norm, &t_p);
    let mut h = mul(&t_w_inv, &tmp);
    if h[8].abs() > 1e-12 {
        let s = 1.0 / h[8];
        for v in h.iter_mut() {
            *v *= s;
        }
    }

    let Some(h_inv) = invert_3x3(&h) else {
        return reject("Computed least-squares homography is not invertible.".to_string());
    };

    let mut max_err = 0.0_f64;
    for (p, w) in pairs {
        let Some(mapped) = apply_homography(&h, *p) else {
            return reject("Forward projection mapped a point to infinity.".to_string());
        };
        max_err = max_err.max(mapped.distance_mm(*w));
    }

    let sampling = md_w / md_p;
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

    let status = if max_err <= 1.0 {
        CalibrationStatus::Provisional
    } else {
        CalibrationStatus::Rejected
    };

    CaptureTransform {
        id: transform_id,
        source_id,
        profile_id: None,
        homography_pixel_to_world: Some(h),
        homography_world_to_pixel: Some(h_inv),
        sampling_mm_per_px: Some(sampling),
        max_fit_residual_mm: Some(max_err),
        check_residuals,
        status,
        reason: if status == CalibrationStatus::Provisional {
            format!(
                "Least-squares homography solved from {} points (max fit residual {:.4} mm; PROVISIONAL until verified with lens profile).",
                pairs.len(),
                max_err
            )
        } else {
            format!(
                "Least-squares fit residual {:.4} mm exceeds 1.000 mm acceptance threshold.",
                max_err
            )
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_svg_with_100mm_check_bar() {
        let svg = generate_charuco_board_svg(&CharucoBoardConfig::default()).expect("valid svg");
        assert!(svg.contains("REFERENCE CHECK BAR: 100.0 mm"));
        assert!(svg.contains("scanCAD by Nexvora"));
    }

    #[test]
    fn solves_six_point_least_squares_homography() {
        let pairs = [
            (
                PixelPoint { x: 0.0, y: 0.0 },
                WorldPointMm { x: 0.0, y: 300.0 },
            ),
            (
                PixelPoint { x: 400.0, y: 0.0 },
                WorldPointMm { x: 100.0, y: 300.0 },
            ),
            (
                PixelPoint { x: 800.0, y: 0.0 },
                WorldPointMm { x: 200.0, y: 300.0 },
            ),
            (
                PixelPoint { x: 0.0, y: 1200.0 },
                WorldPointMm { x: 0.0, y: 0.0 },
            ),
            (
                PixelPoint {
                    x: 400.0,
                    y: 1200.0,
                },
                WorldPointMm { x: 100.0, y: 0.0 },
            ),
            (
                PixelPoint {
                    x: 800.0,
                    y: 1200.0,
                },
                WorldPointMm { x: 200.0, y: 0.0 },
            ),
        ];
        let t = solve_homography_least_squares("lsq_6", None, &pairs, &[]);
        assert_eq!(t.status, CalibrationStatus::Provisional);
        assert!(t.max_fit_residual_mm.unwrap() < 1e-6);
    }

    #[test]
    fn detects_four_dark_fiducials() {
        let w = 64usize;
        let h = 48usize;
        let mut img = vec![240u8; w * h];
        for &(bx, by) in &[(6usize, 6usize), (52, 6), (52, 36), (6, 36)] {
            for y in by..(by + 6) {
                for x in bx..(bx + 6) {
                    img[y * w + x] = 20;
                }
            }
        }
        let pts = detect_dark_fiducial_centroids(&img, w, h, 80, 16, 200);
        assert_eq!(pts.len(), 4);
        // Verify strict TL, TR, BR, BL order
        assert!(pts[0].x < pts[1].x && pts[0].y < pts[3].y);
        assert!(pts[1].y < pts[2].y && pts[3].x < pts[2].x);
    }

    #[test]
    fn orders_skewed_quad_and_solves_fiducial_homography() {
        let skewed = [
            PixelPoint { x: 18.0, y: 120.0 },  // BL
            PixelPoint { x: 112.0, y: 18.0 },  // TR
            PixelPoint { x: 125.0, y: 115.0 }, // BR
            PixelPoint { x: 10.0, y: 12.0 },   // TL
        ];
        let ordered = order_quad_tl_tr_br_bl(&skewed).expect("ordered quad");
        assert_eq!(ordered[0], PixelPoint { x: 10.0, y: 12.0 });
        assert_eq!(ordered[1], PixelPoint { x: 112.0, y: 18.0 });
        assert_eq!(ordered[2], PixelPoint { x: 125.0, y: 115.0 });
        assert_eq!(ordered[3], PixelPoint { x: 18.0, y: 120.0 });

        let w = 220usize;
        let h = 160usize;
        let mut img = vec![240u8; w * h];
        // Place 10x10 dark squares centered at (20,20), (200,20), (200,140), (20,140)
        // => span 180x120 px for a 360x240 mm board (exact 2.0 mm/px)
        for &(cx, cy) in &[(20usize, 20usize), (200, 20), (200, 140), (20, 140)] {
            for y in (cy - 5)..(cy + 5) {
                for x in (cx - 5)..(cx + 5) {
                    img[y * w + x] = 20;
                }
            }
        }
        let tr = solve_homography_from_four_fiducials(
            "auto_fid",
            None,
            &img,
            w,
            h,
            360.0,
            240.0,
            80,
            20,
            400,
            &[],
        )
        .expect("fiducial homography");
        assert_eq!(tr.status, CalibrationStatus::Provisional);
        assert!(tr.max_fit_residual_mm.expect("residual") < 1e-6);
        let mapped = apply_homography(
            tr.homography_pixel_to_world.as_ref().expect("h"),
            PixelPoint { x: 110.0, y: 80.0 },
        )
        .expect("mapped center");
        assert!((mapped.x - 180.0).abs() < 1e-3);
        assert!((mapped.y - 120.0).abs() < 1e-3);
    }

    #[test]
    fn escapes_svg_metadata_and_estimates_dim_fiducial_threshold() {
        let cfg = CharucoBoardConfig {
            title: "R&D <Board> \"A\"".into(),
            dictionary_name: "DICT & 4X4".into(),
            ..CharucoBoardConfig::default()
        };
        let svg = generate_charuco_board_svg(&cfg).expect("valid svg");
        assert!(svg.contains("R&amp;D &lt;Board&gt; &quot;A&quot;"));
        assert!(svg.contains("DICT &amp; 4X4"));

        // Flat image -> None
        assert_eq!(estimate_dark_fiducial_threshold(&[128u8; 64]), None);

        // Dim indoor board (paper=180, dark markers=95 -> above fixed 80 cutoff)
        let mut dim = vec![180u8; 64 * 48];
        for y in 4..12 {
            for x in 4..12 {
                dim[y * 64 + x] = 95;
            }
        }
        let thr = estimate_dark_fiducial_threshold(&dim).expect("adaptive thr");
        assert!(
            (95..180).contains(&thr),
            "expected threshold between 95 and 180, got {thr}"
        );
    }
}
