//! Corner- and notch-preserving curve smoothing and cubic Bézier evaluation.

use scancad_pattern_core::WorldPointMm;

/// Detects sharp corner vertices whose turning angle exceeds `corner_angle_deg`.
pub fn detect_protected_corners(
    points: &[WorldPointMm],
    closed: bool,
    corner_angle_deg: f64,
) -> Vec<usize> {
    let n = points.len();
    if n < 3 {
        return Vec::new();
    }
    let threshold_rad = corner_angle_deg.to_radians();
    let mut protected = Vec::new();
    for i in 0..n {
        if !closed && (i == 0 || i + 1 == n) {
            protected.push(i);
            continue;
        }
        let prev = points[(i + n - 1) % n];
        let curr = points[i];
        let next = points[(i + 1) % n];
        let v1 = (curr.x - prev.x, curr.y - prev.y);
        let v2 = (next.x - curr.x, next.y - curr.y);
        let l1 = v1.0.hypot(v1.1);
        let l2 = v2.0.hypot(v2.1);
        if l1 < 1e-9 || l2 < 1e-9 {
            continue;
        }
        let cos_a = ((v1.0 * v2.0 + v1.1 * v2.1) / (l1 * l2)).clamp(-1.0, 1.0);
        let turn = cos_a.acos();
        if turn >= threshold_rad {
            protected.push(i);
        }
    }
    protected
}

/// Smooths interior vertices while strictly pinning protected corners and notch anchors.
pub fn smooth_preserving_anchors(
    points: &[WorldPointMm],
    protected_indices: &[usize],
    strength: f64,
    iterations: usize,
) -> Vec<WorldPointMm> {
    let n = points.len();
    if n < 3 || iterations == 0 || strength <= 0.0 {
        return points.to_vec();
    }
    let alpha = strength.clamp(0.0, 0.5);
    let mut curr = points.to_vec();
    for _ in 0..iterations {
        let mut next = curr.clone();
        for i in 0..n {
            if protected_indices.contains(&i) {
                continue;
            }
            let p = curr[(i + n - 1) % n];
            let c = curr[i];
            let q = curr[(i + 1) % n];
            next[i] = WorldPointMm {
                x: c.x + alpha * (0.5 * (p.x + q.x) - c.x),
                y: c.y + alpha * (0.5 * (p.y + q.y) - c.y),
            };
        }
        curr = next;
    }
    curr
}

/// Evaluates a cubic Bézier curve at parameter `t` in `[0, 1]`.
pub fn eval_cubic_bezier(
    p0: WorldPointMm,
    c1: WorldPointMm,
    c2: WorldPointMm,
    p3: WorldPointMm,
    t: f64,
) -> WorldPointMm {
    let u = 1.0 - t;
    let b0 = u * u * u;
    let b1 = 3.0 * u * u * t;
    let b2 = 3.0 * u * t * t;
    let b3 = t * t * t;
    WorldPointMm {
        x: b0 * p0.x + b1 * c1.x + b2 * c2.x + b3 * p3.x,
        y: b0 * p0.y + b1 * c1.y + b2 * c2.y + b3 * p3.y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_preserves_protected_rectangle_corners() {
        let rect = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 100.0).expect("ok"),
            WorldPointMm::new(0.0, 100.0).expect("ok"),
        ];
        let corners = detect_protected_corners(&rect, true, 45.0);
        assert_eq!(corners, vec![0, 1, 2, 3]);
        let smoothed = smooth_preserving_anchors(&rect, &corners, 0.5, 5);
        assert_eq!(smoothed, rect.to_vec());
    }
}
