//! Structural and semantic validation rules for `PatternPiece` and `Project`.

use std::collections::HashSet;

use crate::model::{BoundaryRole, FeatureStatus, PatternPiece, Project};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFinding {
    pub severity: Severity,
    pub code: String,
    pub piece_name: Option<String>,
    pub message: String,
}

pub fn validate_piece(piece: &PatternPiece) -> Vec<ValidationFinding> {
    let mut findings = Vec::new();
    let name = Some(piece.name.clone());

    if piece.name.trim().is_empty() {
        findings.push(ValidationFinding {
            severity: Severity::Error,
            code: "EMPTY_PIECE_NAME".to_string(),
            piece_name: name.clone(),
            message: "Piece name cannot be empty.".to_string(),
        });
    }

    if piece.quantity == 0 {
        findings.push(ValidationFinding {
            severity: Severity::Error,
            code: "ZERO_QUANTITY".to_string(),
            piece_name: name.clone(),
            message: "Piece quantity must be at least 1.".to_string(),
        });
    }

    if piece.cut_boundary.segments.len() < 3 {
        findings.push(ValidationFinding {
            severity: Severity::Error,
            code: "DEGENERATE_BOUNDARY".to_string(),
            piece_name: name.clone(),
            message: "Boundary requires at least 3 segments.".to_string(),
        });
    }

    if !piece.cut_boundary.closed {
        findings.push(ValidationFinding {
            severity: Severity::Error,
            code: "OPEN_BOUNDARY".to_string(),
            piece_name: name.clone(),
            message: "Outer pattern boundary is not closed.".to_string(),
        });
    }

    if !piece.cut_boundary.is_finite() {
        findings.push(ValidationFinding {
            severity: Severity::Error,
            code: "NON_FINITE_COORDINATE".to_string(),
            piece_name: name.clone(),
            message: "Boundary contains non-finite coordinates.".to_string(),
        });
    }

    if piece.boundary_role == BoundaryRole::Unknown {
        findings.push(ValidationFinding {
            severity: Severity::Warning,
            code: "BOUNDARY_ROLE_UNKNOWN".to_string(),
            piece_name: name.clone(),
            message: "Boundary role is UNKNOWN (not classified as CUT or SEW); no seam allowance inferred.".to_string(),
        });
    }

    if piece.grain_line.is_none() {
        findings.push(ValidationFinding {
            severity: Severity::Warning,
            code: "MISSING_GRAINLINE".to_string(),
            piece_name: name.clone(),
            message: "Piece has no grainline defined.".to_string(),
        });
    }

    for notch in &piece.notches {
        if notch.depth_mm <= 0.0 || !notch.depth_mm.is_finite() {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "INVALID_NOTCH_DEPTH".to_string(),
                piece_name: name.clone(),
                message: format!(
                    "Notch {} has invalid depth {} mm.",
                    notch.id, notch.depth_mm
                ),
            });
        }
        if notch.edge_index >= piece.cut_boundary.segments.len() {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "NOTCH_EDGE_OUT_OF_RANGE".to_string(),
                piece_name: name.clone(),
                message: format!(
                    "Notch {} references edge {} outside boundary ({} segments).",
                    notch.id,
                    notch.edge_index,
                    piece.cut_boundary.segments.len()
                ),
            });
        }
        if notch.status == FeatureStatus::Proposed {
            findings.push(ValidationFinding {
                severity: Severity::Info,
                code: "UNCONFIRMED_NOTCH".to_string(),
                piece_name: name.clone(),
                message: format!(
                    "Notch {} is still proposed and requires operator review.",
                    notch.id
                ),
            });
        }
    }

    // Duplicate consecutive vertices check (tolerance 0.001 mm).
    let verts = piece.cut_boundary.vertices();
    if verts.len() >= 2 {
        for i in 0..verts.len() {
            let a = verts[i];
            let b = verts[(i + 1) % verts.len()];
            if a.distance_mm(b) < 1e-3 {
                findings.push(ValidationFinding {
                    severity: Severity::Warning,
                    code: "DUPLICATE_VERTEX".to_string(),
                    piece_name: name.clone(),
                    message: format!("Consecutive duplicate vertex near edge {i} (< 0.001 mm)."),
                });
            }
        }
    }

    // Fold-line consistency check.
    if piece.on_fold && piece.fold_edge_index.is_none() {
        let has_fold_internal = piece
            .internal_lines
            .iter()
            .any(|l| l.role == crate::model::InternalRole::Fold);
        if !has_fold_internal {
            findings.push(ValidationFinding {
                severity: Severity::Warning,
                code: "FOLD_EDGE_MISSING".to_string(),
                piece_name: name.clone(),
                message: "Piece marked on_fold but has no explicit fold edge or fold line."
                    .to_string(),
            });
        }
    }

    // Per-edge seam allowance checks (explicit confirmation required).
    for sa in &piece.edge_seam_allowances {
        if sa.edge_index >= piece.cut_boundary.segments.len() {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "SA_EDGE_OUT_OF_RANGE".to_string(),
                piece_name: name.clone(),
                message: format!("Seam allowance edge {} is out of range.", sa.edge_index),
            });
        }
        if let Some(val) = sa.allowance_mm {
            if !val.is_finite() || val < 0.0 {
                findings.push(ValidationFinding {
                    severity: Severity::Error,
                    code: "INVALID_SEAM_ALLOWANCE".to_string(),
                    piece_name: name.clone(),
                    message: format!(
                        "Edge {} has invalid seam allowance {} mm.",
                        sa.edge_index, val
                    ),
                });
            }
            if piece.boundary_role == BoundaryRole::Cut && val > 0.0 && !sa.confirmed {
                findings.push(ValidationFinding {
                    severity: Severity::Warning,
                    code: "UNCONFIRMED_SA_ON_CUT_BOUNDARY".to_string(),
                    piece_name: name.clone(),
                    message: format!(
                        "Edge {} has unconfirmed seam allowance ({val:.2} mm) on a CUT boundary; never auto-added.",
                        sa.edge_index
                    ),
                });
            }
        }
    }

    for drill in &piece.drill_points {
        if !drill.position.is_finite() || drill.diameter_mm <= 0.0 || !drill.diameter_mm.is_finite()
        {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "INVALID_DRILL_POINT".to_string(),
                piece_name: name.clone(),
                message: format!("Drill point {} has invalid position or diameter.", drill.id),
            });
        }
        if drill.status == FeatureStatus::Proposed {
            findings.push(ValidationFinding {
                severity: Severity::Info,
                code: "UNCONFIRMED_DRILL".to_string(),
                piece_name: name.clone(),
                message: format!("Drill point {} requires operator confirmation.", drill.id),
            });
        }
    }

    for internal in &piece.internal_lines {
        if internal.path.segments.is_empty() || !internal.path.is_finite() {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "INVALID_INTERNAL_LINE".to_string(),
                piece_name: name.clone(),
                message: format!("Internal line {} is empty or non-finite.", internal.id),
            });
        }
        if internal.status == FeatureStatus::Proposed {
            findings.push(ValidationFinding {
                severity: Severity::Info,
                code: "UNCONFIRMED_INTERNAL_LINE".to_string(),
                piece_name: name.clone(),
                message: format!(
                    "Internal line {} requires operator confirmation.",
                    internal.id
                ),
            });
        }
    }

    findings
}

