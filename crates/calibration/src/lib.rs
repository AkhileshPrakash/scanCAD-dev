#![forbid(unsafe_code)]
//! Camera profiles, planar homography solver, quality checks, and target generators.

pub mod homography;
pub mod profile;
pub mod quality;
pub mod targets;

pub use homography::{apply_homography, invert_3x3, solve_planar_homography};
pub use profile::default_unverified_profile;
pub use quality::assess_sampling_mm_per_px;
pub use targets::{FiducialBoardConfig, generate_fiducial_board_svg};
