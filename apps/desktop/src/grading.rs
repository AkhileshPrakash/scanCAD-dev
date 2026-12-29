//! Explicit garment size-grading workspace state & multi-size generator for **scanCAD by Nexvora**.
//!
//! Safety invariant: scanCAD **NEVER** invents or guesses garment grading rules.
//! Every horizontal (`dx`) and vertical (`dy`) increment must be explicitly entered
//! by the pattern maker in `mm`, `cm`, or `in` (decimal) relative to the base size.

use scancad_geometry::{
    apply_grade_spec, evaluate_piece_qc, GradePointRule, PieceQcReport, SizeGradeSpec,
};
use scancad_pattern_core::{ContourPath, DisplayUnit, PatternPiece, Segment, WorldPointMm};

#[derive(Debug, Clone)]
pub struct GradedSizeEntry {
    pub size_name: String,
    pub visible: bool,
    pub color_rgb: [u8; 3],
    pub piece: PatternPiece,
    pub qc: PieceQcReport,
}

#[derive(Debug, Clone)]
pub struct GradingRuleRow {
    pub vertex_index: usize,
    pub label: String,
    pub dx_input: String,
    pub dy_input: String,
}

#[derive(Debug, Clone)]
pub struct GradingWorkspaceState {
    pub base_size_name: String,
    pub target_sizes_input: String,
    pub input_unit: DisplayUnit,
    pub selected_target_size: String,
    /// Explicit per-vertex step increments per size step (`dx_mm`, `dy_mm`).
    /// Starts at `"0.0"` — NEVER auto-populated with assumed apparel rules.
    pub rule_rows: Vec<GradingRuleRow>,
    pub generated_sizes: Vec<GradedSizeEntry>,
    pub export_dir: String,
    pub status_message: String,
}

impl Default for GradingWorkspaceState {
    fn default() -> Self {
        Self {
            base_size_name: "M".to_string(),
            target_sizes_input: "S, M, L".to_string(),
            input_unit: DisplayUnit::Mm,
            selected_target_size: "L".to_string(),
            rule_rows: Vec::new(),
            generated_sizes: Vec::new(),
            export_dir: "scancad_graded_exports".to_string(),
            status_message: "Enter explicit per-point dx/dy grading increments (never auto-invented), then click Generate Size Set.".to_string(),
        }
    }
}

pub fn unit_to_mm(val: f64, unit: DisplayUnit) -> f64 {
    match unit {
        DisplayUnit::Mm => val,
        DisplayUnit::Cm => val * 10.0,
        DisplayUnit::Inch => val * 25.4,
    }
}

pub fn mm_to_unit(mm: f64, unit: DisplayUnit) -> f64 {
    match unit {
        DisplayUnit::Mm => mm,
        DisplayUnit::Cm => mm / 10.0,
        DisplayUnit::Inch => mm / 25.4,
    }
}

pub fn unit_suffix(unit: DisplayUnit) -> &'static str {
    match unit {
        DisplayUnit::Mm => "mm",
        DisplayUnit::Cm => "cm",
        DisplayUnit::Inch => "in",
    }
}

/// Extracts ordered anchor vertices from a `ContourPath` (one per segment start).
pub fn extract_anchor_vertices(path: &ContourPath) -> Vec<WorldPointMm> {
    let mut pts = Vec::with_capacity(path.segments.len() + 1);
    for seg in &path.segments {
        match seg {
            Segment::Line { start, .. } | Segment::Cubic { start, .. } => pts.push(*start),
        }
    }
    if !path.closed {
        if let Some(last) = path.segments.last() {
            match last {
                Segment::Line { end, .. } | Segment::Cubic { end, .. } => pts.push(*end),
            }
        }
    }
    pts
}

