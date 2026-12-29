//! Pattern transforms (rotate, align to grain, mirror, duplicate), explicit fold-line
//! half↔full conversion, and overlay dimensional comparison.

use scancad_pattern_core::{
    ContourPath, FeatureStatus, PatternPiece, PieceSide, Segment, WorldPointMm,
};

use crate::measurement::bounding_box;

pub fn rotate_point(p: WorldPointMm, pivot: WorldPointMm, radians: f64) -> WorldPointMm {
    let (s, c) = radians.sin_cos();
    let dx = p.x - pivot.x;
    let dy = p.y - pivot.y;
    WorldPointMm {
        x: pivot.x + dx * c - dy * s,
        y: pivot.y + dx * s + dy * c,
    }
}

pub fn reflect_point_across_line(
    p: WorldPointMm,
    a: WorldPointMm,
    b: WorldPointMm,
) -> WorldPointMm {
    let vx = b.x - a.x;
    let vy = b.y - a.y;
    let len_sq = vx * vx + vy * vy;
    if len_sq < 1e-12 {
        return p;
    }
    let t = ((p.x - a.x) * vx + (p.y - a.y) * vy) / len_sq;
    let proj_x = a.x + t * vx;
    let proj_y = a.y + t * vy;
    WorldPointMm {
        x: 2.0 * proj_x - p.x,
        y: 2.0 * proj_y - p.y,
    }
}

fn map_path(path: &ContourPath, f: impl Fn(WorldPointMm) -> WorldPointMm) -> ContourPath {
    let segments = path
        .segments
        .iter()
        .map(|seg| match seg {
            Segment::Line { id, start, end } => Segment::Line {
                id: id.clone(),
                start: f(*start),
                end: f(*end),
            },
            Segment::Cubic {
                id,
                start,
                c1,
                c2,
                end,
            } => Segment::Cubic {
                id: id.clone(),
                start: f(*start),
                c1: f(*c1),
                c2: f(*c2),
                end: f(*end),
            },
        })
        .collect();
    ContourPath {
        segments,
        closed: path.closed,
    }
}

/// Rotates a pattern piece and all attached features around `pivot` by `degrees`.
pub fn rotate_piece(piece: &PatternPiece, pivot: WorldPointMm, degrees: f64) -> PatternPiece {
    let rad = degrees.to_radians();
    let f = |p| rotate_point(p, pivot, rad);
    let mut out = piece.clone();
    out.raw_contour = piece.raw_contour.iter().copied().map(f).collect();
    out.cut_boundary = map_path(&piece.cut_boundary, f);
    out.sew_boundary = piece.sew_boundary.as_ref().map(|p| map_path(p, f));
    out.holes = piece.holes.iter().map(|h| map_path(h, f)).collect();
    out.internal_lines = piece
        .internal_lines
        .iter()
        .map(|il| {
            let mut c = il.clone();
            c.path = map_path(&il.path, f);
            c
        })
        .collect();
    out.notches = piece
        .notches
        .iter()
        .map(|n| {
            let mut c = n.clone();
            c.anchor = f(n.anchor);
            let (s, cs) = rad.sin_cos();
            c.inward_normal = (
                n.inward_normal.0 * cs - n.inward_normal.1 * s,
                n.inward_normal.0 * s + n.inward_normal.1 * cs,
            );
            c
        })
        .collect();
    out.drill_points = piece
        .drill_points
        .iter()
        .map(|d| {
            let mut c = d.clone();
            c.position = f(d.position);
            c
        })
        .collect();
    out.grain_line = piece.grain_line.as_ref().map(|g| {
        let mut c = g.clone();
        c.start = f(g.start);
        c.end = f(g.end);
        c
    });
    out.review_state = FeatureStatus::Proposed;
    out
}

