use std::collections::HashSet;

use scancad_geometry::has_self_intersection;
use scancad_pattern_core::{Severity, ValidationFinding, validate_project, Project};

use crate::writer::{DxfDialect, sanitize_dxf_name};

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
        let verts = piece.cut_boundary.vertices();
        if has_self_intersection(&verts, piece.cut_boundary.closed) {
            findings.push(ValidationFinding {
                severity: Severity::Error,
                code: "SELF_INTERSECTION".to_string(),
                piece_name: Some(piece.name.clone()),
                message: "Outer boundary self-intersects.".to_string(),
            });
        }
    }

    findings
}
