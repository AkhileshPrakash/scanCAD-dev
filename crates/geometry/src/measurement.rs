use scancad_pattern_core::WorldPointMm;

pub fn signed_area_mm2(points: &[WorldPointMm]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum * 0.5
}

pub fn perimeter_mm(points: &[WorldPointMm], closed: bool) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let count = if closed {
        points.len()
    } else {
        points.len() - 1
    };
    let mut total = 0.0;
    for i in 0..count {
        total += points[i].distance_mm(points[(i + 1) % points.len()]);
    }
    total
}

/// Returns `(min_x, min_y, max_x, max_y)` in mm.
pub fn bounding_box(points: &[WorldPointMm]) -> Option<(f64, f64, f64, f64)> {
    let first = points.first()?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (first.x, first.y, first.x, first.y);
    for p in points.iter().skip(1) {
        if p.x < min_x {
            min_x = p.x;
        }
        if p.y < min_y {
            min_y = p.y;
        }
        if p.x > max_x {
            max_x = p.x;
        }
        if p.y > max_y {
            max_y = p.y;
        }
    }
    Some((min_x, min_y, max_x, max_y))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeProjection {
    pub edge_index: usize,
    pub arc_length_mm: f64,
    pub anchor: WorldPointMm,
    pub distance_mm: f64,
    pub inward_normal: (f64, f64),
}

pub fn project_point_to_contour(
    pt: WorldPointMm,
    contour: &[WorldPointMm],
    closed: bool,
) -> Option<EdgeProjection> {
    if contour.len() < 2 {
        return None;
    }
    let ccw = signed_area_mm2(contour) >= 0.0;
    let seg_count = if closed {
        contour.len()
    } else {
        contour.len() - 1
    };
    let mut best: Option<EdgeProjection> = None;
    let mut cumulative = 0.0;

    for i in 0..seg_count {
        let a = contour[i];
        let b = contour[(i + 1) % contour.len()];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len_sq = dx * dx + dy * dy;
        let len = len_sq.sqrt();
        if len < 1e-9 {
            continue;
        }
        let t = (((pt.x - a.x) * dx + (pt.y - a.y) * dy) / len_sq).clamp(0.0, 1.0);
        let anchor = WorldPointMm::new(a.x + t * dx, a.y + t * dy)?;
        let d = pt.distance_mm(anchor);
        let normal = if ccw {
            (-dy / len, dx / len)
        } else {
            (dy / len, -dx / len)
        };
        if best.is_none_or(|b_val| d < b_val.distance_mm) {
            best = Some(EdgeProjection {
                edge_index: i,
                arc_length_mm: cumulative + t * len,
                anchor,
                distance_mm: d,
                inward_normal: normal,
            });
        }
        cumulative += len;
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_rectangle_100x200_metrics() {
        let rect = [
            WorldPointMm::new(0.0, 0.0).unwrap(),
            WorldPointMm::new(100.0, 0.0).unwrap(),
            WorldPointMm::new(100.0, 200.0).unwrap(),
            WorldPointMm::new(0.0, 200.0).unwrap(),
        ];
        assert!((signed_area_mm2(&rect) - 20_000.0).abs() < 1e-9);
        assert!((perimeter_mm(&rect, true) - 600.0).abs() < 1e-9);
    }
}