/// Mirrors a piece horizontally around its bounding box center (swapping Left ↔ Right metadata).
pub fn mirror_piece_horizontal(piece: &PatternPiece) -> PatternPiece {
    let verts = piece.cut_boundary.vertices();
    let Some((min_x, _, max_x, _)) = bounding_box(&verts) else {
        return piece.clone();
    };
    let cx = 0.5 * (min_x + max_x);
    let f = |p: WorldPointMm| WorldPointMm {
        x: 2.0 * cx - p.x,
        y: p.y,
    };
    let mut out = piece.clone();
    out.raw_contour = piece.raw_contour.iter().copied().map(f).collect();
    out.cut_boundary = map_path(&piece.cut_boundary, f);
    out.sew_boundary = piece.sew_boundary.as_ref().map(|p| map_path(p, f));
    out.holes = piece.holes.iter().map(|h| map_path(h, f)).collect();
    out.internal_lines = piece
        .internal_lines
        .iter()
        .map(|il| {
            let mut c = il.clone();
            c.path = map_path(&il.path, f);
            c
        })
        .collect();
    out.notches = piece
        .notches
        .iter()
        .map(|n| {
            let mut c = n.clone();
            c.anchor = f(n.anchor);
            c.inward_normal = (-n.inward_normal.0, n.inward_normal.1);
            c
        })
        .collect();
    out.drill_points = piece
        .drill_points
        .iter()
        .map(|d| {
            let mut c = d.clone();
            c.position = f(d.position);
            c
        })
        .collect();
    out.grain_line = piece.grain_line.as_ref().map(|g| {
        let mut c = g.clone();
        c.start = f(g.start);
        c.end = f(g.end);
        c
    });
    out.side = match piece.side {
        PieceSide::Left => PieceSide::Right,
        PieceSide::Right => PieceSide::Left,
        other => other,
    };
    out.review_state = FeatureStatus::Proposed;
    out
}

/// Duplicates a piece with a new unique ID, name, and optional X/Y offset in mm.
pub fn duplicate_piece(
    piece: &PatternPiece,
    new_id: impl Into<String>,
    new_name: impl Into<String>,
    dx_mm: f64,
    dy_mm: f64,
) -> PatternPiece {
    let f = |p: WorldPointMm| WorldPointMm {
        x: p.x + dx_mm,
        y: p.y + dy_mm,
    };
    let mut out = piece.clone();
    out.id = new_id.into();
    out.name = new_name.into();
    out.raw_contour = piece.raw_contour.iter().copied().map(f).collect();
    out.cut_boundary = map_path(&piece.cut_boundary, f);
    out.sew_boundary = piece.sew_boundary.as_ref().map(|p| map_path(p, f));
    out.holes = piece.holes.iter().map(|h| map_path(h, f)).collect();
    out.internal_lines = piece
        .internal_lines
        .iter()
        .map(|il| {
            let mut c = il.clone();
            c.path = map_path(&il.path, f);
            c
        })
        .collect();
    out.notches = piece
        .notches
        .iter()
        .map(|n| {
            let mut c = n.clone();
            c.anchor = f(n.anchor);
            c
        })
        .collect();
    out.drill_points = piece
        .drill_points
        .iter()
        .map(|d| {
            let mut c = d.clone();
            c.position = f(d.position);
            c
        })
        .collect();
    out.grain_line = piece.grain_line.as_ref().map(|g| {
        let mut c = g.clone();
        c.start = f(g.start);
        c.end = f(g.end);
        c
    });
    out.review_state = FeatureStatus::Proposed;
    out
}

