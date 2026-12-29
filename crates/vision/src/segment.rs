#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    LightOnDark,
    DarkOnLight,
}

/// Computes deterministic Otsu threshold from 8-bit grayscale pixel slice.
pub fn otsu_threshold(gray: &[u8]) -> u8 {
    if gray.is_empty() {
        return 128;
    }
    let mut hist = [0u64; 256];
    for &p in gray {
        hist[p as usize] += 1;
    }
    let total = gray.len() as f64;
    let sum_all: f64 = hist
        .iter()
        .enumerate()
        .map(|(i, &c)| (i as f64) * (c as f64))
        .sum();

    let mut sum_bg = 0.0;
    let mut weight_bg = 0.0;
    let mut max_var = -1.0;
    let mut best_start = 128usize;
    let mut best_end = 128usize;

    for (t, &count) in hist.iter().enumerate() {
        weight_bg += count as f64;
        if weight_bg == 0.0 {
            continue;
        }
        let weight_fg = total - weight_bg;
        if weight_fg == 0.0 {
            break;
        }
        sum_bg += (t as f64) * (count as f64);
        let mean_bg = sum_bg / weight_bg;
        let mean_fg = (sum_all - sum_bg) / weight_fg;
        let diff = mean_bg - mean_fg;
        let var = weight_bg * weight_fg * diff * diff;
        if var > max_var + 1e-9 {
            max_var = var;
            best_start = t;
            best_end = t;
        } else if (var - max_var).abs() <= 1e-9 {
            best_end = t;
        }
    }
    ((best_start + best_end) / 2) as u8
}

pub fn threshold_mask(gray: &[u8], threshold: u8, polarity: Polarity) -> Vec<bool> {
    match polarity {
        Polarity::LightOnDark => gray.iter().map(|&p| p >= threshold).collect(),
        Polarity::DarkOnLight => gray.iter().map(|&p| p <= threshold).collect(),
    }
}

/// Infers foreground/background polarity by comparing the outer border ring median luminance
/// against `threshold`. Light background border -> `DarkOnLight`; dark mat border -> `LightOnDark`.
pub fn detect_polarity_from_borders(
    gray: &[u8],
    width: usize,
    height: usize,
    threshold: u8,
) -> Polarity {
    if width == 0 || height == 0 || gray.len() != width.saturating_mul(height) {
        return Polarity::DarkOnLight;
    }
    let mut border = Vec::with_capacity(2 * (width + height));
    for x in 0..width {
        border.push(gray[x]);
        if height > 1 {
            border.push(gray[(height - 1) * width + x]);
        }
    }
    for y in 1..height.saturating_sub(1) {
        border.push(gray[y * width]);
        if width > 1 {
            border.push(gray[y * width + (width - 1)]);
        }
    }
    border.sort_unstable();
    let median = border[border.len() / 2];
    if median >= threshold {
        Polarity::DarkOnLight
    } else {
        Polarity::LightOnDark
    }
}

/// Integral-image-backed local adaptive mean thresholding for uneven shadows/folds.
/// Memory-bounded to O(width * height) using a single `u64` prefix sum table.
pub fn adaptive_threshold_mask(
    gray: &[u8],
    width: usize,
    height: usize,
    window_radius: usize,
    bias: i32,
    polarity: Polarity,
) -> Vec<bool> {
    let expected = width.saturating_mul(height);
    if width == 0 || height == 0 || gray.len() != expected {
        return Vec::new();
    }
    let r = window_radius.max(1);
    let stride = width + 1;
    let mut integral = vec![0u64; stride * (height + 1)];
    for y in 0..height {
        let mut row_sum = 0u64;
        let base_in = y * width;
        let prev_row = y * stride;
        let cur_row = (y + 1) * stride;
        for x in 0..width {
            row_sum += u64::from(gray[base_in + x]);
            integral[cur_row + x + 1] = integral[prev_row + x + 1] + row_sum;
        }
    }

    let mut mask = vec![false; expected];
    for y in 0..height {
        let y0 = y.saturating_sub(r);
        let y1 = (y + r + 1).min(height);
        for x in 0..width {
            let x0 = x.saturating_sub(r);
            let x1 = (x + r + 1).min(width);
            let sum = integral[y1 * stride + x1] + integral[y0 * stride + x0]
                - integral[y0 * stride + x1]
                - integral[y1 * stride + x0];
            let count = ((x1 - x0) * (y1 - y0)) as i32;
            let mean = (sum as i32) / count.max(1);
            let px = i32::from(gray[y * width + x]);
            mask[y * width + x] = match polarity {
                Polarity::DarkOnLight => px <= mean - bias,
                Polarity::LightOnDark => px >= mean + bias,
            };
        }
    }
    mask
}

/// 3x3 binary erosion (4-connected cross or 8-connected box).
pub fn morph_erode_3x3(
    mask: &[bool],
    width: usize,
    height: usize,
    eight_connected: bool,
) -> Vec<bool> {
    let expected = width.saturating_mul(height);
    if width == 0 || height == 0 || mask.len() != expected {
        return Vec::new();
    }
    let mut out = vec![false; expected];
    for y in 0..height {
        for x in 0..width {
            let mut keep = true;
            'nbr: for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if !eight_connected && dx != 0 && dy != 0 {
                        continue;
                    }
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx < 0 || ny < 0 || nx >= width as isize || ny >= height as isize {
                        keep = false;
                        break 'nbr;
                    }
                    if !mask[ny as usize * width + nx as usize] {
                        keep = false;
                        break 'nbr;
                    }
                }
            }
            out[y * width + x] = keep;
        }
    }
    out
}

