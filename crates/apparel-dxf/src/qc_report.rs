//! Export loss-audit / QC report generator and per-piece separate DXF exporter.
//! Explicitly documents every dropped/rejected feature, unverified calibration state,
//! and seam-allowance status so nothing is silently dropped during CAD handoff.

use std::collections::HashSet;

use scancad_pattern_core::{
    ExportLabel, ExportReport, FeatureStatus, Project, Severity, ValidationFinding, DISPLAY_LOCKUP,
};

use crate::writer::{export_selected_pieces_dxf, sanitize_dxf_name, DxfDialect, DxfExportResult};

#[derive(Debug, Clone, PartialEq)]
pub struct ExportLossReport {
    pub project_id: String,
    pub project_title: String,
    pub project_revision: u64,
    pub profile: String,
    pub export_label: ExportLabel,
    pub piece_count: usize,
    pub exported_sew_boundaries: usize,
    pub exported_notches: usize,
    pub omitted_rejected_notches: usize,
    pub exported_drills: usize,
    pub omitted_rejected_drills: usize,
    pub exported_internals: usize,
    pub omitted_rejected_internals: usize,
    pub exported_grainlines: usize,
    pub omitted_rejected_grainlines: usize,
    pub explicit_sa_edges_total: usize,
    pub unconfirmed_sa_edges_total: usize,
    pub block_name_map: Vec<(String, String)>,
    pub tessellation_chord_mm: f64,
    pub warnings: Vec<String>,
    pub optitex_gate_status: &'static str,
}

/// Builds a transparent QC/loss report summarizing exported vs omitted semantic features.
pub fn build_loss_report(
    project: &Project,
    export_report: &ExportReport,
    findings: &[ValidationFinding],
) -> ExportLossReport {
    let mut exported_sew_boundaries = 0usize;
    let mut exported_notches = 0usize;
    let mut omitted_rejected_notches = 0usize;
    let mut exported_drills = 0usize;
    let mut omitted_rejected_drills = 0usize;
    let mut exported_internals = 0usize;
    let mut omitted_rejected_internals = 0usize;
    let mut exported_grainlines = 0usize;
    let mut omitted_rejected_grainlines = 0usize;
    let mut explicit_sa_edges_total = 0usize;
    let mut unconfirmed_sa_edges_total = 0usize;
    let mut used_blk = HashSet::new();
    let mut block_name_map = Vec::with_capacity(project.pieces.len());

    for p in &project.pieces {
        let base = sanitize_dxf_name(&p.name);
        let mut blk = base.clone();
        let mut idx = 2u32;
        while !used_blk.insert(blk.clone()) {
            blk = format!("{base}_{idx}");
            idx += 1;
        }
        block_name_map.push((blk, p.name.clone()));

        if p.sew_boundary.is_some() || p.boundary_role == scancad_pattern_core::BoundaryRole::Sew {
            exported_sew_boundaries += 1;
        }
        for n in &p.notches {
            if n.status == FeatureStatus::Rejected {
                omitted_rejected_notches += 1;
            } else {
                exported_notches += 1;
            }
        }
        for d in &p.drill_points {
            if d.status == FeatureStatus::Rejected {
                omitted_rejected_drills += 1;
            } else {
                exported_drills += 1;
            }
        }
        for il in &p.internal_lines {
            if il.status == FeatureStatus::Rejected {
                omitted_rejected_internals += 1;
            } else {
                exported_internals += 1;
            }
        }
        if let Some(g) = &p.grain_line {
            if g.status == FeatureStatus::Rejected {
                omitted_rejected_grainlines += 1;
            } else {
                exported_grainlines += 1;
            }
        }
        for sa in &p.edge_seam_allowances {
            if sa.allowance_mm.is_some() {
                explicit_sa_edges_total += 1;
                if !sa.confirmed {
                    unconfirmed_sa_edges_total += 1;
                }
            }
        }
    }

    let mut warnings: Vec<String> = findings
        .iter()
        .filter(|f| f.severity != Severity::Info)
        .map(|f| format!("[{}] {}", f.code, f.message))
        .collect();
    if omitted_rejected_notches > 0 {
        warnings.push(format!(
            "Omitted {omitted_rejected_notches} rejected notch feature(s) intentionally."
        ));
    }
    if omitted_rejected_drills > 0 {
        warnings.push(format!(
            "Omitted {omitted_rejected_drills} rejected drill hole(s) intentionally."
        ));
    }
    if omitted_rejected_internals > 0 {
        warnings.push(format!(
            "Omitted {omitted_rejected_internals} rejected internal line(s) intentionally."
        ));
    }
    if omitted_rejected_grainlines > 0 {
        warnings.push(format!(
            "Omitted {omitted_rejected_grainlines} rejected grainline(s) intentionally."
        ));
    }
    if unconfirmed_sa_edges_total > 0 {
        warnings.push(format!(
            "{unconfirmed_sa_edges_total} per-edge seam allowance entry(s) remain unconfirmed (not auto-added to cut boundary)."
        ));
    }
    for (sanitized, original) in &block_name_map {
        if sanitized != &original.trim().to_ascii_uppercase() {
            warnings.push(format!(
                "Piece name '{original}' mapped to DXF block '{sanitized}'."
            ));
        }
    }

    ExportLossReport {
        project_id: project.project_id.clone(),
        project_title: project.title.clone(),
        project_revision: project.revision,
        profile: export_report.profile.clone(),
        export_label: export_report.export_label,
        piece_count: project.pieces.len(),
        exported_sew_boundaries,
        exported_notches,
        omitted_rejected_notches,
        exported_drills,
        omitted_rejected_drills,
        exported_internals,
        omitted_rejected_internals,
        exported_grainlines,
        omitted_rejected_grainlines,
        explicit_sa_edges_total,
        unconfirmed_sa_edges_total,
        block_name_map,
        tessellation_chord_mm: export_report.tessellation_chord_mm,
        warnings,
        optitex_gate_status: "NOT_RUN (requires licensed Optitex PDS 25 operator import test)",
    }
}

