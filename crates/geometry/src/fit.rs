//! Polyline simplification and pure-Rust Schneider least-squares cubic Bézier curve fitting
//! with protected corner/notch anchor preservation and bidirectional fit error reporting.

use scancad_pattern_core::{ContourPath, Segment, WorldPointMm};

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

/// Summary of curve fitting accuracy against the input dense contour.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveFitReport {
    pub path: ContourPath,
    pub max_error_mm: f64,
    pub rms_error_mm: f64,
    pub segment_count: usize,
    pub preserved_anchor_count: usize,
}

#[derive(Debug, Clone, Copy)]
struct Vec2 {
    x: f64,
    y: f64,
}

impl Vec2 {
    fn from_pt(p: WorldPointMm) -> Self {
        Self { x: p.x, y: p.y }
    }
    fn to_pt(self) -> WorldPointMm {
        WorldPointMm {
            x: self.x,
            y: self.y,
        }
    }
    fn add(self, o: Self) -> Self {
        Self {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
    fn sub(self, o: Self) -> Self {
        Self {
            x: self.x - o.x,
            y: self.y - o.y,
        }
    }
    fn scale(self, s: f64) -> Self {
        Self {
            x: self.x * s,
            y: self.y * s,
        }
    }
    fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y
    }
    fn norm(self) -> f64 {
        self.x.hypot(self.y)
    }
    fn normalized(self) -> Self {
        let n = self.norm();
        if n > 1e-12 {
            self.scale(1.0 / n)
        } else {
            Self { x: 1.0, y: 0.0 }
        }
    }
}

fn bezier_eval(c: [Vec2; 4], t: f64) -> Vec2 {
    let u = 1.0 - t;
    let b0 = u * u * u;
    let b1 = 3.0 * u * u * t;
    let b2 = 3.0 * u * t * t;
    let b3 = t * t * t;
    c[0].scale(b0)
        .add(c[1].scale(b1))
        .add(c[2].scale(b2))
        .add(c[3].scale(b3))
}

fn bezier_d1(c: [Vec2; 4], t: f64) -> Vec2 {
    let u = 1.0 - t;
    c[1].sub(c[0])
        .scale(3.0 * u * u)
        .add(c[2].sub(c[1]).scale(6.0 * u * t))
        .add(c[3].sub(c[2]).scale(3.0 * t * t))
}

fn bezier_d2(c: [Vec2; 4], t: f64) -> Vec2 {
    let u = 1.0 - t;
    c[2].sub(c[1].scale(2.0))
        .add(c[0])
        .scale(6.0 * u)
        .add(c[3].sub(c[2].scale(2.0)).add(c[1]).scale(6.0 * t))
}

fn chord_length_params(pts: &[Vec2]) -> Vec<f64> {
    let mut u = vec![0.0; pts.len()];
    for i in 1..pts.len() {
        u[i] = u[i - 1] + pts[i].sub(pts[i - 1]).norm();
    }
    let total = *u.last().unwrap_or(&0.0);
    if total > 1e-12 {
        for v in u.iter_mut() {
            *v /= total;
        }
    }
    u
}

fn generate_bezier(pts: &[Vec2], u: &[f64], t1: Vec2, t2: Vec2) -> [Vec2; 4] {
    let p0 = pts[0];
    let p3 = pts[pts.len() - 1];
    let mut c = [[0.0; 2]; 2];
    let mut x = [0.0; 2];

    for (i, &t) in u.iter().enumerate() {
        let one_m = 1.0 - t;
        let b0 = one_m * one_m * one_m;
        let b1 = 3.0 * one_m * one_m * t;
        let b2 = 3.0 * one_m * t * t;
        let b3 = t * t * t;

        let a1 = t1.scale(b1);
        let a2 = t2.scale(b2);
        c[0][0] += a1.dot(a1);
        c[0][1] += a1.dot(a2);
        c[1][0] += a1.dot(a2);
        c[1][1] += a2.dot(a2);

        let tmp = pts[i].sub(p0.scale(b0 + b1).add(p3.scale(b2 + b3)));
        x[0] += a1.dot(tmp);
        x[1] += a2.dot(tmp);
    }

    let det_c0_c1 = c[0][0] * c[1][1] - c[1][0] * c[0][1];
    let seg_len = p3.sub(p0).norm();
    let eps = 1e-6 * seg_len.max(1.0);

    let (mut alpha_l, mut alpha_r) = if det_c0_c1.abs() > 1e-12 {
        let det_c0_x = c[0][0] * x[1] - c[1][0] * x[0];
        let det_x_c1 = x[0] * c[1][1] - x[1] * c[0][1];
        (det_x_c1 / det_c0_c1, det_c0_x / det_c0_c1)
    } else {
        (0.0, 0.0)
    };

    let max_alpha = seg_len * 3.0;
    if !alpha_l.is_finite()
        || !alpha_r.is_finite()
        || alpha_l < eps
        || alpha_r < eps
        || alpha_l > max_alpha
        || alpha_r > max_alpha
    {
        let dist = seg_len / 3.0;
        alpha_l = dist;
        alpha_r = dist;
    }

    [p0, p0.add(t1.scale(alpha_l)), p3.add(t2.scale(alpha_r)), p3]
}

fn reparameterize(pts: &[Vec2], u: &[f64], bez: [Vec2; 4]) -> Vec<f64> {
    pts.iter()
        .zip(u.iter())
        .map(|(&p, &t)| {
            let q = bezier_eval(bez, t);
            let q1 = bezier_d1(bez, t);
            let q2 = bezier_d2(bez, t);
            let diff = q.sub(p);
            let num = diff.dot(q1);
            let den = q1.dot(q1) + diff.dot(q2);
            if den.abs() > 1e-12 {
                (t - num / den).clamp(0.0, 1.0)
            } else {
                t
            }
        })
        .collect()
}

fn max_error(pts: &[Vec2], u: &[f64], bez: [Vec2; 4]) -> (f64, usize, f64) {
    let mut max_d2 = 0.0;
    let mut sum_d2 = 0.0;
    let mut split = pts.len() / 2;
    for (i, (&p, &t)) in pts
        .iter()
        .zip(u.iter())
        .enumerate()
        .take(pts.len() - 1)
        .skip(1)
    {
        let d = bezier_eval(bez, t).sub(p);
        let d2 = d.dot(d);
        sum_d2 += d2;
        if d2 >= max_d2 {
            max_d2 = d2;
            split = i;
        }
    }
    (max_d2.sqrt(), split, sum_d2)
}

fn fit_cubic_recursive(
    pts: &[Vec2],
    t_left: Vec2,
    t_right: Vec2,
    max_err_mm: f64,
    depth: usize,
    out: &mut Vec<Segment>,
    next_id: &mut usize,
) {
    if pts.len() < 2 {
        return;
    }
    if pts.len() == 2 {
        let id = format!("seg_{}", *next_id);
        *next_id += 1;
        out.push(Segment::Line {
            id,
            start: pts[0].to_pt(),
            end: pts[1].to_pt(),
        });
        return;
    }

    let mut u = chord_length_params(pts);
    let mut bez = generate_bezier(pts, &u, t_left, t_right);
    let (mut err, mut split_idx, _) = max_error(pts, &u, bez);

    if err <= max_err_mm || depth >= 10 {
        let id = format!("seg_{}", *next_id);
        *next_id += 1;
        out.push(Segment::Cubic {
            id,
            start: bez[0].to_pt(),
            c1: bez[1].to_pt(),
            c2: bez[2].to_pt(),
            end: bez[3].to_pt(),
        });
        return;
    }

    // Refine parameterization via Newton-Raphson up to 4 iterations when close to tolerance.
    if err <= max_err_mm * 4.0 {
        for _ in 0..4 {
            let u_new = reparameterize(pts, &u, bez);
            bez = generate_bezier(pts, &u_new, t_left, t_right);
            let (e_new, s_new, _) = max_error(pts, &u_new, bez);
            u = u_new;
            err = e_new;
            split_idx = s_new;
            if err <= max_err_mm {
                let id = format!("seg_{}", *next_id);
                *next_id += 1;
                out.push(Segment::Cubic {
                    id,
                    start: bez[0].to_pt(),
                    c1: bez[1].to_pt(),
                    c2: bez[2].to_pt(),
                    end: bez[3].to_pt(),
                });
                return;
            }
        }
    }

    let split_idx = split_idx.clamp(1, pts.len() - 2);
    let t_center = pts[split_idx + 1].sub(pts[split_idx - 1]).normalized();
    fit_cubic_recursive(
        &pts[..=split_idx],
        t_left,
        t_center.scale(-1.0),
        max_err_mm,
        depth + 1,
        out,
        next_id,
    );
    fit_cubic_recursive(
        &pts[split_idx..],
        t_center,
        t_right,
        max_err_mm,
        depth + 1,
        out,
        next_id,
    );
}

/// Fits a polyline into lines and cubic Bézier segments while explicitly keeping every
/// index listed in `protected_indices` (corners, notches, fold endpoints) as an exact anchor.
pub fn fit_contour_with_protected_anchors(
    points: &[WorldPointMm],
    closed: bool,
    protected_indices: &[usize],
    max_error_mm: f64,
) -> CurveFitReport {
    if points.len() < 2 {
        return CurveFitReport {
            path: ContourPath {
                segments: Vec::new(),
                closed,
            },
            max_error_mm: 0.0,
            rms_error_mm: 0.0,
            segment_count: 0,
            preserved_anchor_count: 0,
        };
    }

    let mut anchors: Vec<usize> = protected_indices
        .iter()
        .copied()
        .filter(|&i| i < points.len())
        .collect();
    anchors.sort_unstable();
    anchors.dedup();
    if anchors.is_empty() {
        anchors.push(0);
    }

    let mut segments = Vec::new();
    let mut next_id = 0usize;
    let tol = max_error_mm.max(0.05);

    if !closed && anchors[0] != 0 {
        anchors.insert(0, 0);
    }
    if !closed && *anchors.last().unwrap_or(&0) != points.len() - 1 {
        anchors.push(points.len() - 1);
    }

    let active_spans = if closed {
        anchors.len()
    } else {
        anchors.len().saturating_sub(1)
    };
    for s in 0..active_spans {
        let start_idx = anchors[s];
        let end_idx = anchors[(s + 1) % anchors.len()];
        let mut span: Vec<Vec2> = Vec::new();

        if start_idx < end_idx {
            for p in &points[start_idx..=end_idx] {
                span.push(Vec2::from_pt(*p));
            }
        } else if closed {
            for p in &points[start_idx..] {
                span.push(Vec2::from_pt(*p));
            }
            for p in &points[..=end_idx] {
                span.push(Vec2::from_pt(*p));
            }
        }

        if span.len() < 2 {
            continue;
        }
        // Check whether the span is already straight within tolerance -> keep an exact Line!
        let a = span[0].to_pt();
        let b = span[span.len() - 1].to_pt();
        let mut max_line_dev = 0.0_f64;
        for p in &span[1..span.len() - 1] {
            max_line_dev = max_line_dev.max(perpendicular_distance(p.to_pt(), a, b));
        }

        if span.len() == 2 || max_line_dev <= tol {
            let id = format!("seg_{next_id}");
            next_id += 1;
            segments.push(Segment::Line {
                id,
                start: a,
                end: b,
            });
        } else {
            let t_left = span[1..]
                .iter()
                .map(|p| p.sub(span[0]))
                .find(|v| v.norm() > 1e-9)
                .map(Vec2::normalized)
                .unwrap_or(Vec2 { x: 1.0, y: 0.0 });
            let t_right = span[..span.len() - 1]
                .iter()
                .rev()
                .map(|p| p.sub(span[span.len() - 1]))
                .find(|v| v.norm() > 1e-9)
                .map(Vec2::normalized)
                .unwrap_or(Vec2 { x: -1.0, y: 0.0 });
            fit_cubic_recursive(&span, t_left, t_right, tol, 0, &mut segments, &mut next_id);
        }
    }

    // Measure bidirectional max/RMS deviation: input vertices -> sampled curve AND
    // sampled curve -> input polyline segments (catches wild overshoot loops).
    let mut dense_curve = Vec::new();
    for seg in &segments {
        match seg {
            Segment::Line { start, end, .. } => {
                dense_curve.push(*start);
                dense_curve.push(*end);
            }
            Segment::Cubic {
                start, c1, c2, end, ..
            } => {
                let c = [
                    Vec2::from_pt(*start),
                    Vec2::from_pt(*c1),
                    Vec2::from_pt(*c2),
                    Vec2::from_pt(*end),
                ];
                for k in 0..=16 {
                    dense_curve.push(bezier_eval(c, k as f64 / 16.0).to_pt());
                }
            }
        }
    }

    let point_to_seg_dist = |p: WorldPointMm, a: WorldPointMm, b: WorldPointMm| -> f64 {
        let abx = b.x - a.x;
        let aby = b.y - a.y;
        let len2 = abx * abx + aby * aby;
        if len2 <= 1e-18 {
            return p.distance_mm(a);
        }
        let t = (((p.x - a.x) * abx + (p.y - a.y) * aby) / len2).clamp(0.0, 1.0);
        let proj = WorldPointMm {
            x: a.x + abx * t,
            y: a.y + aby * t,
        };
        p.distance_mm(proj)
    };

    let mut max_err = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    let mut sample_count = 0usize;
    for p in points {
        let mut best = f64::INFINITY;
        for c in &dense_curve {
            let d = p.distance_mm(*c);
            if d < best {
                best = d;
            }
        }
        if best.is_finite() {
            max_err = max_err.max(best);
            sq_sum += best * best;
            sample_count += 1;
        }
    }

    let edge_count = if closed {
        points.len()
    } else {
        points.len().saturating_sub(1)
    };
    if edge_count > 0 {
        for c in &dense_curve {
            let mut best = f64::INFINITY;
            for i in 0..edge_count {
                let a = points[i];
                let b = points[(i + 1) % points.len()];
                let d = point_to_seg_dist(*c, a, b);
                if d < best {
                    best = d;
                }
            }
            if best.is_finite() {
                max_err = max_err.max(best);
                sq_sum += best * best;
                sample_count += 1;
            }
        }
    }
    let rms_error_mm = if sample_count > 0 {
        (sq_sum / sample_count as f64).sqrt()
    } else {
        0.0
    };
    let segment_count = segments.len();

    CurveFitReport {
        path: ContourPath { segments, closed },
        max_error_mm: max_err,
        rms_error_mm,
        segment_count,
        preserved_anchor_count: anchors.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_semicircle_with_low_error_and_preserves_anchors() {
        let mut pts = Vec::new();
        for i in 0..=24 {
            let a = (i as f64) * std::f64::consts::PI / 24.0;
            pts.push(WorldPointMm {
                x: 50.0 * a.cos(),
                y: 50.0 * a.sin(),
            });
        }
        let report = fit_contour_with_protected_anchors(&pts, false, &[0, 24], 0.5);
        assert!(report.segment_count >= 1);
        assert!(report.segment_count < 8);
        assert!(report.max_error_mm < 1.2);
        assert_eq!(report.preserved_anchor_count, 2);
        assert_eq!(report.path.segments[0].start(), pts[0]);
        assert_eq!(
            report.path.segments.last().unwrap().end(),
            *pts.last().unwrap()
        );
    }

    #[test]
    fn keeps_straight_span_as_single_line() {
        let pts = vec![
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 25.0, y: 0.0 },
            WorldPointMm { x: 50.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 0.0 },
        ];
        let report = fit_contour_with_protected_anchors(&pts, false, &[0, 3], 0.25);
        assert_eq!(report.segment_count, 1);
        assert!(matches!(report.path.segments[0], Segment::Line { .. }));
    }

    #[test]
    fn handles_duplicate_adjacent_vertices_without_wild_overshoot() {
        let pts = vec![
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 25.0, y: 12.0 },
            WorldPointMm { x: 50.0, y: 16.0 },
            WorldPointMm { x: 75.0, y: 12.0 },
            WorldPointMm { x: 100.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 0.0 },
        ];
        let report = fit_contour_with_protected_anchors(&pts, false, &[0, 6], 0.5);
        assert!(report.max_error_mm < 1.0, "max_err={}", report.max_error_mm);
        assert!(report.rms_error_mm <= report.max_error_mm + 1e-9);
    }
}
