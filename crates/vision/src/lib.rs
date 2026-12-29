#![forbid(unsafe_code)]
//! Segmentation, illumination normalization, contour extraction, and textile feature proposals.

pub mod contours;
pub mod feature_proposals;
pub mod illumination;
pub mod opencv_adapter;
pub mod quality_checks;
pub mod segment;

pub use contours::{
    compress_collinear_pixels, extract_piece_candidates, label_connected_components,
    trace_moore_contour, ContourRejectReason, ExtractedHole, ExtractedPieceCandidate,
    ExtractionConfig, ExtractionSummary, PixelBounds,
};
pub use feature_proposals::{
    propose_all_features, propose_dart_candidates, propose_drill_holes,
    propose_fold_line_candidates, propose_grainline_proposal, propose_v_notch_candidates,
    DartProposal, DrillProposal, FeatureProposalBundle, FoldLineProposal, GrainLineProposal,
    NotchProposal, ProposedFeatureKind,
};
pub use illumination::normalize_flat_field;
pub use opencv_adapter::{opencv_vision_capabilities, OpenCvVisionCapabilities};
pub use quality_checks::{
    evaluate_image_quality, exposure_stats, frame_motion_mad, laplacian_variance, touches_border,
    CheckStatus, ImageQualityReport, QualityCheckItem, QualityThresholds,
};
pub use segment::{
    adaptive_threshold_mask, detect_polarity_from_borders, morph_close_3x3, morph_dilate_3x3,
    morph_erode_3x3, morph_open_3x3, otsu_threshold, threshold_mask, Polarity,
};
