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
                message: format!("Notch {} has invalid depth {} mm.", notch.id, notch.depth_mm),
            });
        }
        if notch.status == FeatureStatus::Proposed {
            findings.push(ValidationFinding {
                severity: Severity::Info,
                code: "UNCONFIRMED_NOTCH".to_string(),
                piece_name: name.clone(),
                message: format!("Notch {} is still proposed and requires operator review.", notch.id),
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
