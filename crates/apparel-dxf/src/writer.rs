use std::collections::HashSet;

use scancad_geometry::{bounding_box, is_ccw};
use scancad_pattern_core::{
    BoundaryRole, DISPLAY_LOCKUP, ExportDisposition, ExportReport, FeatureStatus, NotchKind,
    Project, Severity, ValidationFinding, WorldPointMm,
};

use crate::{aama, astm, validation::validate_for_dialect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DxfDialect {
    Aama,
    Astmm,
    Generic,
}

impl DxfDialect {
    pub fn as_str(self) -> &'static str {
        match self {
            DxfDialect::Aama => "AAMA",
            DxfDialect::Astm => "ASTM",
            DxfDialect::Generic => "GENERIC",
        }
    }

    pub fn profile_id(self) -> &'static str {
        match self {
            DxfDialect::Aama => aama::PROFILE_ID,
            DxfDialect::Astm => astm::PROFILE_ID,
            DxfDialect::Generic => "GENERIC-R12-DRAFT-1",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DxfExportResult {
    pub dxf_ascii: String,
    pub report: ExportReport,
    pub findings: Vec<ValidationFinding>,
}

pub fn sanitize_dxf_name(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        let up = ch.to_ascii_uppercase();
        if up.is_ascii_alphanumeric() || up == '-' || up == '_' {
            out.push(up);
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "PIECE".to_string()
    } else {
        trimmed
    }
}

fn pair(out: &mut String, code: i32, val: &str) {
    out.push_str(&format!("{code}\n{val}\n"));
}

fn write_line(out: &mut String, layer: &str, a: WorldPointMm, b: WorldPointMm) {
    pair(out, 0, "LINE");
    pair(out, 8, layer);
    pair(out, 10, &format!("{:.4}", a.x));
    pair(out, 20, &format!("{:.4}", a.y));
    pair(out, 30, "0.0000");
    pair(out, 11, &format!("{:.4}", b.x));
    pair(out, 21, &format!("{:.4}", b.y));
    pair(out, 31, "0.0000");
}

fn write_circle(out: &mut String, layer: &str, center: WorldPointMm, radius: f64) {
    pair(out, 0, "CIRCLE");
    pair(out, 8, layer);
    pair(out, 10, &format!("{:.4}", center.x));
    pair(out, 20, &format!("{:.4}", center.y));
    pair(out, 30, "0.0000");
    pair(out, 40, &format!("{radius:.4}"));
}

fn write_polyline(out: &mut String, layer: &str, pts: &[WorldPointMm], closed: bool) {
    pair(out, 0, "POLYLINE");
    pair(out, 8, layer);
    pair(out, 66, "1");
    pair(out, 70, if closed { "1" } else { "0" });
    pair(out, 10, "0.0000");
    pair(out, 20, "0.0000");
    pair(out, 30, "0.0000");
    for p in pts {
        pair(out, 0, "VERTEX");
        pair(out, 8, layer);
        pair(out, 10, &format!("{:.4}", p.x));
        pair(out, 20, &format!("{:.4}", p.y));
        pair(out, 30, "0.0000");
    }
    pair(out, 0, "SEQEND");
    pair(out, 8, layer);
}

fn write_text(out: &mut String, layer: &str, pos: WorldPointMm, height: f64, text: &str) {
    pair(out, 0, "TEXT");
    pair(out, 8, layer);
    pair(out, 10, &format!("{:.4}", pos.x));
    pair(out, 20, &format!("{:.4}", pos.y));
    pair(out, 30, "0.0000");
    pair(out, 40, &format!("{height:.4}"));
    pair(out, 1, text);
}

pub fn export_draft_dxf(project: &Project, dialect: DxfDialect) -> Result<DxfExportResult, String> {
    let findings = validate_for_dialect(project, dialect);
    if findings.iter().any(|f| f.severity == Severity::Error) {
        return Err("Export blocked due to validation errors. Resolve errors before exporting.".to_string());
    }

    let (cut_l, sew_l, notch_l, grain_l, int_l, drill_l, text_l) = match dialect {
        DxfDialect::Generic => (
            "CUT_BOUNDARY",
            "SEW_LINE",
            "NOTCH",
            "GRAINLINE",
            "INTERNAL",
            "DRILL",
            "ANNOTATION",
        ),
        DxfDialect::Aama => (
            aama::LAYER_CUT,
            aama::LAYER_SEW,
            aama::LAYER_NOTCH,
            aama::LAYER_GRAIN,
            aama::LAYER_INTERNAL,
            aama::LAYER_DRILL,
            aama::LAYER_TEXT,
        ),
        DxfDialect::Astm => (
            astm::LAYER_CUT,
            astm::LAYER_SEW,
            astm::LAYER_NOTCH,
            astm::LAYER_GRAIN,
            astm::LAYER_INTERNAL,
            astm::LAYER_DRILL,
            astm::LAYER_TEXT,
        ),
    };

    let mut dxf = String::new();
    pair(
        &mut dxf,
        999,
        &format!("{DISPLAY_LOCKUP} - DRAFT {} R12 ASCII (UNVERIFIED IN OPTITEX)", dialect.as_str()),
    );
    pair(&mut dxf, 999, &format!("PROJECT={} REV={} UNITS=MM SCALE=1:1", project.project_id, project.revision));

    // HEADER
    pair(&mut dxf, 0, "SECTION");
    pair(&mut dxf, 2, "HEADER");
    pair(&mut dxf, 9, "$ACADVER");
    pair(&mut dxf, 1, "AC1009");
    pair(&mut dxf, 9, "$INSUNITS");
    pair(&mut dxf, 70, "4");
    pair(&mut dxf, 9, "$MEASUREMENT");
    pair(&mut dxf, 70, "1");
    pair(&mut dxf, 0, "ENDSEC");

    // TABLES
    pair(&mut dxf, 0, "SECTION");
    pair(&mut dxf, 2, "TABLES");
    pair(&mut dxf, 0, "TABLE");
    pair(&mut dxf, 2, "LAYER");
    let layers = ["0", cut_l, sew_l, notch_l, grain_l, int_l, drill_l, text_l];
    pair(&mut dxf, 70, &layers.len().to_string());
    for l in layers {
        pair(&mut dxf, 0, "LAYER");
        pair(&mut dxf, 2, l);
        pair(&mut dxf, 70, "0");
        pair(&mut dxf, 62, "7");
        pair(&mut dxf, 6, "CONTINUOUS");
    }
    pair(&mut dxf, 0, "ENDTAB");
    pair(&mut dxf, 0, "ENDSEC");

    // BLOCKS
    pair(&mut dxf, 0, "SECTION");
    pair(&mut dxf, 2, "BLOCKS");

    let mut used = HashSet::new();
    let mut insertions: Vec<(String, WorldPointMm)> = Vec::new();
    let mut notch_count = 0usize;
    let mut drill_count = 0usize;
    let mut grain_count = 0usize;
    let mut internal_count = 0usize;

    for piece in &project.pieces {
        let base = sanitize_dxf_name(&piece.name);
        let mut blk = base.clone();
        let mut n = 2u32;
        while !used.insert(blk.clone()) {
            blk = format!("{base}_{n}");
            n += 1;
        }

        let verts = piece.cut_boundary.vertices();
        let (min_x, min_y, max_x, max_y) = bounding_box(&verts).unwrap_or((0.0, 0.0, 0.0, 0.0));
        let origin = WorldPointMm::new(min_x, min_y).unwrap_or(WorldPointMm { x: 0.0, y: 0.0 });
        insertions.push((blk.clone(), origin));

        let local = |p: WorldPointMm| WorldPointMm {
            x: p.x - origin.x,
            y: p.y - origin.y,
        };

        pair(&mut dxf, 0, "BLOCK");
        pair(&mut dxf, 8, "0");
        pair(&mut dxf, 2, &blk);
        pair(&mut dxf, 70, "0");
        pair(&mut dxf, 10, "0.0000");
        pair(&mut dxf, 20, "0.0000");
        pair(&mut dxf, 30, "0.0000");

        let mut ordered: Vec<WorldPointMm> = verts.iter().copied().map(local).collect();
        if !is_ccw(&verts) {
            ordered.reverse();
        }
        let boundary_layer = if piece.boundary_role == BoundaryRole::Sew {
            sew_l
        } else {
            cut_l
        };
        write_polyline(&mut dxf, boundary_layer, &ordered, piece.cut_boundary.closed);

        for notch in piece.notches.iter().filter(|n| n.status != FeatureStatus::Rejected) {
            notch_count += 1;
            let a = local(notch.anchor);
            let (nx, ny) = notch.inward_normal;
            let tip = WorldPointMm {
                x: a.x + nx * notch.depth_mm,
                y: a.y + ny * notch.depth_mm,
            };
            let (tx, ty) = (-ny, nx);
            match notch.kind {
                NotchKind::V if notch.width_mm > 0.0 => {
                    let hw = notch.width_mm * 0.5;
                    let p1 = WorldPointMm { x: a.x - tx * hw, y: a.y - ty * hw };
                    let p2 = WorldPointMm { x: a.x + tx * hw, y: a.y + ty * hw };
                    write_line(&mut dxf, notch_l, p1, tip);
                    write_line(&mut dxf, notch_l, tip, p2);
                }
                NotchKind::U if notch.width_mm > 0.0 => {
                    let hw = notch.width_mm * 0.5;
                    let p1 = WorldPointMm { x: a.x - tx * hw, y: a.y - ty * hw };
                    let p2 = WorldPointMm { x: tip.x - tx * hw, y: tip.y - ty * hw };
                    let p3 = WorldPointMm { x: tip.x + tx * hw, y: tip.y + ty * hw };
                    let p4 = WorldPointMm { x: a.x + tx * hw, y: a.y + ty * hw };
                    write_polyline(&mut dxf, notch_l, &[p1, p2, p3, p4], false);
                }
                _ => write_line(&mut dxf, notch_l, a, tip),
            }
        }

        for drill in piece.drill_points.iter().filter(|d| d.status != FeatureStatus::Rejected) {
            drill_count += 1;
            write_circle(&mut dxf, drill_l, local(drill.position), (drill.diameter_mm * 0.5).max(0.5));
        }

        if let Some(grain) = &piece.grain_line {
            if grain.status != FeatureStatus::Rejected {
                grain_count += 1;
                write_line(&mut dxf, grain_l, local(grain.start), local(grain.end));
            }
        }

        for line in piece.internal_lines.iter().filter(|l| l.status != FeatureStatus::Rejected) {
            internal_count += 1;
            let pts: Vec<WorldPointMm> = line.path.vertices().into_iter().map(local).collect();
            write_polyline(&mut dxf, int_l, &pts, line.path.closed);
        }

        let label_pos = WorldPointMm {
            x: (max_x - min_x) * 0.1,
            y: (max_y - min_y) * 0.5,
        };
        write_text(
            &mut dxf,
            text_l,
            label_pos,
            5.0,
            &format!("PIECE={blk} QTY={}{}", piece.quantity, if piece.on_fold { " ON_FOLD" } else { "" }),
        );

        pair(&mut dxf, 0, "ENDBLK");
    }
    pair(&mut dxf, 0, "ENDSEC");

    // ENTITIES
    pair(&mut dxf, 0, "SECTION");
    pair(&mut dxf, 2, "ENTITIES");
    for (blk, origin) in insertions {
        pair(&mut dxf, 0, "INSERT");
        pair(&mut dxf, 8, "0");
        pair(&mut dxf, 2, &blk);
        pair(&mut dxf, 10, &format!("{:.4}", origin.x));
        pair(&mut dxf, 20, &format!("{:.4}", origin.y));
        pair(&mut dxf, 30, "0.0000");
        pair(&mut dxf, 41, "1.0000");
        pair(&mut dxf, 42, "1.0000");
        pair(&mut dxf, 43, "1.0000");
        pair(&mut dxf, 50, "0.0000");
    }
    pair(&mut dxf, 0, "ENDSEC");
    pair(&mut dxf, 0, "EOF");

    let warnings: Vec<String> = findings
        .iter()
        .filter(|f| f.severity != Severity::Info)
        .map(|f| format!("[{}] {}", f.code, f.message))
        .collect();

    Ok(DxfExportResult {
        dxf_ascii: dxf,
        report: ExportReport {
            profile: dialect.profile_id().to_string(),
            units: "mm".to_string(),
            project_id: project.project_id.clone(),
            project_revision: project.revision,
            piece_count: project.pieces.len(),
            notch_count,
            drill_count,
            grain_count,
            internal_count,
            tessellation_chord_mm: 0.25,
            disposition: ExportDisposition::Draft,
            warnings,
        },
        findings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use scancad_pattern_core::{ContourPath, EvidenceSource, PatternPiece};

    #[test]
    fn exports_100x200_reference_rect_draft() {
        let pts = vec![
            WorldPointMm::new(0.0, 0.0).unwrap(),
            WorldPointMm::new(100.0, 0.0).unwrap(),
            WorldPointMm::new(100.0, 200.0).unwrap(),
            WorldPointMm::new(0.0, 200.0).unwrap(),
        ];
        let mut prj = Project::new("prj_test", "Unit Test");
        prj.pieces.push(PatternPiece {
            id: "pc1".into(),
            source_id: None,
            transform_id: None,
            name: "REF_RECT_100x200".into(),
            size: "TEST".into(),
            quantity: 1,
            material: "".into(),
            on_fold: false,
            boundary_role: BoundaryRole::Cut,
            raw_contour: pts.clone(),
            cut_boundary: ContourPath::from_polyline(&pts, true),
            sew_boundary: None,
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: None,
            evidence: EvidenceSource::Synthetic,
            provenance_note: "Synthetic unit test".into(),
            review_state: FeatureStatus::Proposed,
        });
        let res = export_draft_dxf(&prj, DxfDialect::Aama).expect("draft export");
        assert!(res.dxf_ascii.contains("BLOCK"));
        assert!(res.dxf_ascii.contains("INSERT"));
        assert!(res.dxf_ascii.contains("100.0000"));
        assert!(res.dxf_ascii.contains("200.0000"));
        assert_eq!(res.report.disposition, ExportDisposition::Draft);
    }
}
