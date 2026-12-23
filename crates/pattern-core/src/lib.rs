#![forbid(unsafe_code)]
//! Pure Rust domain model for **scanCAD by Nexvora**.
//!
//! Contains zero OpenCV, GUI, network, or OS filesystem dependencies.

pub mod brand;
pub mod commands;
pub mod model;
pub mod units;
pub mod validation;

pub use brand::{APP_NAME, DISPLAY_LOCKUP, PACKAGE_NAME, PUBLISHER};
pub use commands::{CommandHistory, EditCommand};
pub use model::{
    BoundaryRole, CalibrationProfile, CalibrationStatus, CaptureTransform, CheckDistance,
    CheckResidual, ContourPath, DrillPoint, EvidenceSource, ExportDisposition, ExportReport,
    FeatureStatus, GrainLine, InternalLine, InternalRole, Notch, NotchKind, PatternPiece,
    Project, Segment, SourceImage, WorkflowState,
};
pub use units::{DisplayUnit, Mm, PixelPoint, WorldPointMm};
pub use validation::{Severity, ValidationFinding, validate_piece, validate_project};
