#![forbid(unsafe_code)]
//! Pure Rust domain model for **scanCAD by Nexvora**.
//!
//! Contains zero OpenCV, GUI, network, or OS filesystem dependencies.

pub mod brand;
pub mod commands;
pub mod model;
pub mod preferences;
pub mod units;
pub mod validation;

pub use brand::{APP_NAME, DISPLAY_LOCKUP, LICENSE_SPDX, PACKAGE_NAME, PUBLISHER};
pub use commands::{CommandHistory, EditCommand};
pub use model::{
    BoundaryRole, CalibrationProfile, CalibrationStatus, CaptureTransform, CheckDistance,
    CheckResidual, ContourPath, DrillPoint, EdgeZone, EvidenceSource, ExportDisposition,
    ExportLabel, ExportReport, FeatureStatus, GrainLine, InternalLine, InternalRole, Notch,
    NotchKind, PatternPiece, PieceSide, Project, SeamAllowanceEdge, Segment, SourceImage,
    WorkflowState,
};
pub use preferences::{
    CanvasBackground, GeometryPalette, OperatingMode, PanelLayout, Rgb, SessionPreferences,
    ShortcutAction, ShortcutMap, UiTheme,
};
pub use units::{DisplayUnit, Mm, PixelPoint, WorldPointMm};
pub use validation::{
    classify_export_label, validate_piece, validate_project, Severity, ValidationFinding,
};
