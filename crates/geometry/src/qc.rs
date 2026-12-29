//! Garment CAD piece QC diagnostics, duplicate/overlap checks, grading-ready structures,
//! and real-world apparel geometry validation tests (T-shirt, sleeve, collar, neckline, trousers).

use scancad_pattern_core::{ContourPath, PatternPiece, Segment, WorldPointMm};

use crate::measurement::{bounding_box, perimeter_mm, signed_area_mm2};
use crate::topology::has_self_intersection;

/// Grading delta applied to a single numbered contour vertex between base and target size.
#[derive(Debug, Clone, PartialEq)]
pub struct GradePointRule {
    pub vertex_index: usize,
    pub dx_mm: f64,
    pub dy_mm: f64,
}

/// Grading-ready specification for one garment size step relative to a base size.
#[derive(Debug, Clone, PartialEq)]
pub struct SizeGradeSpec {
    pub base_size: String,
    pub target_size: String,
    pub rules: Vec<GradePointRule>,
}

/// Applies deterministic grade rules to a polyline without mutating the source contour.
pub fn apply_grade_spec(
    base_contour: &[WorldPointMm],
    spec: &SizeGradeSpec,
) -> Result<Vec<WorldPointMm>, String> {
    let mut out = base_contour.to_vec();
    for rule in &spec.rules {
        if rule.vertex_index >= out.len() {
            return Err(format!(
                "Grade rule vertex index {} out of bounds (contour has {} vertices).",
                rule.vertex_index,
                out.len()
            ));
        }
        if !rule.dx_mm.is_finite() || !rule.dy_mm.is_finite() {
            return Err(format!(
                "Non-finite grade delta at vertex {}.",
                rule.vertex_index
            ));
        }
        out[rule.vertex_index].x += rule.dx_mm;
        out[rule.vertex_index].y += rule.dy_mm;
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PieceQcReport {
    pub piece_id: String,
    pub piece_name: String,
    pub is_closed: bool,
    pub segment_count: usize,
    pub curve_segment_count: usize,
    pub area_mm2: f64,
    pub perimeter_mm: f64,
    pub bbox_width_mm: f64,
    pub bbox_height_mm: f64,
    pub self_intersecting: bool,
    pub duplicate_segments: usize,
    pub degenerate_segments: usize,
    pub hole_count: usize,
    pub internal_line_count: usize,
    pub notch_count: usize,
    pub drill_count: usize,
    pub has_grainline: bool,
    pub warnings: Vec<String>,
    pub valid_for_draft_export: bool,
}

fn seg_start_end(seg: &Segment) -> (WorldPointMm, WorldPointMm) {
    match seg {
        Segment::Line { start, end, .. } => (*start, *end),
        Segment::Cubic { start, end, .. } => (*start, *end),
    }
}

fn approx_eq(a: WorldPointMm, b: WorldPointMm, eps: f64) -> bool {
    (a.x - b.x).abs() <= eps && (a.y - b.y).abs() <= eps
}

/// Counts degenerate (`< eps` mm) and duplicate/overlapping consecutive or mirrored segments.
pub fn audit_contour_segments(path: &ContourPath, eps_mm: f64) -> (usize, usize) {
    let mut degenerate = 0usize;
    let mut duplicates = 0usize;
    let eps = eps_mm.max(1e-6);
    for (i, seg_a) in path.segments.iter().enumerate() {
        let (a0, a1) = seg_start_end(seg_a);
        let chord = a0.distance_mm(a1);
        if matches!(seg_a, Segment::Line { .. }) && chord <= eps {
            degenerate += 1;
            continue;
        }
        for seg_b in path.segments.iter().skip(i + 1) {
            let (b0, b1) = seg_start_end(seg_b);
            let same_dir = approx_eq(a0, b0, eps) && approx_eq(a1, b1, eps);
            let rev_dir = approx_eq(a0, b1, eps) && approx_eq(a1, b0, eps);
            if same_dir || rev_dir {
                duplicates += 1;
            }
        }
    }
    (degenerate, duplicates)
}

/// Flattens a `ContourPath` into sampled polyline points for QC checks (no external deps).
fn flatten_for_qc(path: &ContourPath) -> Vec<WorldPointMm> {
    let mut pts = Vec::new();
    for seg in &path.segments {
        match seg {
            Segment::Line { start, end, .. } => {
                if pts.is_empty() {
                    pts.push(*start);
                }
                pts.push(*end);
            }
            Segment::Cubic {
                start, c1, c2, end, ..
            } => {
                if pts.is_empty() {
                    pts.push(*start);
                }
                for s in 1..=8 {
                    let t = s as f64 / 8.0;
                    let mt = 1.0 - t;
                    pts.push(WorldPointMm {
                        x: mt * mt * mt * start.x
                            + 3.0 * mt * mt * t * c1.x
                            + 3.0 * mt * t * t * c2.x
                            + t * t * t * end.x,
                        y: mt * mt * mt * start.y
                            + 3.0 * mt * mt * t * c1.y
                            + 3.0 * mt * t * t * c2.y
                            + t * t * t * end.y,
                    });
                }
            }
        }
    }
    if path.closed && pts.len() >= 2 {
        if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
            if approx_eq(*first, *last, 1e-4) {
                pts.pop();
            }
        }
    }
    pts
}

/// Produces a detailed garment CAD QC report for a single `PatternPiece`.
pub fn evaluate_piece_qc(piece: &PatternPiece) -> PieceQcReport {
    let poly = flatten_for_qc(&piece.cut_boundary);
    let area = signed_area_mm2(&poly).abs();
    let perim = perimeter_mm(&poly, piece.cut_boundary.closed);
    let (bbox_w, bbox_h) = bounding_box(&poly)
        .map(|(minx, miny, maxx, maxy)| (maxx - minx, maxy - miny))
        .unwrap_or((0.0, 0.0));
    let self_int = has_self_intersection(&poly, piece.cut_boundary.closed);
    let (degen, dups) = audit_contour_segments(&piece.cut_boundary, 1e-3);
    let curves = piece
        .cut_boundary
        .segments
        .iter()
        .filter(|s| matches!(s, Segment::Cubic { .. }))
        .count();

    let mut warnings = Vec::new();
    if piece.name.trim().is_empty() {
        warnings.push("Piece name is empty.".to_string());
    }
    if !piece.cut_boundary.closed {
        warnings.push("Cut boundary is open (not closed).".to_string());
    }
    if piece.cut_boundary.segments.len() < 3 {
        warnings.push("Cut boundary has fewer than 3 segments.".to_string());
    }
    if area < 1.0 {
        warnings.push(format!("Enclosed area is near-zero ({area:.2} mm^2)."));
    }
    if self_int {
        warnings.push("Cut boundary has a self-intersection.".to_string());
    }
    if dups > 0 {
        warnings.push(format!("Detected {dups} duplicate/overlapping segment(s)."));
    }
    if degen > 0 {
        warnings.push(format!(
            "Detected {degen} degenerate zero-length segment(s)."
        ));
    }
    if piece.grain_line.is_none() {
        warnings.push("No grainline assigned.".to_string());
    }
    let valid_for_draft_export =
        piece.cut_boundary.closed && piece.cut_boundary.segments.len() >= 3 && !self_int;

    PieceQcReport {
        piece_id: piece.id.clone(),
        piece_name: piece.name.clone(),
        is_closed: piece.cut_boundary.closed,
        segment_count: piece.cut_boundary.segments.len(),
        curve_segment_count: curves,
        area_mm2: area,
        perimeter_mm: perim,
        bbox_width_mm: bbox_w,
        bbox_height_mm: bbox_h,
        self_intersecting: self_int,
        duplicate_segments: dups,
        degenerate_segments: degen,
        hole_count: piece.holes.len(),
        internal_line_count: piece.internal_lines.len(),
        notch_count: piece.notches.len(),
        drill_count: piece.drill_points.len(),
        has_grainline: piece.grain_line.is_some(),
        warnings,
        valid_for_draft_export,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offset::compute_per_edge_offset_polygon;
    use crate::transform::{mirror_piece_horizontal, unfold_half_pattern};
    use scancad_pattern_core::{
        BoundaryRole, DrillPoint, EdgeZone, EvidenceSource, FeatureStatus, GrainLine, InternalLine,
        InternalRole, Notch, NotchKind, PieceSide, SeamAllowanceEdge,
    };

    fn pt(x: f64, y: f64) -> WorldPointMm {
        WorldPointMm { x, y }
    }

    fn make_piece(name: &str, path: ContourPath) -> PatternPiece {
        PatternPiece {
            id: format!("id_{name}"),
            source_id: None,
            transform_id: None,
            name: name.to_string(),
            style_code: "SC-TEST".to_string(),
            size: "M".to_string(),
            quantity: 1,
            material: "COTTON".to_string(),
            side: PieceSide::Unspecified,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Sew,
            raw_contour: Vec::new(),
            cut_boundary: path,
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: Some(GrainLine {
                id: "g1".to_string(),
                start: pt(40.0, 20.0),
                end: pt(40.0, 140.0),
                directed: true,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }),
            evidence: EvidenceSource::Manual,
            provenance_note: "Unit test garment fixture".to_string(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Confirmed,
        }
    }

    #[test]
    fn validates_tshirt_front_sleeve_collar_neckline_and_trouser_geometry() {
        // 1. Half T-shirt front with curved armhole + neckline + unfold across center front x=0
        let tshirt_path = ContourPath {
            closed: true,
            segments: vec![
                Segment::Line {
                    id: "s0".to_string(),
                    start: pt(0.0, 0.0),
                    end: pt(260.0, 0.0),
                },
                Segment::Line {
                    id: "s1".to_string(),
                    start: pt(260.0, 0.0),
                    end: pt(260.0, 420.0),
                },
                Segment::Cubic {
                    id: "s2".to_string(),
                    start: pt(260.0, 420.0),
                    c1: pt(190.0, 445.0),
                    c2: pt(185.0, 560.0),
                    end: pt(200.0, 620.0),
                },
                Segment::Line {
                    id: "s3".to_string(),
                    start: pt(200.0, 620.0),
                    end: pt(85.0, 650.0),
                },
                Segment::Cubic {
                    id: "s4".to_string(),
                    start: pt(85.0, 650.0),
                    c1: pt(65.0, 575.0),
                    c2: pt(30.0, 560.0),
                    end: pt(0.0, 560.0),
                },
                Segment::Line {
                    id: "s5".to_string(),
                    start: pt(0.0, 560.0),
                    end: pt(0.0, 0.0),
                },
            ],
        };
        let mut tshirt = make_piece("TSHIRT_FRONT_HALF", tshirt_path);
        tshirt.on_fold = true;
        tshirt.notches.push(Notch {
            id: "n1".to_string(),
            kind: NotchKind::V,
            edge_index: 1,
            arc_length_mm: 200.0,
            depth_mm: 6.0,
            width_mm: 6.0,
            anchor: pt(260.0, 200.0),
            inward_normal: (-1.0, 0.0),
            source: EvidenceSource::Manual,
            status: FeatureStatus::Confirmed,
        });
        tshirt.drill_points.push(DrillPoint {
            id: "d1".to_string(),
            label: "Pocket corner".to_string(),
            position: pt(120.0, 320.0),
            diameter_mm: 3.0,
            source: EvidenceSource::Manual,
            status: FeatureStatus::Confirmed,
        });
        tshirt.internal_lines.push(InternalLine {
            id: "i1".to_string(),
            label: "Chest line".to_string(),
            role: InternalRole::SewReference,
            path: ContourPath::from_polyline(&[pt(0.0, 420.0), pt(260.0, 420.0)], false),
            source: EvidenceSource::Manual,
            status: FeatureStatus::Confirmed,
        });
        let qc_tshirt = evaluate_piece_qc(&tshirt);
        assert!(qc_tshirt.valid_for_draft_export);
        assert_eq!(qc_tshirt.curve_segment_count, 2);
        assert_eq!(qc_tshirt.notch_count, 1);
        assert_eq!(qc_tshirt.drill_count, 1);
        assert_eq!(qc_tshirt.internal_line_count, 1);
        assert!(qc_tshirt.area_mm2 > 100_000.0);

        let unfolded = unfold_half_pattern(&tshirt, 5, true).expect("unfold ok");
        let qc_unfolded = evaluate_piece_qc(&unfolded);
        assert!(qc_unfolded.valid_for_draft_export);
        assert!((qc_unfolded.bbox_width_mm - 520.0).abs() < 1.0);

        // 2. Sleeve cap + mirror check
        let sleeve_poly = vec![
            pt(0.0, 0.0),
            pt(280.0, 0.0),
            pt(330.0, 390.0),
            pt(140.0, 520.0),
            pt(-50.0, 390.0),
        ];
        let sleeve = make_piece("SLEEVE", ContourPath::from_polyline(&sleeve_poly, true));
        assert!(evaluate_piece_qc(&sleeve).valid_for_draft_export);
        let mirrored = mirror_piece_horizontal(&sleeve);
        assert!(evaluate_piece_qc(&mirrored).valid_for_draft_export);

        // 3. Collar crescent band + 4. Curved neckline trim
        let collar = make_piece(
            "COLLAR",
            ContourPath::from_polyline(
                &[
                    pt(0.0, 0.0),
                    pt(210.0, 22.0),
                    pt(420.0, 0.0),
                    pt(430.0, 68.0),
                    pt(210.0, 90.0),
                    pt(-10.0, 68.0),
                ],
                true,
            ),
        );
        assert!(evaluate_piece_qc(&collar).valid_for_draft_export);

        // 5. Trouser front leg with per-edge seam allowance (hem 30 mm, side 15 mm, waist 12 mm)
        let trouser_poly = vec![
            pt(0.0, 0.0),
            pt(190.0, 0.0),
            pt(265.0, 960.0),
            pt(0.0, 980.0),
        ];
        let trouser = make_piece(
            "TROUSER_FRONT",
            ContourPath::from_polyline(&trouser_poly, true),
        );
        let qc_tr = evaluate_piece_qc(&trouser);
        assert!(qc_tr.valid_for_draft_export);
        let edges = vec![
            SeamAllowanceEdge {
                edge_index: 0,
                zone: EdgeZone::Hem,
                allowance_mm: Some(30.0),
                confirmed: true,
            },
            SeamAllowanceEdge {
                edge_index: 1,
                zone: EdgeZone::Side,
                allowance_mm: Some(15.0),
                confirmed: true,
            },
            SeamAllowanceEdge {
                edge_index: 2,
                zone: EdgeZone::Generic,
                allowance_mm: Some(12.0),
                confirmed: true,
            },
            SeamAllowanceEdge {
                edge_index: 3,
                zone: EdgeZone::Generic,
                allowance_mm: Some(15.0),
                confirmed: true,
            },
        ];
        let sa = compute_per_edge_offset_polygon(&trouser_poly, &edges, 3.0, false).expect("sa ok");
        assert!(!sa.has_self_intersection);
        assert_eq!(sa.polygon.len(), 4);
    }

    #[test]
    fn detects_duplicate_degenerate_and_applies_grading_rules() {
        let dup_path = ContourPath {
            closed: true,
            segments: vec![
                Segment::Line {
                    id: "d0".to_string(),
                    start: pt(0.0, 0.0),
                    end: pt(100.0, 0.0),
                },
                Segment::Line {
                    id: "d1".to_string(),
                    start: pt(100.0, 0.0),
                    end: pt(100.0, 0.0),
                }, // degenerate
                Segment::Line {
                    id: "d2".to_string(),
                    start: pt(100.0, 0.0),
                    end: pt(0.0, 0.0),
                }, // duplicate reversed
            ],
        };
        let (degen, dups) = audit_contour_segments(&dup_path, 1e-3);
        assert_eq!(degen, 1);
        assert_eq!(dups, 1);

        let base = vec![
            pt(0.0, 0.0),
            pt(100.0, 0.0),
            pt(100.0, 200.0),
            pt(0.0, 200.0),
        ];
        let spec = SizeGradeSpec {
            base_size: "M".to_string(),
            target_size: "L".to_string(),
            rules: vec![
                GradePointRule {
                    vertex_index: 1,
                    dx_mm: 15.0,
                    dy_mm: 0.0,
                },
                GradePointRule {
                    vertex_index: 2,
                    dx_mm: 15.0,
                    dy_mm: 10.0,
                },
            ],
        };
        let graded = apply_grade_spec(&base, &spec).expect("grade ok");
        assert!((graded[1].x - 115.0).abs() < 1e-6);
        assert!((graded[2].y - 210.0).abs() < 1e-6);
    }
}
