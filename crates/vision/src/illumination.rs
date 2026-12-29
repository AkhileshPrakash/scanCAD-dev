//! Low-memory coarse-grid flat-field illumination normalizer.
//!
//! Uses a compact percentile background envelope grid (`<= 4 KiB` working memory instead of a
//! full-resolution `u64` integral image) with dark-piece hole-inpainting (linear interpolation
//! across cells covered entirely by a solid garment piece) and bilinear upsampling.
//!
//! This preserves solid dark garment interiors (no hollow-interior artifact) while flattening
//! steep uneven lighting ramps across 2 MP–12 MP photographs, and handles both dark-on-light
//! tables and light-on-dark cutting mats cleanly.

/// Computes an approximate percentile (`0..=100`) from a 256-bin histogram.
fn hist_percentile(hist: &[u32; 256], total: u32, pct: u64) -> u8 {
    if total == 0 {
        return 192;
    }
    let rank = ((total as u64) * pct).div_ceil(100).max(1);
    let mut acc = 0u32;
    for (v, &c) in hist.iter().enumerate() {
        acc += c;
        if (acc as u64) >= rank {
            return v as u8;
        }
    }
    255
}

/// Normalizes uneven illumination across `gray` using a coarse background envelope grid
/// (`cell >= max(radius_px, ceil(dim / 32))`), interpolating across cells fully covered by a
/// foreground piece so large solid pieces are never hollowed out.
pub fn normalize_flat_field(
    gray: &[u8],
    width: usize,
    height: usize,
    radius_px: usize,
    target_mean: f64,
) -> Vec<u8> {
    let total = width.saturating_mul(height);
    if width == 0 || height == 0 || gray.len() != total || radius_px == 0 {
        return gray.to_vec();
    }

    // Coarse grid bounded to <= 32x32 cells (< 4 KiB memory).
    let cell = radius_px
        .max(8)
        .max(width.div_ceil(32))
        .max(height.div_ceil(32));
    let gx = width.div_ceil(cell).max(1);
    let gy = height.div_ceil(cell).max(1);

    // Quick polarity check: compare outer border median against whole-image median.
    let mut border_hist = [0u32; 256];
    let mut border_cnt = 0u32;
    let bstep = (width.max(height) / 128).max(1);
    for x in (0..width).step_by(bstep) {
        border_hist[gray[x] as usize] += 1;
        border_hist[gray[(height - 1) * width + x] as usize] += 1;
        border_cnt += 2;
    }
    for y in (0..height).step_by(bstep) {
        border_hist[gray[y * width] as usize] += 1;
        border_hist[gray[y * width + (width - 1)] as usize] += 1;
        border_cnt += 2;
    }
    let border_med = hist_percentile(&border_hist, border_cnt, 50) as f32;
    let border_p15 = hist_percentile(&border_hist, border_cnt, 15) as f32;
    let border_p85 = hist_percentile(&border_hist, border_cnt, 85) as f32;

    let mut global_hist = [0u32; 256];
    let mut global_cnt = 0u32;
    let gstep = if total > 250_000 { 16 } else { 4 };
    let mut idx = 0usize;
    while idx < total {
        global_hist[gray[idx] as usize] += 1;
        global_cnt += 1;
        idx += gstep;
    }
    let global_med = hist_percentile(&global_hist, global_cnt, 50) as f32;
    let dark_bg_scene = border_med + 12.0 < global_med || border_p85 < 95.0;

    // For light-paper-on-dark-mat scenes, avoid dividing dark mat pixels up to bright white
    // (which amplifies sensor noise on the mat and erases contrast with white paper).
    if dark_bg_scene {
        return gray.to_vec();
    }

    let mut grid = vec![border_med.max(24.0); gx * gy];
    let mut hist = [0u32; 256];
    let mut valid = vec![true; gx * gy];

    for cy in 0..gy {
        let y0 = cy * cell;
        let y1 = (y0 + cell).min(height);
        for cx in 0..gx {
            let x0 = cx * cell;
            let x1 = (x0 + cell).min(width);
            hist.fill(0);
            let mut count = 0u32;
            let step = if (x1 - x0) * (y1 - y0) > 4096 { 4 } else { 1 };
            let mut y = y0;
            while y < y1 {
                let row = &gray[y * width..y * width + width];
                let mut x = x0;
                while x < x1 {
                    hist[row[x] as usize] += 1;
                    count += 1;
                    x += step;
                }
                y += step;
            }
            if count == 0 {
                valid[cy * gx + cx] = false;
                continue;
            }
            let p90 = hist_percentile(&hist, count, 90) as f32;
            grid[cy * gx + cx] = p90.max(24.0);
        }
    }

    // Mark cells that are clearly dominated by a solid dark garment piece (far darker than
    // the image's own bright border envelope), so we interpolate background across them instead
    // of dividing dark garment interiors by themselves.
    let dark_cutoff = (border_p15 * 0.58).max(40.0);
    for cy in 0..gy {
        for cx in 0..gx {
            let is_border = cx == 0 || cy == 0 || cx + 1 == gx || cy + 1 == gy;
            if !is_border && grid[cy * gx + cx] < dark_cutoff {
                valid[cy * gx + cx] = false;
            }
        }
    }

    // Linearly interpolate invalid (piece-covered) cells horizontally from nearest valid
    // cells in the same row; fall back to border median if an entire row is covered.
    let mut filled = grid.clone();
    for cy in 0..gy {
        for cx in 0..gx {
            let gi = cy * gx + cx;
            if valid[gi] {
                continue;
            }
            let left = (0..cx).rev().find(|&lx| valid[cy * gx + lx]);
            let right = ((cx + 1)..gx).find(|&rx| valid[cy * gx + rx]);
            filled[gi] = match (left, right) {
                (Some(lx), Some(rx)) => {
                    let t = (cx - lx) as f32 / (rx - lx) as f32;
                    grid[cy * gx + lx] * (1.0 - t) + grid[cy * gx + rx] * t
                }
                (Some(lx), None) => grid[cy * gx + lx],
                (None, Some(rx)) => grid[cy * gx + rx],
                (None, None) => {
                    let up = (0..cy).rev().find(|&uy| valid[uy * gx + cx]);
                    let dn = ((cy + 1)..gy).find(|&dy| valid[dy * gx + cx]);
                    match (up, dn) {
                        (Some(uy), Some(dy)) => {
                            let t = (cy - uy) as f32 / (dy - uy) as f32;
                            grid[uy * gx + cx] * (1.0 - t) + grid[dy * gx + cx] * t
                        }
                        (Some(uy), None) => grid[uy * gx + cx],
                        (None, Some(dy)) => grid[dy * gx + cx],
                        (None, None) => border_med.max(24.0),
                    }
                }
            };
        }
    }

    // Gentle center-weighted 4-neighbor smooth [1, 4, 1].
    let mut smooth = filled.clone();
    for cy in 0..gy {
        for cx in 0..gx {
            let mut sum = filled[cy * gx + cx] * 4.0;
            let mut w = 4.0f32;
            if cx > 0 {
                sum += filled[cy * gx + (cx - 1)];
                w += 1.0;
            }
            if cx + 1 < gx {
                sum += filled[cy * gx + (cx + 1)];
                w += 1.0;
            }
            if cy > 0 {
                sum += filled[(cy - 1) * gx + cx];
                w += 1.0;
            }
            if cy + 1 < gy {
                sum += filled[(cy + 1) * gx + cx];
                w += 1.0;
            }
            smooth[cy * gx + cx] = (sum / w).max(24.0);
        }
    }

    let inv_cell = 1.0 / cell as f32;
    let target = target_mean as f32;
    let mut out = vec![0u8; total];

    let mut x_idx0 = Vec::with_capacity(width);
    let mut x_idx1 = Vec::with_capacity(width);
    let mut x_frac = Vec::with_capacity(width);
    for x in 0..width {
        let fx = ((x as f32 + 0.5) * inv_cell - 0.5).clamp(0.0, (gx - 1) as f32);
        let ix0 = fx.floor() as usize;
        let ix1 = (ix0 + 1).min(gx - 1);
        x_idx0.push(ix0);
        x_idx1.push(ix1);
        x_frac.push(fx - ix0 as f32);
    }

    for y in 0..height {
        let fy = ((y as f32 + 0.5) * inv_cell - 0.5).clamp(0.0, (gy - 1) as f32);
        let iy0 = fy.floor() as usize;
        let iy1 = (iy0 + 1).min(gy - 1);
        let wy = fy - iy0 as f32;
        let wy0 = 1.0 - wy;
        let row0 = &smooth[iy0 * gx..iy0 * gx + gx];
        let row1 = &smooth[iy1 * gx..iy1 * gx + gx];
        let src_row = &gray[y * width..y * width + width];
        let dst_row = &mut out[y * width..y * width + width];
        for x in 0..width {
            let ix0 = x_idx0[x];
            let ix1 = x_idx1[x];
            let wx = x_frac[x];
            let wx0 = 1.0 - wx;
            let top = row0[ix0] * wx0 + row0[ix1] * wx;
            let bot = row1[ix0] * wx0 + row1[ix1] * wx;
            let bg = (top * wy0 + bot * wy).max(24.0);
            let val = (src_row[x] as f32 * (target / bg)).round();
            dst_row[x] = val.clamp(0.0, 255.0) as u8;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flattens_horizontal_lighting_ramp_while_preserving_dark_patch() {
        let w = 64usize;
        let h = 24usize;
        let mut img = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let ramp = 90.0 + (x as f64 / w as f64) * 140.0;
                let dark = (8..16).contains(&y) && (26..38).contains(&x);
                img[y * w + x] = if dark {
                    (ramp * 0.25) as u8
                } else {
                    ramp as u8
                };
            }
        }
        let norm = normalize_flat_field(&img, w, h, 14, 180.0);
        let left_bg = norm[2 * w + 4] as i32;
        let right_bg = norm[2 * w + (w - 5)] as i32;
        let center_dark = norm[12 * w + 32] as i32;
        assert!(
            (left_bg - right_bg).abs() < 40,
            "left_bg={left_bg} right_bg={right_bg}"
        );
        assert!(center_dark + 50 < left_bg);
    }

    #[test]
    fn preserves_solid_large_dark_piece_interior_without_hollowing() {
        let w = 320usize;
        let h = 260usize;
        let mut img = vec![225u8; w * h];
        for y in 40..220 {
            for x in 70..250 {
                img[y * w + x] = 35;
            }
        }
        let norm = normalize_flat_field(&img, w, h, 24, 192.0);
        let bg = norm[10 * w + 10] as i32;
        let center = norm[130 * w + 160] as i32;
        assert!(center < 80, "interior must stay dark, got {center}");
        assert!(bg > 170, "background must stay bright, got {bg}");
    }
}
