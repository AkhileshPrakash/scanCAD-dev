use crate::device::CaptureError;

/// Placeholder guard for native Linux V4L2 camera backend (scheduled P5-T02).
/// Never claims phantom connected cameras.
pub fn probe_linux_v4l2() -> Result<(), CaptureError> {
    Err(CaptureError::NotSupported(
        "Linux V4L2 UVC backend is not yet enabled. Use JPEG/PNG file import or enable in P5-T02.".to_string(),
    ))
}
