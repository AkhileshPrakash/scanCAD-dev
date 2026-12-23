use scancad_pattern_core::{CalibrationProfile, CalibrationStatus};

/// Creates a blank unverified camera profile keyed by device/mode/resolution.
/// Changing zoom, focus, lens mode, or resolution invalidates the profile.
pub fn default_unverified_profile(
    id: impl Into<String>,
    camera_identity: impl Into<String>,
    width_px: u32,
    height_px: u32,
) -> CalibrationProfile {
    CalibrationProfile {
        id: id.into(),
        camera_identity: camera_identity.into(),
        lens_mode: "rear-main-unverified".to_string(),
        width_px,
        height_px,
        focus_zoom_state: "unverified".to_string(),
        intrinsic_matrix: None,
        distortion_coeffs: Vec::new(),
        board_spec_description: "Not yet calibrated".to_string(),
        mean_reprojection_err_px: None,
        status: CalibrationStatus::Unverified,
        revision: 1,
    }
}
