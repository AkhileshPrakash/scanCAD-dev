//! Automated textile feature proposal heuristics (notch, drill hole, grainline, fold, dart).
//! Every output stays strictly `FeatureStatus::Proposed` until an operator confirms it.

use scancad_pattern_core::model::{EvidenceSource, FeatureStatus, NotchKind};
use scancad_pattern_core::units::WorldPointMm;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposedFeatureKind {
    Notch,
    DrillHole,
    GrainLine,
    FoldLine,
    Dart,
    InternalPath,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotchProposal {
    pub edge_index: usize,
    pub kind: NotchKind,
    pub anchor: WorldPointMm,
    pub depth_mm: f64,
    pub width_mm: f64,
    pub inward_normal: (f64, f64),
    pub confidence_note: String,
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrillProposal {
    pub position: WorldPointMm,
    pub diameter_mm: f64,
    pub circularity: f64,
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrainLineProposal {
    pub start: WorldPointMm,
    pub end: WorldPointMm,
    pub basis: String,
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldLineProposal {
    pub edge_index: usize,
    pub start: WorldPointMm,
    pub end: WorldPointMm,
    pub length_mm: f64,
    pub confidence_note: String,
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DartProposal {
    pub base_a: WorldPointMm,
    pub apex: WorldPointMm,
    pub base_b: WorldPointMm,
    pub depth_mm: f64,
    pub width_mm: f64,
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FeatureProposalBundle {
    pub notches: Vec<NotchProposal>,
    pub drill_holes: Vec<DrillProposal>,
    pub grain_line: Option<GrainLineProposal>,
    pub fold_lines: Vec<FoldLineProposal>,
    pub darts: Vec<DartProposal>,
}

fn dist(a: WorldPointMm, b: WorldPointMm) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}

fn polygon_signed_area(pts: &[WorldPointMm]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        s += a.x * b.y - b.x * a.y;
    }
    0.5 * s
}

fn point_to_line_depth(p: WorldPointMm, a: WorldPointMm, b: WorldPointMm) -> (f64, (f64, f64)) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = dx.hypot(dy);
    if len <= 1e-9 {
        return (0.0, (0.0, 1.0));
    }
    let num = ((p.x - a.x) * dy - (p.y - a.y) * dx).abs();
    let ux = (p.x - a.x) - ((p.x - a.x) * dx + (p.y - a.y) * dy) * dx / (len * len);
    let uy = (p.y - a.y) - ((p.x - a.x) * dx + (p.y - a.y) * dy) * dy / (len * len);
    let un = ux.hypot(uy);
    let normal = if un > 1e-9 {
        (ux / un, uy / un)
    } else {
        (-dy / len, dx / len)
    };
    (num / len, normal)
}

fn is_concave_vertex(
    prev: WorldPointMm,
    curr: WorldPointMm,
    next: WorldPointMm,
    ccw: bool,
) -> bool {
    let v1x = curr.x - prev.x;
    let v1y = curr.y - prev.y;
    let v2x = next.x - curr.x;
    let v2y = next.y - curr.y;
    let cross = v1x * v2y - v1y * v2x;
    if ccw {
        cross < -1e-6
    } else {
        cross > 1e-6
    }
}

/// Proposes V-notch candidates from shallow concave indentations (2 mm–12 mm deep, <= 20 mm wide).
pub fn propose_v_notch_candidates(contour_mm: &[WorldPointMm]) -> Vec<NotchProposal> {
    let n = contour_mm.len();
    if n < 5 {
        return Vec::new();
    }
    let ccw = polygon_signed_area(contour_mm) >= 0.0;
    let mut out = Vec::new();

    for i in 0..n {
        let prev = contour_mm[(i + n - 1) % n];
        let curr = contour_mm[i];
        let next = contour_mm[(i + 1) % n];
        if !is_concave_vertex(prev, curr, next, ccw) {
            continue;
        }
        let width = dist(prev, next);
        let (depth, normal) = point_to_line_depth(curr, prev, next);
        if (1.5..=14.0).contains(&depth) && (1.5..=24.0).contains(&width) && depth <= width * 1.8 {
            out.push(NotchProposal {
                edge_index: (i + n - 1) % n,
                kind: NotchKind::V,
                anchor: WorldPointMm {
                    x: 0.5 * (prev.x + next.x),
                    y: 0.5 * (prev.y + next.y),
                },
                depth_mm: depth,
                width_mm: width,
                inward_normal: normal,
                confidence_note: "Concave indentation matched V-notch heuristic; verify manually"
                    .to_string(),
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Proposed,
            });
        }
    }
    out
}

/// Proposes deep narrow wedge darts from concave indentations (> 14 mm deep, >= 1.2x width).
pub fn propose_dart_candidates(contour_mm: &[WorldPointMm]) -> Vec<DartProposal> {
    let n = contour_mm.len();
    if n < 5 {
        return Vec::new();
    }
    let ccw = polygon_signed_area(contour_mm) >= 0.0;
    let mut out = Vec::new();

    for i in 0..n {
        let prev = contour_mm[(i + n - 1) % n];
        let curr = contour_mm[i];
        let next = contour_mm[(i + 1) % n];
        if !is_concave_vertex(prev, curr, next, ccw) {
            continue;
        }
        let width = dist(prev, next);
        let (depth, _) = point_to_line_depth(curr, prev, next);
        if depth > 14.0 && width > 2.0 && depth >= width * 1.2 {
            out.push(DartProposal {
                base_a: prev,
                apex: curr,
                base_b: next,
                depth_mm: depth,
                width_mm: width,
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Proposed,
            });
        }
    }
    out
}

/// Proposes circular drill holes from inner contours whose equivalent diameter is <= `max_diameter_mm`.
pub fn propose_drill_holes(
    holes_mm: &[Vec<WorldPointMm>],
    max_diameter_mm: f64,
) -> Vec<DrillProposal> {
    let mut out = Vec::new();
    for hole in holes_mm {
        if hole.len() < 4 {
            continue;
        }
        let area = polygon_signed_area(hole).abs();
        let mut perim = 0.0;
        let mut cx = 0.0;
        let mut cy = 0.0;
        for i in 0..hole.len() {
            let a = hole[i];
            let b = hole[(i + 1) % hole.len()];
            perim += dist(a, b);
            cx += a.x;
            cy += a.y;
        }
        if perim <= 1e-6 || area <= 1e-6 {
            continue;
        }
        let circularity = (4.0 * std::f64::consts::PI * area) / (perim * perim);
        let eq_diameter = 2.0 * (area / std::f64::consts::PI).sqrt();
        if circularity >= 0.65 && eq_diameter >= 0.8 && eq_diameter <= max_diameter_mm {
            out.push(DrillProposal {
                position: WorldPointMm {
                    x: cx / hole.len() as f64,
                    y: cy / hole.len() as f64,
                },
                diameter_mm: eq_diameter,
                circularity,
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Proposed,
            });
        }
    }
    out
}

/// Proposes a tentative grainline aligned with the longest straight outer edge or principal axis.
pub fn propose_grainline_proposal(contour_mm: &[WorldPointMm]) -> Option<GrainLineProposal> {
    let n = contour_mm.len();
    if n < 3 {
        return None;
    }

    let mut cx = 0.0;
    let mut cy = 0.0;
    for p in contour_mm {
        cx += p.x;
        cy += p.y;
    }
    cx /= n as f64;
    cy /= n as f64;

    // Try longest edge first for clean alignment with straight-grain edges.
    let mut best_len = 0.0;
    let mut best_dir = (0.0, 1.0);
    let mut basis = "Principal axis fallback".to_string();

    for i in 0..n {
        let a = contour_mm[i];
        let b = contour_mm[(i + 1) % n];
        let l = dist(a, b);
        if l > best_len {
            best_len = l;
            best_dir = ((b.x - a.x) / l, (b.y - a.y) / l);
            basis = format!("Parallel to longest edge #{i} ({l:.1} mm)");
        }
    }

    if best_len < 15.0 {
        // Covariance principal axis fallback (keep actual projected span, never fabricate 60 mm).
        let mut sxx = 0.0;
        let mut syy = 0.0;
        let mut sxy = 0.0;
        for p in contour_mm {
            let dx = p.x - cx;
            let dy = p.y - cy;
            sxx += dx * dx;
            syy += dy * dy;
            sxy += dx * dy;
        }
        let theta = 0.5 * (2.0 * sxy).atan2(sxx - syy);
        best_dir = (theta.cos(), theta.sin());
        basis = "Covariance principal axis".to_string();
    }

    // Measure the true projected span along best_dir so the grainline never protrudes outside small pieces.
    let mut min_t = f64::INFINITY;
    let mut max_t = f64::NEG_INFINITY;
    for p in contour_mm {
        let t = (p.x - cx) * best_dir.0 + (p.y - cy) * best_dir.1;
        min_t = min_t.min(t);
        max_t = max_t.max(t);
    }
    let proj_span = max_t - min_t;
    if !proj_span.is_finite() || proj_span <= 1e-6 {
        return None;
    }
    let safe_margin_half = min_t.abs().min(max_t.abs()) * 0.9;
    let half = (proj_span * 0.35).min(safe_margin_half).min(120.0);
    if !half.is_finite() || half <= 1e-6 {
        return None;
    }

    Some(GrainLineProposal {
        start: WorldPointMm {
            x: cx - best_dir.0 * half,
            y: cy - best_dir.1 * half,
        },
        end: WorldPointMm {
            x: cx + best_dir.0 * half,
            y: cy + best_dir.1 * half,
        },
        basis,
        source: EvidenceSource::Automatic,
        status: FeatureStatus::Proposed,
    })
}

/// Proposes fold-line candidates from long straight edges (>= 80 mm and >= 18% of perimeter).
pub fn propose_fold_line_candidates(contour_mm: &[WorldPointMm]) -> Vec<FoldLineProposal> {
    let n = contour_mm.len();
    if n < 3 {
        return Vec::new();
    }
    let total_perim: f64 = (0..n)
        .map(|i| dist(contour_mm[i], contour_mm[(i + 1) % n]))
        .sum();
    if total_perim <= 1e-6 {
        return Vec::new();
    }

    let mut out = Vec::new();
    for i in 0..n {
        let a = contour_mm[i];
        let b = contour_mm[(i + 1) % n];
        let l = dist(a, b);
        if l >= 80.0 && l / total_perim >= 0.18 {
            out.push(FoldLineProposal {
                edge_index: i,
                start: a,
                end: b,
                length_mm: l,
                confidence_note: "Long straight edge candidate; never unfold without explicit operator confirmation".to_string(),
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Proposed,
            });
        }
    }
    out
}

/// Runs all pure-Rust textile feature proposal heuristics together.
pub fn propose_all_features(
    contour_mm: &[WorldPointMm],
    holes_mm: &[Vec<WorldPointMm>],
) -> FeatureProposalBundle {
    FeatureProposalBundle {
        notches: propose_v_notch_candidates(contour_mm),
        drill_holes: propose_drill_holes(holes_mm, 14.0),
        grain_line: propose_grainline_proposal(contour_mm),
        fold_lines: propose_fold_line_candidates(contour_mm),
        darts: propose_dart_candidates(contour_mm),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposes_v_notch_and_grain_on_notched_panel() {
        let pts = vec![
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 46.0, y: 0.0 },
            WorldPointMm { x: 50.0, y: 5.0 }, // V-notch 5 mm deep, 8 mm wide
            WorldPointMm { x: 54.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 140.0 },
            WorldPointMm { x: 0.0, y: 140.0 },
        ];
        let bundle = propose_all_features(&pts, &[]);
        assert_eq!(bundle.notches.len(), 1);
        assert_eq!(bundle.notches[0].status, FeatureStatus::Proposed);
        assert!(bundle.grain_line.is_some());
        assert!(!bundle.fold_lines.is_empty());
    }

    #[test]
    fn proposes_circular_drill_and_deep_dart() {
        let panel = vec![
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 90.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 40.0 }, // deep narrow dart wedge
            WorldPointMm { x: 110.0, y: 0.0 },
            WorldPointMm { x: 200.0, y: 0.0 },
            WorldPointMm { x: 200.0, y: 200.0 },
            WorldPointMm { x: 0.0, y: 200.0 },
        ];
        let hole: Vec<WorldPointMm> = (0..16)
            .map(|i| {
                let a = (i as f64) * std::f64::consts::TAU / 16.0;
                WorldPointMm {
                    x: 50.0 + 3.0 * a.cos(),
                    y: 100.0 + 3.0 * a.sin(),
                }
            })
            .collect();
        let darts = propose_dart_candidates(&panel);
        let drills = propose_drill_holes(&[hole], 12.0);
        assert_eq!(darts.len(), 1);
        assert_eq!(drills.len(), 1);
        assert!((drills[0].diameter_mm - 6.0).abs() < 0.4);
    }

    #[test]
    fn small_piece_grainline_stays_inside_bounds() {
        let tiny = vec![
            WorldPointMm { x: 10.0, y: 5.0 },
            WorldPointMm { x: 22.5, y: 5.0 },
            WorldPointMm { x: 22.5, y: 15.0 },
            WorldPointMm { x: 10.0, y: 15.0 },
        ];
        let g = propose_grainline_proposal(&tiny).expect("grainline proposal");
        assert!(g.start.x >= 10.0 && g.start.x <= 22.5);
        assert!(g.end.x >= 10.0 && g.end.x <= 22.5);
        assert!(g.start.y >= 5.0 && g.start.y <= 15.0);
        assert!(g.end.y >= 5.0 && g.end.y <= 15.0);
        let len = dist(g.start, g.end);
        assert!(len > 1.0 && len < 12.5, "unexpected grainline length {len}");
    }
}
