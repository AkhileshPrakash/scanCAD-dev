use crate::device::{CameraMode, CaptureError, CaptureFrame, CaptureSource, DeviceInfo};

/// Advertised capabilities of the Windows Media Foundation / DirectShow UVC adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsUvcCapabilities {
    pub compiled_in: bool,
    pub supports_mjpeg: bool,
    pub supports_nv12: bool,
    pub supports_still_max_res: bool,
    pub recommended_fallback: &'static str,
}

impl Default for WindowsUvcCapabilities {
    fn default() -> Self {
        Self {
            compiled_in: cfg!(feature = "uvc-windows-mf"),
            supports_mjpeg: cfg!(feature = "uvc-windows-mf"),
            supports_nv12: cfg!(feature = "uvc-windows-mf"),
            supports_still_max_res: cfg!(feature = "uvc-windows-mf"),
            recommended_fallback:
                "JPEG/PNG file import or Samsung Galaxy M20 USB MTP folder import",
        }
    }
}

/// Checks whether the Windows Media Foundation UVC backend is compiled in.
/// Never claims phantom connected cameras when disabled or unprobed.
pub fn probe_windows_uvc() -> Result<WindowsUvcCapabilities, CaptureError> {
    let caps = WindowsUvcCapabilities::default();
    if caps.compiled_in {
        Ok(caps)
    } else {
        Err(CaptureError::NotSupported(
            "Windows MSMF/DirectShow UVC backend feature (`uvc-windows-mf`) is disabled in this build. Use JPEG/PNG file import or enable the audited MSMF adapter on Windows 10/11.".to_string(),
        ))
    }
}

/// Adapter boundary implementing `CaptureSource` for Windows UVC devices via Media Foundation.
/// Bind `MFEnumDeviceSources` / `IMFSourceReader` inside this adapter once the Windows crate
/// version is audited in `UPSTREAM_LOCK.json`.
#[derive(Debug, Default)]
pub struct WindowsMsmfCaptureSource {
    selected_device: Option<String>,
    selected_mode: Option<CameraMode>,
}

impl WindowsMsmfCaptureSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn capabilities(&self) -> WindowsUvcCapabilities {
        WindowsUvcCapabilities::default()
    }
}

impl CaptureSource for WindowsMsmfCaptureSource {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError> {
        #[cfg(feature = "uvc-windows-mf")]
        {
            Err(CaptureError::NotSupported(
                "uvc-windows-mf adapter binding requires audited native Windows Media Foundation dependency from UPSTREAM_LOCK.json.".to_string(),
            ))
        }
        #[cfg(not(feature = "uvc-windows-mf"))]
        {
            Err(CaptureError::NotSupported(
                "Windows MSMF/DirectShow UVC backend is disabled in this build. Use JPEG/PNG file import.".to_string(),
            ))
        }
    }

    fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError> {
        if device_id.trim().is_empty() {
            return Err(CaptureError::NotFound(
                "Empty Windows UVC device ID".to_string(),
            ));
        }
        self.selected_device = Some(device_id.to_string());
        self.selected_mode = Some(mode.clone());
        Err(CaptureError::NotSupported(
            "Windows Media Foundation stream opening is deferred until native Windows hardware integration.".to_string(),
        ))
    }

    fn capture_still(&mut self) -> Result<CaptureFrame, CaptureError> {
        if self.selected_device.is_none() {
            return Err(CaptureError::NotFound(
                "No Windows UVC device selected".to_string(),
            ));
        }
        Err(CaptureError::NotSupported(
            "Windows Media Foundation still capture requires audited native MSMF binding."
                .to_string(),
        ))
    }

    fn close(&mut self) {
        self.selected_device = None;
        self.selected_mode = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_build_never_fabricates_windows_cameras() {
        let src = WindowsMsmfCaptureSource::new();
        assert!(matches!(
            src.list_devices(),
            Err(CaptureError::NotSupported(_))
        ));
        assert!(matches!(
            probe_windows_uvc(),
            Err(CaptureError::NotSupported(_))
        ));
    }
}
