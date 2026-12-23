use crate::device::CaptureError;

/// Placeholder guard for native Windows Media Foundation / DirectShow UVC backend (scheduled P5-T02).
/// Never claims phantom connected cameras.
pub fn probe_windows_uvc() -> Result<(), CaptureError> {
    Err(CaptureError::NotSupported(
        "Windows MSMF/DirectShow UVC backend is not yet enabled. Use JPEG/PNG file import or enable in P5-T02.".to_string(),
    ))
}