pub fn validate_project(project: &Project) -> Vec<ValidationFinding> {
    let mut findings = Vec::new();
    if project.pieces.is_empty() {
        findings.push(ValidationFinding {
            severity: Severity::Error,
            code: "NO_PIECES".to_string(),
            piece_name: None,
            message: "Project contains no pattern pieces.".to_string(),
        });
        return findings;
    }

    let mut seen_names = HashSet::new();
    for piece in &project.pieces {
        let key = piece.name.trim().to_uppercase();
        if !seen_names.insert(key) {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "DUPLICATE_PIECE_NAME".to_string(),
                piece_name: Some(piece.name.clone()),
                message: format!("Duplicate piece name '{}' detected.", piece.name),
            });
        }
        findings.extend(validate_piece(piece));
    }

    findings
}

/// Classifies the export label without modifying pattern geometry.
/// Returns `ProductionCandidate` only when verified calibration, zero errors,
/// and operator review all pass.
pub fn classify_export_label(
    project: &Project,
    findings: &[ValidationFinding],
) -> crate::model::ExportLabel {
    use crate::model::{CalibrationStatus, ExportLabel};
    let has_verified_transform = project
        .transforms
        .iter()
        .any(|t| t.status == CalibrationStatus::VerifiedSetup);
    if !has_verified_transform {
        return ExportLabel::DraftUncalibrated;
    }
    let has_errors = findings.iter().any(|f| f.severity == Severity::Error);
    let all_reviewed = !project.pieces.is_empty()
        && project
            .pieces
            .iter()
            .all(|p| p.review_state == FeatureStatus::Confirmed);
    if has_errors || !all_reviewed {
        return ExportLabel::DraftUnreviewed;
    }
    ExportLabel::ProductionCandidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use crate::units::WorldPointMm;

    fn sample_piece() -> PatternPiece {
        let pts = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 200.0).expect("ok"),
            WorldPointMm::new(0.0, 200.0).expect("ok"),
        ];
        PatternPiece {
            id: "p1".into(),
            source_id: None,
            transform_id: None,
            name: "FRONT".into(),
            style_code: "ST-1".into(),
            size: "M".into(),
            quantity: 1,
            material: "COTTON".into(),
            side: PieceSide::Pair,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Cut,
            raw_contour: pts.to_vec(),
            cut_boundary: ContourPath::from_polyline(&pts, true),
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: Some(GrainLine {
                id: "g1".into(),
                start: WorldPointMm::new(50.0, 20.0).expect("ok"),
                end: WorldPointMm::new(50.0, 180.0).expect("ok"),
                directed: true,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }),
            evidence: EvidenceSource::Manual,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Confirmed,
        }
    }

    #[test]
    fn uncalibrated_project_is_labeled_draft_uncalibrated() {
        let mut proj = Project::new("pr1", "Demo");
        proj.pieces.push(sample_piece());
        let findings = validate_project(&proj);
        assert_eq!(
            classify_export_label(&proj, &findings),
            ExportLabel::DraftUncalibrated
        );
    }

    #[test]
    fn unconfirmed_sa_on_cut_boundary_warns() {
        let mut p = sample_piece();
        p.edge_seam_allowances.push(SeamAllowanceEdge {
            edge_index: 0,
            zone: EdgeZone::Hem,
            allowance_mm: Some(20.0),
            confirmed: false,
        });
        let findings = validate_piece(&p);
        assert!(findings
            .iter()
            .any(|f| f.code == "UNCONFIRMED_SA_ON_CUT_BOUNDARY"));
    }

    #[test]
    fn verified_and_reviewed_project_is_production_candidate() {
        let mut proj = Project::new("pr1", "Verified");
        proj.transforms.push(CaptureTransform {
            id: "t1".into(),
            source_id: None,
            profile_id: None,
            homography_pixel_to_world: None,
            homography_world_to_pixel: None,
            sampling_mm_per_px: Some(0.3),
            max_fit_residual_mm: Some(0.4),
            check_residuals: Vec::new(),
            status: CalibrationStatus::VerifiedSetup,
            reason: "ok".into(),
        });
        proj.pieces.push(sample_piece());
        let findings = validate_project(&proj);
        assert_eq!(
            classify_export_label(&proj, &findings),
            ExportLabel::ProductionCandidate
        );
    }
}
