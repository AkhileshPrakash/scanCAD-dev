//! End-to-end integration test covering a curved pattern piece across DXF-AAMA, DXF-ASTM,
//! Generic DXF, 1:1 SVG, full/tiled PDF, CSV, PNG, and QC loss report generation.

use scancad_apparel_dxf::{
    audit_dxf_ascii, build_loss_report, export_draft_dxf, export_project_csv, export_project_pdf,
    export_project_png, export_project_svg, export_separate_pieces_dxf, format_qc_report_json,
    format_qc_report_md, DxfDialect, PdfPageMode,
};
use scancad_pattern_core::{
    BoundaryRole, ContourPath, DrillPoint, EvidenceSource, ExportLabel, FeatureStatus, GrainLine,
    Notch, NotchKind, PatternPiece, PieceSide, Project, Segment, WorldPointMm,
};

fn build_curved_bodice_project() -> Project {
    let mut prj = Project::new("int_curved_01", "Curved Bodice Integration");
    prj.pieces.push(PatternPiece {
        id: "bodice_front".into(),
        source_id: None,
        transform_id: None,
        name: "Bodice Front".into(),
        style_code: "BL-101".into(),
        size: "M".into(),
        quantity: 1,
        material: "POPLIN".into(),
        side: PieceSide::SymmetricFull,
        on_fold: false,
        fold_edge_index: None,
        boundary_role: BoundaryRole::Cut,
        raw_contour: vec![
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 200.0, y: 0.0 },
            WorldPointMm { x: 200.0, y: 260.0 },
            WorldPointMm { x: 0.0, y: 260.0 },
        ],
        cut_boundary: ContourPath {
            closed: true,
            segments: vec![
                Segment::Line {
                    id: "hem".into(),
                    start: WorldPointMm { x: 0.0, y: 0.0 },
                    end: WorldPointMm { x: 200.0, y: 0.0 },
                },
                Segment::Line {
                    id: "side".into(),
                    start: WorldPointMm { x: 200.0, y: 0.0 },
                    end: WorldPointMm { x: 200.0, y: 200.0 },
                },
                Segment::Cubic {
                    id: "armhole".into(),
                    start: WorldPointMm { x: 200.0, y: 200.0 },
                    c1: WorldPointMm { x: 140.0, y: 205.0 },
                    c2: WorldPointMm { x: 120.0, y: 260.0 },
                    end: WorldPointMm { x: 110.0, y: 280.0 },
                },
                Segment::Line {
                    id: "shoulder".into(),
                    start: WorldPointMm { x: 110.0, y: 280.0 },
                    end: WorldPointMm { x: 0.0, y: 260.0 },
                },
                Segment::Line {
                    id: "cf".into(),
                    start: WorldPointMm { x: 0.0, y: 260.0 },
                    end: WorldPointMm { x: 0.0, y: 0.0 },
                },
            ],
        },
        sew_boundary: None,
        edge_seam_allowances: Vec::new(),
        holes: Vec::new(),
        internal_lines: Vec::new(),
        notches: vec![Notch {
            id: "n1".into(),
            kind: NotchKind::V,
            edge_index: 1,
            arc_length_mm: 100.0,
            depth_mm: 4.0,
            width_mm: 3.0,
            anchor: WorldPointMm { x: 200.0, y: 100.0 },
            inward_normal: (-1.0, 0.0),
            source: EvidenceSource::Manual,
            status: FeatureStatus::Confirmed,
        }],
        drill_points: vec![DrillPoint {
            id: "d1".into(),
            label: "Dart Apex".into(),
            position: WorldPointMm { x: 90.0, y: 120.0 },
            diameter_mm: 2.5,
            source: EvidenceSource::Manual,
            status: FeatureStatus::Confirmed,
        }],
        grain_line: Some(GrainLine {
            id: "g1".into(),
            start: WorldPointMm { x: 40.0, y: 30.0 },
            end: WorldPointMm { x: 40.0, y: 200.0 },
            directed: true,
            source: EvidenceSource::Manual,
            status: FeatureStatus::Confirmed,
        }),
        evidence: EvidenceSource::Manual,
        provenance_note: "Integration test".into(),
        operator_notes: String::new(),
        review_state: FeatureStatus::Proposed,
    });
    prj
}

#[test]
fn end_to_end_all_export_formats_and_qc_report() {
    let prj = build_curved_bodice_project();

    for dialect in [DxfDialect::Aama, DxfDialect::Astm, DxfDialect::Generic] {
        let res = export_draft_dxf(&prj, dialect).expect("dxf export");
        assert!(res.dxf_ascii.contains("EOF"));
        assert!(res.dxf_ascii.contains("DRAFT_UNCALIBRATED"));
        assert_eq!(res.report.export_label, ExportLabel::DraftUncalibrated);
        assert_eq!(res.report.notch_count, 1);
        assert_eq!(res.report.drill_count, 1);
        assert_eq!(res.report.grain_count, 1);
        let audit = audit_dxf_ascii(&res.dxf_ascii, Some(dialect));
        assert!(audit.valid, "{}: {:?}", dialect.as_str(), audit.errors);
        assert_eq!(audit.insunits, Some(4));
        assert_eq!(audit.blocks.len(), 1);
        assert_eq!(audit.inserts.len(), 1);

        let qc = build_loss_report(&prj, &res.report, &res.findings);
        assert!(format_qc_report_json(&qc).contains("DRAFT_UNCALIBRATED"));
        assert!(format_qc_report_md(&qc).contains("Notches"));
    }

    let separate = export_separate_pieces_dxf(&prj, DxfDialect::Aama).expect("separate");
    assert_eq!(separate.len(), 1);

    let (svg, svg_lbl) = export_project_svg(&prj).expect("svg");
    assert!(svg.contains("<svg"));
    assert!(svg.contains("100.0 mm scale bar"));
    assert_eq!(svg_lbl, ExportLabel::DraftUncalibrated);

    let (pdf, pages, pdf_lbl) =
        export_project_pdf(&prj, PdfPageMode::TiledA4 { margin_mm: 10.0 }).expect("pdf");
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(pages >= 2);
    assert_eq!(pdf_lbl, ExportLabel::DraftUncalibrated);

    let csv = export_project_csv(&prj);
    assert!(csv.contains("Bodice Front"));

    let png = export_project_png(&prj, 512, 512, true).expect("png");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
}
