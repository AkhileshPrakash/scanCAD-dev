//! Pure-Rust vector PDF 1.4 exporter supporting full-size single-page AND
//! 1:1 tiled printing (A4, A3, or configurable plotter sheet dimensions) with
//! a 100.0 mm reference scale bar on page 1.

use crate::tessellate::{tessellate_contour_path, DEFAULT_CHORD_TOLERANCE_MM};
use scancad_geometry::bounding_box;
use scancad_pattern_core::{
    classify_export_label, validate_project, BoundaryRole, ExportLabel, FeatureStatus, NotchKind,
    Project, DISPLAY_LOCKUP,
};

const PT_PER_MM: f64 = 72.0 / 25.4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PdfPageMode {
    FullSize {
        margin_mm: f64,
    },
    TiledA4 {
        margin_mm: f64,
    },
    TiledA3 {
        margin_mm: f64,
    },
    TiledCustom {
        width_mm: f64,
        height_mm: f64,
        margin_mm: f64,
    },
}

fn pdf_escape_text(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\\' => "\\\\".to_string(),
            '(' => "\\(".to_string(),
            ')' => "\\)".to_string(),
            c if c.is_ascii() => c.to_string(),
            _ => "?".to_string(),
        })
        .collect()
}

fn build_pdf_document(pages: &[(f64, f64, String)]) -> Vec<u8> {
    // Object layout:
    // 1: Catalog
    // 2: Pages
    // 3: Font (Helvetica)
    // For each page i: (4 + 2*i) = Page, (5 + 2*i) = Contents stream
    let mut objs: Vec<String> = Vec::with_capacity(3 + pages.len() * 2);
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());

    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 4 + i * 2))
        .collect();
    objs.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        pages.len()
    ));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string());

    for (i, (w_mm, h_mm, stream)) in pages.iter().enumerate() {
        let w_pt = w_mm * PT_PER_MM;
        let h_pt = h_mm * PT_PER_MM;
        let content_id = 5 + i * 2;
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w_pt:.2} {h_pt:.2}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
        ));
        objs.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }

    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = Vec::with_capacity(objs.len() + 1);
    offsets.push(0usize);
    for (idx, body) in objs.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", idx + 1).as_bytes());
    }
    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objs.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for off in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