/// 3x3 binary dilation (4-connected cross or 8-connected box).
pub fn morph_dilate_3x3(
    mask: &[bool],
    width: usize,
    height: usize,
    eight_connected: bool,
) -> Vec<bool> {
    let expected = width.saturating_mul(height);
    if width == 0 || height == 0 || mask.len() != expected {
        return Vec::new();
    }
    let mut out = vec![false; expected];
    for y in 0..height {
        for x in 0..width {
            let mut hit = false;
            'nbr: for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if !eight_connected && dx != 0 && dy != 0 {
                        continue;
                    }
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0
                        && ny >= 0
                        && nx < width as isize
                        && ny < height as isize
                        && mask[ny as usize * width + nx as usize]
                    {
                        hit = true;
                        break 'nbr;
                    }
                }
            }
            out[y * width + x] = hit;
        }
    }
    out
}

/// Removes isolated foreground speckles without shrinking broad garment pieces.
pub fn morph_open_3x3(mask: &[bool], width: usize, height: usize) -> Vec<bool> {
    let eroded = morph_erode_3x3(mask, width, height, false);
    morph_dilate_3x3(&eroded, width, height, false)
}

/// Fills 1-pixel pinholes and hairline gaps along garment boundaries.
pub fn morph_close_3x3(mask: &[bool], width: usize, height: usize) -> Vec<bool> {
    let dilated = morph_dilate_3x3(mask, width, height, false);
    morph_erode_3x3(&dilated, width, height, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_bimodal_foreground_and_background() {
        let mut img = vec![20u8; 100];
        img.extend(vec![220u8; 100]);
        let t = otsu_threshold(&img);
        assert!((20..220).contains(&t));
    }

    #[test]
    fn detects_light_table_and_dark_mat_polarity_from_borders() {
        let w = 20usize;
        let h = 20usize;
        let mut light_bg = vec![235u8; w * h];
        for y in 5..15 {
            for x in 5..15 {
                light_bg[y * w + x] = 30;
            }
        }
        let t_l = otsu_threshold(&light_bg);
        assert_eq!(
            detect_polarity_from_borders(&light_bg, w, h, t_l),
            Polarity::DarkOnLight
        );

        let mut dark_mat = vec![25u8; w * h];
        for y in 5..15 {
            for x in 5..15 {
                dark_mat[y * w + x] = 230;
            }
        }
        let t_d = otsu_threshold(&dark_mat);
        assert_eq!(
            detect_polarity_from_borders(&dark_mat, w, h, t_d),
            Polarity::LightOnDark
        );
    }

    #[test]
    fn adaptive_threshold_handles_shadow_gradient_and_low_contrast() {
        let w = 64usize;
        let h = 48usize;
        let mut gray = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                // Strong shadow gradient across background from 220 down to 95
                let bg = (220.0 - (x as f64 / w as f64) * 125.0) as u8;
                let in_piece = (14..50).contains(&x) && (10..38).contains(&y);
                gray[y * w + x] = if in_piece { bg.saturating_sub(28) } else { bg };
            }
        }
        let mask = adaptive_threshold_mask(&gray, w, h, 9, 10, Polarity::DarkOnLight);
        assert_eq!(mask.len(), w * h);
        // Right border (background in shadow) stays false; edge inside piece turns true
        assert!(!mask[2 * w + 60]);
        assert!(mask[12 * w + 20]);
        assert!(mask[12 * w + 45]);
    }

    #[test]
    fn morph_open_removes_speckle_and_close_fills_pinhole() {
        let w = 20usize;
        let h = 20usize;
        let mut mask = vec![false; w * h];
        for y in 5..15 {
            for x in 5..15 {
                mask[y * w + x] = true;
            }
        }
        // Single speckle noise pixel outside piece
        mask[w + 1] = true;
        // Single pinhole inside piece
        mask[10 * w + 10] = false;

        let opened = morph_open_3x3(&mask, w, h);
        assert!(!opened[w + 1], "speckle should be removed by open");
        assert!(opened[7 * w + 7], "solid interior must remain");

        let closed = morph_close_3x3(&opened, w, h);
        assert!(closed[10 * w + 10], "pinhole should be filled by close");
    }

    #[test]
    fn handles_multi_piece_folded_noise_and_internal_hole_synthetic_frames() {
        let w = 100usize;
        let h = 60usize;
        let mut img = vec![230u8; w * h];
        // Two separated dark pattern pieces with deterministic pseudo-noise
        for y in 10..50 {
            for x in 8..42 {
                let n = ((x * 13 + y * 7) % 11) as u8;
                img[y * w + x] = 35 + n;
            }
            for x in 58..92 {
                let n = ((x * 17 + y * 5) % 9) as u8;
                let in_hole = (72..78).contains(&x) && (27..33).contains(&y);
                let fold_shadow = (y as i32 - 30).abs() <= 1;
                img[y * w + x] = if in_hole {
                    225
                } else if fold_shadow {
                    58 + n
                } else {
                    38 + n
                };
            }
        }
        // Inject 1-px noise specks
        img[3 * w + 50] = 20;
        img[55 * w + 50] = 25;

        let t = otsu_threshold(&img);
        let raw_mask = threshold_mask(&img, t, Polarity::DarkOnLight);
        let clean_mask = morph_open_3x3(&raw_mask, w, h);
        assert!(!clean_mask[3 * w + 50]);
        assert!(!clean_mask[55 * w + 50]);
        assert!(!clean_mask[30 * w + 75], "internal hole must remain open");
        // Separation gap between pieces must remain background
        assert!(!clean_mask[30 * w + 50]);
        assert!(clean_mask[25 * w + 25]);
        assert!(clean_mask[25 * w + 65]);
    }
}