/// Rebuilds a `PatternPiece` from explicit per-vertex grade rules while preserving
/// cubic Bézier curves (handles shift by start/end deltas), notches, drills, internal
/// lines, and grainline without mutating the base piece.
pub fn grade_pattern_piece(
    base: &PatternPiece,
    spec: &SizeGradeSpec,
) -> Result<PatternPiece, String> {
    let base_verts = extract_anchor_vertices(&base.cut_boundary);
    if base_verts.is_empty() {
        return Err("Base piece has no contour vertices to grade.".to_string());
    }
    let graded_verts = apply_grade_spec(&base_verts, spec)?;
    let deltas: Vec<(f64, f64)> = base_verts
        .iter()
        .zip(graded_verts.iter())
        .map(|(b, g)| (g.x - b.x, g.y - b.y))
        .collect();

    let n = base.cut_boundary.segments.len();
    let mut new_segs = Vec::with_capacity(n);
    for (i, seg) in base.cut_boundary.segments.iter().enumerate() {
        let (dx0, dy0) = deltas[i];
        let end_idx = if base.cut_boundary.closed {
            (i + 1) % n
        } else {
            (i + 1).min(deltas.len() - 1)
        };
        let (dx1, dy1) = deltas[end_idx];
        match seg {
            Segment::Line { id, start, end } => {
                new_segs.push(Segment::Line {
                    id: id.clone(),
                    start: WorldPointMm {
                        x: start.x + dx0,
                        y: start.y + dy0,
                    },
                    end: WorldPointMm {
                        x: end.x + dx1,
                        y: end.y + dy1,
                    },
                });
            }
            Segment::Cubic {
                id,
                start,
                c1,
                c2,
                end,
            } => {
                // Move each Bézier control handle with its adjacent endpoint to preserve tangents.
                new_segs.push(Segment::Cubic {
                    id: id.clone(),
                    start: WorldPointMm {
                        x: start.x + dx0,
                        y: start.y + dy0,
                    },
                    c1: WorldPointMm {
                        x: c1.x + dx0,
                        y: c1.y + dy0,
                    },
                    c2: WorldPointMm {
                        x: c2.x + dx1,
                        y: c2.y + dy1,
                    },
                    end: WorldPointMm {
                        x: end.x + dx1,
                        y: end.y + dy1,
                    },
                });
            }
        }
    }

    let mut graded = base.clone();
    graded.id = format!("{}_{}", base.id, spec.target_size.replace(' ', "_"));
    graded.name = format!("{}_{}", base.name, spec.target_size.replace(' ', "_"));
    graded.size = spec.target_size.clone();
    graded.cut_boundary = ContourPath {
        closed: base.cut_boundary.closed,
        segments: new_segs,
    };
    graded.raw_contour = graded_verts.clone();
    // Preserve notches anchored to their edge midpoint delta
    for notch in &mut graded.notches {
        if let Some((dx, dy)) = deltas.get(notch.edge_index) {
            let next = if base.cut_boundary.closed {
                (notch.edge_index + 1) % n
            } else {
                (notch.edge_index + 1).min(deltas.len() - 1)
            };
            let (dx1, dy1) = deltas[next];
            notch.anchor.x += 0.5 * (dx + dx1);
            notch.anchor.y += 0.5 * (dy + dy1);
        }
    }
    // Keep grainline & drill points centered proportionally to overall bbox shift
    let mean_dx = deltas.iter().map(|d| d.0).sum::<f64>() / deltas.len() as f64;
    let mean_dy = deltas.iter().map(|d| d.1).sum::<f64>() / deltas.len() as f64;
    if let Some(g) = &mut graded.grain_line {
        g.start.x += mean_dx;
        g.start.y += mean_dy;
        g.end.x += mean_dx;
        g.end.y += mean_dy;
    }
    for d in &mut graded.drill_points {
        d.position.x += mean_dx;
        d.position.y += mean_dy;
    }
    for line in &mut graded.internal_lines {
        for seg in &mut line.path.segments {
            match seg {
                Segment::Line { start, end, .. } => {
                    start.x += mean_dx;
                    start.y += mean_dy;
                    end.x += mean_dx;
                    end.y += mean_dy;
                }
                Segment::Cubic {
                    start, c1, c2, end, ..
                } => {
                    for p in [start, c1, c2, end] {
                        p.x += mean_dx;
                        p.y += mean_dy;
                    }
                }
            }
        }
    }
    Ok(graded)
}