/// Exports every piece in `project` as its own separate DXF payload `(filename, result)`.
pub fn export_separate_pieces_dxf(
    project: &Project,
    dialect: DxfDialect,
) -> Result<Vec<(String, DxfExportResult)>, String> {
    if project.pieces.is_empty() {
        return Err("Project has no pattern pieces to export separately.".to_string());
    }
    let mut outputs = Vec::with_capacity(project.pieces.len());
    for (idx, piece) in project.pieces.iter().enumerate() {
        let res = export_selected_pieces_dxf(project, std::slice::from_ref(&piece.id), dialect)?;
        let fname = format!(
            "{:02}_{}_{}.dxf",
            idx + 1,
            sanitize_dxf_name(&piece.name),
            dialect.as_str()
        );
        outputs.push((fname, res));
    }
    Ok(outputs)
}

fn esc_json(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

pub fn format_qc_report_json(report: &ExportLossReport) -> String {
    let warnings: Vec<String> = report
        .warnings
        .iter()
        .map(|w| format!("\"{}\"", esc_json(w)))
        .collect();
    let blk_map: Vec<String> = report
        .block_name_map
        .iter()
        .map(|(k, v)| format!("\"{}\": \"{}\"", esc_json(k), esc_json(v)))
        .collect();
    format!(
        "{{\n  \"publisher\": \"{DISPLAY_LOCKUP}\",\n  \"project_id\": \"{}\",\n  \"project_title\": \"{}\",\n  \"revision\": {},\n  \"profile\": \"{}\",\n  \"export_label\": \"{}\",\n  \"piece_count\": {},\n  \"exported_sew_boundaries\": {},\n  \"exported_notches\": {},\n  \"omitted_rejected_notches\": {},\n  \"exported_drills\": {},\n  \"omitted_rejected_drills\": {},\n  \"exported_internals\": {},\n  \"omitted_rejected_internals\": {},\n  \"exported_grainlines\": {},\n  \"omitted_rejected_grainlines\": {},\n  \"explicit_sa_edges_total\": {},\n  \"unconfirmed_sa_edges_total\": {},\n  \"block_name_map\": {{{}}},\n  \"tessellation_chord_mm\": {:.3},\n  \"optitex_gate_status\": \"{}\",\n  \"warnings\": [{}]\n}}\n",
        esc_json(&report.project_id),
        esc_json(&report.project_title),
        report.project_revision,
        esc_json(&report.profile),
        report.export_label.as_str(),
        report.piece_count,
        report.exported_sew_boundaries,
        report.exported_notches,
        report.omitted_rejected_notches,
        report.exported_drills,
        report.omitted_rejected_drills,
        report.exported_internals,
        report.omitted_rejected_internals,
        report.exported_grainlines,
        report.omitted_rejected_grainlines,
        report.explicit_sa_edges_total,
        report.unconfirmed_sa_edges_total,
        blk_map.join(", "),
        report.tessellation_chord_mm,
        esc_json(report.optitex_gate_status),
        warnings.join(", ")
    )
}

pub fn format_qc_report_md(report: &ExportLossReport) -> String {
    let mut md = format!(
        "# {DISPLAY_LOCKUP} — Export QC & Loss Report\n\n\
         - **Project:** `{}` ({}) — Rev {}\n\
         - **Profile:** `{}`\n\
         - **Classification:** `{}`\n\
         - **Optitex PDS 25 Gate:** `{}`\n\
         - **Curve Tessellation Tolerance:** `{:.2} mm`\n\n\
         | Metric | Exported | Omitted (Rejected) |\n\
         | :--- | ---: | ---: |\n\
         | Pieces | {} | 0 |\n\
         | Sew Boundaries | {} | 0 |\n\
         | Notches | {} | {} |\n\
         | Drill Holes | {} | {} |\n\
         | Internal Lines | {} | {} |\n\
         | Grainlines | {} | {} |\n\
         | Explicit SA Edges | {} | ({} unconfirmed) |\n",
        report.project_id,
        report.project_title,
        report.project_revision,
        report.profile,
        report.export_label.as_str(),
        report.optitex_gate_status,
        report.tessellation_chord_mm,
        report.piece_count,
        report.exported_sew_boundaries,
        report.exported_notches,
        report.omitted_rejected_notches,
        report.exported_drills,
        report.omitted_rejected_drills,
        report.exported_internals,
        report.omitted_rejected_internals,
        report.exported_grainlines,
        report.omitted_rejected_grainlines,
        report.explicit_sa_edges_total,
        report.unconfirmed_sa_edges_total
    );
    if !report.block_name_map.is_empty() {
        md.push_str("\n## Block Name Map\n");
        for (blk, orig) in &report.block_name_map {
            md.push_str(&format!("- `{blk}` ← `{orig}`\n"));
        }
    }
    if !report.warnings.is_empty() {
        md.push_str("\n## Explicit Warnings\n");
        for w in &report.warnings {
            md.push_str(&format!("- {w}\n"));
        }
    }
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writer::export_draft_dxf;
    use scancad_pattern_core::{
        BoundaryRole, ContourPath, EvidenceSource, GrainLine, PatternPiece, PieceSide, WorldPointMm,
    };

    #[test]
    fn generates_qc_report_and_separate_piece_dxfs() {
        let rect = vec![
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 150.0 },
            WorldPointMm { x: 0.0, y: 150.0 },
        ];
        let sew = vec![
            WorldPointMm { x: 10.0, y: 10.0 },
            WorldPointMm { x: 90.0, y: 10.0 },
            WorldPointMm { x: 90.0, y: 140.0 },
            WorldPointMm { x: 10.0, y: 140.0 },
        ];
        let mut p = Project::new("qc_1", "QC Test");
        p.pieces.push(PatternPiece {
            id: "a".into(),
            source_id: None,
            transform_id: None,
            name: "आस्तीन".into(),
            style_code: "T1".into(),
            size: "L".into(),
            quantity: 1,
            material: "COTTON".into(),
            side: PieceSide::SymmetricFull,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Cut,
            raw_contour: rect.clone(),
            cut_boundary: ContourPath::from_polyline(&rect, true),
            sew_boundary: Some(ContourPath::from_polyline(&sew, true)),
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: Some(GrainLine {
                id: "g_rej".into(),
                start: WorldPointMm { x: 50.0, y: 20.0 },
                end: WorldPointMm { x: 50.0, y: 130.0 },
                directed: false,
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Rejected,
            }),
            evidence: EvidenceSource::Synthetic,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Proposed,
        });
        let res = export_draft_dxf(&p, DxfDialect::Astm).expect("export");
        let loss = build_loss_report(&p, &res.report, &res.findings);
        assert_eq!(loss.exported_sew_boundaries, 1);
        assert_eq!(loss.omitted_rejected_grainlines, 1);
        assert_eq!(loss.block_name_map, vec![("PIECE".into(), "आस्तीन".into())]);
        let json = format_qc_report_json(&loss);
        let md = format_qc_report_md(&loss);
        assert!(json.contains("DRAFT_UNCALIBRATED"));
        assert!(json.contains("\"exported_sew_boundaries\": 1"));
        assert!(json.contains("\"PIECE\": \"आस्तीन\""));
        assert!(md.contains("Optitex PDS 25 Gate"));
        assert!(md.contains("Block Name Map"));
        let sep = export_separate_pieces_dxf(&p, DxfDialect::Aama).expect("separate");
        assert_eq!(sep.len(), 1);
        assert!(sep[0].0.ends_with(".dxf"));
    }
}