/// Unfolds a half-pattern across an explicitly confirmed `fold_edge_index`.
/// Refuses to unfold unless the operator explicitly passed `fold_confirmed = true`.
pub fn unfold_half_pattern(
    piece: &PatternPiece,
    fold_edge_index: usize,
    fold_confirmed: bool,
) -> Result<PatternPiece, String> {
    if !fold_confirmed {
        return Err(
            "Half-to-full conversion requires explicit operator fold-line confirmation."
                .to_string(),
        );
    }
    if piece.sew_boundary.is_some() {
        return Err(
            "Cannot unfold a piece with an existing sew_boundary; clear or rebuild seam allowance after unfolding so offsets are not corrupted."
                .to_string(),
        );
    }
    let verts = piece.cut_boundary.vertices();
    if verts.len() < 3 || fold_edge_index >= verts.len() {
        return Err("Invalid fold edge index for half-to-full conversion.".to_string());
    }
    let a = verts[fold_edge_index];
    let b = verts[(fold_edge_index + 1) % verts.len()];
    if a.distance_mm(b) < 1.0 {
        return Err("Fold edge is degenerate (< 1.0 mm).".to_string());
    }
    let reflect = |p: WorldPointMm| reflect_point_across_line(p, a, b);
    let reflect_vec = |v: (f64, f64)| -> (f64, f64) {
        let vx = b.x - a.x;
        let vy = b.y - a.y;
        let len_sq = vx * vx + vy * vy;
        if len_sq < 1e-12 {
            return v;
        }
        let dot = v.0 * vx + v.1 * vy;
        let px = dot * vx / len_sq;
        let py = dot * vy / len_sq;
        (2.0 * px - v.0, 2.0 * py - v.1)
    };
    let dist_to_axis = |p: WorldPointMm| -> f64 {
        let vx = b.x - a.x;
        let vy = b.y - a.y;
        let len = (vx * vx + vy * vy).sqrt();
        if len < 1e-12 {
            return 0.0;
        }
        ((p.x - a.x) * vy - (p.y - a.y) * vx).abs() / len
    };

    // Order original open chain starting at `b` and ending at `a`, then mirror back from `a` to `b`.
    let n = verts.len();
    let mut unfolded = Vec::with_capacity(2 * n - 2);
    for offset in 1..=n {
        unfolded.push(verts[(fold_edge_index + offset) % n]);
    }
    // Now `unfolded` ends at `a` (index n-1) and starts at `b` (index 0).
    // Append mirrored interior vertices in reverse so we return smoothly to `b`.
    for i in (1..(n - 1)).rev() {
        unfolded.push(reflect(unfolded[i]));
    }

    let mut out = piece.clone();
    out.on_fold = false;
    out.fold_edge_index = None;
    out.side = PieceSide::SymmetricFull;
    out.raw_contour = unfolded.clone();
    out.cut_boundary = ContourPath::from_polyline(&unfolded, true);

    let mut mirrored_count = 0usize;
    for hole in &piece.holes {
        out.holes.push(map_path(hole, reflect));
        mirrored_count += 1;
    }
    for il in &piece.internal_lines {
        let mut m = il.clone();
        m.id = format!("{}_mirror", il.id);
        m.path = map_path(&il.path, reflect);
        m.status = FeatureStatus::Proposed;
        out.internal_lines.push(m);
        mirrored_count += 1;
    }
    for notch in &piece.notches {
        if dist_to_axis(notch.anchor) >= 0.5 {
            let mut m = notch.clone();
            m.id = format!("{}_mirror", notch.id);
            m.anchor = reflect(notch.anchor);
            m.inward_normal = reflect_vec(notch.inward_normal);
            m.status = FeatureStatus::Proposed;
            out.notches.push(m);
            mirrored_count += 1;
        }
    }
    for drill in &piece.drill_points {
        if dist_to_axis(drill.position) >= 0.5 {
            let mut m = drill.clone();
            m.id = format!("{}_mirror", drill.id);
            m.position = reflect(drill.position);
            m.status = FeatureStatus::Proposed;
            out.drill_points.push(m);
            mirrored_count += 1;
        }
    }

    out.review_state = FeatureStatus::Proposed;
    out.provenance_note = if mirrored_count > 0 {
        format!(
            "Unfolded from half-pattern across edge {fold_edge_index}; {mirrored_count} mirrored interior feature(s) marked Proposed for review"
        )
    } else {
        format!("Unfolded from half-pattern across edge {fold_edge_index}")
    };
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlayComparison {
    pub width_diff_mm: f64,
    pub height_diff_mm: f64,
    pub max_vertex_deviation_mm: f64,
    pub mean_vertex_deviation_mm: f64,
}

/// Compares a candidate contour (e.g., edited pattern or second capture) against a reference contour.
pub fn compare_contours_mm(
    reference: &[WorldPointMm],
    candidate: &[WorldPointMm],
) -> Option<OverlayComparison> {
    let (rminx, rminy, rmaxx, rmaxy) = bounding_box(reference)?;
    let (cminx, cminy, cmaxx, cmaxy) = bounding_box(candidate)?;
    let mut max_dev = 0.0f64;
    let mut sum_dev = 0.0f64;
    for pt in candidate {
        let d = crate::measurement::project_point_to_contour(*pt, reference, true)
            .map(|p| p.distance_mm)
            .unwrap_or(0.0);
        if d > max_dev {
            max_dev = d;
        }
        sum_dev += d;
    }
    Some(OverlayComparison {
        width_diff_mm: (cmaxx - cminx) - (rmaxx - rminx),
        height_diff_mm: (cmaxy - cminy) - (rminy - rmaxy).abs(),
        max_vertex_deviation_mm: max_dev,
        mean_vertex_deviation_mm: sum_dev / (candidate.len() as f64),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measurement::signed_area_mm2;

    #[test]
    fn unfold_doubles_half_rectangle_area_and_requires_confirmation() {
        let half = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(50.0, 0.0).expect("ok"),
            WorldPointMm::new(50.0, 100.0).expect("ok"),
            WorldPointMm::new(0.0, 100.0).expect("ok"),
        ];
        let piece = PatternPiece {
            id: "half".into(),
            source_id: None,
            transform_id: None,
            name: "BACK_HALF".into(),
            style_code: String::new(),
            size: "M".into(),
            quantity: 1,
            material: String::new(),
            side: PieceSide::Unspecified,
            on_fold: true,
            fold_edge_index: Some(3),
            boundary_role: scancad_pattern_core::BoundaryRole::Cut,
            raw_contour: half.to_vec(),
            cut_boundary: ContourPath::from_polyline(&half, true),
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: None,
            evidence: scancad_pattern_core::EvidenceSource::Manual,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Confirmed,
        };
        assert!(unfold_half_pattern(&piece, 3, false).is_err());
        let full = unfold_half_pattern(&piece, 3, true).expect("unfold");
        let area = signed_area_mm2(&full.cut_boundary.vertices()).abs();
        assert!((area - 10_000.0).abs() < 1e-6);
        assert_eq!(full.side, PieceSide::SymmetricFull);
    }

    #[test]
    fn compare_contours_detects_width_difference() {
        let a = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 200.0).expect("ok"),
            WorldPointMm::new(0.0, 200.0).expect("ok"),
        ];
        let b = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(102.5, 0.0).expect("ok"),
            WorldPointMm::new(102.5, 200.0).expect("ok"),
            WorldPointMm::new(0.0, 200.0).expect("ok"),
        ];
        let cmp = compare_contours_mm(&a, &b).expect("cmp");
        assert!((cmp.width_diff_mm - 2.5).abs() < 1e-6);
        assert!((cmp.max_vertex_deviation_mm - 2.5).abs() < 1e-6);
    }

    #[test]
    fn rotate_mirror_duplicate_and_unfold_preserve_raw_contour_and_internal_lines() {
        use scancad_pattern_core::{
            DrillPoint, EvidenceSource, InternalLine, InternalRole, Notch, NotchKind,
        };
        let half = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(50.0, 0.0).expect("ok"),
            WorldPointMm::new(50.0, 100.0).expect("ok"),
            WorldPointMm::new(0.0, 100.0).expect("ok"),
        ];
        let il_pts = [
            WorldPointMm::new(10.0, 20.0).expect("ok"),
            WorldPointMm::new(40.0, 20.0).expect("ok"),
        ];
        let piece = PatternPiece {
            id: "half".into(),
            source_id: None,
            transform_id: None,
            name: "FRONT_HALF".into(),
            style_code: String::new(),
            size: "M".into(),
            quantity: 1,
            material: String::new(),
            side: PieceSide::Left,
            on_fold: true,
            fold_edge_index: Some(3),
            boundary_role: scancad_pattern_core::BoundaryRole::Cut,
            raw_contour: half.to_vec(),
            cut_boundary: ContourPath::from_polyline(&half, true),
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: vec![InternalLine {
                id: "il1".into(),
                label: "DART".into(),
                role: InternalRole::Dart,
                path: ContourPath::from_polyline(&il_pts, false),
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            notches: vec![Notch {
                id: "n1".into(),
                kind: NotchKind::Slit,
                edge_index: 1,
                arc_length_mm: 50.0,
                depth_mm: 4.0,
                width_mm: 0.0,
                anchor: WorldPointMm::new(50.0, 50.0).expect("ok"),
                inward_normal: (-1.0, 0.0),
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            drill_points: vec![DrillPoint {
                id: "d1".into(),
                label: "D1".into(),
                position: WorldPointMm::new(20.0, 50.0).expect("ok"),
                diameter_mm: 4.0,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            grain_line: None,
            evidence: EvidenceSource::Manual,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Confirmed,
        };

        let rot = rotate_piece(&piece, WorldPointMm::new(0.0, 0.0).expect("ok"), 90.0);
        assert!((rot.raw_contour[1].x - 0.0).abs() < 1e-6);
        assert!((rot.raw_contour[1].y - 50.0).abs() < 1e-6);

        let mir = mirror_piece_horizontal(&piece);
        assert_eq!(mir.side, PieceSide::Right);
        assert!((mir.raw_contour[0].x - 50.0).abs() < 1e-6);
        match mir.internal_lines[0].path.segments[0] {
            Segment::Line { start, end, .. } => {
                assert!((start.x - 40.0).abs() < 1e-6);
                assert!((end.x - 10.0).abs() < 1e-6);
            }
            _ => panic!("expected line segment"),
        }

        let dup = duplicate_piece(&piece, "dup1", "COPY", 10.0, -5.0);
        assert!((dup.raw_contour[0].x - 10.0).abs() < 1e-6);
        assert!((dup.raw_contour[0].y - (-5.0)).abs() < 1e-6);
        match dup.internal_lines[0].path.segments[0] {
            Segment::Line { start, end, .. } => {
                assert!((start.x - 20.0).abs() < 1e-6);
                assert!((start.y - 15.0).abs() < 1e-6);
                assert!((end.x - 50.0).abs() < 1e-6);
                assert!((end.y - 15.0).abs() < 1e-6);
            }
            _ => panic!("expected line segment"),
        }

        let unfolded = unfold_half_pattern(&piece, 3, true).expect("unfold");
        assert_eq!(
            unfolded.raw_contour.len(),
            unfolded.cut_boundary.vertices().len()
        );
        assert_eq!(unfolded.internal_lines.len(), 2);
        assert_eq!(unfolded.notches.len(), 2);
        assert_eq!(unfolded.drill_points.len(), 2);
        assert_eq!(unfolded.notches[1].status, FeatureStatus::Proposed);
        assert!((unfolded.notches[1].anchor.x - (-50.0)).abs() < 1e-6);
        assert!((unfolded.drill_points[1].position.x - (-20.0)).abs() < 1e-6);

        let mut with_sew = piece.clone();
        with_sew.sew_boundary = Some(ContourPath::from_polyline(&half, true));
        assert!(unfold_half_pattern(&with_sew, 3, true).is_err());
    }
}