const SIZE_PALETTE: [[u8; 3]; 7] = [
    [96, 165, 250],  // blue
    [52, 211, 153],  // emerald
    [251, 191, 36],  // amber
    [248, 113, 113], // coral
    [192, 132, 252], // violet
    [45, 212, 191],  // teal
    [251, 146, 60],  // orange
];

impl GradingWorkspaceState {
    /// Initializes zero-increment explicit rule rows for the currently active piece.
    pub fn load_rows_for_piece(&mut self, piece: &PatternPiece) {
        let verts = extract_anchor_vertices(&piece.cut_boundary);
        self.rule_rows = verts
            .into_iter()
            .enumerate()
            .map(|(i, p)| GradingRuleRow {
                vertex_index: i,
                label: format!("V{i} ({:.1}, {:.1})", p.x, p.y),
                dx_input: "0.0".to_string(),
                dy_input: "0.0".to_string(),
            })
            .collect();
        self.generated_sizes.clear();
        self.status_message = format!(
            "Loaded {} vertex rows from '{}'. Enter explicit increments before generating sizes.",
            self.rule_rows.len(),
            piece.name
        );
    }

    pub fn parse_size_list(&self) -> Vec<String> {
        self.target_sizes_input
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// Builds a `SizeGradeSpec` multiplying explicit user increments by `step_multiplier`
    /// relative to the position of `base_size_name` inside the user's ordered size list.
    pub fn generate_size_set(&mut self, base: &PatternPiece) -> Result<usize, String> {
        let sizes = self.parse_size_list();
        if sizes.is_empty() {
            return Err("Enter at least one size name (e.g. S, M, L).".to_string());
        }
        let base_idx = sizes
            .iter()
            .position(|s| s.eq_ignore_ascii_case(self.base_size_name.trim()))
            .ok_or_else(|| {
                format!(
                    "Base size '{}' must appear in the size list ({sizes:?}).",
                    self.base_size_name
                )
            })?;

        let base_rules: Vec<GradePointRule> = self
            .rule_rows
            .iter()
            .map(|row| {
                let dx_u = row.dx_input.trim().parse::<f64>().map_err(|_| {
                    format!(
                        "Invalid dx value '{}' at V{}",
                        row.dx_input, row.vertex_index
                    )
                })?;
                let dy_u = row.dy_input.trim().parse::<f64>().map_err(|_| {
                    format!(
                        "Invalid dy value '{}' at V{}",
                        row.dy_input, row.vertex_index
                    )
                })?;
                Ok(GradePointRule {
                    vertex_index: row.vertex_index,
                    dx_mm: unit_to_mm(dx_u, self.input_unit),
                    dy_mm: unit_to_mm(dy_u, self.input_unit),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        let mut out = Vec::with_capacity(sizes.len());
        let mut invalid_count = 0usize;
        for (i, size_name) in sizes.iter().enumerate() {
            let step = i as f64 - base_idx as f64;
            let scaled_rules = base_rules
                .iter()
                .map(|r| GradePointRule {
                    vertex_index: r.vertex_index,
                    dx_mm: r.dx_mm * step,
                    dy_mm: r.dy_mm * step,
                })
                .collect();
            let spec = SizeGradeSpec {
                base_size: self.base_size_name.clone(),
                target_size: size_name.clone(),
                rules: scaled_rules,
            };
            let piece = grade_pattern_piece(base, &spec)?;
            let qc = evaluate_piece_qc(&piece);
            if !qc.valid_for_draft_export {
                invalid_count += 1;
            }
            out.push(GradedSizeEntry {
                size_name: size_name.clone(),
                visible: true,
                color_rgb: SIZE_PALETTE[i % SIZE_PALETTE.len()],
                piece,
                qc,
            });
        }
        let count = out.len();
        self.generated_sizes = out;
        self.status_message = if invalid_count == 0 {
            format!("Generated {count} graded size piece(s); all passed geometry QC.")
        } else {
            format!(
                "Generated {count} graded size piece(s); {invalid_count} flagged QC warnings — review before export."
            )
        };
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scancad_pattern_core::{
        BoundaryRole, EvidenceSource, FeatureStatus, GrainLine, Notch, NotchKind, PieceSide,
    };

    fn pt(x: f64, y: f64) -> WorldPointMm {
        WorldPointMm { x, y }
    }

    fn base_piece(name: &str, segs: Vec<Segment>) -> PatternPiece {
        PatternPiece {
            id: format!("id_{name}"),
            source_id: None,
            transform_id: None,
            name: name.to_string(),
            style_code: "GRADE-TEST".to_string(),
            size: "M".to_string(),
            quantity: 1,
            material: "COTTON".to_string(),
            side: PieceSide::Unspecified,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Cut,
            raw_contour: Vec::new(),
            cut_boundary: ContourPath {
                closed: true,
                segments: segs,
            },
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: vec![Notch {
                id: "n1".to_string(),
                kind: NotchKind::V,
                edge_index: 1,
                arc_length_mm: 50.0,
                depth_mm: 5.0,
                width_mm: 5.0,
                anchor: pt(200.0, 100.0),
                inward_normal: (-1.0, 0.0),
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            drill_points: Vec::new(),
            grain_line: Some(GrainLine {
                id: "g1".to_string(),
                start: pt(100.0, 30.0),
                end: pt(100.0, 180.0),
                directed: true,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }),
            evidence: EvidenceSource::Manual,
            provenance_note: "Synthetic grading test fixture".to_string(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Confirmed,
        }
    }

    #[test]
    fn grades_tshirt_front_back_sleeve_collar_and_trouser_preserving_features() {
        // 1. T-shirt front with curved armhole & neckline
        let tshirt_front = base_piece(
            "TSHIRT_FRONT",
            vec![
                Segment::Line {
                    id: "s0".into(),
                    start: pt(0.0, 0.0),
                    end: pt(260.0, 0.0),
                },
                Segment::Line {
                    id: "s1".into(),
                    start: pt(260.0, 0.0),
                    end: pt(260.0, 420.0),
                },
                Segment::Cubic {
                    id: "s2".into(),
                    start: pt(260.0, 420.0),
                    c1: pt(200.0, 455.0),
                    c2: pt(190.0, 560.0),
                    end: pt(200.0, 620.0),
                },
                Segment::Line {
                    id: "s3".into(),
                    start: pt(200.0, 620.0),
                    end: pt(0.0, 620.0),
                },
                Segment::Line {
                    id: "s4".into(),
                    start: pt(0.0, 620.0),
                    end: pt(0.0, 0.0),
                },
            ],
        );
        // 2. T-shirt back
        let tshirt_back = base_piece(
            "TSHIRT_BACK",
            vec![
                Segment::Line {
                    id: "b0".into(),
                    start: pt(0.0, 0.0),
                    end: pt(260.0, 0.0),
                },
                Segment::Line {
                    id: "b1".into(),
                    start: pt(260.0, 0.0),
                    end: pt(260.0, 430.0),
                },
                Segment::Line {
                    id: "b2".into(),
                    start: pt(260.0, 430.0),
                    end: pt(205.0, 640.0),
                },
                Segment::Line {
                    id: "b3".into(),
                    start: pt(205.0, 640.0),
                    end: pt(0.0, 640.0),
                },
                Segment::Line {
                    id: "b4".into(),
                    start: pt(0.0, 640.0),
                    end: pt(0.0, 0.0),
                },
            ],
        );
        // 3. Sleeve
        let sleeve = base_piece(
            "SLEEVE",
            vec![
                Segment::Line {
                    id: "sl0".into(),
                    start: pt(0.0, 0.0),
                    end: pt(280.0, 0.0),
                },
                Segment::Line {
                    id: "sl1".into(),
                    start: pt(280.0, 0.0),
                    end: pt(320.0, 380.0),
                },
                Segment::Cubic {
                    id: "sl2".into(),
                    start: pt(320.0, 380.0),
                    c1: pt(250.0, 520.0),
                    c2: pt(70.0, 520.0),
                    end: pt(-40.0, 380.0),
                },
                Segment::Line {
                    id: "sl3".into(),
                    start: pt(-40.0, 380.0),
                    end: pt(0.0, 0.0),
                },
            ],
        );
        // 4. Collar
        let collar = base_piece(
            "COLLAR",
            vec![
                Segment::Line {
                    id: "c0".into(),
                    start: pt(0.0, 0.0),
                    end: pt(420.0, 0.0),
                },
                Segment::Line {
                    id: "c1".into(),
                    start: pt(420.0, 0.0),
                    end: pt(430.0, 68.0),
                },
                Segment::Line {
                    id: "c2".into(),
                    start: pt(430.0, 68.0),
                    end: pt(-10.0, 68.0),
                },
                Segment::Line {
                    id: "c3".into(),
                    start: pt(-10.0, 68.0),
                    end: pt(0.0, 0.0),
                },
            ],
        );
        // 5. Trouser front
        let trouser = base_piece(
            "TROUSER_FRONT",
            vec![
                Segment::Line {
                    id: "t0".into(),
                    start: pt(0.0, 0.0),
                    end: pt(190.0, 0.0),
                },
                Segment::Line {
                    id: "t1".into(),
                    start: pt(190.0, 0.0),
                    end: pt(265.0, 960.0),
                },
                Segment::Line {
                    id: "t2".into(),
                    start: pt(265.0, 960.0),
                    end: pt(0.0, 980.0),
                },
                Segment::Line {
                    id: "t3".into(),
                    start: pt(0.0, 980.0),
                    end: pt(0.0, 0.0),
                },
            ],
        );

        for (piece, dx_v1, dy_v2, expected_curve_count) in [
            (&tshirt_front, 12.5, 10.0, 1),
            (&tshirt_back, 12.5, 10.0, 0),
            (&sleeve, 10.0, 15.0, 1),
            (&collar, 15.0, 0.0, 0),
            (&trouser, 10.0, 20.0, 0),
        ] {
            let mut ws = GradingWorkspaceState::default();
            ws.load_rows_for_piece(piece);
            // Explicit test rules — never auto-invented by the engine.
            ws.rule_rows[1].dx_input = format!("{dx_v1}");
            ws.rule_rows[2].dx_input = format!("{dx_v1}");
            ws.rule_rows[2].dy_input = format!("{dy_v2}");
            let n = ws.generate_size_set(piece).expect("grade set ok");
            assert_eq!(n, 3);
            let s_entry = &ws.generated_sizes[0];
            let m_entry = &ws.generated_sizes[1];
            let l_entry = &ws.generated_sizes[2];
            assert_eq!(s_entry.size_name, "S");
            assert_eq!(m_entry.size_name, "M");
            assert_eq!(l_entry.size_name, "L");
            assert!(s_entry.qc.valid_for_draft_export);
            assert!(m_entry.qc.valid_for_draft_export);
            assert!(l_entry.qc.valid_for_draft_export);
            assert_eq!(l_entry.qc.curve_segment_count, expected_curve_count);
            assert_eq!(l_entry.piece.notches.len(), 1);
            assert!(l_entry.piece.grain_line.is_some());
            assert!(
                l_entry.qc.bbox_width_mm > m_entry.qc.bbox_width_mm,
                "expected L wider than M for {}",
                piece.name
            );
            assert!(
                s_entry.qc.bbox_width_mm < m_entry.qc.bbox_width_mm,
                "expected S narrower than M for {}",
                piece.name
            );
        }
    }

    #[test]
    fn unit_conversion_handles_mm_cm_in_decimal() {
        assert!((unit_to_mm(1.5, DisplayUnit::Cm) - 15.0).abs() < 1e-9);
        assert!((unit_to_mm(0.5, DisplayUnit::Inch) - 12.7).abs() < 1e-9);
        assert!((mm_to_unit(25.4, DisplayUnit::Inch) - 1.0).abs() < 1e-9);
    }
}
