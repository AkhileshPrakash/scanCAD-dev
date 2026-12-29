use crate::device::{CameraMode, CaptureError, CaptureFrame, CaptureSource, DeviceInfo};

/// Advertised capabilities of the Linux V4L2 camera adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxV4l2Capabilities {
    pub compiled_in: bool,
    pub supports_mjpeg: bool,
    pub supports_yuyv: bool,
    pub supports_still_max_res: bool,
    pub recommended_fallback: &'static str,
}

impl Default for LinuxV4l2Capabilities {
    fn default() -> Self {
        Self {
            compiled_in: cfg!(feature = "uvc-linux-v4l2"),
            supports_mjpeg: cfg!(feature = "uvc-linux-v4l2"),
            supports_yuyv: cfg!(feature = "uvc-linux-v4l2"),
            supports_still_max_res: cfg!(feature = "uvc-linux-v4l2"),
            recommended_fallback:
                "JPEG/PNG file import or Samsung Galaxy M20 USB MTP folder import",
        }
    }
}

/// Checks whether the Linux V4L2 backend is compiled in.
/// Never claims phantom connected cameras when disabled or unprobed.
pub fn probe_linux_v4l2() -> Result<LinuxV4l2Capabilities, CaptureError> {
    let caps = LinuxV4l2Capabilities::default();
    if caps.compiled_in {
        Ok(caps)
    } else {
        Err(CaptureError::NotSupported(
            "Linux V4L2 UVC backend feature (`uvc-linux-v4l2`) is disabled in this build. Use JPEG/PNG file import or enable the audited V4L2 adapter on Ubuntu.".to_string(),
        ))
    }
}

/// Adapter boundary implementing `CaptureSource` for Linux `/dev/video*` UVC devices.
/// On native Ubuntu builds with `uvc-linux-v4l2` enabled and an audited V4L2 crate pinned
/// in `UPSTREAM_LOCK.json`, bind `VIDIOC_QUERYCAP` / `VIDIOC_ENUM_FRAMESIZES` / mmap streaming here.
#[derive(Debug, Default)]
pub struct LinuxV4l2CaptureSource {
    selected_device: Option<String>,
    selected_mode: Option<CameraMode>,
}

impl LinuxV4l2CaptureSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn capabilities(&self) -> LinuxV4l2Capabilities {
        LinuxV4l2Capabilities::default()
    }
}

impl CaptureSource for LinuxV4l2CaptureSource {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError> {
        #[cfg(feature = "uvc-linux-v4l2")]
        {
            Err(CaptureError::NotSupported(
                "uvc-linux-v4l2 adapter binding requires audited native V4L2 dependency from UPSTREAM_LOCK.json on Ubuntu.".to_string(),
            ))
        }
        #[cfg(not(feature = "uvc-linux-v4l2"))]
        {
            Err(CaptureError::NotSupported(
                "Linux V4L2 UVC backend is disabled in this build. Use JPEG/PNG file import."
                    .to_string(),
            ))
        }
    }

    fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError> {
        if device_id.trim().is_empty() {
            return Err(CaptureError::NotFound("Empty V4L2 device ID".to_string()));
        }
        self.selected_device = Some(device_id.to_string());
        self.selected_mode = Some(mode.clone());
        Err(CaptureError::NotSupported(
            "Linux V4L2 stream opening is deferred until native Ubuntu hardware integration."
                .to_string(),
        ))
    }

    fn capture_still(&mut self) -> Result<CaptureFrame, CaptureError> {
        if self.selected_device.is_none() {
            return Err(CaptureError::NotFound(
                "No V4L2 device selected".to_string(),
            ));
        }
        Err(CaptureError::NotSupported(
            "Linux V4L2 still capture requires audited native V4L2 driver binding.".to_string(),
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
    fn default_build_never_fabricates_linux_cameras() {
        let src = LinuxV4l2CaptureSource::new();
        assert!(matches!(
            src.list_devices(),
            Err(CaptureError::NotSupported(_))
        ));
        assert!(matches!(
            probe_linux_v4l2(),
            Err(CaptureError::NotSupported(_))
        ));
    }
}
