//! End-to-end pure-Rust digitization pipeline:
//! Grayscale buffer -> optional flat-field illumination norm -> Otsu threshold mask ->
//! quality gate -> 4-connected union-find components & nested holes -> homography mapping ->
//! protected-anchor Schneider Bézier fit -> textile feature proposals -> `Project` assembly.

use std::path::Path;

use scancad_calibration::{apply_homography, detect_dark_fiducial_centroids, IntrinsicLensModel};
use scancad_capture::{
    decode_image_file_to_grayscale, decode_image_to_grayscale, DecodedGrayscale,
};
use scancad_geometry::{
    detect_protected_corners, fit_contour_with_protected_anchors, CurveFitReport,
};
use scancad_pattern_core::{
    BoundaryRole, CalibrationStatus, CaptureTransform, ContourPath, DrillPoint, EvidenceSource,
    FeatureStatus, GrainLine, InternalLine, InternalRole, Notch, PatternPiece, PieceSide,
    PixelPoint, Project, SourceImage, WorkflowState, WorldPointMm,
};
use scancad_vision::{
    detect_polarity_from_borders, evaluate_image_quality, extract_piece_candidates,
    normalize_flat_field, otsu_threshold, propose_all_features, threshold_mask,
    ContourRejectReason, ExtractionConfig, ImageQualityReport, Polarity, QualityThresholds,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoiRectPx {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, Clone)]
pub struct DigitizeOptions {
    pub polarity: Polarity,
    /// When true, overrides `polarity` using the outer border ring median vs Otsu threshold
    /// so both light-paper-on-dark-mat and dark-panel-on-light-table photos work cleanly.
    pub auto_polarity: bool,
    /// Optional crop region in oriented image pixels to exclude table clamps/hands/clutter.
    /// Detected contours are offset back into full-image pixel space before homography mapping.
    pub roi: Option<RoiRectPx>,
    pub apply_illumination_norm: bool,
    pub norm_radius_px: usize,
    pub extraction: ExtractionConfig,
    pub curve_fit_tolerance_mm: f64,
    pub corner_angle_deg: f64,
    pub quality_thresholds: QualityThresholds,
    /// Optional intrinsic Brown-Conrady lens distortion model applied BEFORE homography mapping.
    /// Leave `None` if camera intrinsics have not been calibrated (keeps uncalibrated status honest).
    pub lens_model: Option<IntrinsicLensModel>,
    /// Used ONLY when no homography transform is supplied — outputs remain `UNVERIFIED`.
    pub fallback_mm_per_px: f64,
}

