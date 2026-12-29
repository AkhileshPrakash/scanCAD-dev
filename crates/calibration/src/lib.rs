#![forbid(unsafe_code)]
//! Camera profiles, planar homography solvers, ChArUco board generator, and quality checks.

pub mod aruco;
pub mod charuco;
pub mod checkerboard;
pub mod homography;
pub mod intrinsics;
pub mod opencv_adapter;
pub mod profile;
pub mod quality;
pub mod targets;

pub use aruco::{
    aruco_marker_grid, decode_aruco_4x4_50, decode_aruco_marker_in_quad,
    detect_aruco_markers_in_gray, detect_charuco_corners_in_gray,
    estimate_intrinsics_from_planar_correspondences, generate_genuine_charuco_board_svg,
    ArucoMatch, CalibrationProfile, DetectedArucoMarker, DetectedCharucoCorner, ARUCO_DICT_NAME,
    DEFAULT_MAX_HAMMING, DICT_4X4_50_BYTES,
};
pub use charuco::{
    detect_dark_fiducial_centroids, generate_charuco_board_svg, order_quad_tl_tr_br_bl,
    solve_homography_from_four_fiducials, solve_homography_least_squares, CharucoBoardConfig,
};
pub use checkerboard::{
    calibrate_planar_with_k1, check_measurement_drift, decode_fiducial_4x4, detect_saddle_corners,
    CalibrationConfidence, SaddleCorner,
};
pub use homography::{apply_homography, invert_3x3, solve_planar_homography};
pub use intrinsics::{evaluate_scale_checks, DriftLogEntry, IntrinsicLensModel};
pub use opencv_adapter::{opencv_calib_capabilities, OpenCvCalibCapabilities};
pub use profile::default_unverified_profile;
pub use quality::assess_sampling_mm_per_px;
pub use targets::{generate_fiducial_board_svg, FiducialBoardConfig};
