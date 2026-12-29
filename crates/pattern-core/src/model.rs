//! Canonical serializable domain model matching `docs/02_ARCHITECTURE_CONTRACTS.md`.
//! Unknown metrics are stored as `Option::None` (never fabricated as zero).

use crate::units::{PixelPoint, WorldPointMm};

pub const PROJECT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowState {
    Empty,
    SourceSelected,
    CalibrationUnverified,
    Calibrated,
    Rejected,
    Segmented,
    Editing,
    Reviewed,
    ExportValidated,
    Exported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationStatus {
    Unverified,
    Provisional,
    VerifiedSetup,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryRole {
    Cut,
    Sew,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotchKind {
    V,
    U,
    Slit,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InternalRole {
    Internal,
    Fold,
    Dart,
    SewReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceSource {
    Synthetic,
    Automatic,
    Manual,
    Imported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureStatus {
    Proposed,
    Confirmed,
    Rejected,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportDisposition {
    Draft,
    Reviewed,
}

/// Explicit non-destructive export classification label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportLabel {
    DraftUncalibrated,
    DraftUnreviewed,
    ProductionCandidate,
}

impl ExportLabel {
    pub fn as_str(self) -> &'static str {
        match self {
            ExportLabel::DraftUncalibrated => "DRAFT_UNCALIBRATED",
            ExportLabel::DraftUnreviewed => "DRAFT_UNREVIEWED",
            ExportLabel::ProductionCandidate => "PRODUCTION_CANDIDATE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceSide {
    Unspecified,
    Left,
    Right,
    Pair,
    SymmetricFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeZone {
    Generic,
    Neckline,
    Shoulder,
    Armhole,
    Side,
    Hem,
    CenterFront,
    CenterBack,
    Cuff,
}

/// Explicit per-edge seam allowance entry. Never inferred automatically.
#[derive(Debug, Clone, PartialEq)]
pub struct SeamAllowanceEdge {
    pub edge_index: usize,
    pub zone: EdgeZone,
    /// `None` means operator has not specified seam allowance on this edge.
    pub allowance_mm: Option<f64>,
    pub confirmed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceImage {
    pub id: String,
    /// Relative path inside project directory; reject absolute paths or traversal.
    pub relative_path: String,
    pub sha256_hex: String,
    pub mime_type: String,
    pub byte_count: u64,
    pub original_width_px: u32,
    pub original_height_px: u32,
    pub exif_orientation: u8,
    pub normalized_width_px: u32,
    pub normalized_height_px: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationProfile {
    pub id: String,
    pub camera_identity: String,
    pub lens_mode: String,
    pub width_px: u32,
    pub height_px: u32,
    pub focus_zoom_state: String,
    pub intrinsic_matrix: Option<[f64; 9]>,
    pub distortion_coeffs: Vec<f64>,
    pub board_spec_description: String,
    pub mean_reprojection_err_px: Option<f64>,
    pub status: CalibrationStatus,
    pub revision: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckDistance {
    pub id: String,
    pub label: String,
    pub pixel_a: PixelPoint,
    pub pixel_b: PixelPoint,
    pub measured_mm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckResidual {
    pub id: String,
    pub label: String,
    pub expected_mm: f64,
    pub computed_mm: f64,
    pub signed_error_mm: f64,
    pub abs_error_mm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureTransform {
    pub id: String,
    pub source_id: Option<String>,
    pub profile_id: Option<String>,
    /// Row-major 3x3 matrix mapping oriented pixel -> world mm.
    pub homography_pixel_to_world: Option<[f64; 9]>,
    /// Row-major 3x3 inverse mapping world mm -> oriented pixel.
    pub homography_world_to_pixel: Option<[f64; 9]>,
    pub sampling_mm_per_px: Option<f64>,
    pub max_fit_residual_mm: Option<f64>,
    pub check_residuals: Vec<CheckResidual>,
    pub status: CalibrationStatus,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    Line {
        id: String,
        start: WorldPointMm,
        end: WorldPointMm,
    },
    Cubic {
        id: String,
        start: WorldPointMm,
        c1: WorldPointMm,
        c2: WorldPointMm,
        end: WorldPointMm,
    },
}

impl Segment {
    pub fn start(&self) -> WorldPointMm {
        match self {
            Segment::Line { start, .. } | Segment::Cubic { start, .. } => *start,
        }
    }

    pub fn end(&self) -> WorldPointMm {
        match self {
            Segment::Line { end, .. } | Segment::Cubic { end, .. } => *end,
        }
    }

    pub fn is_finite(&self) -> bool {
        match self {
            Segment::Line { start, end, .. } => start.is_finite() && end.is_finite(),
            Segment::Cubic {
                start, c1, c2, end, ..
            } => start.is_finite() && c1.is_finite() && c2.is_finite() && end.is_finite(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContourPath {
    pub segments: Vec<Segment>,
    pub closed: bool,
}

impl ContourPath {
    pub fn from_polyline(points: &[WorldPointMm], closed: bool) -> Self {
        let mut segments = Vec::new();
        if points.len() >= 2 {
            let count = if closed {
                points.len()
            } else {
                points.len() - 1
            };
            for i in 0..count {
                let start = points[i];
                let end = points[(i + 1) % points.len()];
                segments.push(Segment::Line {
                    id: format!("seg_{i}"),
                    start,
                    end,
                });
            }
        }
        Self { segments, closed }
    }

    pub fn vertices(&self) -> Vec<WorldPointMm> {
        self.segments.iter().map(|s| s.start()).collect()
    }

    pub fn is_finite(&self) -> bool {
        self.segments.iter().all(|s| s.is_finite())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notch {
    pub id: String,
    pub kind: NotchKind,
    pub edge_index: usize,
    pub arc_length_mm: f64,
    pub depth_mm: f64,
    pub width_mm: f64,
    pub anchor: WorldPointMm,
    pub inward_normal: (f64, f64),
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrillPoint {
    pub id: String,
    pub label: String,
    pub position: WorldPointMm,
    pub diameter_mm: f64,
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InternalLine {
    pub id: String,
    pub label: String,
    pub role: InternalRole,
    pub path: ContourPath,
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrainLine {
    pub id: String,
    pub start: WorldPointMm,
    pub end: WorldPointMm,
    pub directed: bool,
    pub source: EvidenceSource,
    pub status: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PatternPiece {
    pub id: String,
    pub source_id: Option<String>,
    pub transform_id: Option<String>,
    pub name: String,
    pub style_code: String,
    pub size: String,
    pub quantity: u32,
    pub material: String,
    pub side: PieceSide,
    pub on_fold: bool,
    pub fold_edge_index: Option<usize>,
    pub boundary_role: BoundaryRole,
    /// Original contour kept separate from edits so raw capture data is never overwritten.
    pub raw_contour: Vec<WorldPointMm>,
    pub cut_boundary: ContourPath,
    pub sew_boundary: Option<ContourPath>,
    /// Explicit per-edge seam allowances (empty by default; never auto-added).
    pub edge_seam_allowances: Vec<SeamAllowanceEdge>,
    pub holes: Vec<ContourPath>,
    pub internal_lines: Vec<InternalLine>,
    pub notches: Vec<Notch>,
    pub drill_points: Vec<DrillPoint>,
    pub grain_line: Option<GrainLine>,
    pub evidence: EvidenceSource,
    pub provenance_note: String,
    pub operator_notes: String,
    pub review_state: FeatureStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportReport {
    pub profile: String,
    pub units: String,
    pub project_id: String,
    pub project_revision: u64,
    pub piece_count: usize,
    pub notch_count: usize,
    pub drill_count: usize,
    pub grain_count: usize,
    pub internal_count: usize,
    pub tessellation_chord_mm: f64,
    pub disposition: ExportDisposition,
    pub export_label: ExportLabel,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub schema_version: u32,
    pub project_id: String,
    pub title: String,
    pub style_code: String,
    pub tags: Vec<String>,
    pub revision: u64,
    pub workflow_state: WorkflowState,
    pub sources: Vec<SourceImage>,
    pub profiles: Vec<CalibrationProfile>,
    pub transforms: Vec<CaptureTransform>,
    pub pieces: Vec<PatternPiece>,
    pub warnings: Vec<String>,
}

impl Project {
    pub fn new(project_id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            schema_version: PROJECT_SCHEMA_VERSION,
            project_id: project_id.into(),
            title: title.into(),
            style_code: String::new(),
            tags: Vec::new(),
            revision: 1,
            workflow_state: WorkflowState::Empty,
            sources: Vec::new(),
            profiles: Vec::new(),
            transforms: Vec::new(),
            pieces: Vec::new(),
            warnings: Vec::new(),
        }
    }
}
