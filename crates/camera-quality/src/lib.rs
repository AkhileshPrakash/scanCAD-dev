#![forbid(unsafe_code)]
//! Shared lightweight garment-pattern capture guidance and deterministic camera simulator.
//!
//! Reuses `scancad-vision::quality_checks` and `scancad-calibration::aruco` directly —
//! zero duplicate marker or blur math, zero AI model downloads, zero `unsafe`.

pub mod guidance;
pub mod simulator;

pub use guidance::{
    analyze_capture_frame, estimate_quad_skew_ratio, quadrant_luminance_spread,
    CalibrationGuidanceStatus, CaptureGuidanceReport, GuidanceIssue, GuidanceSeverity,
};
pub use simulator::{
    list_camera_profiles, render_simulated_pattern, CameraProfileSpec, SimulationParams,
    SimulatedCapture,
};
