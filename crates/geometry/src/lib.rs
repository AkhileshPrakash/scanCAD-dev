#![forbid(unsafe_code)]
//! Planar metric geometry, topology checks, measurements, and fitting.

pub mod fit;
pub mod measurement;
pub mod offset;
pub mod topology;

pub use fit::simplify_polyline_mm;
pub use measurement::{bounding_box, perimeter_mm, project_point_to_contour, signed_area_mm2};
pub use offset::explicit_offset_not_enabled;
pub use topology::{has_self_intersection, is_ccw};
