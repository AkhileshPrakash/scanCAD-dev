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
    let mut best = 128u8;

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
        if var > max_var {
            max_var = var;
            best = t as u8;
        }
    }
    best
}

pub fn threshold_mask(gray: &[u8], threshold: u8, polarity: Polarity) -> Vec<bool> {
    match polarity {
        Polarity::LightOnDark => gray.iter().map(|&p| p >= threshold).collect(),
        Polarity::DarkOnLight => gray.iter().map(|&p| p <= threshold).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_bimodal_foreground_and_background() {
        let mut img = vec![20u8; 100];
        img.extend(vec![220u8; 100]);
        let t = otsu_threshold(&img);
        assert!(t >= 20 && t < 220);
    }
}
