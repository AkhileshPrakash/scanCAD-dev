#![forbid(unsafe_code)]
//! Segmentation, contour extraction, and textile feature proposals.

pub mod contours;
pub mod feature_proposals;
pub mod segment;

pub use segment::{Polarity, otsu_threshold, threshold_mask};
