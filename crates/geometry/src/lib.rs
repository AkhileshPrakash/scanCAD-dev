#![forbid(unsafe_code)]
//! Planar metric geometry, topology checks, measurements, fitting, and explicit seam offsets.

pub mod fit;
pub mod measurement;
pub mod offset;
pub mod qc;
pub mod smooth;
pub mod topology;
pub mod transform;

pub use fit::{fit_contour_with_protected_anchors, simplify_polyline_mm, CurveFitReport};
pub use measurement::{
    bounding_box, contour_path_length_mm, format_length_display, perimeter_mm,
    project_point_to_contour, relocate_notch_or_flag, segment_length_mm, signed_area_mm2,
    EdgeProjection,
};
pub use offset::{compute_per_edge_offset_polygon, explicit_offset_not_enabled, OffsetResult};
pub use qc::{
    apply_grade_spec, audit_contour_segments, evaluate_piece_qc, GradePointRule, PieceQcReport,
    SizeGradeSpec,
};
pub use smooth::{detect_protected_corners, eval_cubic_bezier, smooth_preserving_anchors};
pub use topology::{has_self_intersection, is_ccw};
pub use transform::{
    compare_contours_mm, duplicate_piece, mirror_piece_horizontal, reflect_point_across_line,
    rotate_piece, rotate_point, unfold_half_pattern, OverlayComparison,
};
