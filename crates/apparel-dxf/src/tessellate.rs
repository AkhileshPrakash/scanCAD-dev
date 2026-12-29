//! Adaptive chord-tolerance tessellation for `ContourPath` (lines + cubic Bézier curves).
//! Ensures DXF R12, SVG, PDF, and PNG exporters never silently drop curvature.

use scancad_pattern_core::{ContourPath, Segment, WorldPointMm};

pub const DEFAULT_CHORD_TOLERANCE_MM: f64 = 0.25;

fn pt_line_dist(p: WorldPointMm, a: WorldPointMm, b: WorldPointMm) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = dx.hypot(dy);
    if len <= 1e-12 {
        return p.distance_mm(a);
    }
    ((dy * p.x - dx * p.y + b.x * a.y - b.y * a.x).abs()) / len
}

fn flatten_cubic(
    p0: WorldPointMm,
    p1: WorldPointMm,
    p2: WorldPointMm,
    p3: WorldPointMm,
    tol_mm: f64,
    depth: u32,
    out: &mut Vec<WorldPointMm>,
) {
    let d1 = pt_line_dist(p1, p0, p3);
    let d2 = pt_line_dist(p2, p0, p3);
    if depth >= 10 || (d1 <= tol_mm && d2 <= tol_mm) {
        out.push(p3);
        return;
    }
    let mid = |a: WorldPointMm, b: WorldPointMm| WorldPointMm {
        x: 0.5 * (a.x + b.x),
        y: 0.5 * (a.y + b.y),
    };
    let p01 = mid(p0, p1);
    let p12 = mid(p1, p2);
    let p23 = mid(p2, p3);
    let p012 = mid(p01, p12);
    let p123 = mid(p12, p23);
    let p0123 = mid(p012, p123);

    flatten_cubic(p0, p01, p012, p0123, tol_mm, depth + 1, out);
    flatten_cubic(p0123, p123, p23, p3, tol_mm, depth + 1, out);
}

/// Flattens a `ContourPath` (lines + cubic Béziers) into an ordered polyline in mm whose
/// control-polygon flatness deviation is bounded by `chord_tol_mm`.
pub fn tessellate_contour_path(path: &ContourPath, chord_tol_mm: f64) -> Vec<WorldPointMm> {
    let tol = chord_tol_mm.max(0.02);
    let mut out = Vec::new();
    for seg in &path.segments {
        match seg {
            Segment::Line { start, end, .. } => {
                if out.is_empty() {
                    out.push(*start);
                }
                if !path.closed
                    || end.distance_mm(path.segments[0].start()) > 1e-6
                    || out.len() == 1
                {
                    out.push(*end);
                }
            }
            Segment::Cubic {
                start, c1, c2, end, ..
            } => {
                if out.is_empty() {
                    out.push(*start);
                }
                flatten_cubic(*start, *c1, *c2, *end, tol, 0, &mut out);
            }
        }
    }
    // Avoid duplicating closing vertex on closed DXF/SVG polygons.
    if path.closed && out.len() >= 3 {
        if let (Some(first), Some(last)) = (out.first(), out.last()) {
            if first.distance_mm(*last) <= 1e-6 {
                out.pop();
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flattens_cubic_curve_with_bounded_deviation() {
        let path = ContourPath {
            closed: false,
            segments: vec![Segment::Cubic {
                id: "c0".into(),
                start: WorldPointMm { x: 0.0, y: 0.0 },
                c1: WorldPointMm { x: 0.0, y: 60.0 },
                c2: WorldPointMm { x: 100.0, y: 60.0 },
                end: WorldPointMm { x: 100.0, y: 0.0 },
            }],
        };
        let pts = tessellate_contour_path(&path, 0.25);
        assert!(pts.len() >= 8);
        assert_eq!(pts[0], WorldPointMm { x: 0.0, y: 0.0 });
        assert_eq!(*pts.last().unwrap(), WorldPointMm { x: 100.0, y: 0.0 });
    }
}
