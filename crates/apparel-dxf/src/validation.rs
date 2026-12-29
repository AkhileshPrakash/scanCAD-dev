use std::collections::HashSet;

use scancad_geometry::has_self_intersection;
use scancad_pattern_core::{validate_project, Project, Severity, ValidationFinding};

use crate::tessellate::{tessellate_contour_path, DEFAULT_CHORD_TOLERANCE_MM};
use crate::writer::{sanitize_dxf_name, DxfDialect};

pub fn validate_for_dialect(project: &Project, dialect: DxfDialect) -> Vec<ValidationFinding> {
    let mut findings = validate_project(project);

    if dialect != DxfDialect::Generic {
        findings.push(ValidationFinding {
            severity: Severity::Warning,
            code: "OPTITEX_UNVERIFIED".to_string(),
            piece_name: None,
            message: format!(
                "{} dialect profile is DRAFT. Independent ezdxf audit and licensed Optitex PDS 25 import are NOT_RUN.",
                dialect.as_str()
            ),
        });
    }

    let mut seen_blocks = HashSet::new();
    for piece in &project.pieces {
        let blk = sanitize_dxf_name(&piece.name);
        if !seen_blocks.insert(blk.clone()) {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "DUPLICATE_BLOCK_NAME".to_string(),
                piece_name: Some(piece.name.clone()),
                message: format!("Sanitized DXF block name '{blk}' collides with another piece."),
            });
        }
        let cut_pts = tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM);
        if has_self_intersection(&cut_pts, piece.cut_boundary.closed) {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "SELF_INTERSECTION".to_string(),
                piece_name: Some(piece.name.clone()),
                message: "Outer boundary self-intersects.".to_string(),
            });
        }
        if let Some(sew) = &piece.sew_boundary {
            let sew_pts = tessellate_contour_path(sew, DEFAULT_CHORD_TOLERANCE_MM);
            if has_self_intersection(&sew_pts, sew.closed) {
                findings.push(ValidationFinding {
                    severity: Severity::Error,
                    code: "SEW_SELF_INTERSECTION".to_string(),
                    piece_name: Some(piece.name.clone()),
                    message: "Sew boundary self-intersects.".to_string(),
                });
            }
        }
        for (hi, hole) in piece.holes.iter().enumerate() {
            let hole_pts = tessellate_contour_path(hole, DEFAULT_CHORD_TOLERANCE_MM);
            if has_self_intersection(&hole_pts, hole.closed) {
                findings.push(ValidationFinding {
                    severity: Severity::Error,
                    code: "HOLE_SELF_INTERSECTION".to_string(),
                    piece_name: Some(piece.name.clone()),
                    message: format!("Internal hole #{hi} self-intersects."),
                });
            }
        }
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use scancad_pattern_core::{
        BoundaryRole, ContourPath, EvidenceSource, FeatureStatus, PatternPiece, PieceSide,
        WorldPointMm,
    };

    #[test]
    fn flags_self_intersecting_sew_boundary_and_hole() {
        let outer = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 100.0).expect("ok"),
            WorldPointMm::new(0.0, 100.0).expect("ok"),
        ];
        let bowtie = [
            WorldPointMm::new(10.0, 10.0).expect("ok"),
            WorldPointMm::new(40.0, 40.0).expect("ok"),
            WorldPointMm::new(40.0, 10.0).expect("ok"),
            WorldPointMm::new(10.0, 40.0).expect("ok"),
        ];
        let mut proj = Project::new("val_1", "SelfInt");
        proj.pieces.push(PatternPiece {
            id: "p1".into(),
            source_id: None,
            transform_id: None,
            name: "PANEL".into(),
            style_code: "ST".into(),
            size: "M".into(),
            quantity: 1,
            material: "COTTON".into(),
            side: PieceSide::Pair,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Cut,
            raw_contour: outer.to_vec(),
            cut_boundary: ContourPath::from_polyline(&outer, true),
            sew_boundary: Some(ContourPath::from_polyline(&bowtie, true)),
            edge_seam_allowances: Vec::new(),
            holes: vec![ContourPath::from_polyline(&bowtie, true)],
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: None,
            evidence: EvidenceSource::Synthetic,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Proposed,
        });
        let findings = validate_for_dialect(&proj, DxfDialect::Generic);
        assert!(findings.iter().any(|f| f.code == "SEW_SELF_INTERSECTION"));
        assert!(findings.iter().any(|f| f.code == "HOLE_SELF_INTERSECTION"));
    }
}
