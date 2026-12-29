use scancad_pattern_core::{
    BoundaryRole, ContourPath, EvidenceSource, FeatureStatus, GrainLine, Notch, NotchKind,
    PatternPiece, Project, WorkflowState, WorldPointMm,
};

/// Creates an explicitly labelled synthetic reference project (`100x200 mm` rectangle
/// plus notch and grainline) for P0/P1 CLI and Optitex PDS 25 early smoke tests.
pub fn build_synthetic_demo_project() -> Project {
    let pts = vec![
        WorldPointMm::new(0.0, 0.0).expect("finite"),
        WorldPointMm::new(100.0, 0.0).expect("finite"),
        WorldPointMm::new(100.0, 200.0).expect("finite"),
        WorldPointMm::new(0.0, 200.0).expect("finite"),
    ];
    let mut project = Project::new("prj_synth_p0", "Synthetic Reference 100x200");
    project.workflow_state = WorkflowState::Editing;
    project.pieces.push(PatternPiece {
        id: "pc_ref_100x200".to_string(),
        source_id: None,
        transform_id: None,
        name: "REF_RECT_100x200".to_string(),
        style_code: "REF-P1".to_string(),
        size: "TEST".to_string(),
        quantity: 1,
        material: "Synthetic Calibration".to_string(),
        side: scancad_pattern_core::PieceSide::Unspecified,
        on_fold: false,
        fold_edge_index: None,
        boundary_role: BoundaryRole::Cut,
        raw_contour: pts.clone(),
        cut_boundary: ContourPath::from_polyline(&pts, true),
        sew_boundary: None,
        edge_seam_allowances: Vec::new(),
        holes: Vec::new(),
        internal_lines: Vec::new(),
        notches: vec![Notch {
            id: "ntc_1".to_string(),
            kind: NotchKind::V,
            edge_index: 0,
            arc_length_mm: 50.0,
            depth_mm: 6.0,
            width_mm: 6.0,
            anchor: WorldPointMm::new(50.0, 0.0).expect("finite"),
            inward_normal: (0.0, 1.0),
            source: EvidenceSource::Synthetic,
            status: FeatureStatus::Confirmed,
        }],
        drill_points: Vec::new(),
        grain_line: Some(GrainLine {
            id: "grn_1".to_string(),
            start: WorldPointMm::new(25.0, 40.0).expect("finite"),
            end: WorldPointMm::new(25.0, 160.0).expect("finite"),
            directed: true,
            source: EvidenceSource::Synthetic,
            status: FeatureStatus::Confirmed,
        }),
        evidence: EvidenceSource::Synthetic,
        provenance_note: "Synthetic gold reference fixture (NOT a digitized physical pattern)."
            .to_string(),
        operator_notes: "Early P1 Optitex PDS 25 reference check sample.".to_string(),
        review_state: FeatureStatus::Proposed,
    });
    project
}
