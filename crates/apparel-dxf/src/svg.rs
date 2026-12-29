//! Editable true-scale 1:1 mm SVG pattern exporter.
//! Draft labels are emitted strictly in XML metadata/title — never as watermark curves over geometry.

use crate::tessellate::{tessellate_contour_path, DEFAULT_CHORD_TOLERANCE_MM};
use scancad_geometry::bounding_box;
use scancad_pattern_core::{
    classify_export_label, validate_project, BoundaryRole, ExportLabel, FeatureStatus, NotchKind,
    Project, WorldPointMm, DISPLAY_LOCKUP,
};

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn poly_points(pts: &[WorldPointMm], origin_x: f64, max_y: f64, pad: f64) -> String {
    pts.iter()
        .map(|p| format!("{:.3},{:.3}", p.x - origin_x + pad, max_y - p.y + pad))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn export_project_svg(project: &Project) -> Result<(String, ExportLabel), String> {
    if project.pieces.is_empty() {
        return Err("Project has no pieces to export to SVG.".to_string());
    }
    let findings = validate_project(project);
    let label = classify_export_label(project, &findings);

    let mut all_pts = Vec::new();
    for p in &project.pieces {
        all_pts.extend(tessellate_contour_path(
            &p.cut_boundary,
            DEFAULT_CHORD_TOLERANCE_MM,
        ));
        if let Some(sew) = &p.sew_boundary {
            all_pts.extend(tessellate_contour_path(sew, DEFAULT_CHORD_TOLERANCE_MM));
        }
    }
    let (min_x, min_y, max_x, max_y) =
        bounding_box(&all_pts).ok_or_else(|| "Pattern geometry is empty.".to_string())?;
    let pad = 20.0;
    let width_mm = (max_x - min_x + 2.0 * pad).max(120.0);
    let height_mm = (max_y - min_y + 2.0 * pad + 20.0).max(60.0);

    let mut svg = String::new();
    svg.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    svg.push('\n');
    svg.push_str(&format!(
        r#"<!-- {DISPLAY_LOCKUP} | LABEL={} | SCALE=1:1 mm | PROJECT={} -->"#,
        label.as_str(),
        xml_escape(&project.project_id)
    ));
    svg.push('\n');
    svg.push_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width_mm:.3}mm" height="{height_mm:.3}mm" viewBox="0 0 {width_mm:.3} {height_mm:.3}">"#
    ));
    svg.push('\n');
    svg.push_str(&format!(
        "  <title>{} — {} ({})</title>\n",
        xml_escape(DISPLAY_LOCKUP),
        xml_escape(&project.title),
        label.as_str()
    ));

    for piece in &project.pieces {
        let verts = tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM);
        let pid = xml_escape(&piece.name);
        svg.push_str(&format!(
            "  <g id=\"piece_{pid}\" data-size=\"{}\" data-qty=\"{}\">\n",
            xml_escape(&piece.size),
            piece.quantity
        ));
        let stroke = if piece.boundary_role == BoundaryRole::Sew {
            "#C93B2B\" stroke-dasharray=\"3 1.5"
        } else {
            "#0A7B5A"
        };
        svg.push_str(&format!(
            "    <polygon points=\"{}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"0.4\"/>\n",
            poly_points(&verts, min_x, max_y, pad)
        ));
        if piece.boundary_role != BoundaryRole::Sew {
            if let Some(sew) = &piece.sew_boundary {
                let sv = tessellate_contour_path(sew, DEFAULT_CHORD_TOLERANCE_MM);
                let tag = if sew.closed { "polygon" } else { "polyline" };
                svg.push_str(&format!(
                    "    <{tag} data-role=\"sew\" points=\"{}\" fill=\"none\" stroke=\"#C93B2B\" stroke-width=\"0.35\" stroke-dasharray=\"3 1.5\"/>\n",
                    poly_points(&sv, min_x, max_y, pad)
                ));
            }
        }
        for hole in &piece.holes {
            svg.push_str(&format!(
                "    <polygon points=\"{}\" fill=\"none\" stroke=\"#12549C\" stroke-width=\"0.35\"/>\n",
                poly_points(&tessellate_contour_path(hole, DEFAULT_CHORD_TOLERANCE_MM), min_x, max_y, pad)
            ));
        }
        for notch in piece
            .notches
            .iter()
            .filter(|n| n.status != FeatureStatus::Rejected)
        {
            let (nx, ny) = notch.inward_normal;
            let (tx, ty) = (-ny, nx);
            let to_svg = |wx: f64, wy: f64| (wx - min_x + pad, max_y - wy + pad);
            let tip_w = (
                notch.anchor.x + nx * notch.depth_mm,
                notch.anchor.y + ny * notch.depth_mm,
            );
            match notch.kind {
                NotchKind::V if notch.width_mm > 0.0 => {
                    let hw = notch.width_mm * 0.5;
                    let (p1x, p1y) = to_svg(notch.anchor.x - tx * hw, notch.anchor.y - ty * hw);
                    let (tpx, tpy) = to_svg(tip_w.0, tip_w.1);
                    let (p2x, p2y) = to_svg(notch.anchor.x + tx * hw, notch.anchor.y + ty * hw);
                    svg.push_str(&format!(
                        "    <polyline points=\"{p1x:.3},{p1y:.3} {tpx:.3},{tpy:.3} {p2x:.3},{p2y:.3}\" fill=\"none\" stroke=\"#B57400\" stroke-width=\"0.35\"/>\n"
                    ));
                }
                NotchKind::U if notch.width_mm > 0.0 => {
                    let hw = notch.width_mm * 0.5;
                    let (p1x, p1y) = to_svg(notch.anchor.x - tx * hw, notch.anchor.y - ty * hw);
                    let (p2x, p2y) = to_svg(tip_w.0 - tx * hw, tip_w.1 - ty * hw);
                    let (p3x, p3y) = to_svg(tip_w.0 + tx * hw, tip_w.1 + ty * hw);
                    let (p4x, p4y) = to_svg(notch.anchor.x + tx * hw, notch.anchor.y + ty * hw);
                    svg.push_str(&format!(
                        "    <polyline points=\"{p1x:.3},{p1y:.3} {p2x:.3},{p2y:.3} {p3x:.3},{p3y:.3} {p4x:.3},{p4y:.3}\" fill=\"none\" stroke=\"#B57400\" stroke-width=\"0.35\"/>\n"
                    ));
                }
                _ => {
                    let (ax, ay) = to_svg(notch.anchor.x, notch.anchor.y);
                    let (tpx, tpy) = to_svg(tip_w.0, tip_w.1);
                    svg.push_str(&format!(
                        "    <line x1=\"{ax:.3}\" y1=\"{ay:.3}\" x2=\"{tpx:.3}\" y2=\"{tpy:.3}\" stroke=\"#B57400\" stroke-width=\"0.35\"/>\n"
                    ));
                }
            }
        }
        for drill in piece
            .drill_points
            .iter()
            .filter(|d| d.status != FeatureStatus::Rejected)
        {
            let cx = drill.position.x - min_x + pad;
            let cy = max_y - drill.position.y + pad;
            let r = (drill.diameter_mm * 0.5).max(0.5);
            svg.push_str(&format!(
                "    <circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{r:.3}\" fill=\"none\" stroke=\"#B57400\" stroke-width=\"0.35\"/>\n"
            ));
        }
        if let Some(grain) = &piece.grain_line {
            if grain.status != FeatureStatus::Rejected {
                let gx1 = grain.start.x - min_x + pad;
                let gy1 = max_y - grain.start.y + pad;
                let gx2 = grain.end.x - min_x + pad;
                let gy2 = max_y - grain.end.y + pad;
                svg.push_str(&format!(
                    "    <line data-role=\"grain\" x1=\"{gx1:.3}\" y1=\"{gy1:.3}\" x2=\"{gx2:.3}\" y2=\"{gy2:.3}\" stroke=\"#761E98\" stroke-width=\"0.35\"/>\n"
                ));
            }
        }
        for line in piece
            .internal_lines
            .iter()
            .filter(|l| l.status != FeatureStatus::Rejected)
        {
            svg.push_str(&format!(
                "    <polyline points=\"{}\" fill=\"none\" stroke=\"#3366B2\" stroke-width=\"0.3\" stroke-dasharray=\"2 1.5\"/>\n",
                poly_points(&tessellate_contour_path(&line.path, DEFAULT_CHORD_TOLERANCE_MM), min_x, max_y, pad)
            ));
        }
        svg.push_str("  </g>\n");
    }

    // 100.0 mm reference scale verification bar outside geometry bounds
    let bar_y = height_mm - 10.0;
    svg.push_str(&format!(
        "  <line x1=\"{pad:.3}\" y1=\"{bar_y:.3}\" x2=\"{:.3}\" y2=\"{bar_y:.3}\" stroke=\"#000000\" stroke-width=\"0.6\"/>\n",
        pad + 100.0
    ));
    svg.push_str(&format!(
        "  <text x=\"{pad:.3}\" y=\"{:.3}\" font-family=\"monospace\" font-size=\"4\" fill=\"#000000\">100.0 mm scale bar · {}</text>\n",
        bar_y - 2.0,
        label.as_str()
    ));
    svg.push_str("</svg>\n");
    Ok((svg, label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use scancad_pattern_core::{
        ContourPath, EvidenceSource, GrainLine, Notch, PatternPiece, PieceSide,
    };

    #[test]
    fn svg_omits_rejected_grainline_and_emits_sew_boundary_and_v_notch() {
        let cut = [
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 120.0 },
            WorldPointMm { x: 0.0, y: 120.0 },
        ];
        let sew = [
            WorldPointMm { x: -10.0, y: -10.0 },
            WorldPointMm { x: 110.0, y: -10.0 },
            WorldPointMm { x: 110.0, y: 130.0 },
            WorldPointMm { x: -10.0, y: 130.0 },
        ];
        let mut p = Project::new("svg_1", "SVG Parity");
        p.pieces.push(PatternPiece {
            id: "p1".into(),
            source_id: None,
            transform_id: None,
            name: "PANEL".into(),
            style_code: String::new(),
            size: "M".into(),
            quantity: 1,
            material: String::new(),
            side: PieceSide::Unspecified,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Cut,
            raw_contour: cut.to_vec(),
            cut_boundary: ContourPath::from_polyline(&cut, true),
            sew_boundary: Some(ContourPath::from_polyline(&sew, true)),
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: vec![Notch {
                id: "n1".into(),
                kind: NotchKind::V,
                edge_index: 0,
                arc_length_mm: 50.0,
                depth_mm: 5.0,
                width_mm: 6.0,
                anchor: WorldPointMm { x: 50.0, y: 0.0 },
                inward_normal: (0.0, 1.0),
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            drill_points: Vec::new(),
            grain_line: Some(GrainLine {
                id: "g_rej".into(),
                start: WorldPointMm { x: 50.0, y: 10.0 },
                end: WorldPointMm { x: 50.0, y: 110.0 },
                directed: false,
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Rejected,
            }),
            evidence: EvidenceSource::Synthetic,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Proposed,
        });
        let (svg, _) = export_project_svg(&p).expect("svg");
        assert!(svg.contains("data-role=\"sew\""));
        assert!(!svg.contains("data-role=\"grain\""));
        assert!(svg.contains("<polyline points="));
    }
}
