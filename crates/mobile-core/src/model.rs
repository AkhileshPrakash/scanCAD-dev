//! Offline capture project models shared between Android and Desktop.

/// Standard garment pattern piece categories (10 types).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternPieceKind {
    FrontBodice,
    BackBodice,
    Sleeve,
    Collar,
    Pocket,
    TrouserFront,
    TrouserBack,
    Facing,
    Waistband,
    Other,
}

impl PatternPieceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FrontBodice => "FrontBodice",
            Self::BackBodice => "BackBodice",
            Self::Sleeve => "Sleeve",
            Self::Collar => "Collar",
            Self::Pocket => "Pocket",
            Self::TrouserFront => "TrouserFront",
            Self::TrouserBack => "TrouserBack",
            Self::Facing => "Facing",
            Self::Waistband => "Waistband",
            Self::Other => "Other",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::FrontBodice => "Front Bodice",
            Self::BackBodice => "Back Bodice",
            Self::Sleeve => "Sleeve",
            Self::Collar => "Collar",
            Self::Pocket => "Pocket",
            Self::TrouserFront => "Trouser Front",
            Self::TrouserBack => "Trouser Back",
            Self::Facing => "Facing",
            Self::Waistband => "Waistband",
            Self::Other => "Other",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "FrontBodice" | "Front Bodice" => Self::FrontBodice,
            "BackBodice" | "Back Bodice" => Self::BackBodice,
            "Sleeve" => Self::Sleeve,
            "Collar" => Self::Collar,
            "Pocket" => Self::Pocket,
            "TrouserFront" | "Trouser Front" => Self::TrouserFront,
            "TrouserBack" | "Trouser Back" => Self::TrouserBack,
            "Facing" => Self::Facing,
            "Waistband" => Self::Waistband,
            _ => Self::Other,
        }
    }

    pub fn all() -> &'static [PatternPieceKind] {
        &[
            Self::FrontBodice,
            Self::BackBodice,
            Self::Sleeve,
            Self::Collar,
            Self::Pocket,
            Self::TrouserFront,
            Self::TrouserBack,
            Self::Facing,
            Self::Waistband,
            Self::Other,
        ]
    }
}

/// Honest calibration status badge for every captured pattern photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationBadge {
    MarkersDetected,
    IncompleteMarkers,
    Uncalibrated,
}

impl CalibrationBadge {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MarkersDetected => "MARKERS_DETECTED",
            Self::IncompleteMarkers => "UNCALIBRATED_INCOMPLETE_MARKERS",
            Self::Uncalibrated => "UNCALIBRATED",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "MARKERS_DETECTED" => Self::MarkersDetected,
            "UNCALIBRATED_INCOMPLETE_MARKERS" => Self::IncompleteMarkers,
            _ => Self::Uncalibrated,
        }
    }
}

/// Lifecycle state of an individual upload job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferJobState {
    Queued,
    InProgress,
    Retrying,
    Completed,
    Failed,
    Cancelled,
}

impl TransferJobState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "QUEUED",
            Self::InProgress => "IN_PROGRESS",
            Self::Retrying => "RETRYING",
            Self::Completed => "COMPLETED",
            Self::Failed => "FAILED",
            Self::Cancelled => "CANCELLED",
        }
    }
}

/// Individual immutable captured photograph stored inside a project.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureItem {
    pub capture_id: String,
    pub piece_name: String,
    pub piece_kind: PatternPieceKind,
    pub relative_image_path: String,
    pub sha256: String,
    pub byte_len: u64,
    pub width: u32,
    pub height: u32,
    pub exif_orientation: u8,
    pub sharpness_laplacian: f64,
    pub quality_ready: bool,
    pub calibration_badge: CalibrationBadge,
    pub captured_at_unix: u64,
    pub notes: String,
    pub transferred_at_unix: Option<u64>,
}

/// Offline garment capture project containing zero or more immutable pattern photos.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureProject {
    pub project_id: String,
    pub name: String,
    pub garment_style: String,
    pub notes: String,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub captures: Vec<CaptureItem>,
}

/// Immutable audit log entry for completed, failed, or cancelled transfers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferHistoryEntry {
    pub job_id: String,
    pub project_id: String,
    pub capture_id: String,
    pub target_desktop: String,
    pub state: TransferJobState,
    pub attempts: u32,
    pub sha256: String,
    pub message: String,
    pub timestamp_unix: u64,
}
