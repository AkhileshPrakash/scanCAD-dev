use scancad_pattern_core::{ContourPath, DisplayUnit, Mm, Segment, WorldPointMm};

pub fn signed_area_mm2(points: &[WorldPointMm]) -> f64 {
    if points.len() < 3 {
        return 0.0;
    }
    let ox = points[0].x;
    let oy = points[0].y;
    let mut sum = 0.0;
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        sum += (a.x - ox) * (b.y - oy) - (b.x - ox) * (a.y - oy);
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
    let ccw = if closed {
        signed_area_mm2(contour) >= 0.0
    } else {
        true
    };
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

/// Approximates cubic Bézier arc length using adaptive subdivision (`steps` chord samples).
pub fn segment_length_mm(segment: &Segment, cubic_steps: usize) -> f64 {
    match segment {
        Segment::Line { start, end, .. } => start.distance_mm(*end),
        Segment::Cubic {
            start, c1, c2, end, ..
        } => {
            let steps = cubic_steps.max(32);
            let mut total = 0.0;
            let mut prev = *start;
            for i in 1..=steps {
                let t = i as f64 / steps as f64;
                let u = 1.0 - t;
                let b0 = u * u * u;
                let b1 = 3.0 * u * u * t;
                let b2 = 3.0 * u * t * t;
                let b3 = t * t * t;
                let cur = WorldPointMm {
                    x: b0 * start.x + b1 * c1.x + b2 * c2.x + b3 * end.x,
                    y: b0 * start.y + b1 * c1.y + b2 * c2.y + b3 * end.y,
                };
                total += prev.distance_mm(cur);
                prev = cur;
            }
            total
        }
    }
}

/// Computes total perimeter or open curve length across lines and cubic Bézier segments in mm.
pub fn contour_path_length_mm(path: &ContourPath, cubic_steps: usize) -> f64 {
    path.segments
        .iter()
        .map(|s| segment_length_mm(s, cubic_steps))
        .sum()
}

/// Formats an internal mm distance for UI/CSV display in `mm`, `cm`, or `in`.
pub fn format_length_display(mm: f64, unit: DisplayUnit) -> String {
    let Some(val) = Mm::new(mm) else {
        return "UNKNOWN".to_string();
    };
    match unit {
        DisplayUnit::Mm => format!("{:.2} mm", val.to_display(DisplayUnit::Mm)),
        DisplayUnit::Cm => format!("{:.2} cm", val.to_display(DisplayUnit::Cm)),
        DisplayUnit::Inch => format!("{:.3} in", val.to_display(DisplayUnit::Inch)),
    }
}

/// Relocates an edge-anchored notch onto the nearest updated contour edge or flags if shifted > `max_drift_mm`.
pub fn relocate_notch_or_flag(
    old_anchor: WorldPointMm,
    updated_contour: &[WorldPointMm],
    closed: bool,
    max_drift_mm: f64,
) -> Option<(EdgeProjection, bool)> {
    let proj = project_point_to_contour(old_anchor, updated_contour, closed)?;
    let drifted = proj.distance_mm > max_drift_mm;
    Some((proj, drifted))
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

    #[test]
    fn measures_curved_path_and_formats_units() {
        let path = ContourPath {
            closed: false,
            segments: vec![Segment::Cubic {
                id: "c0".into(),
                start: WorldPointMm { x: 0.0, y: 0.0 },
                c1: WorldPointMm { x: 0.0, y: 50.0 },
                c2: WorldPointMm { x: 100.0, y: 50.0 },
                end: WorldPointMm { x: 100.0, y: 0.0 },
            }],
        };
        let len = contour_path_length_mm(&path, 32);
        assert!(len > 100.0 && len < 140.0);
        assert_eq!(format_length_display(25.4, DisplayUnit::Inch), "1.000 in");
        assert_eq!(format_length_display(120.0, DisplayUnit::Cm), "12.00 cm");
    }
}