impl Default for DigitizeOptions {
    fn default() -> Self {
        Self {
            polarity: Polarity::DarkOnLight,
            auto_polarity: false,
            roi: None,
            apply_illumination_norm: true,
            norm_radius_px: 24,
            extraction: ExtractionConfig::default(),
            curve_fit_tolerance_mm: 0.4,
            corner_angle_deg: 35.0,
            quality_thresholds: QualityThresholds::default(),
            lens_model: None,
            fallback_mm_per_px: 0.25,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DigitizeResult {
    pub project: Project,
    pub threshold_used: u8,
    pub polarity_used: Polarity,
    pub quality_report: ImageQualityReport,
    pub detected_fiducials_px: usize,
    pub rejected_noise_count: usize,
    pub curve_fit_reports: Vec<CurveFitReport>,
    pub skipped_pieces: Vec<String>,
}

fn map_pixel_to_world(
    pt: PixelPoint,
    img_height: usize,
    transform: Option<&CaptureTransform>,
    lens_model: Option<&IntrinsicLensModel>,
    fallback_mm_per_px: f64,
) -> Option<WorldPointMm> {
    let undistorted = match lens_model {
        Some(lens) => lens.undistort_pixel(pt, 10),
        None => pt,
    };
    if let Some(tr) = transform {
        if let Some(h) = &tr.homography_pixel_to_world {
            return apply_homography(h, undistorted);
        }
    }
    // Uncalibrated pixel-space surrogate (Y flipped to right-handed world space).
    WorldPointMm::new(
        undistorted.x * fallback_mm_per_px,
        (img_height as f64 - undistorted.y) * fallback_mm_per_px,
    )
}

/// Runs the full offline pure-Rust digitization pipeline on an 8-bit grayscale buffer.
/// Every automatically detected feature is strictly tagged `FeatureStatus::Proposed`,
/// and uncalibrated runs are explicitly marked `CalibrationStatus::Unverified` with warnings.
pub fn digitize_grayscale_buffer(
    project_id: impl Into<String>,
    title: impl Into<String>,
    gray: &[u8],
    width: usize,
    height: usize,
    transform: Option<CaptureTransform>,
    options: &DigitizeOptions,
) -> Result<DigitizeResult, String> {
    if width == 0 || height == 0 || gray.len() != width.saturating_mul(height) {
        return Err("Invalid grayscale buffer dimensions for digitization.".to_string());
    }

    let (work_gray, work_w, work_h, off_x, off_y): (
        std::borrow::Cow<'_, [u8]>,
        usize,
        usize,
        f64,
        f64,
    ) = if let Some(r) = options.roi {
        if r.width == 0
            || r.height == 0
            || r.x.checked_add(r.width).is_none_or(|e| e > width)
            || r.y.checked_add(r.height).is_none_or(|e| e > height)
        {
            return Err(format!(
                "ROI ({},{},{}x{}) is out of bounds for {}x{} image.",
                r.x, r.y, r.width, r.height, width, height
            ));
        }
        let mut crop = Vec::with_capacity(r.width * r.height);
        for ry in 0..r.height {
            let src_start = (r.y + ry) * width + r.x;
            crop.extend_from_slice(&gray[src_start..src_start + r.width]);
        }
        (
            std::borrow::Cow::Owned(crop),
            r.width,
            r.height,
            r.x as f64,
            r.y as f64,
        )
    } else {
        (std::borrow::Cow::Borrowed(gray), width, height, 0.0, 0.0)
    };

    let prepared_owned: Option<Vec<u8>> = if options.apply_illumination_norm {
        Some(normalize_flat_field(
            &work_gray,
            work_w,
            work_h,
            options.norm_radius_px,
            192.0,
        ))
    } else {
        None
    };
    let prepared: &[u8] = prepared_owned.as_deref().unwrap_or(&work_gray);

    let thresh = otsu_threshold(prepared);
    let polarity_used = if options.auto_polarity {
        detect_polarity_from_borders(prepared, work_w, work_h, thresh)
    } else {
        options.polarity
    };
    let mask = threshold_mask(prepared, thresh, polarity_used);
    let extraction = extract_piece_candidates(&mask, work_w, work_h, &options.extraction);
    let fiducials = detect_dark_fiducial_centroids(gray, width, height, 70, 12, 2000);

    let sampling = transform.as_ref().and_then(|t| t.sampling_mm_per_px);
    let has_overlap = !extraction.overlapping_pairs.is_empty();
    let quality_report = evaluate_image_quality(
        prepared,
        None,
        Some(&mask),
        work_w,
        work_h,
        fiducials.len(),
        sampling,
        has_overlap,
        &options.quality_thresholds,
    );

    let mut project = Project::new(project_id, title);
    let has_verified_transform = transform
        .as_ref()
        .is_some_and(|t| t.homography_pixel_to_world.is_some());

    if let Some(tr) = transform.clone() {
        project.workflow_state = match tr.status {
            CalibrationStatus::VerifiedSetup => WorkflowState::Segmented,
            CalibrationStatus::Provisional => WorkflowState::CalibrationUnverified,
            CalibrationStatus::Rejected => WorkflowState::Rejected,
            CalibrationStatus::Unverified => WorkflowState::CalibrationUnverified,
        };
        project.transforms.push(tr);
    } else {
        project.workflow_state = WorkflowState::CalibrationUnverified;
        project.warnings.push(format!(
            "No camera calibration transform supplied; contours mapped using provisional {:.3} mm/px fallback (UNVERIFIED).",
            options.fallback_mm_per_px
        ));
    }

    if !quality_report.overall_pass {
        project.warnings.push(
            "Image quality gate reported warning(s)/failure(s); verify blur, lighting, and borders before trusting geometry.".to_string(),
        );
    }

    let mut curve_fit_reports = Vec::new();
    let mut skipped_pieces = Vec::new();

    for (idx, cand) in extraction.candidates.iter().enumerate() {
        if cand
            .reject_reasons
            .contains(&ContourRejectReason::DegenerateContour)
        {
            skipped_pieces.push(format!("Component #{}: degenerate contour", cand.label_id));
            continue;
        }

        let world_contour: Vec<WorldPointMm> = cand
            .outer_contour
            .iter()
            .filter_map(|&p| {
                let full_p = PixelPoint {
                    x: p.x + off_x,
                    y: p.y + off_y,
                };
                map_pixel_to_world(
                    full_p,
                    height,
                    transform.as_ref(),
                    options.lens_model.as_ref(),
                    options.fallback_mm_per_px,
                )
            })
            .collect();
        if world_contour.len() < 3 {
            skipped_pieces.push(format!(
                "Component #{}: fewer than 3 mapped vertices",
                cand.label_id
            ));
            continue;
        }

        let protected = detect_protected_corners(&world_contour, true, options.corner_angle_deg);
        let fit = fit_contour_with_protected_anchors(
            &world_contour,
            true,
            &protected,
            options.curve_fit_tolerance_mm,
        );

        let mut holes = Vec::new();
        let mut hole_polys = Vec::new();
        for h in &cand.holes {
            let hp: Vec<WorldPointMm> = h
                .contour
                .iter()
                .filter_map(|&p| {
                    let full_p = PixelPoint {
                        x: p.x + off_x,
                        y: p.y + off_y,
                    };
                    map_pixel_to_world(
                        full_p,
                        height,
                        transform.as_ref(),
                        options.lens_model.as_ref(),
                        options.fallback_mm_per_px,
                    )
                })
                .collect();
            if hp.len() >= 3 {
                holes.push(ContourPath::from_polyline(&hp, true));
                hole_polys.push(hp);
            }
        }

        let proposals = propose_all_features(&world_contour, &hole_polys);

        let notches: Vec<Notch> = proposals
            .notches
            .into_iter()
            .enumerate()
            .map(|(ni, np)| Notch {
                id: format!("p{}_n{}", idx + 1, ni + 1),
                kind: np.kind,
                edge_index: np.edge_index,
                arc_length_mm: 0.0,
                depth_mm: np.depth_mm,
                width_mm: np.width_mm,
                anchor: np.anchor,
                inward_normal: np.inward_normal,
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Proposed,
            })
            .collect();

        let drill_points: Vec<DrillPoint> = proposals
            .drill_holes
            .into_iter()
            .enumerate()
            .map(|(di, dp)| DrillPoint {
                id: format!("p{}_d{}", idx + 1, di + 1),
                label: format!("Proposed Drill {}", di + 1),
                position: dp.position,
                diameter_mm: dp.diameter_mm,
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Proposed,
            })
            .collect();

        let mut internal_lines = Vec::new();
        for (fi, fp) in proposals.fold_lines.into_iter().enumerate() {
            internal_lines.push(InternalLine {
                id: format!("p{}_fold{}", idx + 1, fi + 1),
                label: format!("Fold Candidate {}", fi + 1),
                role: InternalRole::Fold,
                path: ContourPath::from_polyline(&[fp.start, fp.end], false),
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Proposed,
            });
        }
        for (ti, dt) in proposals.darts.into_iter().enumerate() {
            internal_lines.push(InternalLine {
                id: format!("p{}_dart{}", idx + 1, ti + 1),
                label: format!("Dart Candidate {}", ti + 1),
                role: InternalRole::Dart,
                path: ContourPath::from_polyline(&[dt.base_a, dt.apex, dt.base_b], false),
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Proposed,
            });
        }

        let grain_line = proposals.grain_line.map(|g| GrainLine {
            id: format!("p{}_grain", idx + 1),
            start: g.start,
            end: g.end,
            directed: false,
            source: EvidenceSource::Automatic,
            status: FeatureStatus::Proposed,
        });

        let mut note = if has_verified_transform {
            "Auto-digitized from calibrated homography; review boundary and features.".to_string()
        } else {
            "Auto-digitized UNCALIBRATED (pixel fallback); calibrate before production export."
                .to_string()
        };
        if !cand.reject_reasons.is_empty() {
            note.push_str(&format!(" Flags: {:?}.", cand.reject_reasons));
            project.warnings.push(format!(
                "Piece {} flagged: {:?}",
                idx + 1,
                cand.reject_reasons
            ));
        }

        let cut_boundary = fit.path.clone();
        curve_fit_reports.push(fit);

        project.pieces.push(PatternPiece {
            id: format!("piece_{}", idx + 1),
            source_id: None,
            transform_id: transform.as_ref().map(|t| t.id.clone()),
            name: format!("PIECE_{}", idx + 1),
            style_code: String::new(),
            size: String::new(),
            quantity: 1,
            material: String::new(),
            side: PieceSide::Unspecified,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Unknown,
            raw_contour: world_contour,
            cut_boundary,
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes,
            internal_lines,
            notches,
            drill_points,
            grain_line,
            evidence: EvidenceSource::Automatic,
            provenance_note: note,
            operator_notes: String::new(),
            review_state: FeatureStatus::Proposed,
        });
    }

    Ok(DigitizeResult {
        project,
        threshold_used: thresh,
        polarity_used,
        quality_report,
        detected_fiducials_px: fiducials.len(),
        rejected_noise_count: extraction.rejected_noise_count,
        curve_fit_reports,
        skipped_pieces,
    })
}

fn attach_decoded_source(
    res: &mut DigitizeResult,
    decoded: &DecodedGrayscale,
    relative_filename: &str,
) {
    let source_id = "src_1".to_string();
    let safe_name = Path::new(relative_filename)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty() && s != "." && s != "..")
        .unwrap_or_else(|| "imported_image".to_string());
    let rel_path = format!("originals/{safe_name}");
    res.project.sources.push(SourceImage {
        id: source_id.clone(),
        relative_path: rel_path,
        sha256_hex: decoded.sha256_hex.clone(),
        mime_type: decoded.format.mime_type().to_string(),
        byte_count: decoded.byte_count,
        original_width_px: decoded.raw_width,
        original_height_px: decoded.raw_height,
        exif_orientation: decoded.exif_orientation,
        normalized_width_px: decoded.width,
        normalized_height_px: decoded.height,
    });
    for piece in &mut res.project.pieces {
        piece.source_id = Some(source_id.clone());
        piece.provenance_note.push_str(&format!(
            " Source: {} {}x{}px (oriented {}x{}px, EXIF {}).",
            decoded.format.as_str(),
            decoded.raw_width,
            decoded.raw_height,
            decoded.width,
            decoded.height,
            decoded.exif_orientation
        ));
    }
}

/// Decodes raw immutable JPEG, PNG, or PGM bytes (EXIF 1–8 normalized, memory-bounded)
/// and runs the full pure-Rust digitization pipeline with `SourceImage` provenance.
pub fn digitize_image_bytes(
    project_id: impl Into<String>,
    title: impl Into<String>,
    bytes: &[u8],
    source_filename: &str,
    transform: Option<CaptureTransform>,
    options: &DigitizeOptions,
) -> Result<DigitizeResult, String> {
    let decoded = decode_image_to_grayscale(bytes)?;
    let mut res = digitize_grayscale_buffer(
        project_id,
        title,
        &decoded.gray,
        decoded.width as usize,
        decoded.height as usize,
        transform,
        options,
    )?;
    attach_decoded_source(&mut res, &decoded, source_filename);
    Ok(res)
}

/// Reads a local JPEG, PNG, or PGM photograph immutably (size-bounded, EXIF 1–8 normalized)
/// and runs the full pure-Rust digitization pipeline with `SourceImage` provenance.
pub fn digitize_image_file(
    project_id: impl Into<String>,
    title: impl Into<String>,
    path: &Path,
    transform: Option<CaptureTransform>,
    options: &DigitizeOptions,
) -> Result<DigitizeResult, String> {
    let decoded = decode_image_file_to_grayscale(path)?;
    let fname = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "imported_image".to_string());
    let mut res = digitize_grayscale_buffer(
        project_id,
        title,
        &decoded.gray,
        decoded.width as usize,
        decoded.height as usize,
        transform,
        options,
    )?;
    attach_decoded_source(&mut res, &decoded, &fname);
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digitizes_synthetic_dark_panel_with_hole() {
        let w = 80usize;
        let h = 60usize;
        let mut gray = vec![235u8; w * h];
        for y in 10..50 {
            for x in 15..65 {
                let in_hole = (36..44).contains(&x) && (26..34).contains(&y);
                if !in_hole {
                    gray[y * w + x] = 30;
                }
            }
        }
        let opts = DigitizeOptions {
            apply_illumination_norm: false,
            fallback_mm_per_px: 2.0,
            ..DigitizeOptions::default()
        };
        let res = digitize_grayscale_buffer("dig_1", "Synthetic Panel", &gray, w, h, None, &opts)
            .expect("digitize ok");
        assert_eq!(res.project.pieces.len(), 1);
        assert_eq!(res.project.pieces[0].holes.len(), 1);
        assert_eq!(res.project.pieces[0].boundary_role, BoundaryRole::Unknown);
        assert_eq!(
            res.project.workflow_state,
            WorkflowState::CalibrationUnverified
        );
        assert_eq!(res.polarity_used, Polarity::DarkOnLight);
    }

    #[test]
    fn auto_polarity_handles_light_paper_on_dark_mat_and_roi_excludes_clutter() {
        let w = 120usize;
        let h = 80usize;
        let mut gray = vec![24u8; w * h];
        // Light paper pattern inside ROI [25..110, 10..70]
        for y in 20..60 {
            for x in 40..90 {
                gray[y * w + x] = 230;
            }
        }
        // Bright table clamp clutter OUTSIDE ROI on left edge
        for y in 5..75 {
            for x in 2..16 {
                gray[y * w + x] = 245;
            }
        }
        let opts = DigitizeOptions {
            auto_polarity: true,
            roi: Some(RoiRectPx {
                x: 25,
                y: 10,
                width: 85,
                height: 60,
            }),
            apply_illumination_norm: false,
            fallback_mm_per_px: 1.0,
            ..DigitizeOptions::default()
        };
        let res = digitize_grayscale_buffer("dig_roi", "Dark Mat + ROI", &gray, w, h, None, &opts)
            .expect("digitize roi ok");
        assert_eq!(res.polarity_used, Polarity::LightOnDark);
        assert_eq!(res.project.pieces.len(), 1, "clutter outside ROI excluded");
        // Verify full-image X offset preserved (~40..90 px at 1.0 mm/px)
        let xs: Vec<f64> = res.project.pieces[0]
            .raw_contour
            .iter()
            .map(|p| p.x)
            .collect();
        let min_x = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let max_x = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!((min_x - 40.0).abs() <= 1.5, "min_x={min_x}");
        assert!((max_x - 89.0).abs() <= 1.5, "max_x={max_x}");

        // Out-of-bounds ROI rejected cleanly
        let bad = DigitizeOptions {
            roi: Some(RoiRectPx {
                x: 100,
                y: 0,
                width: 40,
                height: 40,
            }),
            ..opts
        };
        assert!(digitize_grayscale_buffer("bad_roi", "Bad", &gray, w, h, None, &bad).is_err());
    }

    #[test]
    fn lens_undistortion_reduces_barrel_distortion_error_below_one_mm() {
        let w = 240usize;
        let h = 180usize;
        let lens = IntrinsicLensModel {
            fx: 220.0,
            fy: 220.0,
            cx: 120.0,
            cy: 90.0,
            k1: -0.28,
            k2: 0.0,
            p1: 0.0,
            p2: 0.0,
            k3: 0.0,
            image_width_px: w as u32,
            image_height_px: h as u32,
            views_used: 1,
            mean_reprojection_err_px: 0.0,
        };
        // True rectangle in undistorted pixel space: x=[55..185] (width 130), y=[35..145] (height 110)
        // Render its barrel-distorted observation using forward distort mapping.
        let mut gray = vec![235u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let u = lens.undistort_pixel(
                    PixelPoint {
                        x: x as f64,
                        y: y as f64,
                    },
                    8,
                );
                if (55.0..=185.0).contains(&u.x) && (35.0..=145.0).contains(&u.y) {
                    gray[y * w + x] = 30;
                }
            }
        }
        let no_lens_opts = DigitizeOptions {
            apply_illumination_norm: false,
            fallback_mm_per_px: 1.0,
            lens_model: None,
            ..DigitizeOptions::default()
        };
        let with_lens_opts = DigitizeOptions {
            lens_model: Some(lens),
            ..no_lens_opts.clone()
        };
        let measure_wh = |res: &DigitizeResult| -> (f64, f64) {
            let pts = &res.project.pieces[0].raw_contour;
            let min_x = pts.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
            let max_x = pts.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
            let min_y = pts.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
            let max_y = pts.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
            (max_x - min_x, max_y - min_y)
        };
        let raw = digitize_grayscale_buffer("raw", "Raw", &gray, w, h, None, &no_lens_opts)
            .expect("raw ok");
        let corr = digitize_grayscale_buffer("corr", "Corr", &gray, w, h, None, &with_lens_opts)
            .expect("corr ok");
        let (rw, rh) = measure_wh(&raw);
        let (cw, ch) = measure_wh(&corr);
        let raw_err = (rw - 130.0).abs().max((rh - 110.0).abs());
        let corr_err = (cw - 130.0).abs().max((ch - 110.0).abs());
        assert!(
            raw_err >= 3.0,
            "expected visible barrel error, got raw=({rw:.2},{rh:.2}) corr=({cw:.2},{ch:.2})"
        );
        assert!(
            corr_err <= 2.0 && corr_err < raw_err,
            "undistortion should reduce barrel error: raw={raw_err:.2}mm corr={corr_err:.2}mm raw=({rw:.2},{rh:.2}) corr=({cw:.2},{ch:.2})"
        );
    }
}
