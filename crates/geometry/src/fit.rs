use scancad_pattern_core::WorldPointMm;

fn perpendicular_distance(pt: WorldPointMm, a: WorldPointMm, b: WorldPointMm) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = dx.hypot(dy);
    if len < 1e-9 {
        return pt.distance_mm(a);
    }
    ((dy * pt.x - dx * pt.y + b.x * a.y - b.y * a.x).abs()) / len
}

/// Douglas-Peucker simplification in mm.
/// Protected-anchor corner/cubic Bezier fitting with `kurbo` lands in P3 (`MOD-GEO`).
pub fn simplify_polyline_mm(points: &[WorldPointMm], epsilon_mm: f64) -> Vec<WorldPointMm> {
    if points.len() <= 2 || epsilon_mm <= 0.0 {
        return points.to_vec();
    }
    let start = points[0];
    let end = points[points.len() - 1];
    let mut max_dist = 0.0;
    let mut index = 0;
    for (i, pt) in points.iter().enumerate().take(points.len() - 1).skip(1) {
        let d = perpendicular_distance(*pt, start, end);
        if d > max_dist {
            max_dist = d;
            index = i;
        }
    }
    if max_dist > epsilon_mm {
        let mut left = simplify_polyline_mm(&points[..=index], epsilon_mm);
        let right = simplify_polyline_mm(&points[index..], epsilon_mm);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![start, end]
    }
}