/// Exports project pieces as a true-scale 1:1 PDF 1.4 vector document.
/// Includes a 100.0 mm scale verification bar on page 1 and non-destructive draft labeling.
pub fn export_project_pdf(
    project: &Project,
    mode: PdfPageMode,
) -> Result<(Vec<u8>, usize, ExportLabel), String> {
    if project.pieces.is_empty() {
        return Err("Project contains no pieces to export to PDF.".to_string());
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
    let total_w = (max_x - min_x).max(1.0);
    let total_h = (max_y - min_y).max(1.0);

    let (page_w, page_h, margin, cols, rows) = match mode {
        PdfPageMode::FullSize { margin_mm } => {
            let m = margin_mm.max(15.0);
            (
                (total_w + 2.0 * m).max(140.0),
                (total_h + 2.0 * m + 16.0).max(80.0),
                m,
                1usize,
                1usize,
            )
        }
        PdfPageMode::TiledA4 { margin_mm } => {
            let m = margin_mm.clamp(5.0, 25.0);
            let uw = 210.0 - 2.0 * m;
            let uh = 297.0 - 2.0 * m - 12.0;
            (
                210.0,
                297.0,
                m,
                (total_w / uw).ceil().max(1.0) as usize,
                (total_h / uh).ceil().max(1.0) as usize,
            )
        }
        PdfPageMode::TiledA3 { margin_mm } => {
            let m = margin_mm.clamp(5.0, 25.0);
            let uw = 297.0 - 2.0 * m;
            let uh = 420.0 - 2.0 * m - 12.0;
            (
                297.0,
                420.0,
                m,
                (total_w / uw).ceil().max(1.0) as usize,
                (total_h / uh).ceil().max(1.0) as usize,
            )
        }
        PdfPageMode::TiledCustom {
            width_mm,
            height_mm,
            margin_mm,
        } => {
            if width_mm < 50.0 || height_mm < 50.0 {
                return Err("Custom plotter page must be at least 50x50 mm.".to_string());
            }
            let m = margin_mm.clamp(5.0, 30.0);
            let uw = (width_mm - 2.0 * m).max(20.0);
            let uh = (height_mm - 2.0 * m - 12.0).max(20.0);
            (
                width_mm,
                height_mm,
                m,
                (total_w / uw).ceil().max(1.0) as usize,
                (total_h / uh).ceil().max(1.0) as usize,
            )
        }
    };

    let tile_w = (page_w - 2.0 * margin).max(1.0);
    let tile_h = (page_h - 2.0 * margin - 12.0).max(1.0);
    let mut pages = Vec::new();

    for r in 0..rows {
        for c in 0..cols {
            let ox = min_x + (c as f64) * tile_w;
            let oy = min_y + (r as f64) * tile_h;
            let mut s = String::new();
            // Header text outside cutting geometry
            let header = format!(
                "{DISPLAY_LOCKUP} | {} | Tile R{}C{}/{}x{} | 1:1 mm",
                label.as_str(),
                r + 1,
                c + 1,
                rows,
                cols
            );
            s.push_str("BT /F1 8 Tf ");
            s.push_str(&format!(
                "{:.2} {:.2} Td ({}) Tj ET\n",
                margin * PT_PER_MM,
                (page_h - margin * 0.65) * PT_PER_MM,
                pdf_escape_text(&header)
            ));

            // Crop frame (subtle light grey)
            s.push_str("0.75 G 0.5 w\n");
            s.push_str(&format!(
                "{:.2} {:.2} {:.2} {:.2} re S\n",
                margin * PT_PER_MM,
                margin * PT_PER_MM,
                tile_w * PT_PER_MM,
                tile_h * PT_PER_MM
            ));

            // Clip drawing strictly to tile printable area
            s.push_str("q\n");
            s.push_str(&format!(
                "{:.2} {:.2} {:.2} {:.2} re W n\n",
                margin * PT_PER_MM,
                margin * PT_PER_MM,
                tile_w * PT_PER_MM,
                tile_h * PT_PER_MM
            ));

            let to_pt = |wx: f64, wy: f64| -> (f64, f64) {
                (
                    (wx - ox + margin) * PT_PER_MM,
                    (wy - oy + margin) * PT_PER_MM,
                )
            };

            s.push_str("0 G 0.8 w\n");
            for piece in &project.pieces {
                let verts =
                    tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM);
                if verts.len() >= 2 {
                    let (x0, y0) = to_pt(verts[0].x, verts[0].y);
                    s.push_str(&format!("{x0:.2} {y0:.2} m\n"));
                    for v in verts.iter().skip(1) {
                        let (x, y) = to_pt(v.x, v.y);
                        s.push_str(&format!("{x:.2} {y:.2} l\n"));
                    }
                    if piece.cut_boundary.closed {
                        s.push_str("h\n");
                    }
                    s.push_str("S\n");
                }
                if piece.boundary_role != BoundaryRole::Sew {
                    if let Some(sew) = &piece.sew_boundary {
                        let sv = tessellate_contour_path(sew, DEFAULT_CHORD_TOLERANCE_MM);
                        if sv.len() >= 2 {
                            s.push_str("[4 2] 0 d 0.6 w\n");
                            let (x0, y0) = to_pt(sv[0].x, sv[0].y);
                            s.push_str(&format!("{x0:.2} {y0:.2} m\n"));
                            for v in sv.iter().skip(1) {
                                let (x, y) = to_pt(v.x, v.y);
                                s.push_str(&format!("{x:.2} {y:.2} l\n"));
                            }
                            if sew.closed {
                                s.push_str("h\n");
                            }
                            s.push_str("S [] 0 d 0.8 w\n");
                        }
                    }
                }
                for hole in &piece.holes {
                    let hv = tessellate_contour_path(hole, DEFAULT_CHORD_TOLERANCE_MM);
                    if hv.len() >= 2 {
                        let (x0, y0) = to_pt(hv[0].x, hv[0].y);
                        s.push_str(&format!("{x0:.2} {y0:.2} m\n"));
                        for v in hv.iter().skip(1) {
                            let (x, y) = to_pt(v.x, v.y);
                            s.push_str(&format!("{x:.2} {y:.2} l\n"));
                        }
                        if hole.closed {
                            s.push_str("h\n");
                        }
                        s.push_str("S\n");
                    }
                }
                for notch in piece
                    .notches
                    .iter()
                    .filter(|n| n.status != FeatureStatus::Rejected)
                {
                    let (nx, ny) = notch.inward_normal;
                    let (tx, ty) = (-ny, nx);
                    let tip_x = notch.anchor.x + nx * notch.depth_mm;
                    let tip_y = notch.anchor.y + ny * notch.depth_mm;
                    match notch.kind {
                        NotchKind::V if notch.width_mm > 0.0 => {
                            let hw = notch.width_mm * 0.5;
                            let (p1x, p1y) =
                                to_pt(notch.anchor.x - tx * hw, notch.anchor.y - ty * hw);
                            let (tpx, tpy) = to_pt(tip_x, tip_y);
                            let (p2x, p2y) =
                                to_pt(notch.anchor.x + tx * hw, notch.anchor.y + ty * hw);
                            s.push_str(&format!(
                                "{p1x:.2} {p1y:.2} m {tpx:.2} {tpy:.2} l {p2x:.2} {p2y:.2} l S\n"
                            ));
                        }
                        NotchKind::U if notch.width_mm > 0.0 => {
                            let hw = notch.width_mm * 0.5;
                            let (p1x, p1y) =
                                to_pt(notch.anchor.x - tx * hw, notch.anchor.y - ty * hw);
                            let (p2x, p2y) = to_pt(tip_x - tx * hw, tip_y - ty * hw);
                            let (p3x, p3y) = to_pt(tip_x + tx * hw, tip_y + ty * hw);
                            let (p4x, p4y) =
                                to_pt(notch.anchor.x + tx * hw, notch.anchor.y + ty * hw);
                            s.push_str(&format!(
                                "{p1x:.2} {p1y:.2} m {p2x:.2} {p2y:.2} l {p3x:.2} {p3y:.2} l {p4x:.2} {p4y:.2} l S\n"
                            ));
                        }
                        _ => {
                            let (x0, y0) = to_pt(notch.anchor.x, notch.anchor.y);
                            let (x1, y1) = to_pt(tip_x, tip_y);
                            s.push_str(&format!("{x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S\n"));
                        }
                    }
                }
                for drill in piece
                    .drill_points
                    .iter()
                    .filter(|d| d.status != FeatureStatus::Rejected)
                {
                    let r_mm = (drill.diameter_mm * 0.5).max(0.5);
                    let segs = 12usize;
                    for i in 0..segs {
                        let a = 2.0 * std::f64::consts::PI * (i as f64) / (segs as f64);
                        let (x, y) = to_pt(
                            drill.position.x + r_mm * a.cos(),
                            drill.position.y + r_mm * a.sin(),
                        );
                        if i == 0 {
                            s.push_str(&format!("{x:.2} {y:.2} m "));
                        } else {
                            s.push_str(&format!("{x:.2} {y:.2} l "));
                        }
                    }
                    s.push_str("h S\n");
                }
                for il in piece
                    .internal_lines
                    .iter()
                    .filter(|l| l.status != FeatureStatus::Rejected)
                {
                    let iv = tessellate_contour_path(&il.path, DEFAULT_CHORD_TOLERANCE_MM);
                    if iv.len() >= 2 {
                        s.push_str("[2 1.5] 0 d 0.5 w\n");
                        let (x0, y0) = to_pt(iv[0].x, iv[0].y);
                        s.push_str(&format!("{x0:.2} {y0:.2} m\n"));
                        for v in iv.iter().skip(1) {
                            let (x, y) = to_pt(v.x, v.y);
                            s.push_str(&format!("{x:.2} {y:.2} l\n"));
                        }
                        if il.path.closed {
                            s.push_str("h\n");
                        }
                        s.push_str("S [] 0 d 0.8 w\n");
                    }
                }
                if let Some(g) = &piece.grain_line {
                    if g.status != FeatureStatus::Rejected {
                        let (x0, y0) = to_pt(g.start.x, g.start.y);
                        let (x1, y1) = to_pt(g.end.x, g.end.y);
                        s.push_str(&format!("{x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S\n"));
                    }
                }
            }
            s.push_str("Q\n");

            // 100.0 mm reference scale verification bar on page 1
            if r == 0 && c == 0 {
                let bx = margin * PT_PER_MM;
                let by = (margin * 0.45) * PT_PER_MM;
                let bw = 100.0 * PT_PER_MM;
                s.push_str("0 G 1.2 w\n");
                s.push_str(&format!("{bx:.2} {by:.2} m {:.2} {by:.2} l S\n", bx + bw));
                s.push_str("BT /F1 7 Tf ");
                s.push_str(&format!(
                    "{bx:.2} {:.2} Td (100.0 mm reference scale bar - print at 100% actual size) Tj ET\n",
                    by + 3.0
                ));
            }
            pages.push((page_w, page_h, s));
        }
    }

    let count = pages.len();
    Ok((build_pdf_document(&pages), count, label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use scancad_pattern_core::*;

    #[test]
    fn generates_valid_pdf_header_and_tiled_pages() {
        let pts = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(300.0, 0.0).expect("ok"),
            WorldPointMm::new(300.0, 400.0).expect("ok"),
            WorldPointMm::new(0.0, 400.0).expect("ok"),
        ];
        let mut prj = Project::new("pdf_t", "PDF Test");
        prj.pieces.push(PatternPiece {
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
            raw_contour: pts.to_vec(),
            cut_boundary: ContourPath::from_polyline(&pts, true),
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: None,
            evidence: EvidenceSource::Synthetic,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Proposed,
        });
        let (bytes, pages, label) =
            export_project_pdf(&prj, PdfPageMode::TiledA4 { margin_mm: 10.0 }).expect("pdf");
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(pages >= 4);
        assert_eq!(label, ExportLabel::DraftUncalibrated);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("100.0 mm reference scale bar"));
        assert!(text.contains("DRAFT_UNCALIBRATED"));
    }

    #[test]
    fn pdf_emits_sew_drill_internal_and_filters_rejected_grain() {
        let pts = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 100.0).expect("ok"),
            WorldPointMm::new(0.0, 100.0).expect("ok"),
        ];
        let sew = [
            WorldPointMm::new(10.0, 10.0).expect("ok"),
            WorldPointMm::new(90.0, 10.0).expect("ok"),
            WorldPointMm::new(90.0, 90.0).expect("ok"),
            WorldPointMm::new(10.0, 90.0).expect("ok"),
        ];
        let mut prj = Project::new("pdf_p", "PDF Parity");
        prj.pieces.push(PatternPiece {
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
            raw_contour: pts.to_vec(),
            cut_boundary: ContourPath::from_polyline(&pts, true),
            sew_boundary: Some(ContourPath::from_polyline(&sew, true)),
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: vec![InternalLine {
                id: "il1".into(),
                label: "MARK".into(),
                role: InternalRole::Internal,
                path: ContourPath::from_polyline(
                    &[
                        WorldPointMm::new(20.0, 50.0).expect("ok"),
                        WorldPointMm::new(80.0, 50.0).expect("ok"),
                    ],
                    false,
                ),
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            notches: Vec::new(),
            drill_points: vec![DrillPoint {
                id: "d1".into(),
                label: "D1".into(),
                position: WorldPointMm::new(50.0, 50.0).expect("ok"),
                diameter_mm: 4.0,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            grain_line: Some(GrainLine {
                id: "g_rej".into(),
                start: WorldPointMm::new(33.3, 12.3).expect("ok"),
                end: WorldPointMm::new(33.3, 87.6).expect("ok"),
                directed: false,
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Rejected,
            }),
            evidence: EvidenceSource::Synthetic,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Proposed,
        });
        let (bytes, pages, _) =
            export_project_pdf(&prj, PdfPageMode::FullSize { margin_mm: 15.0 }).expect("pdf");
        assert_eq!(pages, 1);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("[4 2] 0 d"), "missing dashed sew boundary");
        assert!(text.contains("[2 1.5] 0 d"), "missing dashed internal line");
        assert!(text.contains("h S\n"), "missing drill polygon");
        // Rejected grainline x = (33.3 + 15) * 72 / 25.4 = 136.91 pt
        assert!(
            !text.contains("136.91 "),
            "rejected grainline leaked into PDF"
        );
    }
}
